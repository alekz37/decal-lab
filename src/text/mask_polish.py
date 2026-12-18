"""Polish mask generation: clip coarse trace overflow with FH6 mask layers."""

from __future__ import annotations

from typing import List, Sequence, Tuple

from text.layer_masks import MASK_ROLE_POLISH, make_fh6_mask_shape

Rect = Tuple[int, int, int, int]


def _load_pillow():
    try:
        from PIL import Image, ImageDraw
    except ImportError as exc:
        raise RuntimeError("Pillow is required for polish masks.") from exc
    return Image, ImageDraw


def rasterize_trace_rectangles(width: int, height: int, rectangles: Sequence[Rect]):
    Image, ImageDraw = _load_pillow()
    image = Image.new("L", (width, height), 0)
    draw = ImageDraw.Draw(image)
    for x0, y0, rect_w, rect_h in rectangles:
        if rect_w <= 0 or rect_h <= 0:
            continue
        draw.rectangle((x0, y0, x0 + rect_w - 1, y0 + rect_h - 1), fill=255)
    return image


def build_overflow_bitmap(ideal_mask, coverage_mask, *, margin: int = 0):
    from PIL import ImageChops, ImageFilter

    Image, _ImageDraw = _load_pillow()
    width, height = ideal_mask.size
    ideal = ideal_mask.convert("L").point(lambda v: 255 if v >= 128 else 0)
    coverage = coverage_mask.convert("L").point(lambda v: 255 if v >= 128 else 0)
    if margin > 0:
        from text.geometry import normalize_trace_cell_size

        shrink = max(1, normalize_trace_cell_size(margin))
        # Pad with 0 border so pixels within `shrink` of the image edge erode to 0,
        # matching the previous out-of-bounds check behavior.
        padded = Image.new("L", (width + 2 * shrink, height + 2 * shrink), 0)
        padded.paste(ideal, (shrink, shrink))
        eroded = padded.filter(ImageFilter.MinFilter(2 * shrink + 1))
        ideal = eroded.crop((shrink, shrink, shrink + width, shrink + height))

    return ImageChops.subtract(coverage, ideal)


def build_polish_mask_rectangles(
    ideal_mask,
    trace_rectangles: Sequence[Rect],
    *,
    polish_cell_size: int = 4,
    margin: int = 0,
) -> List[Rect]:
    if not trace_rectangles:
        return []
    width, height = ideal_mask.size
    coverage = rasterize_trace_rectangles(width, height, trace_rectangles)
    overflow = build_overflow_bitmap(ideal_mask, coverage, margin=margin)
    if overflow.getextrema()[1] <= 0:
        return []
    from text.geometry import decompose_mask_to_rectangles, normalize_trace_cell_size

    return decompose_mask_to_rectangles(overflow, cell_size=normalize_trace_cell_size(polish_cell_size))


def build_polish_mask_shapes(
    ideal_mask,
    trace_rectangles: Sequence[Rect],
    *,
    polish_cell_size: int = 4,
    margin: int = 0,
) -> List[dict]:
    rectangles = build_polish_mask_rectangles(
        ideal_mask,
        trace_rectangles,
        polish_cell_size=polish_cell_size,
        margin=margin,
    )
    return [
        make_fh6_mask_shape(x0, y0, rect_w, rect_h, mask_role=MASK_ROLE_POLISH)
        for x0, y0, rect_w, rect_h in rectangles
    ]


def estimate_polish_mask_layers(
    ideal_mask,
    trace_rectangles: Sequence[Rect],
    *,
    polish_cell_size: int = 4,
    margin: int = 0,
) -> int:
    return len(
        build_polish_mask_rectangles(
            ideal_mask,
            trace_rectangles,
            polish_cell_size=polish_cell_size,
            margin=margin,
        )
    )
