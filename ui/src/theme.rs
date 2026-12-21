//! Centralized design tokens mirroring the reference HTML Liquid Glass UI in OLED dark mode.
//! Uses premultiplied colors carefully to avoid egui's linear/sRGB over-brightening on dark surfaces.

use egui::epaint::Shadow;
use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke,
    TextStyle, Visuals,
};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Concentric radii matching the reference CSS tokens.
pub const RADIUS_CARD: f32 = 18.0;
pub const RADIUS_SUBCARD: f32 = 12.0;
pub const RADIUS_CONTROL: f32 = 10.0;
pub const RADIUS_BTN_SM: f32 = 9.0;
pub const RADIUS_BTN_LG: f32 = 12.0;
#[allow(dead_code)]
pub const RADIUS_PILL: f32 = 999.0;

/// Shell and layout spacing.
pub const SHELL_PAD_X: i8 = 16;
pub const SHELL_PAD_Y: i8 = 10;
pub const SHELL_GAP: f32 = 12.0;
pub const SPLIT_GAP: f32 = 14.0;
pub const CARD_PAD: i8 = 14;
pub const TOP_BAR_HEIGHT: f32 = 46.0;

/// Shared animation durations.
pub const ANIM_FAST: f32 = 0.14;
pub const ANIM_MED: f32 = 0.22;

/// Font family name for semibold/bold UI labels (`segoeuib.ttf`).
pub const FONT_SEMIBOLD: &str = "semibold";

static CJK_LOADED: AtomicBool = AtomicBool::new(false);

pub fn semibold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(Arc::from(FONT_SEMIBOLD)))
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    // Deep OLED / smoked charcoal surfaces
    pub bg_base: Color32,
    pub surface: Color32,
    pub surface_elevated: Color32,
    pub surface_recessed: Color32,
    pub surface_hover: Color32,
    pub modal_bg: Color32,
    pub stage_bg: Color32,

    // Soft borders & shadows
    pub border: Color32,
    pub border_strong: Color32,
    pub border_highlight: Color32,
    pub shadow_card: Shadow,
    pub shadow_dock: Shadow,

    // Smoked liquid-glass buttons (smooth vertical gradients)
    pub btn_bg: Color32,
    pub btn_bg_hover: Color32,
    pub btn_bg_active: Color32,
    pub btn_top_idle: Color32,
    pub btn_bot_idle: Color32,
    pub btn_top_hover: Color32,
    pub btn_bot_hover: Color32,
    pub btn_top_active: Color32,
    pub btn_bot_active: Color32,

    // Accents
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_strong: Color32,
    pub emerald: Color32,
    pub amber: Color32,
    pub coral: Color32,
    pub coral_bg: Color32,
    #[allow(dead_code)]
    pub coral_bg_hover: Color32,
    #[allow(dead_code)]
    pub coral_bg_active: Color32,
    pub coral_border: Color32,
    pub coral_text: Color32,

    // Text
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
}

impl Default for Theme {
    fn default() -> Self {
        Self::oled_black()
    }
}

impl Theme {
    pub fn oled_black() -> Self {
        Self {
            bg_base: Color32::from_rgb(0x04, 0x05, 0x07),
            surface: Color32::from_rgb(0x09, 0x0a, 0x0d),
            surface_elevated: Color32::from_rgb(0x0f, 0x11, 0x16),
            surface_recessed: Color32::from_rgb(0x05, 0x06, 0x08),
            surface_hover: Color32::from_rgb(0x18, 0x1b, 0x24),
            modal_bg: Color32::from_rgb(0x0c, 0x0d, 0x11),
            stage_bg: Color32::from_rgb(0x06, 0x07, 0x09),
            // Soft, subtle hairline borders matching the reference HTML UI
            border: Color32::from_rgba_premultiplied(26, 28, 35, 220),
            border_strong: Color32::from_rgba_premultiplied(46, 50, 62, 235),
            border_highlight: Color32::from_rgba_premultiplied(64, 70, 86, 170),
            shadow_card: Shadow::NONE,
            shadow_dock: Shadow {
                offset: [0, 6],
                blur: 18,
                spread: 0,
                color: Color32::from_rgba_premultiplied(0, 0, 0, 170),
            },
            // Smoked translucent liquid-glass button surfaces
            btn_bg: Color32::from_rgba_premultiplied(16, 18, 24, 220),
            btn_bg_hover: Color32::from_rgba_premultiplied(28, 33, 45, 235),
            btn_bg_active: Color32::from_rgba_premultiplied(36, 43, 58, 245),
            btn_top_idle: Color32::from_rgb(0x1b, 0x1e, 0x27),
            btn_bot_idle: Color32::from_rgb(0x10, 0x12, 0x18),
            btn_top_hover: Color32::from_rgb(0x2a, 0x30, 0x3f),
            btn_bot_hover: Color32::from_rgb(0x1a, 0x1e, 0x28),
            btn_top_active: Color32::from_rgb(0x18, 0x1c, 0x25),
            btn_bot_active: Color32::from_rgb(0x22, 0x27, 0x34),
            // Calm, slightly desaturated steel-blue accent
            accent: Color32::from_rgb(0x3a, 0x6d, 0xbd),
            accent_hover: Color32::from_rgb(0x4b, 0x7e, 0xcc),
            accent_strong: Color32::from_rgb(0x2b, 0x58, 0xa1),
            emerald: Color32::from_rgb(0x30, 0xd1, 0x58),
            amber: Color32::from_rgb(0xff, 0xd6, 0x0a),
            coral: Color32::from_rgb(0xff, 0x45, 0x3a),
            coral_bg: Color32::from_rgba_premultiplied(46, 14, 14, 210),
            coral_bg_hover: Color32::from_rgba_premultiplied(72, 22, 22, 225),
            coral_bg_active: Color32::from_rgba_premultiplied(92, 28, 26, 235),
            coral_border: Color32::from_rgba_premultiplied(105, 34, 30, 180),
            coral_text: Color32::from_rgb(0xff, 0xc2, 0xbe),
            text_primary: Color32::from_rgb(0xf2, 0xf3, 0xf5),
            text_secondary: Color32::from_rgb(0xa1, 0xa6, 0xb0),
            text_muted: Color32::from_rgb(0x70, 0x75, 0x80),
        }
    }

    /// Smoked charcoal Liquid Glass palette matching the default HTML UI (`tokens.css`).
    pub fn smoked_charcoal() -> Self {
        Self {
            bg_base: Color32::from_rgb(0x0e, 0x0f, 0x12),
            surface: Color32::from_rgb(0x17, 0x19, 0x1e),
            surface_elevated: Color32::from_rgb(0x20, 0x23, 0x2a),
            surface_recessed: Color32::from_rgb(0x10, 0x12, 0x16),
            surface_hover: Color32::from_rgb(0x28, 0x2c, 0x35),
            modal_bg: Color32::from_rgb(0x16, 0x18, 0x1e),
            stage_bg: Color32::from_rgb(0x10, 0x12, 0x16),
            border: Color32::from_rgba_premultiplied(38, 42, 52, 220),
            border_strong: Color32::from_rgba_premultiplied(60, 66, 80, 235),
            border_highlight: Color32::from_rgba_premultiplied(84, 92, 112, 175),
            shadow_card: Shadow::NONE,
            shadow_dock: Shadow {
                offset: [0, 8],
                blur: 22,
                spread: 0,
                color: Color32::from_rgba_premultiplied(0, 0, 0, 150),
            },
            btn_bg: Color32::from_rgba_premultiplied(30, 34, 42, 220),
            btn_bg_hover: Color32::from_rgba_premultiplied(44, 50, 64, 235),
            btn_bg_active: Color32::from_rgba_premultiplied(54, 62, 78, 245),
            btn_top_idle: Color32::from_rgb(0x28, 0x2d, 0x38),
            btn_bot_idle: Color32::from_rgb(0x1b, 0x1e, 0x26),
            btn_top_hover: Color32::from_rgb(0x36, 0x3d, 0x4c),
            btn_bot_hover: Color32::from_rgb(0x24, 0x28, 0x33),
            btn_top_active: Color32::from_rgb(0x22, 0x26, 0x30),
            btn_bot_active: Color32::from_rgb(0x2d, 0x33, 0x41),
            accent: Color32::from_rgb(0x33, 0x71, 0xc2),
            accent_hover: Color32::from_rgb(0x45, 0x82, 0xd1),
            accent_strong: Color32::from_rgb(0x26, 0x5d, 0xa8),
            emerald: Color32::from_rgb(0x30, 0xd1, 0x58),
            amber: Color32::from_rgb(0xff, 0xd6, 0x0a),
            coral: Color32::from_rgb(0xff, 0x45, 0x3a),
            coral_bg: Color32::from_rgba_premultiplied(56, 18, 18, 210),
            coral_bg_hover: Color32::from_rgba_premultiplied(82, 26, 26, 225),
            coral_bg_active: Color32::from_rgba_premultiplied(102, 32, 30, 235),
            coral_border: Color32::from_rgba_premultiplied(120, 40, 36, 180),
            coral_text: Color32::from_rgb(0xff, 0xc2, 0xbe),
            text_primary: Color32::from_rgb(0xf2, 0xf3, 0xf5),
            text_secondary: Color32::from_rgb(0xa1, 0xa6, 0xb0),
            text_muted: Color32::from_rgb(0x70, 0x75, 0x80),
        }
    }
}

impl Theme {
    pub fn border_stroke(&self) -> Stroke {
        Stroke::new(1.0_f32, self.border)
    }

    pub fn border_strong_stroke(&self) -> Stroke {
        Stroke::new(1.0_f32, self.border_strong)
    }

    pub fn accent_stroke(&self) -> Stroke {
        Stroke::new(1.0_f32, self.accent)
    }

    pub fn card_margin(&self) -> Margin {
        Margin::same(CARD_PAD)
    }

    pub fn apply_to_ctx(&self, ctx: &egui::Context) {
        let mut visuals = Visuals::dark();
        visuals.dark_mode = true;
        // Do NOT set override_text_color: it forces hint_text/placeholders to pure white.
        visuals.override_text_color = None;
        visuals.panel_fill = self.bg_base;
        visuals.window_fill = self.modal_bg;
        visuals.extreme_bg_color = self.surface_recessed;
        visuals.faint_bg_color = self.surface;
        visuals.code_bg_color = self.surface_recessed;

        visuals.window_corner_radius = CornerRadius::same(RADIUS_CARD as u8);
        visuals.menu_corner_radius = CornerRadius::same(RADIUS_SUBCARD as u8);
        visuals.window_stroke = self.border_stroke();
        visuals.window_shadow = self.shadow_dock;
        visuals.popup_shadow = self.shadow_dock;

        visuals.selection.bg_fill = self.accent;
        // CRITICAL: egui `interact_selectable` uses `selection.stroke` as the selected item's
        // text color (`fg_stroke`). Setting `Stroke::NONE` makes dropdown text completely invisible!
        visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
        // Show filled accent progress track to the left of every slider thumb.
        visuals.slider_trailing_fill = true;

        let r_ctrl = CornerRadius::same(RADIUS_CONTROL as u8);

        visuals.widgets.noninteractive.bg_fill = self.surface;
        visuals.widgets.noninteractive.weak_bg_fill = self.surface;
        visuals.widgets.noninteractive.bg_stroke = self.border_stroke();
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.noninteractive.corner_radius = r_ctrl;

        visuals.widgets.inactive.bg_fill = self.surface_elevated;
        visuals.widgets.inactive.weak_bg_fill = self.btn_bg;
        visuals.widgets.inactive.bg_stroke = self.border_stroke();
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.inactive.corner_radius = r_ctrl;

        visuals.widgets.hovered.bg_fill = self.btn_bg_hover;
        visuals.widgets.hovered.weak_bg_fill = self.btn_bg_hover;
        visuals.widgets.hovered.bg_stroke = self.border_strong_stroke();
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
        visuals.widgets.hovered.corner_radius = r_ctrl;
        visuals.widgets.hovered.expansion = 0.0;

        visuals.widgets.active.bg_fill = self.btn_bg_active;
        visuals.widgets.active.weak_bg_fill = self.btn_bg_active;
        visuals.widgets.active.bg_stroke = self.border_strong_stroke();
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
        visuals.widgets.active.corner_radius = r_ctrl;
        visuals.widgets.active.expansion = 0.0;

        visuals.widgets.open.bg_fill = self.surface_elevated;
        visuals.widgets.open.weak_bg_fill = self.surface_elevated;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, self.border_strong);
        visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
        visuals.widgets.open.corner_radius = r_ctrl;

        ctx.set_visuals(visuals);

        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = egui::vec2(8.0, 5.0);
        style.spacing.button_padding = egui::vec2(12.0, 4.0);
        style.spacing.interact_size = egui::vec2(32.0, 24.0);
        style.spacing.window_margin = Margin::same(CARD_PAD);
        // Subtle, slim scrollbars matching the HTML UI
        style.spacing.scroll = egui::style::ScrollStyle::floating();
        style.spacing.scroll.bar_width = 5.0;
        style.spacing.scroll.handle_min_length = 24.0;
        style.spacing.scroll.bar_inner_margin = 2.0;
        style.spacing.scroll.bar_outer_margin = 1.0;

        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(15.0, FontFamily::Name(Arc::from(FONT_SEMIBOLD))),
        );
        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(13.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(13.0, FontFamily::Name(Arc::from(FONT_SEMIBOLD))),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(12.0, FontFamily::Monospace),
        );
        ctx.set_style(style);
        ctx.tessellation_options_mut(|t| {
            t.round_text_to_pixels = true;
        });
    }
}

fn build_base_fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();

    let mut sans_loaded = false;
    if let Ok(bytes) = std::fs::read(Path::new(r"C:\Windows\Fonts\segoeui.ttf")) {
        fonts
            .font_data
            .insert("win_sans".to_string(), Arc::new(FontData::from_owned(bytes)));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "win_sans".to_string());
        sans_loaded = true;
    }

    let mut semibold_chain = Vec::new();
    if let Ok(bytes) = std::fs::read(Path::new(r"C:\Windows\Fonts\seguisb.ttf"))
        .or_else(|_| std::fs::read(Path::new(r"C:\Windows\Fonts\segoeuib.ttf")))
    {
        fonts.font_data.insert(
            "win_semibold".to_string(),
            Arc::new(FontData::from_owned(bytes)),
        );
        semibold_chain.push("win_semibold".to_string());
    } else if sans_loaded {
        semibold_chain.push("win_sans".to_string());
    }
    if let Some(prop) = fonts.families.get(&FontFamily::Proportional) {
        for f in prop {
            if !semibold_chain.contains(f) {
                semibold_chain.push(f.clone());
            }
        }
    }
    fonts
        .families
        .insert(FontFamily::Name(Arc::from(FONT_SEMIBOLD)), semibold_chain);

    if let Ok(bytes) = std::fs::read(Path::new(r"C:\Windows\Fonts\consola.ttf")) {
        fonts
            .font_data
            .insert("win_mono".to_string(), Arc::new(FontData::from_owned(bytes)));
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "win_mono".to_string());
    }

    // Load CJK/Unicode fallback fonts immediately at startup so the top-bar language
    // dropdown (`中文`, `中文 (繁體)`, `한국어`, etc.) never renders missing glyph boxes.
    let fonts_dir = std::env::var_os("WINDIR")
        .map(|w| std::path::PathBuf::from(w).join("Fonts"))
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows\Fonts"));
    let cjk_candidates = [
        ("win_cjk_sc", "msyh.ttc"),
        ("win_cjk_tc", "msjh.ttc"),
        ("win_cjk_kr", "malgun.ttf"),
        ("win_cjk_jp", "YuGothR.ttc"),
    ];
    for (name, file) in cjk_candidates {
        let path = fonts_dir.join(file);
        if let Ok(bytes) = std::fs::read(&path) {
            fonts
                .font_data
                .insert(name.to_string(), Arc::new(FontData::from_owned(bytes)));
            for fam in [
                FontFamily::Proportional,
                FontFamily::Name(Arc::from(FONT_SEMIBOLD)),
                FontFamily::Monospace,
            ] {
                let list = fonts.families.entry(fam).or_default();
                if !list.iter().any(|f| f == name) {
                    list.push(name.to_string());
                }
            }
        }
    }
    // Mark attempted even if none of the optional CJK fonts exist, so we don't rebuild the
    // font atlas on every frame.
    CJK_LOADED.store(true, Ordering::Relaxed);

    fonts
}

/// Loads native Windows fonts (Segoe UI Regular + Bold + Consolas + CJK fallbacks) at runtime.
pub fn install_system_fonts(ctx: &egui::Context) {
    CJK_LOADED.store(false, Ordering::Relaxed);
    ctx.set_fonts(build_base_fonts());
}

/// Kept as an idempotent safety hook — CJK fonts are already attached on startup.
pub fn install_cjk_fonts_once(ctx: &egui::Context) {
    if CJK_LOADED.load(Ordering::Relaxed) {
        return;
    }
    ctx.set_fonts(build_base_fonts());
}

/// Helper for linear interpolation between two premultiplied RGBA `Color32` values.
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { ((x as f32) + ((y as f32) - (x as f32)) * t).round() as u8 };
    Color32::from_rgba_premultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lerp_color_preserves_endpoints_and_midpoint() {
        let a = Color32::from_rgba_premultiplied(10, 20, 30, 200);
        let b = Color32::from_rgba_premultiplied(50, 60, 70, 240);
        assert_eq!(lerp_color(a, b, 0.0), a);
        assert_eq!(lerp_color(a, b, 1.0), b);
        assert_eq!(
            lerp_color(a, b, 0.5),
            Color32::from_rgba_premultiplied(30, 40, 50, 220)
        );
    }

    #[test]
    fn oled_and_smoked_themes_have_distinct_surfaces() {
        let oled = Theme::oled_black();
        let smoked = Theme::smoked_charcoal();
        assert_ne!(oled.bg_base, smoked.bg_base);
        assert_ne!(oled.surface, smoked.surface);
        assert!(smoked.bg_base.r() > oled.bg_base.r());
    }

    #[test]
    fn apply_to_ctx_keeps_selected_dropdown_text_visible_and_slider_fill() {
        let ctx = egui::Context::default();
        Theme::default().apply_to_ctx(&ctx);
        let visuals = ctx.style().visuals.clone();
        assert_eq!(visuals.selection.stroke.color, Color32::WHITE);
        assert!(visuals.slider_trailing_fill);
        assert!(visuals.override_text_color.is_none());
    }

    #[test]
    fn base_fonts_include_cjk_fallbacks_when_available() {
        let fonts = build_base_fonts();
        let has_system_cjk = [
            r"C:\Windows\Fonts\msyh.ttc",
            r"C:\Windows\Fonts\msjh.ttc",
            r"C:\Windows\Fonts\malgun.ttf",
            r"C:\Windows\Fonts\YuGothR.ttc",
        ]
        .iter()
        .any(|p| Path::new(p).exists());

        if has_system_cjk {
            for fam in [
                FontFamily::Proportional,
                FontFamily::Name(Arc::from(FONT_SEMIBOLD)),
                FontFamily::Monospace,
            ] {
                let list = fonts.families.get(&fam).expect("font family must exist");
                assert!(
                    list.iter().any(|n| n.starts_with("win_cjk_")),
                    "expected CJK fallback in {fam:?}, got {list:?}"
                );
            }
        }
    }
}
