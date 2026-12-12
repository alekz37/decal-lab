"""Benchmark harness comparing legacy and turbo geometry generators.

Generates deterministic synthetic test images (sharp geometric logo, complex
multi-frequency scene, transparent alpha sprite), runs one or more generator
executables, and reports wall-clock time, ms/layer, RMSE, PSNR, and mean Lab
DeltaE against the target image.
"""

from __future__ import annotations

import argparse
import json
import math
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import cv2
import numpy as np

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "src"
if str(SRC) not in sys.path:
    sys.path.insert(0, str(SRC))

from geometry_json import load_normalized_geometry  # noqa: E402
from region_painter.ini_manager import modify_ini  # noqa: E402


def make_logo_image(size: int = 1400) -> np.ndarray:
    """Create a deterministic high-contrast geometric logo (BGRA, opaque)."""
    img = np.zeros((size, size, 4), dtype=np.uint8)
    img[:, :, 3] = 255
    # Vertical twilight background gradient
    y_grad = np.linspace(0.0, 1.0, size, dtype=np.float32)[:, None]
    img[:, :, 0] = np.clip(45 + 90 * (1.0 - y_grad), 0, 255).astype(np.uint8)
    img[:, :, 1] = np.clip(22 + 35 * y_grad, 0, 255).astype(np.uint8)
    img[:, :, 2] = np.clip(20 + 60 * y_grad, 0, 255).astype(np.uint8)

    cx, cy = size // 2, size // 2
    cv2.circle(img, (cx, cy), int(size * 0.36), (25, 195, 245, 255), thickness=-1)
    cv2.circle(img, (cx, cy), int(size * 0.28), (35, 30, 32, 255), thickness=-1)
    cv2.ellipse(
        img, (cx, cy), (int(size * 0.32), int(size * 0.11)),
        -28, 0, 360, (240, 240, 245, 255), thickness=-1,
    )
    cv2.ellipse(
        img, (cx, cy), (int(size * 0.27), int(size * 0.08)),
        -28, 0, 360, (60, 75, 235, 255), thickness=-1,
    )
    # Sharp diagonal accent stripes
    for idx in range(-2, 3):
        off = idx * int(size * 0.065)
        pts = np.array([
            [int(size * 0.14), int(size * 0.82) + off],
            [int(size * 0.40), int(size * 0.64) + off],
            [int(size * 0.43), int(size * 0.67) + off],
            [int(size * 0.17), int(size * 0.85) + off],
        ], dtype=np.int32)
        cv2.fillConvexPoly(img, pts, (255, 210, 60, 255))
    return img


def make_scene_image(size: int = 1400) -> np.ndarray:
    """Create a deterministic multi-frequency complex scene (BGRA, opaque)."""
    yy, xx = np.mgrid[0:size, 0:size].astype(np.float32)
    nx = xx / size
    ny = yy / size
    r = 128.0 + 70.0 * np.sin(nx * 9.0) * np.cos(ny * 7.0) + 45.0 * np.cos((nx + ny) * 23.0)
    g = 115.0 + 65.0 * np.cos(nx * 13.0 - ny * 5.0) + 40.0 * np.sin(nx * 31.0)
    b = 135.0 + 75.0 * np.sin(ny * 11.0) + 35.0 * np.cos((nx - ny) * 19.0)
    img = np.zeros((size, size, 4), dtype=np.uint8)
    img[:, :, 0] = np.clip(b, 0, 255).astype(np.uint8)
    img[:, :, 1] = np.clip(g, 0, 255).astype(np.uint8)
    img[:, :, 2] = np.clip(r, 0, 255).astype(np.uint8)
    img[:, :, 3] = 255

    rng = np.random.default_rng(42)
    for _ in range(45):
        cx = int(rng.integers(size // 10, size - size // 10))
        cy = int(rng.integers(size // 10, size - size // 10))
        rx = int(rng.integers(size // 40, size // 7))
        ry = int(rng.integers(size // 50, size // 9))
        ang = float(rng.uniform(0.0, 180.0))
        col = tuple(int(v) for v in rng.integers(20, 245, size=3)) + (255,)
        cv2.ellipse(img, (cx, cy), (rx, ry), ang, 0, 360, col, thickness=-1)
    return img


def make_sprite_image(size: int = 1024) -> np.ndarray:
    """Create a deterministic transparent-background sprite (BGRA)."""
    img = np.zeros((size, size, 4), dtype=np.uint8)
    cx, cy = size // 2, size // 2
    cv2.ellipse(
        img, (cx, cy), (int(size * 0.34), int(size * 0.24)),
        22, 0, 360, (45, 140, 255, 255), thickness=-1,
    )
    cv2.ellipse(
        img, (cx - int(size * 0.08), cy - int(size * 0.05)),
        (int(size * 0.16), int(size * 0.10)),
        -35, 0, 360, (235, 245, 255, 255), thickness=-1,
    )
    cv2.circle(
        img, (cx + int(size * 0.10), cy + int(size * 0.04)),
        int(size * 0.11), (80, 220, 140, 255), thickness=-1,
    )
    return img


def generate_benchmark_images(work_dir: Path) -> dict[str, Path]:
    work_dir.mkdir(parents=True, exist_ok=True)
    builders = {
        "logo": (make_logo_image, 1400),
        "scene": (make_scene_image, 1400),
        "sprite": (make_sprite_image, 1024),
    }
    paths: dict[str, Path] = {}
    for name, (fn, size) in builders.items():
        path = work_dir / f"bench_{name}.png"
        if not path.exists():
            cv2.imwrite(str(path), fn(size))
        paths[name] = path
    return paths


def _shape_alpha_mask(
    stype: int,
    data: list,
    width: int,
    height: int,
    xx: np.ndarray,
    yy: np.ndarray,
) -> tuple[slice, slice, np.ndarray] | None:
    """Compute bounding-box-clipped float32 alpha mask [0..1] using FH6 conventions."""
    if stype == 1:
        x, y, w, h = [float(v) for v in data[:4]]
        x0 = max(0, int(math.floor(x - w * 0.5)))
        y0 = max(0, int(math.floor(y - h * 0.5)))
        x1 = min(width, int(math.ceil(x + w * 0.5)) + 1)
        y1 = min(height, int(math.ceil(y + h * 0.5)) + 1)
        if x0 >= x1 or y0 >= y1:
            return None
        gx = xx[y0:y1, x0:x1]
        gy = yy[y0:y1, x0:x1]
        m = ((gx >= x - w * 0.5) & (gx <= x + w * 0.5) & (gy >= y - h * 0.5) & (gy <= y + h * 0.5)).astype(np.float32)
        return slice(y0, y1), slice(x0, x1), m

    if len(data) < 5:
        return None
    x, y, w, h, rot_deg = [float(v) for v in data[:5]]
    skew = float(data[5]) if len(data) >= 6 else 0.0
    th = math.radians(rot_deg)
    sn, cs = math.sin(th), math.cos(th)

    if stype == 16:
        fw, fh = max(1.0, w), max(1.0, h)
        hx = int(math.ceil(math.hypot(fw * cs, fh * sn))) + 1
        hy = int(math.ceil(math.hypot(fw * sn, fh * cs))) + 1
        x0, x1 = max(0, int(round(x)) - hx), min(width, int(round(x)) + hx + 1)
        y0, y1 = max(0, int(round(y)) - hy), min(height, int(round(y)) + hy + 1)
        if x0 >= x1 or y0 >= y1:
            return None
        dx = xx[y0:y1, x0:x1] - x
        dy = yy[y0:y1, x0:x1] - y
        uw = dx * cs + dy * sn
        uh = dx * sn - dy * cs
        m = ((uw * uw) / (fw * fw) + (uh * uh) / (fh * fh) <= 1.0).astype(np.float32)
        return slice(y0, y1), slice(x0, x1), m

    hw = max(0.5, w * 0.5)
    hh = max(0.5, h * 0.5)
    eff_skew = 0.0 if stype == 68 else skew
    ext_x = max(abs((s * hw + eff_skew * t * hh) * cs - (t * hh) * sn) for s in (-1.0, 1.0) for t in (-1.0, 1.0))
    ext_y = max(abs((s * hw + eff_skew * t * hh) * sn + (t * hh) * cs) for s in (-1.0, 1.0) for t in (-1.0, 1.0))
    hx = int(math.ceil(ext_x)) + 1
    hy = int(math.ceil(ext_y)) + 1
    x0, x1 = max(0, int(round(x)) - hx), min(width, int(round(x)) + hx + 1)
    y0, y1 = max(0, int(round(y)) - hy), min(height, int(round(y)) + hy + 1)
    if x0 >= x1 or y0 >= y1:
        return None
    dx = xx[y0:y1, x0:x1] - x
    dy = yy[y0:y1, x0:x1] - y
    lx = dx * cs + dy * sn
    ly = -dx * sn + dy * cs
    u = (lx - eff_skew * ly) / hw
    v = ly / hh
    in_box = (u >= -1.0 - 1e-4) & (u <= 1.0 + 1e-4) & (v >= -1.0 - 1e-4) & (v <= 1.0 + 1e-4)

    if stype == 2:
        m = in_box.astype(np.float32)
    elif stype == 4:
        m = (in_box & (np.abs(u) <= 0.5 * (v + 1.0) + 1e-4)).astype(np.float32)
    elif stype == 32:
        t = 0.5 * (v + 1.0)
        m = (in_box & (u * u + t * t <= 1.0 + 1e-4)).astype(np.float32)
    elif stype == 64:
        m = (in_box & (v >= u - 1e-4)).astype(np.float32)
    elif stype == 65:
        m = (in_box & ((u + 1.0) ** 2 + (v + 1.0) ** 2 <= 4.0 + 1e-4)).astype(np.float32)
    elif stype == 66:
        m = (in_box & ((u - 1.0) ** 2 + (v + 1.0) ** 2 >= 4.0 - 1e-4)).astype(np.float32)
    elif stype == 67:
        r2 = (u + 1.0) ** 2 + (v + 1.0) ** 2
        m = (in_box & (r2 <= 4.0 + 1e-4) & (r2 >= 1.6889 - 1e-4)).astype(np.float32)
    elif stype == 68:
        r = np.sqrt(u * u + v * v)
        m = np.clip(1.0 - r, 0.0, 1.0).astype(np.float32)
    elif stype == 69:
        m = np.where(in_box, np.clip(0.5 * (1.0 - v), 0.0, 1.0), 0.0).astype(np.float32)
    else:
        return None
    return slice(y0, y1), slice(x0, x1), m


def render_geometry_rgba(json_path: Path, width: int, height: int) -> np.ndarray:
    """Render geometry JSON into BGR uint8 using FH6 conventions."""
    raw = json.loads(Path(json_path).read_text(encoding="utf-8"))
    shapes = raw["shapes"] if isinstance(raw, dict) else raw
    canvas = np.zeros((height, width, 3), dtype=np.float32)
    bg_color = shapes[0].get("color", [0, 0, 0, 0])
    if len(bg_color) == 4 and int(bg_color[3]) > 0:
        r, g, b, _a = [int(c) for c in bg_color]
        canvas[:, :] = (b, g, r)

    yy, xx = np.mgrid[0:height, 0:width].astype(np.float32)
    for shape in shapes[1:]:
        color = shape.get("color", [])
        if len(color) != 4 or int(color[3]) <= 0:
            continue
        r, g, b, a = [int(c) for c in color]
        stype = int(shape["type"])
        res = _shape_alpha_mask(stype, shape["data"], width, height, xx, yy)
        if res is None:
            continue
        sy, sx, m = res
        eff_a = (a / 255.0) * m
        nz = eff_a > 0.0
        if not np.any(nz):
            continue
        sub = canvas[sy, sx]
        ea = eff_a[nz, None]
        sub[nz] = (1.0 - ea) * sub[nz] + ea * np.array([b, g, r], dtype=np.float32)
    return np.clip(np.rint(canvas), 0, 255).astype(np.uint8)


def compute_quality_metrics(target_bgra: np.ndarray, rendered_bgr: np.ndarray) -> dict[str, float]:
    """Compute global & edge-region RMSE, PSNR, and mean CIE76 Lab DeltaE over non-transparent pixels."""
    alpha_mask = target_bgra[:, :, 3] > 0
    if not np.any(alpha_mask):
        return {"rmse": 0.0, "psnr": 100.0, "delta_e": 0.0, "edge_psnr": 100.0, "edge_delta_e": 0.0}

    t_bgr = target_bgra[:, :, :3]
    diff = rendered_bgr[alpha_mask].astype(np.float64) - t_bgr[alpha_mask].astype(np.float64)
    mse = float(np.mean(diff * diff))
    rmse = math.sqrt(mse)
    psnr = 100.0 if mse <= 1e-12 else 20.0 * math.log10(255.0 / rmse)

    t_lab = cv2.cvtColor(t_bgr, cv2.COLOR_BGR2Lab).astype(np.float32)
    r_lab = cv2.cvtColor(rendered_bgr, cv2.COLOR_BGR2Lab).astype(np.float32)
    d_l = (r_lab[:, :, 0] - t_lab[:, :, 0]) * (100.0 / 255.0)
    d_a = r_lab[:, :, 1] - t_lab[:, :, 1]
    d_b = r_lab[:, :, 2] - t_lab[:, :, 2]
    de_map = np.sqrt(d_l * d_l + d_a * d_a + d_b * d_b)
    delta_e = float(np.mean(de_map[alpha_mask]))

    gray = cv2.cvtColor(t_bgr, cv2.COLOR_BGR2GRAY).astype(np.float32)
    gx = cv2.Sobel(gray, cv2.CV_32F, 1, 0, ksize=3)
    gy = cv2.Sobel(gray, cv2.CV_32F, 0, 1, ksize=3)
    gmag = np.sqrt(gx * gx + gy * gy)
    thresh = float(np.percentile(gmag[alpha_mask], 80.0))
    edge_mask = alpha_mask & (gmag >= thresh)
    if np.any(edge_mask):
        ediff = rendered_bgr[edge_mask].astype(np.float64) - t_bgr[edge_mask].astype(np.float64)
        emse = float(np.mean(ediff * ediff))
        edge_psnr = 100.0 if emse <= 1e-12 else 20.0 * math.log10(255.0 / math.sqrt(emse))
        edge_delta_e = float(np.mean(de_map[edge_mask]))
    else:
        edge_psnr = psnr
        edge_delta_e = delta_e

    return {
        "rmse": rmse,
        "psnr": psnr,
        "delta_e": delta_e,
        "edge_psnr": edge_psnr,
        "edge_delta_e": edge_delta_e,
    }


def _parse_prefixed_json(stdout: str, prefix: str):
    for line in reversed(stdout.splitlines()):
        if line.startswith(prefix):
            return json.loads(line[len(prefix):])
    return None


def _build_bench_ini(
    settings_path: Path,
    ini_path: Path,
    layers: int | None,
) -> None:
    if layers is not None:
        modify_ini(settings_path, ini_path, stop_at=layers, save_at=[layers])
    else:
        ini_path.write_text(settings_path.read_text(encoding="utf-8"), encoding="utf-8")


def run_benchmark(
    exe_path: Path,
    image_path: Path,
    settings_path: Path,
    work_dir: Path,
    *,
    layers: int | None = None,
    extra_args: list[str] | None = None,
    seed: int = 12345,
    use_native_metrics: bool = True,
) -> dict:
    run_dir = work_dir / f"run_{exe_path.stem}_{image_path.stem}"
    run_dir.mkdir(parents=True, exist_ok=True)
    ini_path = run_dir / "bench.ini"
    _build_bench_ini(settings_path, ini_path, layers)

    out_prefix = run_dir / "output"
    json_path = out_prefix.with_suffix(".json")
    if json_path.exists():
        json_path.unlink()
    preview_path = run_dir / "preview.png"

    cmd = [
        str(exe_path),
        str(image_path),
        "-settings", str(ini_path),
        "-output", str(out_prefix),
        "-preview", str(preview_path),
        "-seed", str(seed),
    ]
    if extra_args:
        cmd.extend(extra_args)
    added_metrics_flag = False
    if use_native_metrics and "-metrics" not in cmd and "--metrics" not in cmd:
        cmd.append("-metrics")
        added_metrics_flag = True

    t0 = time.perf_counter()
    proc = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace")
    elapsed = time.perf_counter() - t0
    if proc.returncode != 0 and added_metrics_flag and "unknown flag: -metrics" in (proc.stdout + proc.stderr):
        cmd.remove("-metrics")
        t0 = time.perf_counter()
        proc = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace")
        elapsed = time.perf_counter() - t0
    if proc.returncode != 0 or not json_path.is_file():
        raise RuntimeError(
            f"Generator failed ({proc.returncode}): {' '.join(cmd)}\nSTDOUT:\n{proc.stdout}\nSTDERR:\n{proc.stderr}"
        )

    native_metrics = _parse_prefixed_json(proc.stdout, "METRICS_JSON:")
    if native_metrics is not None:
        raw_payload = json.loads(json_path.read_text(encoding="utf-8"))
        shapes_list = raw_payload["shapes"] if isinstance(raw_payload, dict) else raw_payload
        bg_w, bg_h = [int(v) for v in shapes_list[0]["data"][2:4]]
        drawable = max(0, len(shapes_list) - 1)
        return {
            "exe": exe_path.name,
            "image": image_path.stem,
            "resolution": f"{bg_w}x{bg_h}",
            "layers": drawable,
            "elapsed_s": elapsed,
            "ms_per_layer": (elapsed * 1000.0) / max(1, drawable),
            **native_metrics,
        }

    target_bgra = cv2.imread(str(image_path), cv2.IMREAD_UNCHANGED)
    if target_bgra.shape[2] == 3:
        alpha = np.full(target_bgra.shape[:2] + (1,), 255, dtype=np.uint8)
        target_bgra = np.concatenate([target_bgra, alpha], axis=2)

    raw_payload = json.loads(json_path.read_text(encoding="utf-8"))
    shapes_list = raw_payload["shapes"] if isinstance(raw_payload, dict) else raw_payload
    bg_w, bg_h = [int(v) for v in shapes_list[0]["data"][2:4]]
    if (bg_w, bg_h) != (target_bgra.shape[1], target_bgra.shape[0]):
        target_bgra = cv2.resize(target_bgra, (bg_w, bg_h), interpolation=cv2.INTER_AREA)

    rendered_bgr = render_geometry_rgba(json_path, bg_w, bg_h)
    metrics = compute_quality_metrics(target_bgra, rendered_bgr)
    drawable = max(0, len(shapes_list) - 1)
    return {
        "exe": exe_path.name,
        "image": image_path.stem,
        "resolution": f"{bg_w}x{bg_h}",
        "layers": drawable,
        "elapsed_s": elapsed,
        "ms_per_layer": (elapsed * 1000.0) / max(1, drawable),
        **metrics,
    }


def run_benchmark_batch(
    exe_path: Path,
    images: dict[str, Path],
    image_names: list[str],
    settings_path: Path,
    work_dir: Path,
    *,
    layers: int | None = None,
    extra_args: list[str] | None = None,
    seed: int = 12345,
) -> list[dict]:
    jobs = []
    for name in image_names:
        image_path = images[name]
        run_dir = work_dir / f"run_{exe_path.stem}_{image_path.stem}"
        run_dir.mkdir(parents=True, exist_ok=True)
        ini_path = run_dir / "bench.ini"
        _build_bench_ini(settings_path, ini_path, layers)
        out_prefix = run_dir / "output"
        json_path = out_prefix.with_suffix(".json")
        if json_path.exists():
            json_path.unlink()
        jobs.append({
            "id": name,
            "image": str(image_path),
            "settings": str(ini_path),
            "output": str(out_prefix),
            "seed": seed,
            "metrics": True,
        })

    manifest_path = work_dir / f"batch_manifest_{exe_path.stem}.json"
    manifest_path.write_text(json.dumps({"jobs": jobs}, indent=2), encoding="utf-8")

    cmd = [
        str(exe_path),
        "-batch-manifest", str(manifest_path),
        "-metrics",
    ]
    if extra_args:
        cmd.extend(extra_args)

    proc = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if proc.returncode != 0:
        raise RuntimeError(
            f"Batch generator failed ({proc.returncode}): {' '.join(cmd)}\nSTDOUT:\n{proc.stdout}\nSTDERR:\n{proc.stderr}"
        )

    batch_results = _parse_prefixed_json(proc.stdout, "BATCH_RESULTS_JSON:")
    if batch_results is None:
        raise RuntimeError(
            f"Missing BATCH_RESULTS_JSON in stdout:\n{proc.stdout}\nSTDERR:\n{proc.stderr}"
        )

    rows = []
    for item in batch_results:
        metrics = item["metrics"] or {}
        layers_done = int(item["layers"])
        elapsed_s = float(item["elapsed_s"])
        rows.append({
            "exe": exe_path.name,
            "image": item.get("id") or Path(item["image"]).stem,
            "resolution": f"{item['width']}x{item['height']}",
            "layers": layers_done,
            "elapsed_s": elapsed_s,
            "ms_per_layer": (elapsed_s * 1000.0) / max(1, layers_done),
            **metrics,
        })
    return rows


def main():
    parser = argparse.ArgumentParser(description="Benchmark Forza Painter generators.")
    parser.add_argument("--exe", action="append", required=True, help="Generator executable path(s)")
    parser.add_argument("--settings", default=str(ROOT / "config" / "settings" / "c. balanced - good quality and speed.ini"))
    parser.add_argument("--layers", type=int, default=None, help="Override stopAt layer count")
    parser.add_argument("--images", nargs="*", default=["logo", "scene", "sprite"], choices=["logo", "scene", "sprite"])
    parser.add_argument("--work-dir", default=None)
    parser.add_argument("--extra", default="", help="Extra CLI args string passed to generator")
    parser.add_argument("--batch", action="store_true", help="Run all images in one OpenCL batch-manifest invocation")
    parser.add_argument("--no-native-metrics", action="store_true", help="Force legacy Python CPU metrics")
    args = parser.parse_args()

    extra_args = args.extra.split() if args.extra else []
    tmp_ctx = None
    if args.work_dir:
        work_dir = Path(args.work_dir)
    else:
        tmp_ctx = tempfile.TemporaryDirectory(prefix="fp_bench_")
        work_dir = Path(tmp_ctx.name)

    try:
        images = generate_benchmark_images(work_dir)
        settings_path = Path(args.settings)
        rows = []
        for exe in args.exe:
            exe_path = Path(exe)
            if args.batch:
                batch_rows = run_benchmark_batch(
                    exe_path,
                    images,
                    args.images,
                    settings_path,
                    work_dir,
                    layers=args.layers,
                    extra_args=extra_args,
                )
                for res in batch_rows:
                    rows.append(res)
                    print(
                        f"{res['exe']} | {res['image']} ({res['resolution']}) | "
                        f"{res['layers']} layers | {res['elapsed_s']:.2f}s ({res['ms_per_layer']:.2f} ms/layer) | "
                        f"PSNR={res['psnr']:.2f} dB | EdgePSNR={res['edge_psnr']:.2f} dB | RMSE={res['rmse']:.2f} | DeltaE={res['delta_e']:.2f}",
                        flush=True,
                    )
            else:
                for name in args.images:
                    res = run_benchmark(
                        exe_path,
                        images[name],
                        settings_path,
                        work_dir,
                        layers=args.layers,
                        extra_args=extra_args,
                        use_native_metrics=not args.no_native_metrics,
                    )
                    rows.append(res)
                    print(
                        f"{res['exe']} | {res['image']} ({res['resolution']}) | "
                        f"{res['layers']} layers | {res['elapsed_s']:.2f}s ({res['ms_per_layer']:.2f} ms/layer) | "
                        f"PSNR={res['psnr']:.2f} dB | EdgePSNR={res['edge_psnr']:.2f} dB | RMSE={res['rmse']:.2f} | DeltaE={res['delta_e']:.2f}",
                        flush=True,
                    )
        print(json.dumps(rows, indent=2))
    finally:
        if tmp_ctx is not None:
            tmp_ctx.cleanup()


if __name__ == "__main__":
    main()
