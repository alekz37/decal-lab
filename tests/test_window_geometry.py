from __future__ import annotations

from types import SimpleNamespace

from ui_bridge.window_geometry import (
    DEFAULT_WINDOW_HEIGHT,
    DEFAULT_WINDOW_WIDTH,
    WorkArea,
    compute_window_geometry,
    get_logical_work_areas,
)


class TestComputeWindowGeometry:
    def test_1440p_desktop_uses_default_1380x860_centered(self):
        area = WorkArea(0, 0, 2560, 1392, scale=1.0)
        geom = compute_window_geometry([area])
        assert geom.width == DEFAULT_WINDOW_WIDTH
        assert geom.height == DEFAULT_WINDOW_HEIGHT
        assert geom.min_width == 820
        assert geom.min_height == 560
        assert geom.x == (2560 - DEFAULT_WINDOW_WIDTH) // 2
        assert geom.y == (1392 - DEFAULT_WINDOW_HEIGHT) // 2
        assert geom.maximized is False

    def test_3k_laptop_200_percent_fits_within_work_area(self):
        # 2880x1800 @ 200% -> 1440x900 logical, minus taskbar -> ~1440x852
        area = WorkArea(0, 0, 1440, 852, scale=2.0)
        geom = compute_window_geometry([area])
        assert geom.width == round(1440 * 0.88)
        assert geom.height == round(852 * 0.88)
        assert geom.width < area.width
        assert geom.height < area.height
        assert geom.x >= area.x
        assert geom.y >= area.y
        assert geom.x + geom.width <= area.x + area.width
        assert geom.y + geom.height <= area.y + area.height

    def test_3k_laptop_225_percent_fits_within_work_area(self):
        # 2880x1800 @ 225% -> 1280x800 logical, minus taskbar -> ~1280x752
        area = WorkArea(0, 0, 1280, 752, scale=2.25)
        geom = compute_window_geometry([area])
        assert geom.width == round(1280 * 0.88)
        assert geom.height == round(752 * 0.88)
        assert geom.min_width <= 820
        assert geom.min_height <= 560
        assert geom.x + geom.width <= area.width
        assert geom.y + geom.height <= area.height

    def test_3k_laptop_250_percent_fits_within_work_area(self):
        # 3000x2000 @ 250% -> 1200x800 logical, minus taskbar -> ~1200x752
        area = WorkArea(0, 0, 1200, 752, scale=2.5)
        geom = compute_window_geometry([area])
        assert geom.width == round(1200 * 0.88)
        assert geom.height == round(752 * 0.88)
        assert geom.min_width == int(1200 * 0.65)
        assert geom.min_height == int(752 * 0.70)
        assert geom.x + geom.width <= area.width
        assert geom.y + geom.height <= area.height

    def test_1080p_150_percent_fits_within_work_area(self):
        # 1920x1080 @ 150% -> 1280x720 logical, minus taskbar -> ~1280x672
        area = WorkArea(0, 0, 1280, 672, scale=1.5)
        geom = compute_window_geometry([area])
        assert geom.width == round(1280 * 0.88)
        assert geom.height == round(672 * 0.88)
        assert geom.min_height == 480
        assert geom.y + geom.height <= area.height

    def test_saved_geometry_on_secondary_monitor_is_preserved(self):
        primary = WorkArea(0, 0, 1440, 852, scale=2.0)
        secondary = WorkArea(1440, 0, 2560, 1392, scale=1.0)
        geom = compute_window_geometry(
            [primary, secondary],
            {
                "window_width": 1300,
                "window_height": 820,
                "window_x": 1600,
                "window_y": 120,
                "window_maximized": False,
            },
        )
        assert geom.width == 1300
        assert geom.height == 820
        assert geom.x == 1600
        assert geom.y == 120

    def test_disconnected_secondary_monitor_recenters_and_clamps_to_primary(self):
        primary = WorkArea(0, 0, 1200, 752, scale=2.5)
        geom = compute_window_geometry(
            [primary],
            {
                "window_width": 1500,
                "window_height": 950,
                "window_x": 2200,
                "window_y": 300,
                "window_maximized": True,
            },
        )
        assert geom.width == 1200
        assert geom.height == 752
        assert geom.x == 0
        assert geom.y == 0
        assert geom.maximized is True

    def test_saved_position_slightly_off_edge_is_clamped_inside_screen(self):
        primary = WorkArea(0, 0, 1440, 852, scale=2.0)
        geom = compute_window_geometry(
            [primary],
            {
                "window_width": 1000,
                "window_height": 700,
                "window_x": 900,
                "window_y": 400,
            },
        )
        assert geom.x == 440
        assert geom.y == 152


class TestGetLogicalWorkAreas:
    def test_reads_pywebview_screen_working_area_frame(self):
        fake_webview = SimpleNamespace(
            screens=[
                SimpleNamespace(
                    x=0,
                    y=0,
                    width=1440,
                    height=900,
                    scale=2.0,
                    frame=SimpleNamespace(X=0, Y=0, Width=1440, Height=852),
                )
            ]
        )
        areas = get_logical_work_areas(fake_webview)
        assert areas == [WorkArea(x=0, y=0, width=1440, height=852, scale=2.0)]

    def test_falls_back_to_screen_bounds_when_frame_missing(self):
        fake_webview = SimpleNamespace(
            screens=[SimpleNamespace(x=100, y=50, width=1280, height=720, scale=1.5)]
        )
        areas = get_logical_work_areas(fake_webview)
        assert areas == [WorkArea(x=100, y=50, width=1280, height=720, scale=1.5)]
