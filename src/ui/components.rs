use crate::theme::Palette;
use crate::ui::icons::{paint_icon, Icon};
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Vec2};

/// Crisp borderless icon button with subtle rounded hover highlight.
pub fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    box_size: f32,
    icon_color: Color32,
    hover_fill: Color32,
    tooltip: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(box_size), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(7), hover_fill);
    }
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(box_size * 0.60));
    paint_icon(ui.painter(), icon_rect, icon, icon_color);
    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    }
}

/// Modern circular task checkbox (Things 3 / Go2Do style) with priority-colored ring
/// when unchecked and emerald fill + vector check when checked.
pub fn circular_checkbox(
    ui: &mut egui::Ui,
    checked: bool,
    ring_color: Color32,
    fill_color: Color32,
    size: f32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let center = rect.center();
    let radius = size * 0.42;

    if checked {
        ui.painter().circle_filled(center, radius, fill_color);
        let icon_rect = Rect::from_center_size(center, Vec2::splat(size * 0.66));
        paint_icon(ui.painter(), icon_rect, Icon::Check, Color32::WHITE);
    } else {
        let fill = if resp.hovered() {
            Palette::with_alpha(ring_color, 0.16)
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().circle(
            center,
            radius,
            fill,
            Stroke::new(1.6_f32, if resp.hovered() { fill_color } else { ring_color }),
        );
        if resp.hovered() {
            let icon_rect = Rect::from_center_size(center, Vec2::splat(size * 0.52));
            paint_icon(
                ui.painter(),
                icon_rect,
                Icon::Check,
                Palette::with_alpha(fill_color, 0.55),
            );
        }
    }

    resp.clicked()
}

/// Primary accent button with optional leading vector icon.
pub fn accent_button(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    label: &str,
    p: Palette,
) -> Response {
    let font = egui::FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, Color32::WHITE);
    let icon_w = if icon.is_some() { 18.0 } else { 0.0 };
    let desired = Vec2::new(galley.size().x + icon_w + 22.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let bg = if resp.hovered() { p.accent_hover } else { p.accent };
    ui.painter().rect_filled(rect, CornerRadius::same(9), bg);

    let mut x = rect.left() + 11.0;
    if let Some(ic) = icon {
        let ir = Rect::from_center_size(Pos2::new(x + 6.0, rect.center().y), Vec2::splat(13.0));
        paint_icon(ui.painter(), ir, ic, Color32::WHITE);
        x += 18.0;
    }
    ui.painter().galley(
        Pos2::new(x, rect.center().y - galley.size().y * 0.5),
        galley,
        Color32::WHITE,
    );
    resp
}

/// Subtle ghost/surface button with leading icon.
pub fn surface_button(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    label: &str,
    enabled: bool,
    p: Palette,
) -> Response {
    let font = egui::FontId::proportional(12.5);
    let text_col = if enabled { p.text_secondary } else { p.muted };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, text_col);
    let icon_w = if icon.is_some() { 18.0 } else { 0.0 };
    let desired = Vec2::new(galley.size().x + icon_w + 20.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(
        desired,
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let fill = if resp.hovered() && enabled {
        p.card_hover
    } else {
        p.card_bg
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(9),
        fill,
        Stroke::new(1.0_f32, p.hairline),
        StrokeKind::Inside,
    );

    let mut x = rect.left() + 10.0;
    if let Some(ic) = icon {
        let ir = Rect::from_center_size(Pos2::new(x + 6.0, rect.center().y), Vec2::splat(13.0));
        paint_icon(ui.painter(), ir, ic, text_col);
        x += 18.0;
    }
    ui.painter().galley(
        Pos2::new(x, rect.center().y - galley.size().y * 0.5),
        galley,
        text_col,
    );
    resp
}

/// Clean Apple/Linear-style segmented tab control.
pub fn segmented_tabs<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    items: &[(T, Icon, &str)],
    current: &mut T,
    p: Palette,
) {
    egui::Frame::NONE
        .fill(p.sidebar_bg)
        .stroke(Stroke::new(1.0_f32, p.hairline))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for &(val, ic, label) in items {
                    let active = *current == val;
                    let font = egui::FontId::proportional(12.5);
                    let fg = if active { p.text } else { p.muted };
                    let galley = ui
                        .painter()
                        .layout_no_wrap(label.to_string(), font, fg);
                    let desired = Vec2::new(galley.size().x + 34.0, 26.0);
                    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

                    if active {
                        ui.painter().rect(
                            rect,
                            CornerRadius::same(7),
                            p.card_bg,
                            Stroke::new(1.0_f32, p.hairline),
                            StrokeKind::Inside,
                        );
                    } else if resp.hovered() {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(7), p.card_hover);
                    }

                    let ir = Rect::from_center_size(
                        Pos2::new(rect.left() + 14.0, rect.center().y),
                        Vec2::splat(13.0),
                    );
                    paint_icon(ui.painter(), ir, ic, if active { p.accent } else { p.muted });
                    ui.painter().galley(
                        Pos2::new(rect.left() + 26.0, rect.center().y - galley.size().y * 0.5),
                        galley,
                        fg,
                    );
                    if resp.clicked() {
                        *current = val;
                    }
                }
            });
        });
}

/// Clean sidebar navigation row with leading vector icon and right-aligned pill counter.
#[allow(clippy::too_many_arguments)]
pub fn sidebar_row(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    count: usize,
    selected: bool,
    icon_color: Color32,
    badge_color: Color32,
    p: Palette,
) -> bool {
    let desired = Vec2::new(ui.available_width(), 34.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    let bg = if selected {
        p.accent_soft
    } else if resp.hovered() {
        p.card_hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, CornerRadius::same(9), bg);

    if selected {
        let indicator = Rect::from_min_size(
            Pos2::new(rect.left() + 2.0, rect.top() + 8.0),
            Vec2::new(3.0, rect.height() - 16.0),
        );
        ui.painter()
            .rect_filled(indicator, CornerRadius::same(2), p.accent);
    }

    let ir = Rect::from_center_size(
        Pos2::new(rect.left() + 18.0, rect.center().y),
        Vec2::splat(14.0),
    );
    paint_icon(
        ui.painter(),
        ir,
        icon,
        if selected { p.accent } else { icon_color },
    );

    ui.painter().text(
        Pos2::new(rect.left() + 34.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        if selected { p.text } else { p.text_secondary },
    );

    if count > 0 {
        let pill_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 18.0, rect.center().y),
            Vec2::new(24.0, 18.0),
        );
        ui.painter().rect_filled(
            pill_rect,
            CornerRadius::same(9),
            Palette::with_alpha(badge_color, 0.14),
        );
        ui.painter().text(
            pill_rect.center(),
            egui::Align2::CENTER_CENTER,
            count.to_string(),
            egui::FontId::proportional(11.0),
            badge_color,
        );
    }

    resp.clicked()
}

/// Compact soft tinted metadata chip (date, time, list, priority, source).
pub fn soft_badge(ui: &mut egui::Ui, icon: Option<Icon>, text: &str, color: Color32) {
    egui::Frame::NONE
        .fill(Palette::with_alpha(color, 0.13))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if let Some(ic) = icon {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(11.0), Sense::hover());
                    paint_icon(ui.painter(), r, ic, color);
                }
                ui.label(RichText::new(text).size(11.0).color(color));
            });
        });
}
