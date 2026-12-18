from __future__ import annotations

import os
import threading
import cv2
import numpy as np
from pathlib import Path

from utils import PreprocessError


def luma_band(image_path: str | Path, output_path: str | Path | None = None) -> Path:
    """Apply luminance banding preprocessing and write result atomically.

    Returns the path to the preprocessed output file.
    """
    image_path = Path(image_path)
    try:
        raw = np.fromfile(str(image_path), dtype=np.uint8)
    except OSError:
        raw = np.empty(0, dtype=np.uint8)
    bgra = cv2.imdecode(raw, cv2.IMREAD_UNCHANGED) if raw.size > 0 else None
    if bgra is None:
        raise PreprocessError(f"failed to read image: {image_path}")

    result = _apply_preprocess(bgra)
    output_path = (
        Path(output_path)
        if output_path is not None
        else image_path.parent / ".preprocessed" / f"{image_path.stem}.luma_band{image_path.suffix}"
    )
    output_path.parent.mkdir(parents=True, exist_ok=True)

    # Atomic write: encode in memory, write to a PID/TID-unique temp file, then replace.
    # Avoids cv2.imwrite Unicode path failures on Windows and temp-file races.
    ext = output_path.suffix or ".png"
    ok, encoded = cv2.imencode(ext, result)
    if not ok:
        raise PreprocessError(f"failed to encode preprocessed image: {output_path}")

    tmp_path = output_path.with_name(
        f"{output_path.stem}.{os.getpid()}.{threading.get_ident()}.tmp{ext}"
    )
    try:
        tmp_path.write_bytes(encoded.tobytes())
        os.replace(str(tmp_path), str(output_path))
    except OSError as exc:
        try:
            tmp_path.unlink(missing_ok=True)
        except OSError:
            pass
        raise PreprocessError(f"failed to finalize preprocessed image: {output_path}") from exc

    return output_path


def _apply_preprocess(bgra: np.ndarray) -> np.ndarray:
    if bgra.ndim != 3:
        raise PreprocessError(f"expected 3D image array, got shape {bgra.shape}")

    channels = bgra.shape[2]
    if channels not in (3, 4):
        raise PreprocessError(f"expected 3 or 4 channels, got {channels}")

    bgr = np.clip(bgra[..., :3], 0, 255).astype(np.uint8)
    has_alpha = channels == 4
    if has_alpha:
        alpha = np.clip(bgra[..., 3], 0, 255).astype(np.uint8)

    # cv2.imread returns BGR, so we convert BGR->LAB, not RGB->LAB.
    lab = cv2.cvtColor(bgr, cv2.COLOR_BGR2LAB)
    lum = lab[..., 0].astype(np.float32)
    levels = 24.0  # TODO make this a setting
    step = 256.0 / levels
    lq = np.floor(lum / step) * step + step * 0.5
    # Keep the band separation, but blend some original luminance back in
    # so the result stays closer to the source and avoids overly harsh steps.
    l_out = lq * 0.82 + lum * 0.18
    # Restore a touch of local contrast so the pass doesn't feel slightly washed.
    l_mid = 128.0
    l_out = (l_out - l_mid) * 1.06 + l_mid
    lab[..., 0] = np.clip(l_out, 0, 255).astype(np.uint8)
    bgr_out = cv2.cvtColor(lab, cv2.COLOR_LAB2BGR)

    if has_alpha:
        out = np.dstack([bgr_out, alpha]).astype(np.uint8)
    else:
        out = bgr_out.astype(np.uint8)
    return out
