"""Regression and hardening tests for core Python backend and preprocessing modules."""

from __future__ import annotations

import hashlib
import io
import json
import math
import stat
import struct
import sys
import threading
import time
import urllib.request
import zipfile
from pathlib import Path
from unittest.mock import MagicMock

import cv2
import numpy as np
import pytest

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "src"
if str(SRC) not in sys.path:
    sys.path.insert(0, str(SRC))

import asset_workspace as aw  # noqa: E402
import fh6_shape_catalog as fsc  # noqa: E402
import fh6_typecode_export as fte  # noqa: E402
import fh6_typecode_import as fti  # noqa: E402
import fh6_typecode_trim as ftt  # noqa: E402
import generator_backend as gb  # noqa: E402
import geometry_json as gj  # noqa: E402
import main as importer_main  # noqa: E402
import native  # noqa: E402
import preprocess.luma as luma_mod  # noqa: E402
import preprocess.subject_mask as sm  # noqa: E402
import security_policy as sp  # noqa: E402
import self_updater as su  # noqa: E402
import ui_preferences as up  # noqa: E402


# ---------------------------------------------------------------------------
# 1. subject_mask: thread-safety & ONNX download hardening
# ---------------------------------------------------------------------------

def test_onnx_inference_is_serialized_across_threads(monkeypatch, tmp_path):
    in_flight = 0
    max_in_flight = 0
    guard = threading.Lock()

    class _FakeNet:
        def setInput(self, blob):
            nonlocal in_flight, max_in_flight
            with guard:
                in_flight += 1
                max_in_flight = max(max_in_flight, in_flight)
            self._last = float(blob.mean())

        def forward(self):
            nonlocal in_flight
            time.sleep(0.015)
            val = self._last
            with guard:
                in_flight -= 1
            arr = np.linspace(val, val + 1.0, 16, dtype=np.float32).reshape(1, 1, 4, 4)
            return arr

    fake_model = tmp_path / "u2netp.onnx"
    fake_model.write_bytes(b"x")
    monkeypatch.setattr(sm, "_get_onnx_net", lambda _p: _FakeNet())

    imgs = [np.full((16, 16, 3), i * 20, dtype=np.uint8) for i in range(4)]
    results = [None] * 4
    errors = []

    def _worker(idx: int):
        try:
            results[idx] = sm._detect_subject_mask_onnx(imgs[idx], fake_model)
        except Exception as exc:
            errors.append(exc)

    threads = [threading.Thread(target=_worker, args=(i,)) for i in range(4)]
    for t in threads:
        t.start()
    for t in threads:
        t.join(timeout=5)

    assert not errors
    assert max_in_flight == 1
    assert all(r is not None and r.shape == (16, 16) for r in results)


def test_ensure_u2netp_model_url_validation_and_sha256(monkeypatch, tmp_path):
    monkeypatch.setattr(sm, "BUNDLED_MODELS_DIR", tmp_path / "no_bundled")
    monkeypatch.delenv("FORZA_PAINTER_OFFLINE", raising=False)

    # Untrusted URL / non-https rejected immediately
    monkeypatch.setenv("FORZA_PAINTER_U2NETP_URL", "http://github.com/u2netp.onnx")
    assert sm._ensure_u2netp_model(tmp_path / "m1", allow_download=True) is None
    monkeypatch.setenv("FORZA_PAINTER_U2NETP_URL", "file:///C:/Windows/win.ini")
    assert sm._ensure_u2netp_model(tmp_path / "m2", allow_download=True) is None
    monkeypatch.setenv("FORZA_PAINTER_U2NETP_URL", "https://evil.example.com/u2netp.onnx")
    assert sm._ensure_u2netp_model(tmp_path / "m3", allow_download=True) is None

    # Bad SHA-256 rejected and temp file removed
    monkeypatch.setenv("FORZA_PAINTER_U2NETP_URL", sm.DEFAULT_U2NETP_URL)
    bad_payload = b"Z" * (120 * 1024)

    class _FakeResp:
        def __init__(self, data: bytes):
            self._buf = io.BytesIO(data)

        def geturl(self):
            return sm.DEFAULT_U2NETP_URL

        def read(self, n=-1):
            return self._buf.read(n)

        def __enter__(self):
            return self

        def __exit__(self, *_a):
            return False

    class _FakeOpener:
        def __init__(self, data: bytes):
            self._data = data

        def open(self, _url, timeout=15):
            return _FakeResp(self._data)

    monkeypatch.setattr(sm.urllib.request, "build_opener", lambda *_a: _FakeOpener(bad_payload))
    models_dir = tmp_path / "m_bad"
    assert sm._ensure_u2netp_model(models_dir, allow_download=True) is None
    assert not (models_dir / sm.U2NETP_FILENAME).exists()
    assert not list(models_dir.glob("*.tmp.onnx"))

    # Oversized payload rejected (> 20 MB cap)
    oversized = b"A" * (sm._MAX_MODEL_BYTES + 1024)
    monkeypatch.setattr(sm.urllib.request, "build_opener", lambda *_a: _FakeOpener(oversized))
    models_big = tmp_path / "m_big"
    assert sm._ensure_u2netp_model(models_big, allow_download=True) is None
    assert not (models_big / sm.U2NETP_FILENAME).exists()


# ---------------------------------------------------------------------------
# 2. self_updater & app.fetch_text_url hardening
# ---------------------------------------------------------------------------

def test_self_updater_sanitize_asset_and_version(tmp_path):
    with pytest.raises(ValueError, match="Unsafe update asset name"):
        su._sanitize_asset_name("../evil.exe", "update.exe")
    with pytest.raises(ValueError, match="Unsafe update asset name"):
        su._sanitize_asset_name("sub/evil.exe", "update.exe")
    with pytest.raises(ValueError, match="Unsafe update asset name"):
        su._sanitize_asset_name("evil\\..\\a.exe", "update.exe")
    assert su._sanitize_asset_name("forza-painter-v2.1.0.exe", "update.exe") == "forza-painter-v2.1.0.exe"

    exe = tmp_path / "forza-painter-fh6-enhanced-v2.0.1.exe"
    with pytest.raises(ValueError, match="Invalid update version"):
        su.resolve_frozen_target_exe(exe, "2.0.1;calc")


def test_self_updater_redirect_handler_and_size_and_sha_required(tmp_path):
    handler = su.TrustedGitHubRedirectHandler()
    req = urllib.request.Request("https://github.com/a/b")
    with pytest.raises(ValueError, match="Untrusted redirect"):
        handler.redirect_request(req, None, 302, "Found", {}, "https://evil.example.com/x")

    with pytest.raises(ValueError, match="Missing required SHA-256"):
        su.download_update_asset(
            "https://github.com/alekz37/forza-painter-fh6-enhanced/releases/download/v2.0.0/a.exe",
            tmp_path / "a.exe",
            require_sha256=True,
        )

    import app as app_mod

    with pytest.raises(ValueError, match="Untrusted URL"):
        app_mod.fetch_text_url("https://evil.example.com/version.py")


def test_safe_extract_zip_rejects_symlink_and_spoofed_size(tmp_path):
    sym_zip = tmp_path / "sym.zip"
    with zipfile.ZipFile(sym_zip, "w") as zf:
        info = zipfile.ZipInfo("evil_link")
        info.create_system = 3  # Unix
        info.external_attr = (stat.S_IFLNK | 0o777) << 16
        zf.writestr(info, "/etc/passwd")
    with pytest.raises(ValueError, match="symlink"):
        su.safe_extract_zip(sym_zip, tmp_path / "out_sym")

    # Spoofed header file_size=0 must still fail when real streamed bytes exceed cap
    big_zip = tmp_path / "spoof.zip"
    with zipfile.ZipFile(big_zip, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        zf.writestr("payload.bin", b"B" * 4096)
    with pytest.raises(ValueError, match="safety limit"):
        su.safe_extract_zip(big_zip, tmp_path / "out_spoof", max_total_bytes=512)


# ---------------------------------------------------------------------------
# 3. fh6_typecode_import bounds & backup-before-write + fh6_typecode_trim bounds
# ---------------------------------------------------------------------------

def test_fh6_typecode_import_rejects_oob_and_backs_up_before_write(monkeypatch, tmp_path):
    src_json = tmp_path / "shapes.json"
    src_json.write_text(
        json.dumps([
            {"type": 0x100065, "data": [10, 20, 1.0, 1.0, 0.0, 0.0], "color": [255, 0, 0, 255]}
        ]),
        encoding="utf-8",
    )
    backup = tmp_path / "backup.json"
    report = tmp_path / "report.json"

    # Sparse/OOB index >= template_count must raise BEFORE opening process
    monkeypatch.setattr(
        fti,
        "load_shapes",
        lambda *_a, **_kw: ([{
            "index": 5, "x": 1.0, "y": 2.0, "sx": 1.0, "sy": 1.0,
            "rotation": 0.0, "skew": 0.0, "color": [255, 0, 0, 255],
            "mask": False, "shape_word": 0x65, "shape_byte": 0x65,
            "page_byte": 0, "type_code": 0x100065,
        }], []),
    )
    opened = []
    monkeypatch.setattr(fti, "open_process", lambda *_a: opened.append(True) or 99)
    monkeypatch.setattr(
        sys, "argv",
        ["fh6_typecode_import.py", "--pid", "1", "--table", "0x1000", "--template-count", "3",
         "--json", str(src_json), "--backup", str(backup), "--report", str(report), "--write"],
    )
    with pytest.raises(ValueError, match="out of bounds"):
        fti.main()
    assert not opened

    # Backup must be written BEFORE write_memory executes (even if write_memory raises)
    monkeypatch.setattr(
        fti,
        "load_shapes",
        lambda *_a, **_kw: ([{
            "index": 0, "x": 1.0, "y": 2.0, "sx": 1.0, "sy": 1.0,
            "rotation": 0.0, "skew": 0.0, "color": [255, 0, 0, 255],
            "mask": False, "shape_word": 0x65, "shape_byte": 0x65,
            "page_byte": 0, "type_code": 0x100065,
        }], []),
    )
    monkeypatch.setattr(fti, "close_handle", lambda _h: None)
    monkeypatch.setattr(fti, "ptr_at", lambda _h, _t, _i: 0x200000)
    monkeypatch.setattr(fti, "read_layer_blob", lambda _h, _p: (bytes(fti.FULL_LAYER_SIZE), fti.FULL_LAYER_SIZE))

    def _boom_write(*_a, **_kw):
        assert backup.is_file(), "Backup must exist on disk BEFORE write_memory is called"
        raise RuntimeError("simulated write failure")

    monkeypatch.setattr(fti, "write_memory", _boom_write)
    with pytest.raises(RuntimeError, match="simulated write failure"):
        fti.main()
    assert backup.is_file()


def test_fh6_typecode_trim_bounds_validation(monkeypatch, tmp_path):
    header = bytearray(ftt.HEADER_SIZE)
    struct.pack_into("<H", header, ftt.COUNT_OFF, 10)
    struct.pack_into("<Q", header, ftt.TABLE_BEGIN_OFF, 0x100000)
    struct.pack_into("<Q", header, ftt.TABLE_END_OFF, 0x100050)
    struct.pack_into("<Q", header, ftt.TABLE_CAP_OFF, 0x100050)

    monkeypatch.setattr(ftt, "open_process", lambda *_a: 42)
    monkeypatch.setattr(ftt, "close_handle", lambda _h: None)
    monkeypatch.setattr(ftt, "read_memory", lambda *_a: bytes(header))
    written = []
    monkeypatch.setattr(ftt, "write_memory", lambda *_a: written.append(_a))

    backup = tmp_path / "trim_backup.json"
    monkeypatch.setattr(
        sys, "argv",
        ["fh6_typecode_trim.py", "--pid", "1", "--group", "0x200000",
         "--new-count", "11", "--backup", str(backup), "--write"],
    )
    with pytest.raises(ValueError, match="out of valid range"):
        ftt.main()
    assert not written

    # Valid trim writes count and new_end
    monkeypatch.setattr(
        sys, "argv",
        ["fh6_typecode_trim.py", "--pid", "1", "--group", "0x200000",
         "--new-count", "5", "--trim-vector-end", "--backup", str(backup), "--write"],
    )
    ftt.main()
    assert len(written) == 2
    assert backup.is_file()


# ---------------------------------------------------------------------------
# 4. generator_backend: parallel INI & stat() OSError safety
# ---------------------------------------------------------------------------

def test_generator_backend_custom_ini_atomic_and_stat_safe(tmp_path, monkeypatch):
    monkeypatch.setattr(gb, "CUSTOM_SETTINGS_DIR", tmp_path / "custom")
    base = gb.SettingProfile(
        index=1,
        source="builtin",
        path=tmp_path / "base.ini",
        label="Base",
        description="desc",
        values={"maxResolution": "512"},
    )
    p1 = gb.write_custom_settings(base, {"maxResolution": "256"})
    assert p1.path.is_file()
    assert p1.path.name.startswith("custom.")
    assert "maxResolution = 256" in p1.path.read_text(encoding="utf-8")

    # Vanishing file in generated_jsons / best_geometry_jsons should not raise
    img = tmp_path / "art.png"
    img.write_bytes(b"img")
    good_json = tmp_path / "art.json"
    good_json.write_text(
        json.dumps([{"type": 1, "data": [0, 0, 100, 100], "color": [0, 0, 0, 255]}]),
        encoding="utf-8",
    )
    bad_json = tmp_path / "art.10.json"
    bad_json.write_text("{}", encoding="utf-8")

    orig_stat = Path.stat

    def flaky_stat(self, *a, **kw):
        if self.name == "art.10.json":
            raise FileNotFoundError(self)
        return orig_stat(self, *a, **kw)

    monkeypatch.setattr(Path, "stat", flaky_stat)
    assert gb.generated_jsons(img, tmp_path / "out") == [good_json]
    assert gb.best_geometry_jsons([good_json, bad_json]) == [good_json]


# ---------------------------------------------------------------------------
# 5. native.py access flags & main.py null checks
# ---------------------------------------------------------------------------

def test_native_access_flags_and_main_null_checks(monkeypatch):
    assert native.PROCESS_READ_ACCESS != native.PROCESS_WRITE_ACCESS
    assert not (native.PROCESS_READ_ACCESS & native.PROCESS_VM_WRITE)
    assert native.PROCESS_WRITE_ACCESS & native.PROCESS_VM_WRITE

    monkeypatch.setattr(importer_main, "dereference_pointer", lambda *_a: 0)
    monkeypatch.setattr(importer_main, "get_base_address", lambda *_a: 0x140000000)
    monkeypatch.setattr(importer_main, "find_livery_signature", lambda *_a: (0x140001000, b"\x90"))
    monkeypatch.setattr(importer_main, "read_long", lambda *_a: 123)

    profile = MagicMock()
    profile.label = "FH6"
    profile.validation_mirror_offset = 8
    profile.livery_root_pointer_offset = 16
    profile.editor_pointer_offset = 24
    profile.livery_pointer_offset = 32
    assert importer_main.calculate_CLivery(1234, profile) == -1
    assert importer_main.draw_memory_shape(1234, profile, MagicMock(), 0, 0x1000, 10) is False


# ---------------------------------------------------------------------------
# 6. asset_workspace & ui_preferences atomicity + pixel_art + broken import
# ---------------------------------------------------------------------------

def test_asset_workspace_and_preferences_hardening(tmp_path, monkeypatch):
    monkeypatch.setattr(aw, "IMAGE_WORKSPACE_ROOT", tmp_path / "ws" / "images")
    monkeypatch.setattr(aw, "TEXT_VINYL_WORKSPACE_ROOT", tmp_path / "ws" / "text")
    monkeypatch.setattr(aw, "PIXEL_ART_WORKSPACE_ROOT", tmp_path / "ws" / "pixel")

    src = tmp_path / "sample.png"
    src.write_bytes(b"png")
    base = aw.generator_json_output_base(src, "luma_band")
    assert base.name.endswith("_luma_band")

    # iter_workspaces includes pixel_art and labels it properly
    (tmp_path / "ws" / "pixel" / "sprite1").mkdir(parents=True)
    found = aw.iter_workspaces(None)
    assert any(p.kind == "pixel_art" and p.workspace_id == "sprite1" for p in found)

    # Atomic manifest write
    ws = aw.image_workspace(src)
    aw.write_manifest(ws, {"source_name": "sample.png"})
    assert ws.manifest.is_file()
    assert json.loads(ws.manifest.read_text(encoding="utf-8"))["source_name"] == "sample.png"

    # Atomic UI preferences save
    pref_path = tmp_path / "prefs" / "ui_preferences.json"
    monkeypatch.setattr(up, "PREFERENCES_PATH", pref_path)
    up.save_ui_preferences({"ui_theme": "oled"})
    assert pref_path.is_file()
    assert json.loads(pref_path.read_text(encoding="utf-8"))["ui_theme"] == "oled"


# ---------------------------------------------------------------------------
# 7. luma.py Unicode path support
# ---------------------------------------------------------------------------

def test_luma_band_supports_unicode_paths(tmp_path):
    uni_dir = tmp_path / "caffè_日本語"
    uni_dir.mkdir()
    src = uni_dir / "tést_画像.png"
    img = np.full((32, 32, 3), (80, 120, 200), dtype=np.uint8)
    ok, enc = cv2.imencode(".png", img)
    assert ok
    src.write_bytes(enc.tobytes())

    out = luma_mod.luma_band(src, uni_dir / "out_日本語.png")
    assert out.is_file()
    decoded = cv2.imdecode(np.fromfile(str(out), dtype=np.uint8), cv2.IMREAD_UNCHANGED)
    assert decoded is not None and decoded.shape == (32, 32, 3)


# ---------------------------------------------------------------------------
# 8. geometry_json color & finiteness & policy caps
# ---------------------------------------------------------------------------

def test_geometry_json_color_and_bounds_validation():
    # Integer [0, 0, 0, 1] must stay alpha=1, NOT get scaled to 255
    assert gj._normalize_color([0, 0, 0, 1]) == [0, 0, 0, 1]
    assert gj._normalize_color([0.5, 0.5, 0.5, 1.0]) == [128, 128, 128, 255]
    assert gj._normalize_color([math.nan, 0, 0, 255]) is None
    assert gj._normalize_color([math.inf, 0, 0, 255]) is None

    assert gj._normalize_data({"type": 1, "data": [0, 0, math.nan, 10]}, 1) is None
    assert gj._normalize_data({"type": 1, "data": [0, 0, 10, math.inf]}, 1) is None

    too_many = [
        {"type": 1, "data": [0, 0, 10, 10], "color": [255, 0, 0, 255]}
        for _ in range(sp.MAX_GEOMETRY_SHAPES + 5)
    ]
    with pytest.raises(ValueError, match="maximum shape count"):
        gj.normalize_geometry_payload(too_many)

    too_big = [
        {"type": 1, "data": [0, 0, sp.MAX_IMAGE_DIMENSION + 1, 100], "color": [0, 0, 0, 255]}
    ]
    with pytest.raises(ValueError, match="maximum"):
        gj.normalize_geometry_payload(too_big)


# ---------------------------------------------------------------------------
# 9. Pure-logic coverage for fh6_typecode_export & fh6_shape_catalog
# ---------------------------------------------------------------------------

def test_fh6_typecode_export_validate_editable_group():
    good_meta = {
        "group": "0x200000000",
        "count_u16_0x5a": 100,
        "table_begin_0x78": "0x200001000",
        "table_end_0x80": "0x200001320",
        "table_capacity_0x88": "0x200001320",
        "vector_count": 100,
        "capacity_count": 100,
    }
    ok, reasons = fte.validate_editable_group(good_meta, 100, 0x200001000)
    assert ok is True
    assert reasons == []

    bad_meta = dict(good_meta, group="0x1000", table_begin_0x78="0x200002000")
    ok2, reasons2 = fte.validate_editable_group(bad_meta, 100, 0x200001000)
    assert ok2 is False
    assert reasons2


def test_fh6_shape_catalog_encoding_and_lookup():
    entry = fsc.ShapeCatalogEntry(
        section="Primitives",
        tab_order=1,
        family="Basic",
        slot=1,
        shape_name="Square",
        type_code=0x100065,
        shape_word=0x65,
        page_byte=0,
        low_byte=0x65,
        confidence="confirmed",
    )
    cat = fsc.ShapeCatalog(
        path=Path("dummy.csv"),
        entries_by_code={entry.type_code: entry},
        entries_by_family_name={("Basic", "Square"): entry},
        known_type_codes=frozenset({entry.type_code}),
        duplicate_type_codes=(),
        row_count=1,
    )
    assert cat.is_known(0x100065) is True
    assert cat.type_code_for("Basic", "Square") == 0x100065
    assert cat.describe(0x100065) == "Basic / Square"
    assert fsc.ShapeCatalog.encoding_matches(0x100065, 0x65) is True
    assert fsc.ShapeCatalog.encoding_matches(0x100065, 0x66) is False


def test_self_updater_source_zip_fallback_skips_sha256_requirement(tmp_path: Path, monkeypatch):
    import io
    import zipfile
    import self_updater

    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as zf:
        zf.writestr("repo-main/src/version.py", '__version__ = "2.0.6"\n')
    zip_bytes = buf.getvalue()

    class _FakeResp:
        def __init__(self, data: bytes, url: str):
            self._bio = io.BytesIO(data)
            self._url = url
            self.headers = {"Content-Length": str(len(data))}

        def read(self, n: int = -1) -> bytes:
            return self._bio.read(n)

        def geturl(self) -> str:
            return self._url

        def __enter__(self):
            return self

        def __exit__(self, *args):
            return False

    monkeypatch.setattr(
        self_updater.urllib.request,
        "urlopen",
        lambda req, timeout=30: _FakeResp(zip_bytes, req.full_url if hasattr(req, "full_url") else str(req)),
    )

    root = tmp_path / "app"
    root.mkdir()
    stage = tmp_path / "stage"

    info_zipball = self_updater.UpdateInfo(
        status="available",
        current="2.0.5",
        latest="2.0.6",
        changelog="",
        release_url="https://github.com/alekz37/forza-painter-fh6-enhanced/releases/tag/v2.0.6",
        asset_name="source.zip",
        asset_url="https://api.github.com/repos/alekz37/forza-painter-fh6-enhanced/zipball/v2.0.6",
        asset_size=0,
        asset_sha256="",
        install_mode="portable_zip",
        can_auto_install=True,
        source="github_release",
    )
    script = self_updater.install_and_restart(
        info_zipball,
        root=root,
        data_root=stage,
        spawn_helper=False,
    )
    assert script.is_file()

    info_uploaded = self_updater.UpdateInfo(
        status="available",
        current="2.0.5",
        latest="2.0.6",
        changelog="",
        release_url="https://github.com/alekz37/forza-painter-fh6-enhanced/releases/tag/v2.0.6",
        asset_name="forza-painter-fh6-v2.0.6.zip",
        asset_url="https://github.com/alekz37/forza-painter-fh6-enhanced/releases/download/v2.0.6/forza-painter-fh6-v2.0.6.zip",
        asset_size=len(zip_bytes),
        asset_sha256="",
        install_mode="portable_zip",
        can_auto_install=True,
        source="github_release",
    )
    with pytest.raises(ValueError, match="SHA-256"):
        self_updater.install_and_restart(
            info_uploaded,
            root=root,
            data_root=tmp_path / "stage2",
            spawn_helper=False,
        )
