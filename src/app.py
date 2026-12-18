from __future__ import annotations

import argparse
import io
import json
import math
import re
import sys
import urllib.error
import urllib.request
from pathlib import Path

import psutil

from app_paths import ROOT

# Allow importing from project-root packages (e.g. scripts/)
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from fh6_vinyl_resources import load_vinyl_polygons
from game_profiles import PROFILES
from geometry_json import (
    CONCAVE_CORNER,
    HALF_CIRCLE,
    LINEAR_GRADIENT,
    QUARTER_ARC,
    QUARTER_CIRCLE,
    RADIAL_GRADIENT,
    RECTANGLE,
    RIGHT_TRIANGLE,
    ROTATED_ELLIPSE,
    ROTATED_RECTANGLE,
    ROTATED_TRIANGLE,
    load_normalized_geometry,
)
from version import APP_DISPLAY_NAME, __version__

from app_config import (
    APP_DIR,
    FULL_SHAPE_ROOT,
    PREVIEW_MAX,
    PROBE_DIR,
    SESSION_PATH,
    UPDATE_CHECK_TIMEOUT_SECONDS,
)

from utils import load_cv2, load_pillow

LANGUAGES = { 
    "English": "en",
    "Português (Brasil)": "pt-br",
    "中文": "zh",
    "中文 (繁體)": "zh-tw",
    "한국어": "ko",
    "Español": "es",
    "Italiano": "it",
}

ETA_MAX_PROGRESS_SAMPLES = 400
ETA_WINDOW_SECONDS = 45.0
ETA_MAX_HISTORY_SECONDS = 180.0
ETA_MIN_WINDOW_SECONDS = 4.0
ETA_MIN_WINDOW_LAYERS = 25
PREVIEW_JSON_SUPERSAMPLE = 2
PREVIEW_RESIZE_DEBOUNCE_MS = 500
PREVIEW_RENDER_START_MS = 1
PREVIEW_SIZE_BUCKET = 32
PREVIEW_CACHE_LIMIT = 24
# The generator alternates a single-threaded CPU sampling phase with a GPU
# evaluation phase, so one process cannot keep a GPU busy. Overlapping images
# fills the gaps; past ~4 the GPU saturates and VRAM becomes the limit.
MAX_PARALLEL_GENERATIONS = 4
LAYOUT_RESIZE_DEBOUNCE_MS = 180

LAYOUT_SIZE_BUCKET = 64
FH6_CIRCLE_BASE_SIZE = 63.0
FH6_RECTANGLE_BASE_SIZE = 127.0
FH6_TYPE_CODE_BASE = 0x100000
FH6_PRIMITIVE_NAME_WORDS = {
    "square": 0x0065,
    "rectangle": 0x0065,
    "rect": 0x0065,
    "circle": 0x0066,
    "sphere": 0x0066,
    "triangle": 0x0067,
    "circle border": 0x0070,
    "circle outline": 0x0070,
    "ellipse": 0x0088,
    "oval": 0x0088,
}
FH6_TYPECODE_MARKER_KEYS = (
    "type_word",
    "typeWord",
    "shape_word",
    "shapeWord",
    "font_shape",
    "fontShape",
    "shape_name",
    "shapeName",
    "font",
    "font_index",
    "fontIndex",
    "forza_font",
    "forzaFont",
    "glyph",
    "char",
    "character",
    "text",
    "font_block",
    "fontBlock",
)


# Removed: TEXT dictionary (now in i18n.py)


def ensure_dirs():
    PROBE_DIR.mkdir(parents=True, exist_ok=True)
    FULL_SHAPE_ROOT.mkdir(parents=True, exist_ok=True)




def version_key(value):
    parts = []
    for part in re.findall(r"\d+", str(value)):
        parts.append(int(part))
    while len(parts) < 3:
        parts.append(0)
    return tuple(parts[:3])


def parse_version_source(source):
    match = re.search(r'__version__\s*=\s*"([^"]+)"', source or "")
    if not match:
        raise ValueError("remote version file did not contain __version__")
    return match.group(1).strip()


def fetch_text_url(url, timeout=UPDATE_CHECK_TIMEOUT_SECONDS):
    from self_updater import is_trusted_github_url, open_trusted_github_url

    if not is_trusted_github_url(url):
        raise ValueError(f"Untrusted URL: {url}")
    request = urllib.request.Request(
        url,
        headers={
            "User-Agent": f"{APP_DISPLAY_NAME}/{__version__}",
            "Accept": "text/plain,*/*",
        },
    )
    with open_trusted_github_url(request, timeout=timeout) as response:
        final_url = response.geturl()
        if final_url and not is_trusted_github_url(final_url):
            raise ValueError(f"Untrusted redirect target: {final_url}")
        data = response.read(256 * 1024)
    return data.decode("utf-8", errors="replace")


def extract_changelog_section(changelog, version):
    text = (changelog or "").strip()
    if not text:
        return ""
    heading = re.compile(rf"^(#{{1,6}})\s+v?{re.escape(str(version))}\b.*$", re.I | re.M)
    match = heading.search(text)
    if not match:
        return text[:6000]
    next_heading = re.compile(rf"^{re.escape(match.group(1))}\s+\S+", re.M)
    next_match = next_heading.search(text, match.end())
    end = next_match.start() if next_match else len(text)
    return text[match.start():end].strip()[:6000]


def helper_command(helper_name):
    if getattr(sys, "frozen", False):
        return [sys.executable, "--helper", helper_name]
    return [sys.executable, APP_DIR / f"{helper_name}.py"]


def run_embedded_helper(helper_name, args):
    if helper_name == "fh6_probe":
        import fh6_probe

        previous_argv = sys.argv
        try:
            sys.argv = ["fh6_probe.py", *args]
            return fh6_probe.main()
        finally:
            sys.argv = previous_argv
    if helper_name == "main":
        import main as importer_main

        return importer_main.main(["main.py", *args])
    if helper_name == "fh6_typecode_probe":
        import fh6_typecode_probe

        previous_argv = sys.argv
        try:
            sys.argv = ["fh6_typecode_probe.py", *args]
            return fh6_typecode_probe.main()
        finally:
            sys.argv = previous_argv
    if helper_name == "fh6_typecode_export":
        import fh6_typecode_export

        previous_argv = sys.argv
        try:
            sys.argv = ["fh6_typecode_export.py", *args]
            return fh6_typecode_export.main()
        finally:
            sys.argv = previous_argv
    if helper_name == "fh6_typecode_import":
        import fh6_typecode_import

        previous_argv = sys.argv
        try:
            sys.argv = ["fh6_typecode_import.py", *args]
            return fh6_typecode_import.main()
        finally:
            sys.argv = previous_argv
    if helper_name == "fh6_typecode_trim":
        import fh6_typecode_trim

        previous_argv = sys.argv
        try:
            sys.argv = ["fh6_typecode_trim.py", *args]
            return fh6_typecode_trim.main()
        finally:
            sys.argv = previous_argv
    raise SystemExit(f"Unknown helper: {helper_name}")


def game_processes():
    names = {name.lower(): key for key, profile in PROFILES.items() for name in profile.process_names}
    found = []
    for proc in psutil.process_iter(["pid", "name", "exe"]):
        try:
            name = proc.info.get("name") or ""
            key = names.get(name.lower())
            if key:
                found.append({
                    "pid": proc.info["pid"],
                    "name": name,
                    "profile": key,
                    "label": f"{name} pid {proc.info['pid']}",
                })
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            continue
    return found


def parse_hex_or_empty(value):
    value = str(value or "").strip()
    return value or None


def typecode_shape_count(path):
    payload = json.loads(Path(path).read_text(encoding="utf-8"))
    shapes = payload.get("shapes")
    if not isinstance(shapes, list):
        raise ValueError("full-shape JSON must contain a shapes list")
    return len(shapes)


def parse_preview_int(value):
    if isinstance(value, bool) or value is None:
        return None
    if isinstance(value, int):
        return value
    if isinstance(value, float) and value.is_integer():
        return int(value)
    if isinstance(value, str):
        text = value.strip()
        if not text:
            return None
        try:
            return int(text, 0)
        except ValueError:
            return None
    return None


def normalize_typecode_name(value):
    if not isinstance(value, str):
        return ""
    return re.sub(r"[^a-z0-9]+", " ", value.strip().lower()).strip()


def shape_has_typecode_marker(shape):
    if not isinstance(shape, dict):
        return False
    if any(key in shape for key in FH6_TYPECODE_MARKER_KEYS):
        return True
    for key in ("type", "name"):
        value = shape.get(key)
        numeric = parse_preview_int(value)
        if numeric is not None and numeric >= FH6_TYPE_CODE_BASE:
            return True
        if normalize_typecode_name(value) in FH6_PRIMITIVE_NAME_WORDS:
            return True
    return False


def is_typecode_payload(payload):
    if not isinstance(payload, dict):
        return False
    fmt = str(payload.get("format") or "")
    if fmt.startswith("fh6_typecode_json"):
        return True
    source = payload.get("source") or {}
    if isinstance(source, dict) and "uint16_at_layer_0x7A" in str(source.get("type_model") or ""):
        return True
    shapes = payload.get("shapes")
    if not isinstance(shapes, list):
        return False
    for shape in shapes:
        if shape_has_typecode_marker(shape):
            return True
    return False


def is_typecode_json(path):
    try:
        return is_typecode_payload(json.loads(Path(path).read_text(encoding="utf-8")))
    except Exception:
        return False


def is_text_vinyl_typecode_json(path):
    try:
        payload = json.loads(Path(path).read_text(encoding="utf-8"))
        if str(payload.get("format") or "").strip().lower() == "fh6_text_typecode_v1":
            return True
        return isinstance(payload.get("text_generation"), dict)
    except Exception:
        return False


def load_session_location():
    if not SESSION_PATH.exists():
        return None
    try:
        return json.loads(SESSION_PATH.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return None


def clear_session_location():
    try:
        SESSION_PATH.unlink(missing_ok=True)
    except OSError:
        pass


def session_pid_is_live(session, game):
    try:
        pid = int(session.get("pid", -1))
        proc = psutil.Process(pid)
        profile = PROFILES.get(game)
        return bool(profile and proc.name().lower() in [name.lower() for name in profile.process_names])
    except (psutil.Error, TypeError, ValueError):
        return False


def session_matches_current_import(session, game, pid, layer_count):
    if not session:
        return False
    if str(session.get("layer_count", "")) != str(layer_count):
        return False
    if not session_pid_is_live(session, game):
        return False
    try:
        session_pid = int(session.get("pid", -1))
        return not pid or int(pid) == session_pid
    except (TypeError, ValueError):
        return False


# load_cv2 and load_pillow are now imported from utils


def preview_size_tuple(max_size=None):
    if max_size is None:
        return PREVIEW_MAX, PREVIEW_MAX
    if isinstance(max_size, (tuple, list)):
        if len(max_size) >= 2:
            width, height = max_size[0], max_size[1]
        elif len(max_size) == 1:
            width = height = max_size[0]
        else:
            width = height = PREVIEW_MAX
    else:
        width = height = max_size
    try:
        width = int(width)
        height = int(height)
    except (TypeError, ValueError):
        width = height = PREVIEW_MAX
    return max(1, width), max(1, height)


def preview_scale(width, height, max_size=None):
    max_w, max_h = preview_size_tuple(max_size)
    if width <= 0 or height <= 0:
        return 1.0
    return min(max_w / width, max_h / height, 1.0)


def resize_keep_aspect(image, max_size=None):
    loaded = load_cv2()
    if not loaded:
        return image
    cv2, _np = loaded
    height, width = image.shape[:2]
    scale = preview_scale(width, height, max_size)
    if scale < 1.0:
        resized_w = max(1, int(round(width * scale)))
        resized_h = max(1, int(round(height * scale)))
        image = cv2.resize(image, (resized_w, resized_h), interpolation=cv2.INTER_AREA)
    return image


def image_to_photo(image, max_size=None):
    loaded = load_cv2()
    if not loaded:
        return None
    cv2, _np = loaded
    image = resize_keep_aspect(image, max_size)
    ok, encoded = cv2.imencode(".png", image)
    if not ok:
        return None
    return encoded.tobytes()


def pil_to_photo(image, max_size=None):
    loaded = load_pillow()
    if not loaded:
        return None
    Image, _ImageDraw = loaded
    has_alpha = image.mode in ("RGBA", "LA", "PA") or "transparency" in image.info
    image = image.convert("RGBA" if has_alpha else "RGB")
    image.thumbnail(preview_size_tuple(max_size), Image.Resampling.LANCZOS)
    buffer = io.BytesIO()
    image.save(buffer, format="PNG")
    return buffer.getvalue()


def render_source_image(path, max_size=None):
    loaded = load_cv2()
    if loaded:
        cv2, _np = loaded
        image = cv2.imread(str(path), cv2.IMREAD_UNCHANGED)
        if image is not None:
            return image_to_photo(image, max_size)
    loaded = load_pillow()
    if not loaded:
        return None
    Image, _ImageDraw = loaded
    try:
        with Image.open(path) as image:
            return pil_to_photo(image, max_size)
    except Exception:
        return None


def _typecode_preview_shapes_from_payload(payload):
    if not is_typecode_payload(payload):
        return None
    from pixel_art_geometry import is_scaled_trace_payload, scaled_trace_preview_shapes

    if is_scaled_trace_payload(payload):
        return scaled_trace_preview_shapes(payload)
    shapes = payload.get("shapes")
    if not isinstance(shapes, list) or not shapes:
        return None
    out = []
    for shape in shapes:
        if not isinstance(shape, dict):
            continue
        data = list(shape.get("data") or [])
        color = list(shape.get("color") or [])
        if len(data) < 4 or len(color) < 4:
            continue
        try:
            x, y, w, h = [float(v) for v in data[:4]]
            rotation = float(data[4]) if len(data) >= 5 else 0.0
            rgba = [max(0, min(255, int(round(float(v))))) for v in color[:4]]
        except (TypeError, ValueError):
            continue
        type_code = typecode_preview_type_code(shape)
        word = type_code & 0xFFFF if type_code is not None else typecode_preview_word(shape)
        if word is None:
            continue
        if rgba[3] <= 0:
            continue
        skew = float(data[5]) if len(data) >= 6 else 0.0
        resource = load_vinyl_polygons(type_code) if type_code is not None else None
        if resource:
            polygons = [
                [_transform_typecode_point(px, py, x, y, w, h, rotation, skew) for px, py in polygon]
                for polygon in resource["polygons"]
            ]
        else:
            polygons = _fallback_typecode_polygons(x, y, w, h, rotation, skew, word & 0xFFFF)
        try:
            data_mask = bool(int(float(data[6]))) if len(data) >= 7 else False
        except (TypeError, ValueError):
            data_mask = bool(data[6]) if len(data) >= 7 else False
        is_mask = bool(shape.get("mask") or shape.get("is_mask") or shape.get("isMask") or data_mask)
        mask_role = shape.get("mask_role")
        if polygons:
            out.append(
                {
                    "polygons": polygons,
                    "color": rgba,
                    "word": word & 0xFFFF,
                    "type_code": type_code,
                    "mask": is_mask,
                    "mask_role": mask_role if isinstance(mask_role, str) else None,
                }
            )
    return out


def _typecode_preview_shapes(path):
    payload = json.loads(Path(path).read_text(encoding="utf-8"))
    return _typecode_preview_shapes_from_payload(payload)


def _typecode_bounds_from_shapes(shapes, payload):
    from pixel_art_geometry import is_scaled_trace_payload

    if not shapes:
        return None
    non_boundary = [item for item in shapes if item.get("mask_role") != "boundary"]
    source_items = non_boundary if non_boundary else shapes
    all_points = [point for item in source_items for polygon in item["polygons"] for point in polygon]
    if not all_points:
        return None
    margin = 64.0
    min_x = min(point[0] for point in all_points) - margin
    max_x = max(point[0] for point in all_points) + margin
    min_y = min(point[1] for point in all_points) - margin
    max_y = max(point[1] for point in all_points) + margin
    image_w = max(1, int(math.ceil(max_x - min_x)))
    image_h = max(1, int(math.ceil(max_y - min_y)))
    coord_kind = "scaled_trace" if is_scaled_trace_payload(payload) else "live_fh6"
    return min_x, min_y, image_w, image_h, coord_kind


def typecode_canvas_bounds(payload):
    """Return preview-space bounds ``(min_x, min_y, width, height, coord_kind)`` for a typecode payload."""
    shapes = _typecode_preview_shapes_from_payload(payload)
    return _typecode_bounds_from_shapes(shapes, payload)


def typecode_preview_type_code(shape):
    type_code = parse_preview_int(shape.get("type"))
    if type_code is not None and type_code >= FH6_TYPE_CODE_BASE:
        return type_code
    word = None
    for key in ("type_word", "typeWord", "shape_word", "shapeWord"):
        value = parse_preview_int(shape.get(key))
        if value is not None:
            word = value & 0xFFFF
            break
    if word is not None:
        return FH6_TYPE_CODE_BASE + word
    for key in ("shape_name", "shapeName", "name", "type"):
        primitive_word = FH6_PRIMITIVE_NAME_WORDS.get(normalize_typecode_name(shape.get(key)))
        if primitive_word is not None:
            return FH6_TYPE_CODE_BASE + primitive_word
    try:
        from fh6_typecode_import import load_font_registry, shape_type_fields

        resolved_type_code, resolved_word, _font_item = shape_type_fields(shape, load_font_registry())
        if resolved_type_code >= FH6_TYPE_CODE_BASE:
            return int(resolved_type_code)
        return FH6_TYPE_CODE_BASE + (int(resolved_word) & 0xFFFF)
    except Exception:
        return None


def typecode_preview_word(shape):
    type_code = typecode_preview_type_code(shape)
    if type_code is not None:
        return type_code & 0xFFFF
    for key in ("type_word", "typeWord", "shape_word", "shapeWord"):
        value = parse_preview_int(shape.get(key))
        if value is not None:
            return value & 0xFFFF
    type_code = parse_preview_int(shape.get("type"))
    if type_code is not None:
        return type_code & 0xFFFF
    for key in ("shape_name", "shapeName", "name", "type"):
        word = FH6_PRIMITIVE_NAME_WORDS.get(normalize_typecode_name(shape.get(key)))
        if word is not None:
            return word & 0xFFFF
    try:
        from fh6_typecode_import import load_font_registry, shape_type_fields

        _type_code, word, _font_item = shape_type_fields(shape, load_font_registry())
        return int(word) & 0xFFFF
    except Exception:
        return None


def _safe_nonzero_float(value, default=1.0):
    try:
        numeric = float(value)
    except (TypeError, ValueError):
        return default
    if not math.isfinite(numeric) or numeric == 0.0:
        return default
    return numeric


def _transform_typecode_point(local_x, local_y, shape_x, shape_y, scale_x, scale_y, rotation, skew):
    sx = _safe_nonzero_float(scale_x)
    sy = _safe_nonzero_float(scale_y)
    x = float(local_x) * sx
    y = float(local_y) * sy
    x = x + float(skew) * y
    theta = math.radians(-float(rotation))
    cos_t = math.cos(theta)
    sin_t = math.sin(theta)
    return (
        float(shape_x) + x * cos_t - y * sin_t,
        -float(shape_y) + x * sin_t + y * cos_t,
    )


def _fallback_typecode_polygons(x, y, sx, sy, rotation, skew, word):
    base_size = FH6_CIRCLE_BASE_SIZE if word in (0x66, 0x88) else FH6_RECTANGLE_BASE_SIZE
    if word in (0x66, 0x88):
        points = []
        steps = 48
        for i in range(steps):
            theta = (math.pi * 2.0 * i) / steps
            points.append((math.cos(theta) * base_size, math.sin(theta) * base_size))
        return [[_transform_typecode_point(px, py, x, y, sx, sy, rotation, skew) for px, py in points]]
    half = base_size / 2.0
    points = ((-half, -half), (half, -half), (half, half), (-half, half))
    if word == 0x67:
        points = ((0.0, -half), (half, half), (-half, half))
    return [[_transform_typecode_point(px, py, x, y, sx, sy, rotation, skew) for px, py in points]]


def _rotated_points(cx, cy, width, height, degrees):
    hw = float(width) / 2.0
    hh = float(height) / 2.0
    theta = math.radians(float(degrees))
    cos_t = math.cos(theta)
    sin_t = math.sin(theta)
    points = []
    for x, y in ((-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)):
        points.append((cx + x * cos_t - y * sin_t, cy + x * sin_t + y * cos_t))
    return points


def _render_typecode_payload(payload, max_size=None):
    loaded = load_pillow()
    if not loaded:
        return None
    Image, ImageDraw = loaded
    try:
        shapes = _typecode_preview_shapes_from_payload(payload)
        bounds = _typecode_bounds_from_shapes(shapes, payload)
        if not shapes or not bounds:
            return None
        min_x, min_y, image_w, image_h, _coord_kind = bounds
        scale = preview_scale(image_w, image_h, max_size)
        preview_w = max(1, int(round(image_w * scale)))
        preview_h = max(1, int(round(image_h * scale)))
        render_scale = scale * PREVIEW_JSON_SUPERSAMPLE
        render_w = max(1, preview_w * PREVIEW_JSON_SUPERSAMPLE)
        render_h = max(1, preview_h * PREVIEW_JSON_SUPERSAMPLE)
        background = Image.new("RGB", (render_w, render_h), (38, 38, 38))
        draw_bg = ImageDraw.Draw(background)
        tile = max(8, int(round(32 * render_scale)))
        for y in range(0, render_h, tile):
            for x in range(0, render_w, tile):
                if ((x // tile) + (y // tile)) % 2 == 0:
                    draw_bg.rectangle((x, y, min(render_w, x + tile), min(render_h, y + tile)), fill=(58, 58, 58))
        preview_layer = Image.new("RGBA", (render_w, render_h), (0, 0, 0, 0))
        draw = ImageDraw.Draw(preview_layer, "RGBA")
        for item in shapes:
            r, g, b, a = item["color"]
            if item.get("mask"):
                if item.get("mask_role") == "boundary":
                    continue
                mask = Image.new("L", (render_w, render_h), 0)
                mask_draw = ImageDraw.Draw(mask)
                for polygon in item["polygons"]:
                    points = [((px - min_x) * render_scale, (py - min_y) * render_scale) for px, py in polygon]
                    mask_draw.polygon(points, fill=a)
                alpha = preview_layer.getchannel("A")
                alpha.paste(0, (0, 0), mask)
                preview_layer.putalpha(alpha)
                continue
            for polygon in item["polygons"]:
                points = [((px - min_x) * render_scale, (py - min_y) * render_scale) for px, py in polygon]
                draw.polygon(points, fill=(r, g, b, a))
        preview = background.convert("RGBA")
        preview.alpha_composite(preview_layer)
        preview = preview.convert("RGB")
        if PREVIEW_JSON_SUPERSAMPLE > 1:
            preview = preview.resize((preview_w, preview_h), Image.Resampling.LANCZOS)
        return pil_to_photo(preview)
    except Exception:
        return None


def render_typecode_json(path, max_size=None):
    try:
        payload = json.loads(Path(path).read_text(encoding="utf-8"))
    except Exception:
        return None
    return _render_typecode_payload(payload, max_size)


def render_geometry_json(path, max_size=None):
    try:
        payload = json.loads(Path(path).read_text(encoding="utf-8"))
    except Exception:
        return None
    typecode_preview = _render_typecode_payload(payload, max_size)
    if typecode_preview:
        return typecode_preview
    try:
        data = normalize_geometry_payload(payload)
    except Exception:
        return None
    rgba_preview = render_geometry_json_rgba(path, max_size, _data=data)
    if rgba_preview:
        return rgba_preview
    pillow_preview = render_geometry_json_pillow(path, max_size, _data=data)
    if pillow_preview:
        return pillow_preview
    loaded = load_cv2()
    if not loaded:
        return None
    cv2, np = loaded
    try:
        shapes = data["shapes"]
        image_w, image_h = [int(v) for v in shapes[0]["data"][2:]]
        bg_r, bg_g, bg_b, bg_a = [int(v) for v in shapes[0]["color"]]
        scale = preview_scale(image_w, image_h, max_size)
        preview_w = max(1, int(round(image_w * scale)))
        preview_h = max(1, int(round(image_h * scale)))
        preview = np.zeros((preview_h, preview_w, 3), np.uint8)
        if bg_a > 0:
            preview[:, :] = (bg_b, bg_g, bg_r)
        else:
            preview[:, :] = (38, 38, 38)
            tile = max(8, int(round(32 * scale)))
            for y in range(0, preview_h, tile):
                for x in range(0, preview_w, tile):
                    if ((x // tile) + (y // tile)) % 2 == 0:
                        preview[y:y + tile, x:x + tile] = (58, 58, 58)
        for shape in shapes[1:]:
            color = [int(v) for v in shape.get("color", [])]
            if len(color) == 4 and color[3] <= 0:
                continue
            r, g, b, _a = color
            shape_type = int(shape.get("type", 0))
            if shape_type == ROTATED_ELLIPSE:
                x, y, w, h, rot_deg = [float(v) for v in shape["data"][:5]]
                center = (int(round(float(x) * scale)), int(round(float(y) * scale)))
                axes = (max(1, int(round(float(h) * scale))), max(1, int(round(float(w) * scale))))
                preview = cv2.ellipse(preview, center, axes, -90 + float(rot_deg), 0.0, 360.0, (b, g, r), thickness=-1)
            elif shape_type == ROTATED_RECTANGLE:
                coords = shape["data"]
                x, y, w, h, rot_deg = [float(v) for v in coords[:5]]
                skew = float(coords[5]) if len(coords) >= 6 else 0.0
                if abs(skew) >= 1e-4:
                    pts = np.rint(_polygon_points_for_shape(shape_type, x, y, w, h, rot_deg, scale, skew)).astype(np.int32)
                    preview = cv2.fillPoly(preview, [pts], (b, g, r))
                else:
                    box = cv2.boxPoints(((x * scale, y * scale), (w * scale, h * scale), rot_deg))
                    preview = cv2.fillPoly(preview, [np.rint(box).astype(np.int32)], (b, g, r))
            elif shape_type in (
                ROTATED_TRIANGLE, HALF_CIRCLE, RIGHT_TRIANGLE, QUARTER_CIRCLE,
                CONCAVE_CORNER, QUARTER_ARC, RADIAL_GRADIENT, LINEAR_GRADIENT,
            ):
                coords = shape["data"]
                x, y, w, h, rot_deg = [float(v) for v in coords[:5]]
                skew = float(coords[5]) if len(coords) >= 6 else 0.0
                pts = np.rint(_polygon_points_for_shape(shape_type, x, y, w, h, rot_deg, scale, skew)).astype(np.int32)
                preview = cv2.fillPoly(preview, [pts], (b, g, r))
            elif shape_type == RECTANGLE:
                x, y, w, h = shape["data"]
                x = float(x)
                y = float(y)
                w = float(w)
                h = float(h)
                x0 = int(round((x - w / 2) * scale))
                y0 = int(round((y - h / 2) * scale))
                x1 = int(round((x + w / 2) * scale))
                y1 = int(round((y + h / 2) * scale))
                preview = cv2.rectangle(preview, (x0, y0), (x1, y1), (b, g, r), thickness=-1)
        return image_to_photo(preview, max_size)
    except Exception:
        return None


def render_geometry_json_rgba(path, max_size=None, _data=None):
    """Render geometry JSON with accurate per-pixel alpha blending and gradients."""
    loaded = load_pillow()
    if not loaded:
        return None
    Image, _ImageDraw = loaded
    try:
        import numpy as np
        from region_painter.preview_renderer import (
            _make_shape_alpha_f32,
            _scale_shape_data,
            shape_pixel_bbox,
        )
    except Exception:
        return None
    try:
        data = _data if _data is not None else load_normalized_geometry(path)
        shapes = data["shapes"]
        image_w, image_h = [int(v) for v in shapes[0]["data"][2:]]
        bg_r, bg_g, bg_b, bg_a = [int(v) for v in shapes[0]["color"]]
        scale = preview_scale(image_w, image_h, max_size)
        preview_w = max(1, int(round(image_w * scale)))
        preview_h = max(1, int(round(image_h * scale)))
        canvas = np.empty((preview_h, preview_w, 3), dtype=np.float32)
        if bg_a > 0:
            canvas[:, :] = (bg_r, bg_g, bg_b)
        else:
            tile = max(8, int(round(32 * scale)))
            tx = np.arange(preview_w, dtype=np.int32) // tile
            ty = np.arange(preview_h, dtype=np.int32) // tile
            even = ((tx[None, :] + ty[:, None]) % 2) == 0
            canvas[:, :] = (38.0, 38.0, 38.0)
            canvas[even] = (58.0, 58.0, 58.0)

        for shape in shapes[1:]:
            color = [int(v) for v in shape.get("color", [])]
            if not color:
                continue
            r, g, b = color[0], color[1], color[2]
            a = color[3] if len(color) >= 4 else 255
            if a <= 0:
                continue
            shape_type = int(shape.get("type", 0))
            scaled_data = _scale_shape_data(shape_type, shape["data"], scale)
            bbox = shape_pixel_bbox(shape_type, scaled_data, preview_w, preview_h, pad=2)
            if bbox is None:
                continue
            x0, y0, x1, y1 = bbox
            fx = (np.arange(x0, x1, dtype=np.float32) + 0.5)[None, :]
            fy = (np.arange(y0, y1, dtype=np.float32) + 0.5)[:, None]
            alpha_mult = _make_shape_alpha_f32(shape_type, scaled_data, fx, fy)
            if alpha_mult is None:
                continue
            eff_a = (float(a) / 255.0) * alpha_mult
            src = np.array([r, g, b], dtype=np.float32)
            roi = canvas[y0:y1, x0:x1]
            canvas[y0:y1, x0:x1] = roi * (1.0 - eff_a[..., None]) + src * eff_a[..., None]

        img = Image.fromarray(np.clip(np.rint(canvas), 0, 255).astype(np.uint8), mode="RGB")
        return pil_to_photo(img)
    except Exception:
        return None


def render_geometry_json_pillow(path, max_size=None, _data=None):
    loaded = load_pillow()
    if not loaded:
        return None
    Image, ImageDraw = loaded
    try:
        data = _data if _data is not None else load_normalized_geometry(path)
        shapes = data["shapes"]
        image_w, image_h = [int(v) for v in shapes[0]["data"][2:]]
        bg_r, bg_g, bg_b, bg_a = [int(v) for v in shapes[0]["color"]]
        scale = preview_scale(image_w, image_h, max_size)
        preview_w = max(1, int(round(image_w * scale)))
        preview_h = max(1, int(round(image_h * scale)))
        render_scale = scale * PREVIEW_JSON_SUPERSAMPLE
        render_w = max(1, preview_w * PREVIEW_JSON_SUPERSAMPLE)
        render_h = max(1, preview_h * PREVIEW_JSON_SUPERSAMPLE)
        if bg_a > 0:
            preview = Image.new("RGB", (render_w, render_h), (bg_r, bg_g, bg_b))
        else:
            preview = Image.new("RGB", (render_w, render_h), (38, 38, 38))
            draw_bg = ImageDraw.Draw(preview)
            tile = max(8, int(round(32 * render_scale)))
            for y in range(0, render_h, tile):
                for x in range(0, render_w, tile):
                    if ((x // tile) + (y // tile)) % 2 == 0:
                        draw_bg.rectangle((x, y, min(render_w, x + tile), min(render_h, y + tile)), fill=(58, 58, 58))
        draw = ImageDraw.Draw(preview, "RGBA")
        for shape in shapes[1:]:
            color = [int(v) for v in shape.get("color", [])]
            if not color:
                continue
            r, g, b = color[0], color[1], color[2]
            a = color[3] if len(color) >= 4 else 255
            if a <= 0:
                continue
            rgba = (r, g, b, a)
            shape_type = int(shape.get("type", 0))
            if shape_type == RECTANGLE:
                x, y, w, h = [float(v) for v in shape["data"][:4]]
                x0 = int(round((x - w / 2) * render_scale))
                y0 = int(round((y - h / 2) * render_scale))
                x1 = int(round((x + w / 2) * render_scale))
                y1 = int(round((y + h / 2) * render_scale))
                draw.rectangle((x0, y0, x1, y1), fill=rgba)
            elif shape_type == ROTATED_RECTANGLE:
                coords = shape["data"]
                x, y, w, h, rot_deg = [float(v) for v in coords[:5]]
                skew = float(coords[5]) if len(coords) >= 6 else 0.0
                if abs(skew) >= 1e-4:
                    pts = _polygon_points_for_shape(shape_type, x, y, w, h, rot_deg, render_scale, skew)
                    draw.polygon(pts, fill=rgba)
                else:
                    draw_preview_rotated_rect_pillow(draw, x, y, w, h, rot_deg, rgba, render_scale)
            elif shape_type in (
                ROTATED_TRIANGLE, HALF_CIRCLE, RIGHT_TRIANGLE, QUARTER_CIRCLE,
                CONCAVE_CORNER, QUARTER_ARC, RADIAL_GRADIENT, LINEAR_GRADIENT,
            ):
                coords = shape["data"]
                x, y, w, h, rot_deg = [float(v) for v in coords[:5]]
                skew = float(coords[5]) if len(coords) >= 6 else 0.0
                pts = _polygon_points_for_shape(shape_type, x, y, w, h, rot_deg, render_scale, skew)
                draw.polygon(pts, fill=rgba)
            elif shape_type == ROTATED_ELLIPSE:
                x, y, w, h, rot_deg = [float(v) for v in shape["data"][:5]]
                draw_preview_ellipse_pillow(preview, x, y, w, h, rot_deg, rgba, render_scale)
        if PREVIEW_JSON_SUPERSAMPLE > 1:
            preview = preview.resize((preview_w, preview_h), Image.Resampling.LANCZOS)
        return pil_to_photo(preview)
    except Exception:
        return None


def draw_preview_ellipse_pillow(image, x, y, w, h, rot_deg, color, scale):
    # Match the historical OpenCV preview path used before the one-file EXE:
    # cv2.ellipse(..., axes=(h, w), angle=-90+rot).
    width, height = image.size
    cx = float(x) * scale
    cy = float(y) * scale
    rx = max(float(h) * scale, 1.0)
    ry = max(float(w) * scale, 1.0)
    theta = (-90.0 + float(rot_deg)) * (math.pi / 180.0)
    cos_t = math.cos(theta)
    sin_t = math.sin(theta)
    inv_rx2 = 1.0 / (rx * rx)
    inv_ry2 = 1.0 / (ry * ry)
    extent_x = math.sqrt(rx * rx * cos_t * cos_t + ry * ry * sin_t * sin_t)
    extent_y = math.sqrt(rx * rx * sin_t * sin_t + ry * ry * cos_t * cos_t)
    x_min = max(0, int(math.floor(cx - extent_x - 1)))
    x_max = min(width - 1, int(math.ceil(cx + extent_x + 1)))
    y_min = max(0, int(math.floor(cy - extent_y - 1)))
    y_max = min(height - 1, int(math.ceil(cy + extent_y + 1)))
    if x_min > x_max or y_min > y_max:
        return
    pixels = image.load()
    r, g, b = int(color[0]), int(color[1]), int(color[2])
    a = int(color[3]) if len(color) >= 4 else 255
    if a <= 0:
        return
    inv_a = 255 - a
    for yy in range(y_min, y_max + 1):
        dy = (float(yy) + 0.5) - cy
        for xx in range(x_min, x_max + 1):
            dx = (float(xx) + 0.5) - cx
            xr = dx * cos_t + dy * sin_t
            yr = -dx * sin_t + dy * cos_t
            if xr * xr * inv_rx2 + yr * yr * inv_ry2 <= 1.0:
                if a >= 255:
                    pixels[xx, yy] = (r, g, b)
                else:
                    dr, dg, db = pixels[xx, yy][:3]
                    pixels[xx, yy] = (
                        (dr * inv_a + r * a + 127) // 255,
                        (dg * inv_a + g * a + 127) // 255,
                        (db * inv_a + b * a + 127) // 255,
                    )


def _polygon_points_for_shape(shape_type, x, y, w, h, rot_deg, scale, skew=0.0):
    cx = float(x) * scale
    cy = float(y) * scale
    hw = max(float(w) * 0.5 * scale, 0.5)
    hh = max(float(h) * 0.5 * scale, 0.5)
    theta = float(rot_deg) * (math.pi / 180.0)
    cos_t = math.cos(theta)
    sin_t = math.sin(theta)
    eff_skew = 0.0 if shape_type == RADIAL_GRADIENT else float(skew)
    if shape_type in (ROTATED_RECTANGLE, LINEAR_GRADIENT):
        local_uv = ((-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0))
    elif shape_type == ROTATED_TRIANGLE:
        local_uv = ((0.0, -1.0), (1.0, 1.0), (-1.0, 1.0))
    elif shape_type == RIGHT_TRIANGLE:
        local_uv = ((-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0))
    elif shape_type == QUARTER_CIRCLE:
        local_uv = [(-1.0, -1.0)]
        steps = 24
        for i in range(steps + 1):
            ang = (math.pi * 0.5 * i) / steps
            local_uv.append((-1.0 + 2.0 * math.cos(ang), -1.0 + 2.0 * math.sin(ang)))
    elif shape_type == CONCAVE_CORNER:
        local_uv = [(-1.0, 1.0)]
        steps = 24
        for i in range(steps + 1):
            ang = math.pi - (math.pi * 0.5 * i) / steps
            local_uv.append((1.0 + 2.0 * math.cos(ang), -1.0 + 2.0 * math.sin(ang)))
    elif shape_type == QUARTER_ARC:
        r_in = 2.0 * (83.5 / 128.5)
        steps = 24
        local_uv = []
        for i in range(steps + 1):
            ang = (math.pi * 0.5 * i) / steps
            local_uv.append((-1.0 + 2.0 * math.cos(ang), -1.0 + 2.0 * math.sin(ang)))
        for i in range(steps, -1, -1):
            ang = (math.pi * 0.5 * i) / steps
            local_uv.append((-1.0 + r_in * math.cos(ang), -1.0 + r_in * math.sin(ang)))
    elif shape_type == RADIAL_GRADIENT:
        steps = 32
        local_uv = [
            (math.cos(2.0 * math.pi * i / steps), math.sin(2.0 * math.pi * i / steps))
            for i in range(steps)
        ]
    else:
        local_uv = [(-1.0, -1.0), (1.0, -1.0)]
        steps = 32
        for i in range(steps + 1):
            ang = (math.pi * i) / steps
            local_uv.append((math.cos(ang), -1.0 + 2.0 * math.sin(ang)))
    pts = []
    for u, v in local_uv:
        ly = v * hh
        lx = u * hw + eff_skew * ly
        pts.append((cx + lx * cos_t - ly * sin_t, cy + lx * sin_t + ly * cos_t))
    return pts


def draw_preview_rotated_rect_pillow(draw, x, y, w, h, rot_deg, color, scale):
    cx = float(x) * scale
    cy = float(y) * scale
    hw = max(float(w) * 0.5 * scale, 0.5)
    hh = max(float(h) * 0.5 * scale, 0.5)
    theta = float(rot_deg) * (math.pi / 180.0)
    cos_t = math.cos(theta)
    sin_t = math.sin(theta)
    pts = []
    for uw, uh in ((-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)):
        dx = uw * cos_t + uh * sin_t
        dy = uw * sin_t - uh * cos_t
        pts.append((cx + dx, cy + dy))
    draw.polygon(pts, fill=color)


def main():
    if len(sys.argv) >= 3 and sys.argv[1] == "--helper":
        run_embedded_helper(sys.argv[2], sys.argv[3:])
        return
    parser = argparse.ArgumentParser(description=f"Standalone {APP_DISPLAY_NAME} desktop app.")
    parser.add_argument("--version", action="version", version=f"{APP_DISPLAY_NAME} {__version__}")
    parser.add_argument("images", nargs="*", help="Optional image files to preload.")
    args = parser.parse_args()
    from ui_bridge.webview_host import launch_liquid_glass_ui

    launch_liquid_glass_ui(args.images)


if __name__ == "__main__":
    main()
