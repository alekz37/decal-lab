# -*- mode: python ; coding: utf-8 -*-
"""PyInstaller spec for a lean, fast, single-file Forza Painter FH6 EXE."""

import os
from pathlib import Path
from PyInstaller.utils.hooks import collect_all

block_cipher = None

ROOT = Path(os.environ.get("FORZA_PAINTER_ROOT", Path(SPECPATH).parent)).resolve()
VINYL_ZIP = Path(
    os.environ.get(
        "FORZA_PAINTER_VINYL_ZIP",
        ROOT / "build" / "pyinstaller" / "fh6_vinyl_resources.zip",
    )
).resolve()

if not VINYL_ZIP.is_file():
    raise FileNotFoundError(
        f"Missing packed vinyl resource archive: {VINYL_ZIP}. "
        "Run scripts/make_exe_release.ps1 to generate it."
    )

_UNUSED_WEBVIEW_TOKENS = (
    "pywebview-android.jar",
    "webbrowserinterop.x86.dll",
    "win-x86",
    "win-arm64",
    "/gtk",
    "\\gtk",
    "/cocoa",
    "\\cocoa",
    "/qt",
    "\\qt",
    "/cef",
    "\\cef",
    "/android",
    "\\android",
    "/mshtml",
    "\\mshtml",
)

_UNUSED_BINARY_OR_DATA_TOKENS = (
    "opencv_videoio_ffmpeg",
    "pywin32.chm",
    "opengl32sw",
    "qt5",
    "qt6",
    "pywebview-android.jar",
    "webbrowserinterop.x86.dll",
    "win-x86",
    "win-arm64",
)


def _keep_toc_entry(entry) -> bool:
    haystack = " ".join(str(part).lower() for part in entry[:2])
    return not any(tok in haystack for tok in _UNUSED_BINARY_OR_DATA_TOKENS)


def _keep_webview_entry(entry) -> bool:
    haystack = " ".join(str(part).lower() for part in entry[:2])
    return not any(tok in haystack for tok in _UNUSED_WEBVIEW_TOKENS)


wv_datas, wv_binaries, wv_hiddenimports = collect_all("webview")
wv_datas = [entry for entry in wv_datas if _keep_webview_entry(entry)]
wv_binaries = [entry for entry in wv_binaries if _keep_webview_entry(entry)]
wv_hiddenimports = [
    mod
    for mod in wv_hiddenimports
    if not any(
        mod.endswith(suffix) or f"{suffix}." in mod
        for suffix in (".gtk", ".cocoa", ".qt", ".cef", ".android", ".mshtml")
    )
]

datas = [
    (str(ROOT / "config"), "config"),
    (str(ROOT / "bin"), "bin"),
    (str(ROOT / "assets" / "icon.ico"), "assets"),
    (str(ROOT / "assets" / "icon.png"), "assets"),
    (str(ROOT / "src" / "data" / "fh6_font_registry.json"), "data"),
    (str(VINYL_ZIP), "data"),
    (str(ROOT / "src" / "webui"), "webui"),
] + wv_datas

hiddenimports = list(
    dict.fromkeys(
        [
            "win32process",
            "win32timezone",
            "cv2",
            "numpy",
            "PIL",
            "PIL.Image",
            "PIL.ImageDraw",
            "PIL.ImageOps",
            "fh6_vinyl_resources",
            "fh6_typecode_probe",
            "fh6_typecode_export",
            "fh6_typecode_import",
            "fh6_typecode_trim",
            "preprocess.luma",
            "preprocess.subject_mask",
            "preprocess.subject_auto",
            "crop_tools",
            "ui_bridge.draw_mixin",
            "scripts.heatmap",
            "region_painter.preview_renderer",
            "self_updater",
            "webview",
            "webview.platforms.edgechromium",
        ]
        + wv_hiddenimports
    )
)

excludes = [
    "tkinter",
    "_tkinter",
    "unittest",
    "pydoc",
    "doctest",
    "pytest",
    "_pytest",
    "pip",
    "setuptools",
    "pkg_resources",
    "wheel",
    "pygments",
    "matplotlib",
    "scipy",
    "IPython",
    "jupyter",
    "curses",
    "lib2to3",
    "test",
    "win32com",
    "pythonwin",
    "PyInstaller",
    "webview.platforms.gtk",
    "webview.platforms.cocoa",
    "webview.platforms.qt",
    "webview.platforms.cef",
    "webview.platforms.android",
    "webview.platforms.mshtml",
]

a = Analysis(
    [str(ROOT / "src" / "app.py")],
    pathex=[str(ROOT / "src"), str(ROOT)],
    binaries=wv_binaries,
    datas=datas,
    hiddenimports=hiddenimports,
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=excludes,
    win_no_prefer_redirects=False,
    win_private_assemblies=False,
    cipher=block_cipher,
    noarchive=False,
)

a.binaries = [entry for entry in a.binaries if _keep_toc_entry(entry)]
a.datas = [entry for entry in a.datas if _keep_toc_entry(entry)]

pyz = PYZ(a.pure, a.zipped_data, cipher=block_cipher)

exe = EXE(
    pyz,
    a.scripts,
    a.binaries,
    a.zipfiles,
    a.datas,
    [],
    name="forza-painter-fh6-enhanced",
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    upx_exclude=[],
    runtime_tmpdir=None,
    console=False,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
    icon=str(ROOT / "assets" / "icon.ico"),
)
