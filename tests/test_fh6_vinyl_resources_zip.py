from __future__ import annotations

import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "src"
if str(SRC) not in sys.path:
    sys.path.insert(0, str(SRC))

import fh6_vinyl_resources as fh6_res  # noqa: E402


def test_load_vinyl_polygons_from_zip_archive(tmp_path, monkeypatch):
    # Pick a known primitive type code: Primitives base is 1048677 -> index 1
    type_code = 1048677
    loose_path = fh6_res.resource_path_for_type_code(type_code)
    assert loose_path is not None and loose_path.is_file()

    fh6_res.load_vinyl_polygons.cache_clear()
    expected = fh6_res.load_vinyl_polygons(type_code)
    assert expected is not None and expected["polygons"]

    zip_file = tmp_path / "fh6_vinyl_resources.zip"
    with zipfile.ZipFile(zip_file, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        zf.write(loose_path, arcname="Primitives/1")

    monkeypatch.setattr(fh6_res, "vinyl_resource_roots", lambda: iter(()))
    monkeypatch.setattr(fh6_res, "vinyl_resource_zip_paths", lambda: iter((zip_file,)))
    fh6_res._open_vinyl_zip.cache_clear()
    fh6_res.load_vinyl_polygons.cache_clear()
    try:
        from_zip = fh6_res.load_vinyl_polygons(type_code)
        assert from_zip == expected
    finally:
        zf_handle = fh6_res._open_vinyl_zip()
        if zf_handle is not None:
            zf_handle.close()
        fh6_res._open_vinyl_zip.cache_clear()
        fh6_res.load_vinyl_polygons.cache_clear()
