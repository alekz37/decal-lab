from __future__ import annotations

from pathlib import Path

from app_paths import APP_DATA_DIR_NAME, PORTABLE_FLAG_NAME, resolve_app_paths
import self_updater as su


def test_resolve_app_paths_non_frozen_returns_repo_root(tmp_path):
    fake_src = tmp_path / "repo" / "src"
    fake_src.mkdir(parents=True)

    root, resource_root, data_root, user_output_root = resolve_app_paths(
        frozen=False,
        source_dir=fake_src,
        env={"LOCALAPPDATA": str(tmp_path / "LocalAppData")},
    )

    expected = (tmp_path / "repo").resolve()
    assert root == expected
    assert resource_root == expected
    assert data_root == expected
    assert user_output_root == expected


def test_resolve_app_paths_frozen_desktop_redirects_to_local_appdata(tmp_path, monkeypatch):
    desktop = tmp_path / "Desktop"
    desktop.mkdir()
    exe_path = desktop / "forza-painter-fh6-enhanced.exe"
    exe_path.write_bytes(b"MZ")

    local_app_data = tmp_path / "LocalAppData"
    local_app_data.mkdir()

    fake_home = tmp_path / "Home"
    docs = fake_home / "Documents"
    docs.mkdir(parents=True)
    monkeypatch.setattr(Path, "home", classmethod(lambda cls: fake_home))

    root, resource_root, data_root, user_output_root = resolve_app_paths(
        frozen=True,
        executable=exe_path,
        meipass=tmp_path / "_MEI123",
        env={"LOCALAPPDATA": str(local_app_data)},
    )

    assert root == desktop.resolve()
    assert resource_root == (tmp_path / "_MEI123").resolve()
    assert data_root == (local_app_data / APP_DATA_DIR_NAME).resolve()
    assert user_output_root == (docs / APP_DATA_DIR_NAME).resolve()
    assert data_root != root
    assert user_output_root != root
    assert list(desktop.iterdir()) == [exe_path]


def test_resolve_app_paths_frozen_portable_flag_keeps_data_beside_exe(tmp_path):
    portable_dir = tmp_path / "PortableApp"
    portable_dir.mkdir()
    exe_path = portable_dir / "forza-painter-fh6-enhanced.exe"
    exe_path.write_bytes(b"MZ")
    (portable_dir / PORTABLE_FLAG_NAME).write_text("", encoding="utf-8")

    root, resource_root, data_root, user_output_root = resolve_app_paths(
        frozen=True,
        executable=exe_path,
        meipass=tmp_path / "_MEI456",
        env={"LOCALAPPDATA": str(tmp_path / "LocalAppData")},
    )

    assert root == portable_dir.resolve()
    assert resource_root == (tmp_path / "_MEI456").resolve()
    assert data_root == portable_dir.resolve()
    assert user_output_root == portable_dir.resolve()


def test_resolve_app_paths_frozen_env_override_takes_precedence(tmp_path):
    desktop = tmp_path / "Desktop"
    desktop.mkdir()
    exe_path = desktop / "forza-painter-fh6-enhanced.exe"
    exe_path.write_bytes(b"MZ")
    (desktop / PORTABLE_FLAG_NAME).write_text("", encoding="utf-8")
    custom_data = tmp_path / "CustomData"

    root, _resource_root, data_root, user_output_root = resolve_app_paths(
        frozen=True,
        executable=exe_path,
        env={
            "LOCALAPPDATA": str(tmp_path / "LocalAppData"),
            "FORZA_PAINTER_DATA_DIR": str(custom_data),
        },
    )

    assert root == desktop.resolve()
    assert data_root == custom_data.resolve()
    assert user_output_root == custom_data.resolve()


def test_self_updater_frozen_stages_in_data_root_not_desktop(tmp_path, monkeypatch):
    desktop_dir = tmp_path / "Desktop"
    desktop_dir.mkdir()
    desktop_exe = desktop_dir / "forza-painter-fh6-enhanced-v2.0.1.exe"
    exe_bytes = b"MZ" + b"\x90" * 70000
    desktop_exe.write_bytes(exe_bytes)

    local_app_data_dir = tmp_path / "LocalAppData" / APP_DATA_DIR_NAME

    monkeypatch.setattr(
        su,
        "download_update_asset",
        lambda url, dest, **kw: (Path(dest).write_bytes(exe_bytes), Path(dest))[1],
    )
    info = su.UpdateInfo(
        status="available",
        current="2.0.1",
        latest="2.1.0",
        asset_name="forza-painter-fh6-enhanced-v2.1.0.exe",
        asset_url="https://github.com/alekz37/forza-painter-fh6-enhanced/releases/download/v2.1.0/app.exe",
        install_mode="frozen_exe",
        can_auto_install=True,
    )

    script_path = su.install_and_restart(
        info,
        root=desktop_dir,
        data_root=local_app_data_dir,
        current_exe=desktop_exe,
        frozen=True,
        spawn_helper=False,
    )

    assert script_path.is_file()
    assert (local_app_data_dir / "runtime" / "updates") in script_path.parents
    assert [p for p in desktop_dir.iterdir() if p.is_dir()] == []
