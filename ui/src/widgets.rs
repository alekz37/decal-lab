//! Reusable native egui widgets matching the reference HTML Liquid Glass UI.

use crate::theme::{
    lerp_color, semibold_font, Theme, ANIM_FAST, ANIM_MED, CARD_PAD, RADIUS_BTN_LG, RADIUS_BTN_SM,
    RADIUS_CARD, RADIUS_CONTROL, RADIUS_SUBCARD, SPLIT_GAP,
};
use egui::epaint::Mesh;
use egui::{
    Align2, Color32, CornerRadius, FontId, Frame, Id, Margin, Pos2, Rect, Response, RichText,
    Sense, Stroke, StrokeKind, Ui, Vec2,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusKind {
    Ready,
    Running,
    Stopped,
    Error,
}

/// Paints a clean rounded rectangle with a silky, continuous vertical GPU gradient
/// computed strictly along the exact rounded-rect perimeter (zero corner ears, zero flat cuts,
/// zero detached top hairline).
pub fn paint_gradient_rounded_rect(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    top_col: Color32,
    bot_col: Color32,
    border_col: Color32,
) {
    if rect.width() <= 1.0 || rect.height() <= 1.0 {
        return;
    }
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5).max(0.0);
    let cr = CornerRadius::same(r.round().min(255.0) as u8);

    // Build exact rounded-rect perimeter (10 segments per quarter-circle corner)
    let corner_segs = 8usize;
    let mut ring: Vec<Pos2> = Vec::with_capacity((corner_segs + 1) * 4);
    let corners = [
        (
            Pos2::new(rect.right() - r, rect.top() + r),
            -std::f32::consts::FRAC_PI_2,
            0.0_f32,
        ),
        (
            Pos2::new(rect.right() - r, rect.bottom() - r),
            0.0_f32,
            std::f32::consts::FRAC_PI_2,
        ),
        (
            Pos2::new(rect.left() + r, rect.bottom() - r),
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
        ),
        (
            Pos2::new(rect.left() + r, rect.top() + r),
            std::f32::consts::PI,
            std::f32::consts::PI * 1.5,
        ),
    ];
    for (center, a0, a1) in corners {
        for i in 0..=corner_segs {
            let frac = i as f32 / corner_segs as f32;
            let a = a0 + (a1 - a0) * frac;
            ring.push(Pos2::new(center.x + a.cos() * r, center.y + a.sin() * r));
        }
    }

    let h = rect.height().max(1.0);
    let mut mesh = Mesh::default();
    let mid_col = lerp_color(top_col, bot_col, 0.5);
    mesh.colored_vertex(rect.center(), mid_col);
    for p in &ring {
        let t = ((p.y - rect.top()) / h).clamp(0.0, 1.0);
        mesh.colored_vertex(*p, lerp_color(top_col, bot_col, t));
    }
    let n = ring.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + ((i + 1) % n));
    }
    painter.add(egui::Shape::mesh(mesh));

    if border_col.a() > 0 {
        painter.rect_stroke(rect, cr, Stroke::new(1.0_f32, border_col), StrokeKind::Inside);
    }
}

pub fn card_frame(theme: &Theme) -> Frame {
    Frame::new()
        .fill(theme.surface)
        .stroke(theme.border_stroke())
        .corner_radius(CornerRadius::same(RADIUS_CARD as u8))
        .shadow(theme.shadow_card)
        .inner_margin(theme.card_margin())
}

pub fn sticky_dock_frame(theme: &Theme) -> Frame {
    Frame::new()
        .fill(theme.surface)
        .stroke(theme.border_stroke())
        .corner_radius(CornerRadius::same(RADIUS_CARD as u8))
        .shadow(theme.shadow_card)
        .inner_margin(Margin::symmetric(12, 10))
}

pub fn recessed_frame(theme: &Theme) -> Frame {
    Frame::new()
        .fill(theme.surface_recessed)
        .stroke(theme.border_stroke())
        .corner_radius(CornerRadius::same(RADIUS_SUBCARD as u8))
        .inner_margin(Margin::same(10))
}

pub fn dock_frame(theme: &Theme) -> Frame {
    Frame::new()
        .fill(theme.surface_elevated)
        .stroke(theme.border_stroke())
        .corner_radius(CornerRadius::same(255))
        .shadow(theme.shadow_dock)
        .inner_margin(Margin::same(4))
}

pub fn modal_frame(theme: &Theme) -> Frame {
    Frame::new()
        .fill(theme.modal_bg)
        .stroke(theme.border_strong_stroke())
        .corner_radius(CornerRadius::same(RADIUS_CARD as u8))
        .shadow(theme.shadow_dock)
        .inner_margin(Margin::same(18))
}

/// Computes uniform left/right split-column widths across every tab.
/// Strictly guarantees `left_w + SPLIT_GAP + right_w <= total_w` even on tiny windows.
#[cfg(test)]
pub fn split_column_widths(
    total_w: f32,
    left_ratio: f32,
    min_left: f32,
    max_left: f32,
) -> (f32, f32) {
    let avail = (total_w - SPLIT_GAP).max(2.0);
    let min_right = (avail * 0.38).clamp(180.0, 260.0).min(avail * 0.5);
    let eff_max_left = max_left.min((avail - min_right).max(1.0));
    let eff_min_left = min_left.min(eff_max_left);
    let left_w = (total_w * left_ratio).clamp(eff_min_left, eff_max_left);
    let right_w = (avail - left_w).max(1.0);
    (left_w, right_w)
}

/// Viewport content width below which split tabs stack vertically (Preview/Canvas on top,
/// scrollable controls below).
pub const STACK_BREAKPOINT: f32 = 760.0;

/// Responsive layout decision shared by every split-pane tab.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SplitLayout {
    SideBySide { left_w: f32, right_w: f32 },
    Stacked {
        width: f32,
        preview_h: f32,
        controls_h: f32,
    },
}

/// Returns `true` when the content width is narrow enough that stacking columns vertically
/// gives a much better experience than crushing two side-by-side panes.
pub fn should_stack_columns(total_w: f32) -> bool {
    total_w < STACK_BREAKPOINT
}

/// Computes either a side-by-side two-column layout or a stacked vertical layout (preview on top,
/// controls below), strictly guaranteeing no overflow on any window size.
pub fn compute_split_layout(
    total_w: f32,
    total_h: f32,
    min_left: f32,
    min_controls_h: f32,
) -> SplitLayout {
    if should_stack_columns(total_w) {
        let safe_w = total_w.max(120.0);
        let avail_h = (total_h - SPLIT_GAP).max(160.0);
        let max_preview = (avail_h - min_controls_h.max(100.0)).max(110.0);
        let preview_h = (total_h * 0.40)
            .clamp(140.0, 320.0)
            .min(max_preview)
            .max(110.0)
            .min(avail_h * 0.60);
        let controls_h = (avail_h - preview_h).max(100.0);
        SplitLayout::Stacked {
            width: safe_w,
            preview_h,
            controls_h,
        }
    } else {
        let (left_w, right_w) = responsive_split_widths(total_w, min_left);
        SplitLayout::SideBySide { left_w, right_w }
    }
}

/// Responsive split-column sizing shared by all tabs:
/// - Wide (`>= 1200px`): exact `1/3` left, `2/3` right.
/// - Medium (`760..1200px`): smoothly widens left column up to `48%` so controls never get crushed.
/// - Very narrow (`< 760px`): proportional split with zero horizontal overflow.
pub fn responsive_split_widths(total_w: f32, min_left: f32) -> (f32, f32) {
    let avail = (total_w - SPLIT_GAP).max(2.0);
    let t = ((1200.0 - total_w) / (1200.0 - 760.0)).clamp(0.0, 1.0);
    let ratio = (1.0 / 3.0) + t * (0.48 - 1.0 / 3.0);
    let min_right = (avail * 0.42).clamp(180.0, 320.0).min(avail * 0.52);
    let max_left = (avail - min_right).max(avail * 0.48);
    let eff_min_left = min_left.min(max_left);
    let left_w = (total_w * ratio).clamp(eff_min_left, max_left);
    let right_w = (avail - left_w).max(1.0);
    (left_w, right_w)
}

/// Renders a card inside a left column with **strictly locked** outer width `outer_w`.
/// Even when expandable panels (`Subject detail focus`, `Use custom settings`) open, the card
/// can never grow wider than its siblings because its background/border are painted around the
/// exact clipped `inner_rect` width.
pub fn left_column_card(
    ui: &mut Ui,
    theme: &Theme,
    outer_w: f32,
    add_contents: impl FnOnce(&mut Ui),
) {
    let pad = CARD_PAD as f32;
    let inner_w = (outer_w - 2.0 * pad).max(40.0);
    let start = ui.cursor().min;

    let bg_slot = ui.painter().add(egui::Shape::Noop);
    let stroke_slot = ui.painter().add(egui::Shape::Noop);

    let inner_origin = Pos2::new(start.x + pad, start.y + pad);
    let inner_max = Rect::from_min_size(inner_origin, Vec2::new(inner_w, 10_000.0));
    let parent_clip = ui.clip_rect();
    let card_clip = Rect::from_min_max(
        Pos2::new(start.x.max(parent_clip.left()), parent_clip.top()),
        Pos2::new((start.x + outer_w).min(parent_clip.right()), parent_clip.bottom()),
    );

    let child = ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(inner_max)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.set_clip_rect(card_clip);
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            add_contents(ui);
        },
    );

    let used_h = child.response.rect.height().max(0.0);
    let outer_rect = Rect::from_min_size(start, Vec2::new(outer_w, used_h + 2.0 * pad));
    let cr = CornerRadius::same(RADIUS_CARD as u8);

    ui.painter()
        .set(bg_slot, egui::Shape::rect_filled(outer_rect, cr, theme.surface));
    ui.painter().set(
        stroke_slot,
        egui::Shape::rect_stroke(outer_rect, cr, theme.border_stroke(), StrokeKind::Inside),
    );
    // `allocate_new_ui` above already advanced the cursor past the content; reserve the
    // full padded card rect instead of allocating a second card-height block.
    ui.allocate_rect(outer_rect, Sense::hover());
}

/// Strictly bounded right-column card: allocates EXACT `size`, paints the card frame directly
/// into that rect, and clips all child content strictly inside `inner_rect`. This makes it
/// mathematically impossible for any Preview/Canvas stage to overflow into the Status Bar.
pub fn bounded_right_card(
    ui: &mut Ui,
    theme: &Theme,
    size: Vec2,
    add_contents: impl FnOnce(&mut Ui, Rect),
) {
    let safe_size = Vec2::new(size.x.max(120.0), size.y.max(120.0));
    let (outer_rect, _) = ui.allocate_exact_size(safe_size, Sense::hover());
    let cr = CornerRadius::same(RADIUS_CARD as u8);
    ui.painter().rect_filled(outer_rect, cr, theme.surface);
    ui.painter()
        .rect_stroke(outer_rect, cr, theme.border_stroke(), StrokeKind::Inside);
    let inner_rect = outer_rect.shrink(CARD_PAD as f32);
    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(inner_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.set_clip_rect(inner_rect);
            ui.set_min_width(inner_rect.width());
            ui.set_max_width(inner_rect.width());
            ui.set_max_height(inner_rect.height());
            add_contents(ui, inner_rect);
        },
    );
}

/// Modern rounded checkbox whose label wraps cleanly inside narrow cards (never expands width).
pub fn wrapped_checkbox(
    ui: &mut Ui,
    theme: &Theme,
    checked: &mut bool,
    label: &str,
) -> Response {
    let resp = ui
        .horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (box_rect, box_resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
            let hover_t = ui.ctx().animate_bool_with_time(
                box_resp.id.with("cb_h"),
                box_resp.hovered(),
                ANIM_FAST,
            );
            let cr = CornerRadius::same(5);
            let fill = if *checked {
                lerp_color(theme.accent, theme.accent_hover, hover_t)
            } else {
                lerp_color(theme.surface_recessed, theme.surface_hover, hover_t)
            };
            let border = if *checked {
                theme.accent_hover
            } else {
                lerp_color(theme.border_strong, theme.border_highlight, hover_t)
            };
            ui.painter().rect_filled(box_rect, cr, fill);
            ui.painter().rect_stroke(
                box_rect,
                cr,
                Stroke::new(1.0_f32, border),
                StrokeKind::Inside,
            );
            if *checked {
                let s = Stroke::new(1.8_f32, Color32::WHITE);
                let c = box_rect.center();
                ui.painter().line_segment(
                    [Pos2::new(c.x - 3.6, c.y + 0.2), Pos2::new(c.x - 1.0, c.y + 3.0)],
                    s,
                );
                ui.painter().line_segment(
                    [Pos2::new(c.x - 1.0, c.y + 3.0), Pos2::new(c.x + 3.8, c.y - 2.8)],
                    s,
                );
            }
            let lbl_resp = ui.add(
                egui::Label::new(
                    RichText::new(label)
                        .size(12.2)
                        .color(theme.text_primary),
                )
                .wrap()
                .sense(Sense::click()),
            );
            let combined = box_resp.union(lbl_resp);
            if combined.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            combined
        })
        .inner;
    let mut out = resp;
    if out.clicked() {
        *checked = !*checked;
        out.mark_changed();
    }
    out
}

/// Uniform single-line TextEdit with comfortable padding and muted placeholder text.
/// Compensates for horizontal margin so finite widths never push parent containers wider.
pub fn styled_text_edit(
    ui: &mut Ui,
    theme: &Theme,
    text: &mut String,
    placeholder: &str,
    monospace: bool,
    width: f32,
) -> Response {
    let font = if monospace {
        egui::TextStyle::Monospace
    } else {
        egui::TextStyle::Body
    };
    let effective_w = if width.is_finite() {
        (width - 20.0).max(24.0)
    } else {
        f32::INFINITY
    };
    ui.add(
        egui::TextEdit::singleline(text)
            .margin(Margin::symmetric(10, 7))
            .font(font)
            .hint_text(RichText::new(placeholder).color(theme.text_muted))
            .desired_width(effective_w),
    )
}

pub fn card_header(ui: &mut Ui, theme: &Theme, title: &str, right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add(
            egui::Label::new(
                RichText::new(title)
                    .font(semibold_font(13.0))
                    .color(theme.text_primary),
            )
            .truncate(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
}

/// Like `card_header`, but wraps right-side actions onto a clean second row on narrow cards
/// so action buttons never overlap the card title.
pub fn card_header_actions(ui: &mut Ui, theme: &Theme, title: &str, right: impl FnOnce(&mut Ui)) {
    let avail_w = ui.available_width();
    let font = semibold_font(13.0);
    let title_w = ui
        .painter()
        .layout_no_wrap(title.to_string(), font.clone(), theme.text_primary)
        .size()
        .x;
    if avail_w < title_w + 170.0 {
        ui.add(
            egui::Label::new(RichText::new(title).font(font).color(theme.text_primary)).truncate(),
        );
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.spacing_mut().item_spacing.y = 4.0;
            right(ui);
        });
    } else {
        card_header(ui, theme, title, right);
    }
}

/// Crisp status dot with soft radial glow and gentle pulse when running.
pub fn status_dot(ui: &mut Ui, theme: &Theme, kind: StatusKind) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
    let center = rect.center();
    let (base_col, pulse) = match kind {
        StatusKind::Ready => (theme.emerald, false),
        StatusKind::Running => (theme.accent, true),
        StatusKind::Stopped => (theme.amber, false),
        StatusKind::Error => (theme.coral, false),
    };

    let t = if pulse {
        let time = ui.ctx().input(|i| i.time) as f32;
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(40));
        0.5 + 0.5 * (time * 4.2).sin()
    } else {
        0.45
    };

    let outer_alpha = (18.0 + t * 24.0).round() as u8;
    let inner_alpha = (42.0 + t * 38.0).round() as u8;
    let painter = ui.painter();
    painter.circle_filled(
        center,
        7.0,
        Color32::from_rgba_unmultiplied(base_col.r(), base_col.g(), base_col.b(), outer_alpha),
    );
    painter.circle_filled(
        center,
        5.0,
        Color32::from_rgba_unmultiplied(base_col.r(), base_col.g(), base_col.b(), inner_alpha),
    );
    painter.circle_filled(center, 3.6, base_col);
}

pub fn primary_button(ui: &mut Ui, _theme: &Theme, label: &str, enabled: bool) -> Response {
    styled_button_impl(
        ui,
        label,
        enabled,
        Color32::from_rgb(0x3f, 0x8d, 0xff),
        Color32::from_rgb(0x1c, 0x66, 0xe2),
        Color32::from_rgb(0x52, 0x99, 0xff),
        Color32::from_rgb(0x28, 0x76, 0xf2),
        Color32::from_rgb(0x18, 0x5c, 0xd0),
        Color32::from_rgb(0x24, 0x6d, 0xe6),
        Color32::from_rgba_premultiplied(88, 152, 255, 190),
        Color32::from_rgba_premultiplied(128, 180, 255, 220),
        Color32::WHITE,
        semibold_font(12.6),
        RADIUS_BTN_LG,
        Vec2::new(15.0, 8.5),
        None,
    )
}

pub fn primary_button_expanded(
    ui: &mut Ui,
    theme: &Theme,
    label: &str,
    enabled: bool,
    width: f32,
) -> Response {
    let _ = theme;
    styled_button_impl(
        ui,
        label,
        enabled,
        Color32::from_rgb(0x3f, 0x8d, 0xff),
        Color32::from_rgb(0x1c, 0x66, 0xe2),
        Color32::from_rgb(0x52, 0x99, 0xff),
        Color32::from_rgb(0x28, 0x76, 0xf2),
        Color32::from_rgb(0x18, 0x5c, 0xd0),
        Color32::from_rgb(0x24, 0x6d, 0xe6),
        Color32::from_rgba_premultiplied(88, 152, 255, 190),
        Color32::from_rgba_premultiplied(128, 180, 255, 220),
        Color32::WHITE,
        semibold_font(12.6),
        RADIUS_BTN_LG,
        Vec2::new(12.0, 8.5),
        Some(width),
    )
}

pub fn secondary_button(ui: &mut Ui, theme: &Theme, label: &str, enabled: bool) -> Response {
    styled_button_impl(
        ui,
        label,
        enabled,
        theme.btn_top_idle,
        theme.btn_bot_idle,
        theme.btn_top_hover,
        theme.btn_bot_hover,
        theme.btn_top_active,
        theme.btn_bot_active,
        theme.border,
        theme.border_strong,
        theme.text_primary,
        semibold_font(12.2),
        RADIUS_CONTROL,
        Vec2::new(13.0, 7.0),
        None,
    )
}

pub fn secondary_button_expanded(
    ui: &mut Ui,
    theme: &Theme,
    label: &str,
    enabled: bool,
    width: f32,
) -> Response {
    styled_button_impl(
        ui,
        label,
        enabled,
        theme.btn_top_idle,
        theme.btn_bot_idle,
        theme.btn_top_hover,
        theme.btn_bot_hover,
        theme.btn_top_active,
        theme.btn_bot_active,
        theme.border,
        theme.border_strong,
        theme.text_primary,
        semibold_font(12.2),
        RADIUS_BTN_LG,
        Vec2::new(12.0, 8.5),
        Some(width),
    )
}

pub fn small_button(ui: &mut Ui, theme: &Theme, label: &str, enabled: bool) -> Response {
    styled_button_impl(
        ui,
        label,
        enabled,
        theme.btn_top_idle,
        theme.btn_bot_idle,
        theme.btn_top_hover,
        theme.btn_bot_hover,
        theme.btn_top_active,
        theme.btn_bot_active,
        theme.border,
        theme.border_strong,
        theme.text_primary,
        semibold_font(11.5),
        RADIUS_BTN_SM,
        Vec2::new(10.0, 5.0),
        None,
    )
}

pub fn danger_button(ui: &mut Ui, theme: &Theme, label: &str, enabled: bool) -> Response {
    styled_button_impl(
        ui,
        label,
        enabled,
        Color32::from_rgb(0x42, 0x16, 0x16),
        Color32::from_rgb(0x28, 0x0c, 0x0c),
        Color32::from_rgb(0x5c, 0x1f, 0x1e),
        Color32::from_rgb(0x3a, 0x12, 0x12),
        Color32::from_rgb(0x34, 0x10, 0x10),
        Color32::from_rgb(0x4a, 0x18, 0x18),
        theme.coral_border,
        Color32::from_rgba_premultiplied(165, 62, 58, 200),
        theme.coral_text,
        semibold_font(12.3),
        RADIUS_BTN_LG,
        Vec2::new(13.0, 8.5),
        None,
    )
}

pub fn danger_button_expanded(
    ui: &mut Ui,
    theme: &Theme,
    label: &str,
    enabled: bool,
    width: f32,
) -> Response {
    styled_button_impl(
        ui,
        label,
        enabled,
        Color32::from_rgb(0x42, 0x16, 0x16),
        Color32::from_rgb(0x28, 0x0c, 0x0c),
        Color32::from_rgb(0x5c, 0x1f, 0x1e),
        Color32::from_rgb(0x3a, 0x12, 0x12),
        Color32::from_rgb(0x34, 0x10, 0x10),
        Color32::from_rgb(0x4a, 0x18, 0x18),
        theme.coral_border,
        Color32::from_rgba_premultiplied(165, 62, 58, 200),
        theme.coral_text,
        semibold_font(12.3),
        RADIUS_BTN_LG,
        Vec2::new(10.0, 8.5),
        Some(width),
    )
}

/// Crisp vector close button (`X`) — avoids missing Unicode glyph boxes.
pub fn close_icon_button(ui: &mut Ui, theme: &Theme, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("h"), response.hovered(), ANIM_FAST);
    let bg = lerp_color(
        Color32::TRANSPARENT,
        Color32::from_rgba_premultiplied(58, 16, 16, 180),
        hover_t,
    );
    let fg = lerp_color(theme.text_muted, theme.coral_text, hover_t);
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(6), bg);
    let c = rect.center();
    let d = size * 0.22;
    let stroke = Stroke::new(1.5_f32, fg);
    painter.line_segment([Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)], stroke);
    painter.line_segment([Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)], stroke);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Neutral info tooltip text for presets 5 & 6 (layer-only bumps over 4. High).
pub fn preset_info_tooltip(label: &str) -> Option<&'static str> {
    let lower = label.to_ascii_lowercase();
    if lower.starts_with("5.") || lower.contains("ultra") {
        Some("2800 layers (+200 vs 4. High)\nSame fast sampling as 4. High\nEstimated time: ~+5% vs 4. High")
    } else if lower.starts_with("6.") || lower.contains("master") {
        Some("2980 layers (+380 vs 4. High)\nSame fast sampling as 4. High\nEstimated time: ~+8% vs 4. High")
    } else {
        None
    }
}

/// Subtle neutral info icon (`i`) shown beside preset selectors for presets 5 & 6.
pub fn preset_info_badge(ui: &mut Ui, theme: &Theme, label: &str) {
    let Some(tip) = preset_info_tooltip(label) else {
        return;
    };
    let size = 15.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let fg = if response.hovered() {
        theme.text_primary
    } else {
        theme.text_muted
    };
    let painter = ui.painter();
    painter.circle_stroke(rect.center(), size * 0.45, Stroke::new(1.1_f32, fg));
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "i",
        semibold_font(10.0),
        fg,
    );
    response.on_hover_text(tip);
}

/// Crisp vector pause/play icon button (36×36, matching the Output folder button).
pub fn pause_play_icon_button(ui: &mut Ui, theme: &Theme, paused: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("h"), response.hovered(), ANIM_FAST);
    let (top_col, bot_col, border, icon_col) = if paused {
        let base_top = Color32::from_rgb(0x1f, 0x3b, 0x6b);
        let base_bot = Color32::from_rgb(0x14, 0x28, 0x4d);
        let hov_top = Color32::from_rgb(0x28, 0x4f, 0x8f);
        let hov_bot = Color32::from_rgb(0x1b, 0x36, 0x66);
        let (t, b) = if response.is_pointer_button_down_on() {
            (base_bot, base_top)
        } else {
            (lerp_color(base_top, hov_top, hover_t), lerp_color(base_bot, hov_bot, hover_t))
        };
        let bd = lerp_color(
            Color32::from_rgba_premultiplied(88, 152, 255, 160),
            Color32::from_rgba_premultiplied(128, 180, 255, 220),
            hover_t,
        );
        (t, b, bd, Color32::WHITE)
    } else {
        let (t, b) = if response.is_pointer_button_down_on() {
            (theme.btn_top_active, theme.btn_bot_active)
        } else {
            (
                lerp_color(theme.btn_top_idle, theme.btn_top_hover, hover_t),
                lerp_color(theme.btn_bot_idle, theme.btn_bot_hover, hover_t),
            )
        };
        let bd = lerp_color(theme.border, theme.border_strong, hover_t);
        (t, b, bd, theme.text_primary)
    };
    paint_gradient_rounded_rect(ui.painter(), rect, RADIUS_BTN_LG, top_col, bot_col, border);

    let c = rect.center();
    if paused {
        // Play triangle
        let pts = vec![
            Pos2::new(c.x - 4.5, c.y - 6.0),
            Pos2::new(c.x + 6.0, c.y),
            Pos2::new(c.x - 4.5, c.y + 6.0),
        ];
        ui.painter().add(egui::Shape::convex_polygon(pts, icon_col, Stroke::NONE));
    } else {
        // Pause double bars
        let bar_w = 3.2;
        let bar_h = 11.5;
        let gap = 2.2;
        let left = Rect::from_center_size(Pos2::new(c.x - (bar_w * 0.5 + gap * 0.5), c.y), Vec2::new(bar_w, bar_h));
        let right = Rect::from_center_size(Pos2::new(c.x + (bar_w * 0.5 + gap * 0.5), c.y), Vec2::new(bar_w, bar_h));
        ui.painter().rect_filled(left, CornerRadius::same(1), icon_col);
        ui.painter().rect_filled(right, CornerRadius::same(1), icon_col);
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Crisp vector folder icon button matching the Output button beside Stop.
pub fn folder_icon_button(ui: &mut Ui, theme: &Theme) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("h"), response.hovered(), ANIM_FAST);
    let (top_col, bot_col) = if response.is_pointer_button_down_on() {
        (theme.btn_top_active, theme.btn_bot_active)
    } else {
        (
            lerp_color(theme.btn_top_idle, theme.btn_top_hover, hover_t),
            lerp_color(theme.btn_bot_idle, theme.btn_bot_hover, hover_t),
        )
    };
    let border = lerp_color(theme.border, theme.border_strong, hover_t);
    paint_gradient_rounded_rect(ui.painter(), rect, RADIUS_BTN_LG, top_col, bot_col, border);

    let c = rect.center();
    let s = Stroke::new(1.4_f32, theme.text_primary);
    let body = Rect::from_center_size(Pos2::new(c.x, c.y + 1.5), Vec2::new(14.0, 10.0));
    ui.painter()
        .rect_stroke(body, CornerRadius::same(2), s, StrokeKind::Inside);
    ui.painter().line_segment(
        [
            Pos2::new(body.left(), body.top() - 2.0),
            Pos2::new(body.left() + 5.0, body.top() - 2.0),
        ],
        s,
    );
    ui.painter().line_segment(
        [
            Pos2::new(body.left() + 5.0, body.top() - 2.0),
            Pos2::new(body.left() + 7.0, body.top()),
        ],
        s,
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Pill button with vector chevron (`▲` / `▼`) for expanding/collapsing the Logs drawer.
pub fn logs_chevron_button(ui: &mut Ui, theme: &Theme, expanded: bool, count: usize) -> Response {
    let label = if count > 0 {
        format!("Logs ({count})")
    } else {
        "Logs".to_string()
    };
    let font = semibold_font(11.8);
    let galley = ui
        .painter()
        .layout_no_wrap(label.clone(), font.clone(), theme.text_primary);
    let desired = Vec2::new(galley.size().x + 36.0, 28.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    let hover_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("h"), response.hovered(), ANIM_FAST);
    let top_col = lerp_color(theme.btn_top_idle, theme.btn_top_hover, hover_t);
    let bot_col = lerp_color(theme.btn_bot_idle, theme.btn_bot_hover, hover_t);
    let border = lerp_color(theme.border, theme.border_strong, hover_t);
    paint_gradient_rounded_rect(ui.painter(), rect, rect.height() * 0.5, top_col, bot_col, border);

    let painter = ui.painter();
    painter.text(
        Pos2::new(rect.left() + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        theme.text_primary,
    );

    let cx = rect.right() - 13.0;
    let cy = rect.center().y;
    let stroke = Stroke::new(1.6_f32, theme.text_secondary);
    if expanded {
        painter.line_segment([Pos2::new(cx - 4.0, cy - 2.0), Pos2::new(cx, cy + 2.5)], stroke);
        painter.line_segment([Pos2::new(cx, cy + 2.5), Pos2::new(cx + 4.0, cy - 2.0)], stroke);
    } else {
        painter.line_segment([Pos2::new(cx - 4.0, cy + 2.0), Pos2::new(cx, cy - 2.5)], stroke);
        painter.line_segment([Pos2::new(cx, cy - 2.5), Pos2::new(cx + 4.0, cy + 2.0)], stroke);
    }

    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

#[allow(clippy::too_many_arguments)]
fn styled_button_impl(
    ui: &mut Ui,
    label: &str,
    enabled: bool,
    top_idle: Color32,
    bot_idle: Color32,
    top_hover: Color32,
    bot_hover: Color32,
    top_active: Color32,
    bot_active: Color32,
    border_idle: Color32,
    border_hover: Color32,
    fg: Color32,
    font: FontId,
    radius: f32,
    padding: Vec2,
    fixed_width: Option<f32>,
) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), fg);
    let desired = Vec2::new(
        fixed_width.unwrap_or(galley.size().x + padding.x * 2.0),
        galley.size().y + padding.y * 2.0,
    );
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(desired, sense);

    let hover_t = ui.ctx().animate_bool_with_time(
        response.id.with("h"),
        enabled && response.hovered(),
        ANIM_FAST,
    );
    let pressed = enabled && response.is_pointer_button_down_on();

    let (mut top_col, mut bot_col) = if pressed {
        (top_active, bot_active)
    } else {
        (
            lerp_color(top_idle, top_hover, hover_t),
            lerp_color(bot_idle, bot_hover, hover_t),
        )
    };
    let mut text_color = fg;
    let mut stroke_color = lerp_color(border_idle, border_hover, hover_t);
    if !enabled {
        top_col = top_col.gamma_multiply(0.45);
        bot_col = bot_col.gamma_multiply(0.45);
        text_color = text_color.gamma_multiply(0.45);
        stroke_color = stroke_color.gamma_multiply(0.45);
    }

    let draw_rect = if pressed { rect.shrink(0.6) } else { rect };
    paint_gradient_rounded_rect(ui.painter(), draw_rect, radius, top_col, bot_col, stroke_color);
    ui.painter().with_clip_rect(draw_rect).text(
        draw_rect.center(),
        Align2::CENTER_CENTER,
        label,
        font,
        text_color,
    );

    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

pub fn pill_button(
    ui: &mut Ui,
    theme: &Theme,
    dot_color: Option<Color32>,
    label: &str,
    accent_highlight: bool,
) -> Response {
    let font = semibold_font(11.8);
    let fg = if accent_highlight {
        Color32::from_rgb(0xfd, 0xe6, 0x8a)
    } else {
        theme.text_primary
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), fg);
    let dot_w = if dot_color.is_some() { 13.0 } else { 0.0 };
    let desired = Vec2::new(galley.size().x + dot_w + 24.0, 29.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    let hover_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("h"), response.hovered(), ANIM_FAST);
    let (top_col, bot_col) = if accent_highlight {
        (
            lerp_color(Color32::from_rgb(0x4a, 0x33, 0x0e), Color32::from_rgb(0x5e, 0x42, 0x14), hover_t),
            lerp_color(Color32::from_rgb(0x2d, 0x1f, 0x08), Color32::from_rgb(0x3b, 0x29, 0x0b), hover_t),
        )
    } else {
        (
            lerp_color(theme.btn_top_idle, theme.btn_top_hover, hover_t),
            lerp_color(theme.btn_bot_idle, theme.btn_bot_hover, hover_t),
        )
    };
    let border = if accent_highlight {
        Color32::from_rgba_premultiplied(150, 102, 22, 210)
    } else {
        lerp_color(theme.border, theme.border_strong, hover_t)
    };
    let draw_rect = if response.is_pointer_button_down_on() {
        rect.shrink(0.5)
    } else {
        rect
    };

    paint_gradient_rounded_rect(
        ui.painter(),
        draw_rect,
        draw_rect.height() * 0.5,
        top_col,
        bot_col,
        border,
    );

    let painter = ui.painter();
    let mut x = draw_rect.left() + 12.0;
    if let Some(dc) = dot_color {
        painter.circle_filled(Pos2::new(x + 3.5, draw_rect.center().y), 3.5, dc);
        x += 13.0;
    }
    painter.text(
        Pos2::new(x, draw_rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        fg,
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Liquid-glass toggle pill button matching HTML `.igp-toggle` / `.igp-toggle.active`.
pub fn toggle_pill_button(ui: &mut Ui, theme: &Theme, label: &str, active: bool) -> Response {
    if active {
        styled_button_impl(
            ui,
            label,
            true,
            Color32::from_rgb(0x21, 0x4c, 0x94),
            Color32::from_rgb(0x11, 0x2c, 0x5c),
            Color32::from_rgb(0x2b, 0x5f, 0xb4),
            Color32::from_rgb(0x17, 0x39, 0x74),
            Color32::from_rgb(0x15, 0x35, 0x6c),
            Color32::from_rgb(0x1f, 0x48, 0x8e),
            theme.accent,
            theme.accent_hover,
            Color32::WHITE,
            semibold_font(11.5),
            RADIUS_BTN_SM,
            Vec2::new(10.0, 5.0),
            None,
        )
    } else {
        small_button(ui, theme, label, true)
    }
}

/// Crisp vector expand/fullscreen icon button (`⤢`) matching the HTML `.stage-expand-btn` and `#igp-fullscreen-btn`.
pub fn expand_icon_button(ui: &mut Ui, theme: &Theme, active: bool, tooltip: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("exp_h"), response.hovered(), ANIM_FAST);
    let (top_col, bot_col) = if active {
        (
            lerp_color(Color32::from_rgb(0x21, 0x4c, 0x94), Color32::from_rgb(0x2b, 0x5f, 0xb4), hover_t),
            lerp_color(Color32::from_rgb(0x11, 0x2c, 0x5c), Color32::from_rgb(0x17, 0x39, 0x74), hover_t),
        )
    } else {
        (
            lerp_color(theme.btn_top_idle, theme.btn_top_hover, hover_t),
            lerp_color(theme.btn_bot_idle, theme.btn_bot_hover, hover_t),
        )
    };
    let border = if active {
        theme.accent
    } else {
        lerp_color(theme.border_strong, theme.border_highlight, hover_t)
    };
    paint_gradient_rounded_rect(ui.painter(), rect, RADIUS_BTN_SM, top_col, bot_col, border);

    let fg = if active || response.hovered() {
        Color32::WHITE
    } else {
        theme.text_secondary
    };
    let c = rect.center();
    let d = 5.5_f32;
    let arm = 3.2_f32;
    let s = Stroke::new(1.5_f32, fg);
    let painter = ui.painter();
    // Diagonal shaft
    painter.line_segment([Pos2::new(c.x - d, c.y + d), Pos2::new(c.x + d, c.y - d)], s);
    // Top-right corner bracket
    painter.line_segment([Pos2::new(c.x + d - arm, c.y - d), Pos2::new(c.x + d, c.y - d)], s);
    painter.line_segment([Pos2::new(c.x + d, c.y - d), Pos2::new(c.x + d, c.y - d + arm)], s);
    // Bottom-left corner bracket
    painter.line_segment([Pos2::new(c.x - d + arm, c.y + d), Pos2::new(c.x - d, c.y + d)], s);
    painter.line_segment([Pos2::new(c.x - d, c.y + d), Pos2::new(c.x - d, c.y + d - arm)], s);

    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.on_hover_text(tooltip)
}

/// Discreet vector crescent-moon theme toggle (`OLED Black` <-> `Smoked Charcoal`).
pub fn oled_moon_button(ui: &mut Ui, theme: &Theme, oled_on: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("oled_h"), response.hovered(), ANIM_FAST);
    let fill = if oled_on {
        Color32::from_rgba_premultiplied(16, 40, 82, 170)
    } else {
        lerp_color(Color32::TRANSPARENT, theme.surface_hover, hover_t)
    };
    let border = if oled_on {
        Color32::from_rgba_premultiplied(40, 120, 248, 165)
    } else {
        lerp_color(Color32::TRANSPARENT, theme.border, hover_t)
    };
    let cr = CornerRadius::same(255);
    ui.painter().rect_filled(rect, cr, fill);
    ui.painter()
        .rect_stroke(rect, cr, Stroke::new(1.0_f32, border), StrokeKind::Inside);

    let fg = if oled_on {
        theme.accent
    } else {
        lerp_color(theme.text_muted, theme.text_primary, hover_t)
    };
    let c = rect.center();
    // Crescent moon: outer circle minus an offset cutout painted in the *opaque* colour that the
    // button background composites to, so the cutout never blends with the moon itself.
    let cutout_col = if oled_on {
        let a = fill.a() as f32 / 255.0;
        let bg = theme.bg_base;
        let mix = |f: u8, b: u8| ((f as f32) + (b as f32) * (1.0 - a)).clamp(0.0, 255.0) as u8;
        Color32::from_rgb(
            mix(fill.r(), bg.r()),
            mix(fill.g(), bg.g()),
            mix(fill.b(), bg.b()),
        )
    } else {
        lerp_color(theme.bg_base, theme.surface_hover, hover_t)
    };
    ui.painter().circle_filled(c, 5.8, fg);
    ui.painter()
        .circle_filled(Pos2::new(c.x + 2.6, c.y - 2.1), 4.7, cutout_col);

    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let tip = if oled_on {
        "Switch to Smoked Charcoal theme"
    } else {
        "Switch to OLED Pure Black theme"
    };
    response.on_hover_text(tip)
}

/// Truncated monospace pill badge for long filenames in headers.
pub fn truncated_badge_pill(
    ui: &mut Ui,
    theme: &Theme,
    text: &str,
    max_width: f32,
    color: Color32,
) {
    let font = FontId::monospace(11.0);
    let measured = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), color)
        .size()
        .x;
    let total_w = (measured + 14.0).min(max_width.max(48.0));
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, 20.0), Sense::hover());
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 24);
    let border = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 68);
    let cr = CornerRadius::same(255);
    ui.painter().rect_filled(rect, cr, bg);
    ui.painter()
        .rect_stroke(rect, cr, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(7.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.shrink_clip_rect(rect.shrink2(Vec2::new(6.0, 0.0)));
            ui.add(
                egui::Label::new(
                    RichText::new(text).monospace().size(11.0).color(
                        if color == theme.text_muted {
                            theme.text_secondary
                        } else {
                            color
                        },
                    ),
                )
                .truncate(),
            );
        },
    );
    resp.on_hover_text(text);
}

pub fn badge_pill(ui: &mut Ui, theme: &Theme, text: &str, color: Color32) {
    let font = FontId::proportional(11.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), color);
    let size = Vec2::new(galley.size().x + 14.0, 20.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 26);
    let border = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 72);
    let cr = CornerRadius::same(255);
    ui.painter().rect_filled(rect, cr, bg);
    ui.painter()
        .rect_stroke(rect, cr, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        font,
        if color == theme.text_muted {
            theme.text_secondary
        } else {
            color
        },
    );
}

/// Animated iOS-style switch matching the reference toggle.
pub fn ios_switch(ui: &mut Ui, theme: &Theme, on: &mut bool, label: &str) -> Response {
    let height = 22.0;
    let width = 38.0;
    let font = semibold_font(12.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), theme.text_primary);
    let total_w = if label.is_empty() {
        width
    } else {
        width + 9.0 + galley.size().x
    };
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }

    let t = ui.ctx().animate_bool_with_time(response.id, *on, ANIM_FAST);
    let track_rect = Rect::from_min_size(rect.min, Vec2::new(width, height));
    let track_color = lerp_color(
        Color32::from_rgba_premultiplied(28, 31, 40, 230),
        theme.accent_strong,
        t,
    );
    let track_border = lerp_color(theme.border_strong, theme.accent, t);
    let cr = CornerRadius::same(255);
    ui.painter().rect_filled(track_rect, cr, track_color);
    ui.painter().rect_stroke(
        track_rect,
        cr,
        Stroke::new(1.0_f32, track_border),
        StrokeKind::Inside,
    );

    let thumb_r = 8.0;
    let x_off = track_rect.left() + 3.0 + thumb_r;
    let x_on = track_rect.right() - 3.0 - thumb_r;
    let thumb_x = x_off + (x_on - x_off) * t;
    ui.painter().circle_filled(
        Pos2::new(thumb_x, track_rect.center().y),
        thumb_r,
        Color32::WHITE,
    );

    if !label.is_empty() {
        ui.painter().text(
            Pos2::new(track_rect.right() + 9.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            theme.text_primary,
        );
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Computes exact rendered width of `segmented_control` so callers can right-align it cleanly.
pub fn segmented_control_width<T>(ui: &Ui, options: &[(T, &str)]) -> f32 {
    let font = semibold_font(11.8);
    let mut w = 6.0; // horizontal inner_margin (3 * 2)
    for (i, (_, text)) in options.iter().enumerate() {
        let galley = ui
            .painter()
            .layout_no_wrap((*text).to_string(), font.clone(), Color32::WHITE);
        w += galley.size().x + 18.0;
        if i + 1 < options.len() {
            w += 2.0; // item_spacing.x
        }
    }
    w
}

/// Tightens vertical row spacing inside ComboBox/dropdown popup lists.
pub fn compact_popup_spacing(ui: &mut Ui) {
    let s = ui.spacing_mut();
    s.item_spacing.y = 2.5;
    s.button_padding = Vec2::new(8.0, 3.0);
    s.interact_size.y = 22.0;
}

/// Segmented control rendered strictly left-to-right (`1 2 3 4`).
pub fn segmented_control<T: Copy + PartialEq>(
    ui: &mut Ui,
    theme: &Theme,
    id: impl std::hash::Hash,
    options: &[(T, &str)],
    selected: &mut T,
) -> bool {
    let mut changed = false;
    let _id = Id::new(id);
    Frame::new()
        .fill(theme.surface_recessed)
        .stroke(theme.border_stroke())
        .corner_radius(CornerRadius::same(RADIUS_CONTROL as u8))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            // Compute the compact button height up front so `Layout::left_to_right(Center)`
            // stays strictly LTR (even inside a right-to-left parent) without stretching vertically.
            let font = semibold_font(11.8);
            let btn_h = options
                .iter()
                .map(|(_, text)| {
                    ui.painter()
                        .layout_no_wrap((*text).to_string(), font.clone(), theme.text_secondary)
                        .size()
                        .y
                })
                .fold(0.0_f32, f32::max)
                + 7.0;
            let total_w: f32 = options
                .iter()
                .enumerate()
                .map(|(i, (_, text))| {
                    ui.painter()
                        .layout_no_wrap((*text).to_string(), font.clone(), theme.text_secondary)
                        .size()
                        .x
                        + 18.0
                        + if i + 1 < options.len() { 2.0 } else { 0.0 }
                })
                .sum();
            ui.allocate_ui_with_layout(
                Vec2::new(total_w, btn_h),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (val, text) in options {
                    let is_active = *selected == *val;
                    let fg = if is_active {
                        Color32::WHITE
                    } else {
                        theme.text_secondary
                    };
                    let galley = ui
                        .painter()
                        .layout_no_wrap((*text).to_string(), font.clone(), fg);
                    let desired = galley.size() + Vec2::new(18.0, 7.0);
                    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
                    let cr = CornerRadius::same(8);
                    if is_active {
                        paint_gradient_rounded_rect(
                            ui.painter(),
                            rect,
                            8.0,
                            Color32::from_rgb(0x28, 0x2d, 0x3b),
                            Color32::from_rgb(0x1a, 0x1e, 0x28),
                            theme.border_strong,
                        );
                    } else if resp.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            cr,
                            Color32::from_rgba_premultiplied(20, 23, 31, 180),
                        );
                    }
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        *text,
                        font.clone(),
                        if !is_active && resp.hovered() {
                            theme.text_primary
                        } else {
                            fg
                        },
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() && !is_active {
                        *selected = *val;
                        changed = true;
                    }
                }
                },
            );
        });
    changed
}

/// Computes the exact width required by `nav_dock_with_pad` for horizontal centering.
pub fn nav_dock_width_padded<T>(ui: &Ui, tabs: &[(T, &str)], pad_x: f32) -> f32 {
    let font = semibold_font(12.0);
    let mut w = 8.0; // dock_frame horizontal inner_margin (4 * 2)
    for (i, (_, label)) in tabs.iter().enumerate() {
        let galley = ui
            .painter()
            .layout_no_wrap((*label).to_string(), font.clone(), Color32::WHITE);
        w += galley.size().x + pad_x;
        if i + 1 < tabs.len() {
            w += 2.0; // item_spacing.x
        }
    }
    w
}

/// Computes the exact width required by `nav_dock` for horizontal centering.
#[allow(dead_code)]
pub fn nav_dock_width<T>(ui: &Ui, tabs: &[(T, &str)]) -> f32 {
    nav_dock_width_padded(ui, tabs, 18.0)
}

/// Floating capsule navigation dock with smoothly sliding active indicator pill.
#[allow(dead_code)]
pub fn nav_dock<T: Copy + PartialEq>(
    ui: &mut Ui,
    theme: &Theme,
    tabs: &[(T, &str)],
    active: &mut T,
) -> bool {
    nav_dock_with_pad(ui, theme, tabs, active, 18.0)
}

/// Floating capsule navigation dock with configurable horizontal pill padding (`18.0` normal,
/// `10.0` compact) so narrow windows never clip or collide.
pub fn nav_dock_with_pad<T: Copy + PartialEq>(
    ui: &mut Ui,
    theme: &Theme,
    tabs: &[(T, &str)],
    active: &mut T,
    pad_x: f32,
) -> bool {
    let mut changed = false;
    dock_frame(theme).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;

            let font = semibold_font(12.0);
            let mut rects = Vec::with_capacity(tabs.len());
            let mut active_idx = 0usize;

            let indicator_layer = ui.painter().add(egui::Shape::Noop);

            for (idx, (val, label)) in tabs.iter().enumerate() {
                if *val == *active {
                    active_idx = idx;
                }
                let galley = ui
                    .painter()
                    .layout_no_wrap((*label).to_string(), font.clone(), theme.text_primary);
                let size = galley.size() + Vec2::new(pad_x, 10.0);
                let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() && *active != *val {
                    *active = *val;
                    active_idx = idx;
                    changed = true;
                }
                rects.push((rect, resp.hovered(), *val == *active, *label));
            }

            if let Some((target_rect, _, _, _)) = rects.get(active_idx) {
                let anim_x = ui.ctx().animate_value_with_time(
                    ui.id().with("nav_ind_x"),
                    target_rect.left(),
                    ANIM_MED,
                );
                let anim_w = ui.ctx().animate_value_with_time(
                    ui.id().with("nav_ind_w"),
                    target_rect.width(),
                    ANIM_MED,
                );
                let ind_rect = Rect::from_min_size(
                    Pos2::new(anim_x, target_rect.top()),
                    Vec2::new(anim_w, target_rect.height()),
                );
                let cr = CornerRadius::same(255);
                ui.painter().set(
                    indicator_layer,
                    egui::Shape::rect_filled(
                        ind_rect,
                        cr,
                        Color32::from_rgb(0x22, 0x27, 0x34),
                    ),
                );
                ui.painter().rect_stroke(
                    ind_rect,
                    cr,
                    Stroke::new(1.0_f32, theme.border_strong),
                    StrokeKind::Inside,
                );
            }

            for (rect, hovered, is_active, label) in rects {
                let fg = if is_active {
                    Color32::WHITE
                } else if hovered {
                    theme.text_primary
                } else {
                    theme.text_secondary
                };
                ui.painter()
                    .text(rect.center(), Align2::CENTER_CENTER, label, font.clone(), fg);
            }
        });
    });
    changed
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueRowAction {
    None,
    Select,
    DoubleClick,
    Crop,
    Remove,
}

/// Fixed-height, strictly non-overlapping queue row: Crop and X are anchored to the
/// right edge with a guaranteed 10px gap from the truncated filename pill.
pub fn queue_row(
    ui: &mut Ui,
    theme: &Theme,
    name: &str,
    tooltip: &str,
    selected: bool,
    show_crop: bool,
) -> QueueRowAction {
    let mut action = QueueRowAction::None;
    let row_w = ui.available_width().max(140.0);
    let row_h = 28.0;
    let (row_rect, _) = ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::hover());

    let crop_w = if show_crop {
        let galley = ui
            .painter()
            .layout_no_wrap("Crop".to_string(), semibold_font(11.5), theme.text_primary);
        galley.size().x + 20.0
    } else {
        0.0
    };
    let close_sz = 24.0;
    let right_gap = 6.0;
    let buttons_total_w = if show_crop {
        crop_w + right_gap + close_sz
    } else {
        close_sz
    };

    let buttons_rect = Rect::from_min_max(
        Pos2::new(
            (row_rect.right() - buttons_total_w).max(row_rect.left() + 50.0),
            row_rect.top(),
        ),
        row_rect.max,
    );
    let name_max_right = (buttons_rect.left() - 10.0).max(row_rect.left() + 40.0);
    let name_rect = Rect::from_min_max(
        Pos2::new(row_rect.left(), row_rect.top() + 1.0),
        Pos2::new(name_max_right, row_rect.bottom() - 1.0),
    );

    let name_resp = ui.interact(
        name_rect,
        ui.id().with(("qrow", tooltip, name)),
        Sense::click(),
    );
    let bg = if selected {
        theme.accent
    } else if name_resp.hovered() {
        theme.surface_hover
    } else {
        Color32::TRANSPARENT
    };
    let fg = if selected {
        Color32::WHITE
    } else {
        theme.text_primary
    };
    ui.painter()
        .rect_filled(name_rect, CornerRadius::same(7), bg);

    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(name_rect.shrink2(Vec2::new(8.0, 2.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.shrink_clip_rect(name_rect.shrink2(Vec2::new(4.0, 0.0)));
            ui.add(egui::Label::new(RichText::new(name).size(12.0).color(fg)).truncate());
        },
    );

    let name_resp = name_resp.on_hover_text(tooltip);
    if name_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if name_resp.double_clicked() {
        action = QueueRowAction::DoubleClick;
    } else if name_resp.clicked() {
        action = QueueRowAction::Select;
    }

    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(buttons_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = right_gap;
            if close_icon_button(ui, theme, close_sz).clicked() {
                action = QueueRowAction::Remove;
            }
            if show_crop && small_button(ui, theme, "Crop", true).clicked() {
                action = QueueRowAction::Crop;
            }
        },
    );

    action
}

/// Preview background selection shared by inline Preview stages and In-Game Preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewBgMode {
    Checker,
    Color(Color32),
}

impl Default for PreviewBgMode {
    fn default() -> Self {
        Self::Checker
    }
}

fn hsv_to_rgb_color32(h_deg: f32, s: f32, v: f32) -> Color32 {
    let h = ((h_deg % 360.0) + 360.0) % 360.0;
    let c = v * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    Color32::from_rgb(
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}

/// Circular swatch matching the reference HTML `.igp-swatch` controls.
pub fn swatch_circle(
    ui: &mut Ui,
    theme: &Theme,
    diameter: f32,
    fill: Option<Color32>,
    is_checker: bool,
    active: bool,
    tooltip: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("sw_h"), resp.hovered(), ANIM_FAST);
    let r = (diameter * 0.5 - 1.5) + hover_t * 0.8;
    let c = rect.center();

    if is_checker {
        crate::image_util::draw_checkerboard_circle(ui.painter(), c, r, 4.0);
    } else if let Some(col) = fill {
        ui.painter().circle_filled(c, r, col);
    }

    if active {
        ui.painter()
            .circle_stroke(c, r, Stroke::new(1.5_f32, Color32::WHITE));
        ui.painter()
            .circle_stroke(c, r + 1.8, Stroke::new(1.5_f32, theme.accent));
    } else {
        let stroke_col = lerp_color(theme.border_strong, Color32::WHITE, hover_t * 0.4);
        ui.painter()
            .circle_stroke(c, r, Stroke::new(1.0_f32, stroke_col));
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip)
}

/// Circular conic rainbow HSV color picker button with popup color selector.
/// Returns `true` when the custom color changed.
pub fn rainbow_color_picker_circle(
    ui: &mut Ui,
    theme: &Theme,
    id_salt: &str,
    rgb: &mut [u8; 3],
    active: bool,
    diameter: f32,
    tooltip: &str,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("rb_h"), resp.hovered(), ANIM_FAST);
    let c = rect.center();
    let r = (diameter * 0.5 - 1.5) + hover_t * 0.8;

    // 36-segment conic rainbow wheel mesh
    let segs = 36usize;
    let mut mesh = Mesh::default();
    let center_col = Color32::from_rgb(245, 247, 250);
    mesh.colored_vertex(c, center_col);
    for i in 0..=segs {
        let frac = i as f32 / segs as f32;
        let angle = frac * std::f32::consts::TAU;
        let pos = Pos2::new(c.x + angle.cos() * r, c.y + angle.sin() * r);
        let col = hsv_to_rgb_color32(frac * 360.0, 0.92, 1.0);
        mesh.colored_vertex(pos, col);
    }
    for i in 1..=segs as u32 {
        mesh.add_triangle(0, i, i + 1);
    }
    ui.painter().add(egui::Shape::mesh(mesh));

    // When active, show a compact inner dot of the chosen custom color while keeping the rainbow ring clearly visible
    if active {
        let chosen = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        ui.painter().circle_filled(c, r * 0.48, chosen);
        ui.painter()
            .circle_stroke(c, r * 0.48, Stroke::new(1.0_f32, Color32::WHITE));
        ui.painter()
            .circle_stroke(c, r, Stroke::new(1.5_f32, Color32::WHITE));
        ui.painter()
            .circle_stroke(c, r + 1.8, Stroke::new(1.5_f32, theme.accent));
    } else {
        let stroke_col = lerp_color(theme.border_strong, Color32::WHITE, hover_t * 0.5);
        ui.painter()
            .circle_stroke(c, r, Stroke::new(1.0_f32, stroke_col));
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let resp = resp.on_hover_text(tooltip);

    let popup_id = ui.make_persistent_id(id_salt);
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }

    let mut changed = false;
    egui::popup_below_widget(
        ui,
        popup_id,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(210.0);
            let mut col = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            if egui::color_picker::color_picker_color32(
                ui,
                &mut col,
                egui::color_picker::Alpha::Opaque,
            ) {
                rgb[0] = col.r();
                rgb[1] = col.g();
                rgb[2] = col.b();
                changed = true;
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let (sw_r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                ui.painter().circle_filled(sw_r.center(), 6.5, col);
                ui.painter()
                    .circle_stroke(sw_r.center(), 6.5, Stroke::new(1.0_f32, theme.border_strong));
                ui.label(
                    RichText::new(format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]))
                        .monospace()
                        .size(11.5)
                        .color(theme.text_secondary),
                );
            });
        },
    );

    changed
}

/// Compact circular swatch bar + rainbow color picker for preview backgrounds.
pub fn preview_bg_bar(
    ui: &mut Ui,
    theme: &Theme,
    id_salt: &str,
    mode: &mut PreviewBgMode,
    custom_rgb: &mut [u8; 3],
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let d = 18.0;

        if swatch_circle(
            ui,
            theme,
            d,
            None,
            true,
            *mode == PreviewBgMode::Checker,
            "Checkerboard",
        )
        .clicked()
        {
            *mode = PreviewBgMode::Checker;
        }

        let presets = [
            ("Studio Dark", Color32::from_rgb(0x1c, 0x1f, 0x26)),
            ("Black", Color32::from_rgb(0x0d, 0x0f, 0x13)),
            ("White", Color32::from_rgb(0xee, 0xf1, 0xf5)),
        ];
        for (label, col) in presets {
            if swatch_circle(
                ui,
                theme,
                d,
                Some(col),
                false,
                *mode == PreviewBgMode::Color(col),
                label,
            )
            .clicked()
            {
                *mode = PreviewBgMode::Color(col);
            }
        }

        let custom_col = Color32::from_rgb(custom_rgb[0], custom_rgb[1], custom_rgb[2]);
        let custom_active = *mode == PreviewBgMode::Color(custom_col)
            && !presets.iter().any(|(_, p)| *p == custom_col);
        if rainbow_color_picker_circle(
            ui,
            theme,
            id_salt,
            custom_rgb,
            custom_active,
            d,
            "Custom background color",
        ) {
            *mode = PreviewBgMode::Color(Color32::from_rgb(
                custom_rgb[0],
                custom_rgb[1],
                custom_rgb[2],
            ));
        }
    });
}

/// Full-width adaptive progress bar matching the reference footer dock.
pub fn progress_bar(ui: &mut Ui, theme: &Theme, pct_0_to_100: f32, width: f32, height: f32) {
    let w = width.max(60.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
    let cr = CornerRadius::same(255);
    ui.painter().rect_filled(
        rect,
        cr,
        Color32::from_rgba_premultiplied(18, 20, 26, 230),
    );
    ui.painter()
        .rect_stroke(rect, cr, theme.border_stroke(), StrokeKind::Inside);
    let frac = (pct_0_to_100 / 100.0).clamp(0.0, 1.0);
    if frac > 0.002 {
        let fill_w = (rect.width() * frac).max(height.min(rect.width()));
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
        ui.painter().rect_filled(fill_rect, cr, theme.accent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn responsive_split_is_one_third_two_thirds_on_wide_screens() {
        for &w in &[1200.0_f32, 1320.0, 1440.0, 1920.0, 2560.0] {
            let (l, r) = responsive_split_widths(w, 300.0);
            assert!((l / w - 1.0 / 3.0).abs() < 0.01, "w={w} left={l}");
            assert!((l + SPLIT_GAP + r - w).abs() < 0.05, "w={w} sum={}", l + SPLIT_GAP + r);
            assert!(r > l * 1.9, "w={w} right={r} left={l}");
        }
    }

    #[test]
    fn responsive_split_protects_left_controls_on_medium_windows() {
        let (l_1020, r_1020) = responsive_split_widths(1020.0, 300.0);
        assert!(l_1020 >= 390.0, "expected >=390px left at 1020w, got {l_1020}");
        assert!(r_1020 >= 580.0, "expected >=580px right at 1020w, got {r_1020}");

        let (l_900, r_900) = responsive_split_widths(900.0, 300.0);
        assert!(l_900 >= 380.0, "expected >=380px left at 900w, got {l_900}");
        assert!(r_900 >= 480.0, "expected >=480px right at 900w, got {r_900}");
    }

    #[test]
    fn responsive_split_never_overflows_at_any_width() {
        for w_int in (320..=2560).step_by(20) {
            let w = w_int as f32;
            for &min_l in &[260.0_f32, 280.0, 300.0] {
                let (l, r) = responsive_split_widths(w, min_l);
                assert!(l.is_finite() && r.is_finite(), "non-finite at w={w}");
                assert!(l > 0.0 && r > 0.0, "non-positive at w={w}: l={l} r={r}");
                assert!(
                    l + SPLIT_GAP + r <= w + 0.05,
                    "overflow at w={w} min_l={min_l}: {l}+{SPLIT_GAP}+{r}={}",
                    l + SPLIT_GAP + r
                );
                let (sl, sr) = split_column_widths(w, 1.0 / 3.0, min_l, (w * 0.34).max(min_l));
                assert!(
                    sl + SPLIT_GAP + sr <= w + 0.05,
                    "split_column_widths overflow at w={w}: {sl}+{SPLIT_GAP}+{sr}"
                );
            }
        }
    }

    #[test]
    fn responsive_split_transitions_smoothly_without_jumps() {
        let mut prev_l: Option<f32> = None;
        for w_int in (600..=1400).step_by(10) {
            let w = w_int as f32;
            let (l, _r) = responsive_split_widths(w, 300.0);
            if let Some(pl) = prev_l {
                let delta = (l - pl).abs();
                assert!(delta < 12.0, "jump of {delta}px at w={w} (prev={pl}, cur={l})");
            }
            prev_l = Some(l);
        }
    }

    #[test]
    fn compute_split_layout_stacks_below_breakpoint_without_overflow() {
        assert!(should_stack_columns(640.0));
        assert!(should_stack_columns(759.9));
        assert!(!should_stack_columns(760.0));
        assert!(!should_stack_columns(1320.0));

        for &w in &[420.0_f32, 600.0, 720.0, 759.0] {
            for &h in &[360.0_f32, 480.0, 640.0, 900.0] {
                match compute_split_layout(w, h, 300.0, 180.0) {
                    SplitLayout::Stacked {
                        width,
                        preview_h,
                        controls_h,
                    } => {
                        assert!((width - w).abs() < 0.05);
                        assert!(preview_h >= 110.0, "preview_h too small: {preview_h}");
                        assert!(controls_h >= 100.0, "controls_h too small: {controls_h}");
                        assert!(
                            preview_h + SPLIT_GAP + controls_h <= h.max(220.0) + 1.0,
                            "stacked height overflow at {w}x{h}: {preview_h}+{SPLIT_GAP}+{controls_h}"
                        );
                    }
                    SplitLayout::SideBySide { .. } => panic!("expected Stacked at w={w}"),
                }
            }
        }
    }
}
