"""Main-subject detection, mask caching, preview overlay, and edit persistence."""

from __future__ import annotations

import base64
import hashlib
import json
import os
import threading
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

import cv2
import numpy as np

from app_paths import DATA_ROOT, RESOURCE_ROOT

SUBJECT_MODELS_DIR = DATA_ROOT / "runtime" / "models"
BUNDLED_MODELS_DIR = RESOURCE_ROOT / "assets" / "models"
SUBJECT_MASKS_DIR = DATA_ROOT / "runtime" / "subject-masks"
U2NETP_FILENAME = "u2netp.onnx"
DEFAULT_U2NETP_URL = "https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx"
U2NETP_SHA256 = "309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8"
_MIN_MODEL_BYTES = 100 * 1024
_MAX_MODEL_BYTES = 20 * 1024 * 1024
_TRUSTED_MODEL_HOSTS = frozenset({
    "github.com",
    "objects.githubusercontent.com",
    "huggingface.co",
    "raw.githubusercontent.com",
})

_ONNX_NET_LOCK = threading.Lock()
_ONNX_NET_CACHE: dict[str, Any] = {}
_DOWNLOAD_LOCK = threading.Lock()


def _read_image_unicode(path: Path) -> np.ndarray | None:
    try:
        raw = np.fromfile(str(path), dtype=np.uint8)
    except OSError:
        return None
    if raw.size == 0:
        return None
    return cv2.imdecode(raw, cv2.IMREAD_UNCHANGED)


def _write_png_atomic(path: Path, arr: np.ndarray) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    ok, encoded = cv2.imencode(".png", arr)
    if not ok:
        raise OSError(f"failed to encode PNG for {path}")
    tmp = path.with_name(f"{path.stem}.{os.getpid()}.{threading.get_ident()}.tmp.png")
    try:
        tmp.write_bytes(encoded.tobytes())
        os.replace(str(tmp), str(path))
    except OSError:
        try:
            tmp.unlink(missing_ok=True)
        except OSError:
            pass
        raise


def _split_bgr_alpha(img: np.ndarray) -> tuple[np.ndarray, np.ndarray | None]:
    if img.ndim == 2:
        return cv2.cvtColor(img, cv2.COLOR_GRAY2BGR), None
    if img.ndim == 3 and img.shape[2] == 4:
        return img[..., :3], img[..., 3]
    if img.ndim == 3 and img.shape[2] >= 3:
        return img[..., :3], None
    raise ValueError(f"unsupported image shape: {img.shape}")


def _image_content_hash(image_path: Path) -> str:
    h = hashlib.sha256()
    with image_path.open("rb") as fh:
        while True:
            chunk = fh.read(65536)
            if not chunk:
                break
            h.update(chunk)
    return h.hexdigest()[:16]


def get_subject_mask_paths(
    image_path: str | Path, masks_dir: Path | None = None
) -> tuple[Path, Path]:
    """Return ``(auto_mask_path, edited_mask_path)`` for *image_path*."""
    src = Path(image_path)
    base_dir = Path(masks_dir) if masks_dir is not None else SUBJECT_MASKS_DIR
    digest = _image_content_hash(src)
    safe_stem = "".join(ch if (ch.isalnum() or ch in ("-", "_")) else "_" for ch in src.stem)[:48] or "image"
    prefix = f"{safe_stem}.{digest}"
    return base_dir / f"{prefix}.auto.png", base_dir / f"{prefix}.edited.png"


def _meta_path_for(auto_path: Path) -> Path:
    return auto_path.with_suffix(".json")


def _is_trusted_model_url(url: str) -> bool:
    parsed = urllib.parse.urlparse(str(url or "").strip())
    if parsed.scheme.lower() != "https" or not parsed.hostname:
        return False
    return parsed.hostname.lower() in _TRUSTED_MODEL_HOSTS


class _TrustedModelRedirectHandler(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        if not _is_trusted_model_url(newurl):
            raise urllib.error.URLError(f"Untrusted model redirect target: {newurl}")
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def _ensure_u2netp_model(
    models_dir: Path | None = None,
    *,
    allow_download: bool = True,
) -> Path | None:
    bundled = BUNDLED_MODELS_DIR / U2NETP_FILENAME
    if bundled.is_file() and bundled.stat().st_size >= _MIN_MODEL_BYTES:
        return bundled

    target_dir = Path(models_dir) if models_dir is not None else SUBJECT_MODELS_DIR
    target = target_dir / U2NETP_FILENAME
    if target.is_file() and target.stat().st_size >= _MIN_MODEL_BYTES:
        return target

    if not allow_download or os.environ.get("FORZA_PAINTER_OFFLINE", "").strip() == "1":
        return None

    url = os.environ.get("FORZA_PAINTER_U2NETP_URL", "").strip() or DEFAULT_U2NETP_URL
    if not _is_trusted_model_url(url):
        return None

    with _DOWNLOAD_LOCK:
        if target.is_file() and target.stat().st_size >= _MIN_MODEL_BYTES:
            return target
        tmp = target.with_name(f"{target.stem}.{os.getpid()}.{threading.get_ident()}.tmp.onnx")
        try:
            target_dir.mkdir(parents=True, exist_ok=True)
            opener = urllib.request.build_opener(_TrustedModelRedirectHandler())
            hasher = hashlib.sha256()
            total = 0
            with opener.open(url, timeout=15) as resp:
                final_url = resp.geturl()
                if final_url and not _is_trusted_model_url(final_url):
                    return None
                with tmp.open("wb") as fh:
                    while True:
                        chunk = resp.read(65536)
                        if not chunk:
                            break
                        total += len(chunk)
                        if total > _MAX_MODEL_BYTES:
                            raise ValueError(
                                f"ONNX model download exceeded {_MAX_MODEL_BYTES} bytes cap"
                            )
                        hasher.update(chunk)
                        fh.write(chunk)
            if total < _MIN_MODEL_BYTES:
                tmp.unlink(missing_ok=True)
                return None
            if hasher.hexdigest().lower() != U2NETP_SHA256:
                tmp.unlink(missing_ok=True)
                return None
            os.replace(str(tmp), str(target))
            return target
        except (OSError, urllib.error.URLError, ValueError):
            try:
                tmp.unlink(missing_ok=True)
            except OSError:
                pass
            return None


def _get_onnx_net(model_path: Path) -> Any:
    key = str(model_path.resolve())
    with _ONNX_NET_LOCK:
        net = _ONNX_NET_CACHE.get(key)
        if net is None:
            net = cv2.dnn.readNetFromONNX(key)
            _ONNX_NET_CACHE[key] = net
        return net


def _detect_subject_mask_onnx(bgr: np.ndarray, model_path: Path) -> np.ndarray | None:
    h, w = bgr.shape[:2]
    if h <= 0 or w <= 0:
        return None
    try:
        net = _get_onnx_net(model_path)
        rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
        resized = cv2.resize(rgb, (320, 320), interpolation=cv2.INTER_LINEAR).astype(np.float32) / 255.0
        mean = np.array([0.485, 0.456, 0.406], dtype=np.float32)
        std = np.array([0.229, 0.224, 0.225], dtype=np.float32)
        normed = (resized - mean) / std
        blob = np.transpose(normed, (2, 0, 1))[np.newaxis, ...].astype(np.float32)
        with _ONNX_NET_LOCK:
            net.setInput(blob)
            out = net.forward()
        pred = np.squeeze(np.asarray(out, dtype=np.float32))
        if pred.ndim == 3:
            pred = pred[0]
        if pred.ndim != 2:
            return None
        lo = float(np.min(pred))
        hi = float(np.max(pred))
        if not np.isfinite(lo) or not np.isfinite(hi) or hi - lo < 1e-6:
            return None
        norm = np.clip((pred - lo) / (hi - lo), 0.0, 1.0)
        up = cv2.resize(norm, (w, h), interpolation=cv2.INTER_LINEAR)
        return np.clip(np.round(up * 255.0), 0, 255).astype(np.uint8)
    except Exception:
        return None


def _detect_subject_mask_cv(bgr: np.ndarray, alpha: np.ndarray | None = None) -> np.ndarray:
    orig_h, orig_w = bgr.shape[:2]
    max_dim = max(orig_h, orig_w)
    scale = min(1.0, 320.0 / max(1, max_dim))
    sw = max(8, int(round(orig_w * scale)))
    sh = max(8, int(round(orig_h * scale)))

    small = cv2.resize(bgr, (sw, sh), interpolation=cv2.INTER_AREA) if (sw, sh) != (orig_w, orig_h) else bgr
    lab = cv2.cvtColor(small, cv2.COLOR_BGR2LAB).astype(np.float32)

    bx = max(1, int(round(sw * 0.06)))
    by = max(1, int(round(sh * 0.06)))
    border_means = np.stack(
        [
            lab[:by, :, :].reshape(-1, 3).mean(axis=0),
            lab[sh - by :, :, :].reshape(-1, 3).mean(axis=0),
            lab[:, :bx, :].reshape(-1, 3).mean(axis=0),
            lab[:, sw - bx :, :].reshape(-1, 3).mean(axis=0),
        ],
        axis=0,
    )
    diff_borders = lab[:, :, None, :] - border_means[None, None, :, :]
    border_dist = np.min(np.linalg.norm(diff_borders, axis=3), axis=2)

    global_med = np.median(lab.reshape(-1, 3), axis=0)
    global_dist = np.linalg.norm(lab - global_med[None, None, :], axis=2)

    b_norm = border_dist / max(1.0, float(np.percentile(border_dist, 98)))
    g_norm = global_dist / max(1.0, float(np.percentile(global_dist, 98)))

    yy, xx = np.mgrid[0:sh, 0:sw].astype(np.float32)
    nx = (xx / max(1.0, float(sw - 1)) - 0.5) * 2.0
    ny = (yy / max(1.0, float(sh - 1)) - 0.5) * 2.0
    center_prior = np.exp(-((nx * nx + ny * ny) / (2.0 * 0.55 * 0.55)))

    score = 0.65 * np.clip(b_norm, 0.0, 1.5) + 0.20 * np.clip(g_norm, 0.0, 1.5) + 0.15 * center_prior

    # Optional face boost via OpenCV Haar cascade if shipped with cv2.
    try:
        cascade_dir = getattr(getattr(cv2, "data", None), "haarcascades", "")
        cascade_path = Path(cascade_dir) / "haarcascade_frontalface_default.xml" if cascade_dir else None
        if cascade_path is not None and cascade_path.is_file():
            gray = cv2.cvtColor(small, cv2.COLOR_BGR2GRAY)
            clf = cv2.CascadeClassifier(str(cascade_path))
            faces = clf.detectMultiScale(gray, scaleFactor=1.1, minNeighbors=4, minSize=(18, 18))
            for fx, fy, fw, fh in faces:
                cx = fx + fw * 0.5
                cy = fy + fh * 0.55
                rx = max(1.0, fw * 0.70)
                ry = max(1.0, fh * 0.85)
                ell = np.exp(-0.5 * (((xx - cx) / rx) ** 2 + ((yy - cy) / ry) ** 2))
                score = np.maximum(score, 0.85 * ell)
    except Exception:
        pass

    p_lo = float(np.percentile(score, 15))
    p_hi = float(np.percentile(score, 95))
    if p_hi - p_lo > 1e-5:
        norm = np.clip((score - p_lo) / (p_hi - p_lo), 0.0, 1.0)
    else:
        norm = np.clip(center_prior, 0.0, 1.0)

    mask_small = np.clip(np.round(norm * 255.0), 0, 255).astype(np.uint8)
    k = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (5, 5))
    mask_small = cv2.morphologyEx(mask_small, cv2.MORPH_CLOSE, k)
    mask_small = cv2.GaussianBlur(mask_small, (0, 0), sigmaX=2.2, sigmaY=2.2)

    if (sw, sh) != (orig_w, orig_h):
        mask = cv2.resize(mask_small, (orig_w, orig_h), interpolation=cv2.INTER_LINEAR)
    else:
        mask = mask_small

    if alpha is not None and bool((alpha < 128).any()):
        mask = mask.copy()
        mask[alpha < 128] = 0
    return mask


def _apply_alpha_and_feather(
    mask: np.ndarray,
    alpha: np.ndarray | None,
    feather_px: float = 0.0,
) -> np.ndarray:
    out = mask.astype(np.uint8, copy=True)
    if feather_px > 0.0:
        sigma = max(0.5, float(feather_px) * 0.5)
        out = cv2.GaussianBlur(out, (0, 0), sigmaX=sigma, sigmaY=sigma)
    if alpha is not None and bool((alpha < 128).any()):
        out[alpha < 128] = 0
    return out


def _compute_coverage(mask: np.ndarray, alpha: np.ndarray | None) -> float:
    if alpha is not None and bool((alpha < 128).any()):
        opaque = alpha >= 128
        if not bool(opaque.any()):
            return 0.0
        return round(float(np.mean(mask[opaque] >= 128)), 4)
    return round(float(np.mean(mask >= 128)), 4)


def _resize_for_preview(arr: np.ndarray, max_dim: int = 1536) -> np.ndarray:
    h, w = arr.shape[:2]
    cur_max = max(h, w)
    if cur_max <= max_dim or cur_max <= 0:
        return arr
    ratio = float(max_dim) / float(cur_max)
    nw = max(1, int(round(w * ratio)))
    nh = max(1, int(round(h * ratio)))
    return cv2.resize(arr, (nw, nh), interpolation=cv2.INTER_AREA)


def _encode_gray_png_data_url(mask: np.ndarray, max_dim: int = 1536) -> str:
    small = _resize_for_preview(mask, max_dim=max_dim)
    ok, buf = cv2.imencode(".png", small)
    if not ok:
        return ""
    return "data:image/png;base64," + base64.b64encode(buf.tobytes()).decode("ascii")


def _build_overlay_data_url(
    bgr: np.ndarray, mask: np.ndarray, max_dim: int = 1536
) -> str:
    small_bgr = _resize_for_preview(bgr, max_dim=max_dim).astype(np.float32)
    sh, sw = small_bgr.shape[:2]
    small_mask = (
        cv2.resize(mask, (sw, sh), interpolation=cv2.INTER_LINEAR)
        if mask.shape[:2] != (sh, sw)
        else mask
    ).astype(np.float32) / 255.0

    # Dim background slightly and apply subtle warm highlight to subject + contour edge.
    bg_dim = small_bgr * 0.35 + np.array([28.0, 16.0, 14.0], dtype=np.float32) * 0.65
    fg_boost = np.clip(small_bgr * 1.04 + np.array([0.0, 8.0, 14.0], dtype=np.float32), 0.0, 255.0)
    alpha_m = small_mask[..., None]
    comp = bg_dim * (1.0 - alpha_m) + fg_boost * alpha_m

    binary = (small_mask >= 0.5).astype(np.uint8) * 255
    edges = cv2.morphologyEx(binary, cv2.MORPH_GRADIENT, np.ones((3, 3), dtype=np.uint8))
    edge_mask = edges > 0
    comp[edge_mask] = np.array([255.0, 200.0, 70.0], dtype=np.float32)  # BGR cyan-gold contour

    out_u8 = np.clip(np.round(comp), 0, 255).astype(np.uint8)
    ok, buf = cv2.imencode(".png", out_u8)
    if not ok:
        return ""
    return "data:image/png;base64," + base64.b64encode(buf.tobytes()).decode("ascii")


def _build_mask_payload(
    bgr: np.ndarray,
    alpha: np.ndarray | None,
    mask: np.ndarray,
    *,
    mask_path: Path,
    auto_path: Path,
    edited: bool,
    method: str,
) -> dict[str, Any]:
    h, w = bgr.shape[:2]
    return {
        "ok": True,
        "mask_path": str(mask_path),
        "auto_mask_path": str(auto_path),
        "edited": bool(edited),
        "method": method,
        "coverage": _compute_coverage(mask, alpha),
        "width": int(w),
        "height": int(h),
        "mask_data_url": _encode_gray_png_data_url(mask),
        "overlay_data_url": _build_overlay_data_url(bgr, mask),
    }


def detect_subject_mask(
    image_path: str | Path,
    *,
    force_redetect: bool = False,
    allow_download: bool = True,
    masks_dir: Path | None = None,
    models_dir: Path | None = None,
) -> dict[str, Any]:
    """Detect or load the cached auto subject mask for *image_path*."""
    src = Path(image_path)
    if not src.is_file():
        return {"ok": False, "error": f"Image not found: {src}"}
    raw = _read_image_unicode(src)
    if raw is None:
        return {"ok": False, "error": f"Failed to decode image: {src}"}

    bgr, alpha = _split_bgr_alpha(raw)
    orig_h, orig_w = bgr.shape[:2]
    auto_path, edited_path = get_subject_mask_paths(src, masks_dir=masks_dir)

    if not force_redetect and auto_path.is_file():
        cached = _read_image_unicode(auto_path)
        if cached is not None:
            if cached.ndim == 3:
                cached = cv2.cvtColor(cached[..., :3], cv2.COLOR_BGR2GRAY)
            if cached.shape[:2] != (orig_h, orig_w):
                cached = cv2.resize(cached, (orig_w, orig_h), interpolation=cv2.INTER_LINEAR)
            if alpha is not None and bool((alpha < 128).any()):
                cached = cached.copy()
                cached[alpha < 128] = 0
            method = "cached"
            meta_p = _meta_path_for(auto_path)
            if meta_p.is_file():
                try:
                    meta = json.loads(meta_p.read_text(encoding="utf-8"))
                    method = str(meta.get("method") or method)
                except (OSError, json.JSONDecodeError):
                    pass
            return _build_mask_payload(
                bgr,
                alpha,
                cached,
                mask_path=auto_path,
                auto_path=auto_path,
                edited=False,
                method=method,
            )

    model_path = _ensure_u2netp_model(models_dir=models_dir, allow_download=allow_download)
    mask: np.ndarray | None = None
    method = "fallback_cv"
    if model_path is not None:
        mask = _detect_subject_mask_onnx(bgr, model_path)
        if mask is not None:
            method = "onnx"
            feather_r = max(1.0, min(4.0, min(orig_w, orig_h) * 0.004))
            mask = _apply_alpha_and_feather(mask, alpha, feather_px=feather_r)

    if mask is None:
        mask = _detect_subject_mask_cv(bgr, alpha=alpha)
        method = "fallback_cv"

    _write_png_atomic(auto_path, mask)
    try:
        _meta_path_for(auto_path).write_text(
            json.dumps({"method": method, "width": orig_w, "height": orig_h}) + "\n",
            encoding="utf-8",
        )
    except OSError:
        pass

    if force_redetect and edited_path.is_file():
        try:
            edited_path.unlink()
        except OSError:
            pass

    return _build_mask_payload(
        bgr,
        alpha,
        mask,
        mask_path=auto_path,
        auto_path=auto_path,
        edited=False,
        method=method,
    )


def save_edited_subject_mask(
    image_path: str | Path,
    mask_png_base64: str,
    *,
    feather_px: int = 4,
    masks_dir: Path | None = None,
) -> dict[str, Any]:
    """Decode a user-edited PNG mask (data URL or base64) and persist it."""
    src = Path(image_path)
    if not src.is_file():
        return {"ok": False, "error": f"Image not found: {src}"}
    raw = _read_image_unicode(src)
    if raw is None:
        return {"ok": False, "error": f"Failed to decode image: {src}"}

    bgr, alpha = _split_bgr_alpha(raw)
    orig_h, orig_w = bgr.shape[:2]

    b64 = str(mask_png_base64 or "").strip()
    if "," in b64 and b64.lower().startswith("data:"):
        b64 = b64.split(",", 1)[1]
    if not b64:
        return {"ok": False, "error": "Empty mask image data"}

    try:
        png_bytes = base64.b64decode(b64, validate=True)
    except (ValueError, TypeError) as exc:
        return {"ok": False, "error": f"Invalid base64 mask payload: {exc}"}

    arr = np.frombuffer(png_bytes, dtype=np.uint8)
    decoded = cv2.imdecode(arr, cv2.IMREAD_UNCHANGED)
    if decoded is None:
        return {"ok": False, "error": "Failed to decode edited mask PNG"}

    if decoded.ndim == 2:
        gray = decoded
    elif decoded.ndim == 3 and decoded.shape[2] == 4:
        rgb = decoded[..., :3]
        a_ch = decoded[..., 3]
        if int(a_ch.min()) < 255 and int(rgb.max()) == 0:
            gray = a_ch
        else:
            gray = cv2.cvtColor(rgb, cv2.COLOR_BGR2GRAY)
    elif decoded.ndim == 3 and decoded.shape[2] >= 3:
        gray = cv2.cvtColor(decoded[..., :3], cv2.COLOR_BGR2GRAY)
    else:
        return {"ok": False, "error": f"Unsupported mask dimensions: {decoded.shape}"}

    if gray.shape[:2] != (orig_h, orig_w):
        gray = cv2.resize(gray, (orig_w, orig_h), interpolation=cv2.INTER_LINEAR)

    final_mask = _apply_alpha_and_feather(gray, alpha, feather_px=max(0, int(feather_px)))
    auto_path, edited_path = get_subject_mask_paths(src, masks_dir=masks_dir)
    _write_png_atomic(edited_path, final_mask)

    return _build_mask_payload(
        bgr,
        alpha,
        final_mask,
        mask_path=edited_path,
        auto_path=auto_path,
        edited=True,
        method="edited",
    )


def reset_subject_mask(
    image_path: str | Path,
    *,
    masks_dir: Path | None = None,
    allow_download: bool = True,
    models_dir: Path | None = None,
) -> dict[str, Any]:
    """Delete any manual edits for *image_path* and return the auto mask."""
    src = Path(image_path)
    if not src.is_file():
        return {"ok": False, "error": f"Image not found: {src}"}
    _, edited_path = get_subject_mask_paths(src, masks_dir=masks_dir)
    if edited_path.is_file():
        try:
            edited_path.unlink()
        except OSError:
            pass
    return detect_subject_mask(
        src,
        force_redetect=False,
        allow_download=allow_download,
        masks_dir=masks_dir,
        models_dir=models_dir,
    )


def resolve_effective_subject_mask(
    image_path: str | Path,
    *,
    allow_download: bool = True,
    masks_dir: Path | None = None,
    models_dir: Path | None = None,
) -> dict[str, Any]:
    """Return edited mask if present, otherwise auto-detected mask."""
    src = Path(image_path)
    if not src.is_file():
        return {"ok": False, "error": f"Image not found: {src}"}
    raw = _read_image_unicode(src)
    if raw is None:
        return {"ok": False, "error": f"Failed to decode image: {src}"}
    bgr, alpha = _split_bgr_alpha(raw)
    orig_h, orig_w = bgr.shape[:2]

    auto_path, edited_path = get_subject_mask_paths(src, masks_dir=masks_dir)
    if edited_path.is_file():
        edited_img = _read_image_unicode(edited_path)
        if edited_img is not None:
            if edited_img.ndim == 3:
                edited_img = cv2.cvtColor(edited_img[..., :3], cv2.COLOR_BGR2GRAY)
            if edited_img.shape[:2] != (orig_h, orig_w):
                edited_img = cv2.resize(edited_img, (orig_w, orig_h), interpolation=cv2.INTER_LINEAR)
            if alpha is not None and bool((alpha < 128).any()):
                edited_img = edited_img.copy()
                edited_img[alpha < 128] = 0
            return _build_mask_payload(
                bgr,
                alpha,
                edited_img,
                mask_path=edited_path,
                auto_path=auto_path,
                edited=True,
                method="edited",
            )

    return detect_subject_mask(
        src,
        force_redetect=False,
        allow_download=allow_download,
        masks_dir=masks_dir,
        models_dir=models_dir,
    )
