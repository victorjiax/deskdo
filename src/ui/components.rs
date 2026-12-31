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

/// Modern circular task checkbox with priority-colored ring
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

/// Primary accent button with optional leading vector icon (28px height for balanced form alignment).
pub fn accent_button(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    label: &str,
    p: Palette,
) -> Response {
    accent_button_sized(ui, icon, label, 28.0, 12.5, p)
}

/// Compact 26px accent button specifically tuned for the 44px unified top bar so it aligns
/// dead-center with `···`, Weather pill, and window controls (`— □ ✕`).
pub fn compact_accent_button(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    label: &str,
    p: Palette,
) -> Response {
    accent_button_sized(ui, icon, label, 26.0, 12.0, p)
}

fn accent_button_sized(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    label: &str,
    height: f32,
    font_size: f32,
    p: Palette,
) -> Response {
    let font = crate::theme::semibold_font(font_size);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, Color32::WHITE);
    let icon_w = if icon.is_some() { 16.0 } else { 0.0 };
    let pad_x = if height <= 26.5 { 10.0 } else { 11.0 };
    let desired = Vec2::new(galley.size().x + icon_w + pad_x * 2.0, height);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let bg = if resp.hovered() { p.accent_hover } else { p.accent };
    let radius = if height <= 26.5 { 8 } else { 9 };
    ui.painter().rect_filled(rect, CornerRadius::same(radius), bg);

    let mut x = rect.left() + pad_x;
    if let Some(ic) = icon {
        let ir = Rect::from_center_size(Pos2::new(x + 5.5, rect.center().y), Vec2::splat(12.5));
        paint_icon(ui.painter(), ir, ic, Color32::WHITE);
        x += icon_w;
    }
    ui.painter().galley(
        Pos2::new(x, rect.center().y - galley.size().y * 0.5),
        galley,
        Color32::WHITE,
    );
    resp
}

/// Subtle ghost/surface button with leading icon (28px height).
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
    let icon_w = if icon.is_some() { 16.0 } else { 0.0 };
    let desired = Vec2::new(galley.size().x + icon_w + 20.0, 28.0);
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
        CornerRadius::same(8),
        fill,
        Stroke::new(1.0_f32, if resp.hovered() && enabled { p.border } else { p.hairline }),
        StrokeKind::Inside,
    );

    let mut x = rect.left() + 10.0;
    if let Some(ic) = icon {
        let ir = Rect::from_center_size(Pos2::new(x + 5.5, rect.center().y), Vec2::splat(12.5));
        paint_icon(ui.painter(), ir, ic, text_col);
        x += icon_w;
    }
    ui.painter().galley(
        Pos2::new(x, rect.center().y - galley.size().y * 0.5),
        galley,
        text_col,
    );
    resp
}

/// Crisp 26px horizontal pill selector with pixel-centered text (eliminates egui label/button vertical drift).
/// Returns `true` when the active value changed.
pub fn pill_selector<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    items: &[(T, &str)],
    current: &mut T,
    p: Palette,
) -> bool {
    let mut changed = false;
    egui::Frame::NONE
        .fill(p.bg)
        .stroke(Stroke::new(1.0_f32, p.hairline))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for &(val, label) in items {
                    let active = *current == val;
                    let fg = if active { p.accent } else { p.text_secondary };
                    let galley = ui.painter().layout_no_wrap(
                        label.to_string(),
                        egui::FontId::proportional(11.5),
                        fg,
                    );
                    let desired = Vec2::new(galley.size().x + 16.0, 22.0);
                    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
                    if active {
                        ui.painter().rect(
                            rect,
                            CornerRadius::same(7),
                            p.accent_soft,
                            Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.35)),
                            StrokeKind::Inside,
                        );
                    } else if resp.hovered() {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(7), p.card_hover);
                    }
                    ui.painter().galley(
                        Pos2::new(
                            rect.center().x - galley.size().x * 0.5,
                            rect.center().y - galley.size().y * 0.5,
                        ),
                        galley,
                        fg,
                    );
                    if resp.clicked() && !active {
                        *current = val;
                        changed = true;
                    }
                }
            });
        });
    changed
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
    sidebar_row_resp(ui, icon, label, count, selected, icon_color, badge_color, p).clicked()
}

/// Same as `sidebar_row`, returning the `Response` for attaching leaf context menus.
#[allow(clippy::too_many_arguments)]
pub fn sidebar_row_resp(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    count: usize,
    selected: bool,
    icon_color: Color32,
    badge_color: Color32,
    p: Palette,
) -> Response {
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
        if selected {
            crate::theme::semibold_font(13.5)
        } else {
            egui::FontId::proportional(13.5)
        },
        if selected { p.text } else { p.text_secondary },
    );

    if count > 0 {
        let pill_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 18.0, rect.center().y),
            Vec2::new(24.0, 18.0),
        );
        let (pill_bg, pill_fg) = if selected {
            (p.accent, Color32::WHITE)
        } else {
            (Palette::with_alpha(badge_color, 0.16), badge_color)
        };
        ui.painter()
            .rect_filled(pill_rect, CornerRadius::same(9), pill_bg);
        ui.painter().text(
            pill_rect.center(),
            egui::Align2::CENTER_CENTER,
            count.to_string(),
            egui::FontId::proportional(11.5),
            pill_fg,
        );
    }

    resp
}

/// Deterministic vibrant color for a task list index.
pub fn list_dot_color(idx: usize, p: Palette) -> Color32 {
    const PALETTE: [Color32; 6] = [
        Color32::from_rgb(59, 130, 246),  // Blue
        Color32::from_rgb(16, 185, 129),  // Emerald
        Color32::from_rgb(245, 158, 11),  // Amber / Orange
        Color32::from_rgb(168, 85, 247),  // Purple
        Color32::from_rgb(236, 72, 153),  // Pink
        Color32::from_rgb(20, 184, 166),  // Teal
    ];
    let _ = p;
    PALETTE[idx % PALETTE.len()]
}

/// Task list sidebar row with colored indicator dot and right-aligned count pill.
pub fn sidebar_list_row_resp(
    ui: &mut egui::Ui,
    dot_color: Color32,
    label: &str,
    count: usize,
    selected: bool,
    p: Palette,
) -> Response {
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

    ui.painter()
        .circle_filled(Pos2::new(rect.left() + 17.0, rect.center().y), 4.0, dot_color);

    let max_text_w = (rect.width() - if count > 0 { 64.0 } else { 40.0 }).max(32.0);
    let mut clipped = label.to_string();
    let font = if selected {
        crate::theme::semibold_font(13.5)
    } else {
        egui::FontId::proportional(13.5)
    };
    let text_col = if selected { p.text } else { p.text_secondary };
    let galley = ui.painter().layout(clipped.clone(), font.clone(), text_col, max_text_w);
    if galley.rows.len() > 1 {
        let mut chars: Vec<char> = label.chars().collect();
        while chars.len() > 1 {
            chars.pop();
            clipped = format!("{}…", chars.iter().collect::<String>());
            if ui.painter().layout_no_wrap(clipped.clone(), font.clone(), text_col).size().x
                <= max_text_w
            {
                break;
            }
        }
    }
    let final_galley = ui.painter().layout_no_wrap(clipped, font, text_col);
    ui.painter().galley(
        Pos2::new(rect.left() + 31.0, rect.center().y - final_galley.size().y * 0.5),
        final_galley,
        text_col,
    );

    if count > 0 {
        let pill_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 17.0, rect.center().y),
            Vec2::new(24.0, 18.0),
        );
        ui.painter().rect_filled(
            pill_rect,
            CornerRadius::same(9),
            Palette::with_alpha(dot_color, 0.14),
        );
        ui.painter().text(
            pill_rect.center(),
            egui::Align2::CENTER_CENTER,
            count.to_string(),
            egui::FontId::proportional(11.5),
            dot_color,
        );
    }

    resp
}

/// Compact 40x38 collapsed-sidebar rail button showing an icon (or colored dot) + task-count badge.
#[allow(clippy::too_many_arguments)]
pub fn sidebar_rail_item(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    dot_color: Option<Color32>,
    count: usize,
    selected: bool,
    icon_color: Color32,
    badge_color: Color32,
    tooltip: &str,
    p: Palette,
) -> Response {
    let desired = Vec2::new(38.0, 38.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    let bg = if selected {
        p.accent_soft
    } else if resp.hovered() {
        p.card_hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, CornerRadius::same(10), bg);

    if selected {
        let ind = Rect::from_min_size(
            Pos2::new(rect.left() + 1.0, rect.top() + 9.0),
            Vec2::new(3.0, rect.height() - 18.0),
        );
        ui.painter().rect_filled(ind, CornerRadius::same(2), p.accent);
    }

    // Always keep icon/dot strictly centered so every item in the collapsed rail forms a straight vertical axis!
    let center = rect.center();
    if let Some(ic) = icon {
        let ir = Rect::from_center_size(center, Vec2::splat(16.0));
        paint_icon(ui.painter(), ir, ic, if selected { p.accent } else { icon_color });
    } else if let Some(dc) = dot_color {
        ui.painter().circle_filled(center, 5.0, dc);
    }

    if count > 0 {
        let count_str = if count > 99 {
            "99+".to_string()
        } else {
            count.to_string()
        };
        let pill_w = if count_str.len() >= 3 {
            22.0
        } else if count_str.len() == 2 {
            17.0
        } else {
            14.0
        };
        let pill = Rect::from_center_size(
            Pos2::new(rect.right() - pill_w * 0.5 - 1.0, rect.top() + 8.0),
            Vec2::new(pill_w, 13.0),
        );
        ui.painter().rect_filled(
            pill,
            CornerRadius::same(6),
            Palette::with_alpha(badge_color, 0.24),
        );
        ui.painter().text(
            pill.center(),
            egui::Align2::CENTER_CENTER,
            count_str,
            egui::FontId::proportional(9.0),
            badge_color,
        );
    }

    resp.on_hover_text(tooltip)
}

/// Soft, understated placeholder text matching the input's exact UI font size so empty-state hints
/// never overpower primary content.
#[inline]
pub fn soft_hint(text: &str, font_size: f32, p: Palette) -> RichText {
    RichText::new(text)
        .size(font_size)
        .color(Palette::with_alpha(p.muted, 0.45))
}

/// Modern Soft Pill Toggle Switch (Style A — user selected) with smooth animated thumb position.
/// Returns `true` when toggled.
pub fn pill_toggle_switch(ui: &mut egui::Ui, value: &mut bool, p: Palette) -> bool {
    let desired = Vec2::new(36.0, 20.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *value = !*value;
        changed = true;
        resp.mark_changed();
    }

    let t = ui.ctx().animate_bool_responsive(resp.id, *value);
    let off_track = if p.is_dark {
        Color32::from_rgba_unmultiplied(148, 163, 184, 72)
    } else {
        Color32::from_rgba_unmultiplied(100, 116, 139, 64)
    };
    let track_col = Color32::from_rgba_unmultiplied(
        (off_track.r() as f32 + (p.accent.r() as f32 - off_track.r() as f32) * t).round() as u8,
        (off_track.g() as f32 + (p.accent.g() as f32 - off_track.g() as f32) * t).round() as u8,
        (off_track.b() as f32 + (p.accent.b() as f32 - off_track.b() as f32) * t).round() as u8,
        (off_track.a() as f32 + (255.0 - off_track.a() as f32) * t).round() as u8,
    );
    let radius = (rect.height() * 0.5).round() as u8;
    ui.painter()
        .rect_filled(rect, CornerRadius::same(radius), track_col);
    if resp.hovered() {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(radius),
            Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.55)),
            StrokeKind::Inside,
        );
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let thumb_r = 7.5_f32;
    let x_off = rect.left() + 2.5 + thumb_r;
    let x_on = rect.right() - 2.5 - thumb_r;
    let thumb_center = Pos2::new(x_off + (x_on - x_off) * t, rect.center().y);
    let thumb_col = if *value {
        Color32::WHITE
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 232)
    };
    ui.painter()
        .circle_filled(thumb_center + Vec2::new(0.0, 0.6), thumb_r, Color32::from_black_alpha(28));
    ui.painter().circle_filled(thumb_center, thumb_r, thumb_col);
    changed
}

/// Full-width toggle row: crisp label on the left, modern Soft Pill Toggle Switch on the right.
/// Clicking either the switch or the label toggles the value!
pub fn toggle_switch_row(
    ui: &mut egui::Ui,
    value: &mut bool,
    label: &str,
    p: Palette,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.set_min_height(26.0);
        let lbl_col = if *value { p.text } else { p.text_secondary };
        if ui
            .add(
                egui::Label::new(RichText::new(label).size(12.5).color(lbl_col))
                    .sense(Sense::click()),
            )
            .clicked()
        {
            *value = !*value;
            changed = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if pill_toggle_switch(ui, value, p) {
                changed = true;
            }
        });
    });
    changed
}

/// Curated 8-color calendar source palette for customizing Google Calendars & ICS feeds.
pub const CALENDAR_SOURCE_SWATCHES: &[(&str, &str)] = &[
    ("#10B981", "翡翠绿 / Emerald"),
    ("#0EA5E9", "晴空蓝 / Ocean"),
    ("#6366F1", "靛蓝 / Indigo"),
    ("#8B5CF6", "紫罗兰 / Violet"),
    ("#F59E0B", "琥珀橙 / Amber"),
    ("#F43F5E", "珊瑚红 / Coral"),
    ("#EC4899", "玫瑰粉 / Rose"),
    ("#64748B", "石板灰 / Slate"),
];

/// Clean egui 0.32+ helper rendering a popup anchored below `resp` controlled by `Popup::toggle_id`/`close_id`.
pub fn show_popup_below(
    ui: &egui::Ui,
    popup_id: egui::Id,
    resp: &Response,
    close_behavior: egui::PopupCloseBehavior,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Popup::new(popup_id, ui.ctx().clone(), resp, ui.layer_id())
        .open_memory(None)
        .close_behavior(close_behavior)
        .show(add_contents);
}

/// Clickable color swatch dot that opens a compact 8-color picker popup (with optional Reset).
/// Returns `Some(Some("#HEX"))` when a color is picked, `Some(None)` when reset to default, or `None`.
pub fn calendar_color_picker_dot(
    ui: &mut egui::Ui,
    id_salt: &str,
    current_hex: &str,
    has_override: bool,
    is_zh: bool,
    p: Palette,
) -> Option<Option<String>> {
    let popup_id = ui.make_persistent_id(("deskdo_cal_color_picker", id_salt));
    let cur_col = crate::theme::parse_hex_color(current_hex);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
    if resp.hovered() {
        ui.painter().circle_filled(
            rect.center(),
            8.5,
            Palette::with_alpha(cur_col, 0.24),
        );
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    ui.painter().circle_filled(rect.center(), 5.5, cur_col);
    let resp = resp.on_hover_text(if is_zh {
        "点击自定义该日历来源颜色"
    } else {
        "Click to customize calendar color"
    });
    if resp.clicked() {
        egui::Popup::toggle_id(ui.ctx(), popup_id);
    }

    let mut result: Option<Option<String>> = None;
    let mut should_close = false;
    show_popup_below(
        ui,
        popup_id,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(160.0);
            ui.label(
                RichText::new(if is_zh { "选择日历颜色" } else { "Calendar Color" })
                    .size(12.0)
                    .color(p.muted),
            );
            ui.add_space(4.0);
            for row in CALENDAR_SOURCE_SWATCHES.chunks(4) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for &(hex, tip) in row {
                        let col = crate::theme::parse_hex_color(hex);
                        let active = current_hex.eq_ignore_ascii_case(hex);
                        let (sr, sresp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                        ui.painter().circle_filled(sr.center(), 8.5, col);
                        if active {
                            ui.painter().circle_stroke(
                                sr.center(),
                                10.5,
                                Stroke::new(1.6_f32, Palette::with_alpha(col, 0.90)),
                            );
                        } else if sresp.hovered() {
                            ui.painter().circle_stroke(
                                sr.center(),
                                10.0,
                                Stroke::new(1.2_f32, Palette::with_alpha(col, 0.55)),
                            );
                        }
                        if sresp.on_hover_text(tip).clicked() {
                            result = Some(Some(hex.to_string()));
                            should_close = true;
                        }
                    }
                });
                ui.add_space(4.0);
            }
            if has_override
                && compact_chip_button(
                    ui,
                    None,
                    if is_zh { "恢复默认颜色" } else { "Reset default" },
                    22.0,
                    11.5,
                    p.sidebar_bg,
                    p.card_hover,
                    p.text_secondary,
                    Stroke::new(1.0_f32, p.hairline),
                )
                .clicked()
            {
                result = Some(None);
                should_close = true;
            }
        },
    );
    if should_close {
        egui::Popup::close_id(ui.ctx(), popup_id);
    }
    result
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
                ui.label(RichText::new(text).size(11.5).color(color));
            });
        });
}

/// Returns true when the pointer is currently inside the 8-direction borderless resize rim.
/// Used to prevent window-move drag from conflicting with edge/corner resizing.
pub fn is_in_borderless_resize_zone(wctx: &egui::Context, locked: bool) -> bool {
    if locked {
        return false;
    }
    let Some(pos) = wctx.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos())) else {
        return false;
    };
    let rect = wctx.screen_rect();
    let edge = 6.0_f32;
    let corner = 12.0_f32;
    pos.x <= rect.left() + edge
        || pos.x >= rect.right() - edge
        || pos.y <= rect.top() + edge
        || pos.y >= rect.bottom() - edge
        || (pos.x >= rect.right() - corner && pos.y >= rect.bottom() - corner)
        || (pos.x <= rect.left() + corner && pos.y >= rect.bottom() - corner)
        || (pos.x >= rect.right() - corner && pos.y <= rect.top() + corner)
        || (pos.x <= rect.left() + corner && pos.y <= rect.top() + corner)
}

/// Processes widget dragging reliably across Windows (direct physical-pixel Win32 cursor anchor
/// with optional zero-RAM magnetic snap to the peer widget & screen edges, Alt to bypass)
/// and Linux/macOS (`ViewportCommand::StartDrag`).
pub fn drive_widget_drag(
    wctx: &egui::Context,
    window_title: &str,
    other_window_title: Option<&str>,
    snap_enabled: bool,
    locked: bool,
    drag_trigger: bool,
    anchor: &mut Option<(i32, i32, i32, i32)>,
) -> crate::platform::SnapFeedback {
    use crate::platform::SnapFeedback;

    if locked {
        *anchor = None;
        return SnapFeedback::default();
    }

    if cfg!(windows) {
        if drag_trigger && anchor.is_none() && !is_in_borderless_resize_zone(wctx, locked) {
            if let Some(a) = crate::platform::begin_widget_drag_anchor(window_title) {
                tracing::info!("Started dragging widget '{}' from ({}, {})", window_title, a.2, a.3);
                *anchor = Some(a);
            }
        }
        if let Some((cx0, cy0, wx0, wy0)) = *anchor {
            let fb = crate::platform::update_widget_drag_anchor(
                window_title,
                other_window_title,
                snap_enabled,
                cx0,
                cy0,
                wx0,
                wy0,
            );
            if fb.active {
                wctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                wctx.request_repaint();
                return fb;
            } else {
                *anchor = None;
            }
        }
    } else if drag_trigger && !is_in_borderless_resize_zone(wctx, locked) {
        wctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    SnapFeedback::default()
}

/// Paints subtle 2.5px accent edge indicators along snapped borders while dragging a desktop widget.
pub fn paint_widget_snap_edge_highlights(
    wctx: &egui::Context,
    snap: crate::platform::SnapFeedback,
    p: Palette,
) {
    if !snap.active || (snap.snap_x_edge == 0 && snap.snap_y_edge == 0) {
        return;
    }
    let rect = wctx.screen_rect().shrink(1.5);
    let col = if snap.snapped_to_other_widget {
        p.accent
    } else {
        Palette::with_alpha(p.accent, 0.65)
    };
    let painter = wctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("deskdo_widget_snap_edges"),
    ));
    let stroke = Stroke::new(2.5_f32, col);
    if snap.snap_x_edge < 0 {
        painter.line_segment(
            [
                Pos2::new(rect.left(), rect.top() + 18.0),
                Pos2::new(rect.left(), rect.bottom() - 18.0),
            ],
            stroke,
        );
    } else if snap.snap_x_edge > 0 {
        painter.line_segment(
            [
                Pos2::new(rect.right(), rect.top() + 18.0),
                Pos2::new(rect.right(), rect.bottom() - 18.0),
            ],
            stroke,
        );
    }
    if snap.snap_y_edge < 0 {
        painter.line_segment(
            [
                Pos2::new(rect.left() + 18.0, rect.top()),
                Pos2::new(rect.right() - 18.0, rect.top()),
            ],
            stroke,
        );
    } else if snap.snap_y_edge > 0 {
        painter.line_segment(
            [
                Pos2::new(rect.left() + 18.0, rect.bottom()),
                Pos2::new(rect.right() - 18.0, rect.bottom()),
            ],
            stroke,
        );
    }
}

/// Sleek ephemeral HUD shown ONLY while moving or resizing a desktop widget (and briefly after release).
/// Displays live logical dimensions (`W × H`), minimum-size hint, a 1-click session toggle for
/// two-widget magnetic snap alignment (not a Settings item), and optional 1-click peer height match.
#[allow(clippy::too_many_arguments)]
pub fn render_widget_resize_move_hud(
    wctx: &egui::Context,
    id_salt: &str,
    size: [f32; 2],
    min_size: [f32; 2],
    is_dragging: bool,
    snap_fb: crate::platform::SnapFeedback,
    peer_enabled: bool,
    snap_enabled: &mut bool,
    hud_until: &mut Option<std::time::Instant>,
    is_zh: bool,
    p: Palette,
) -> bool {
    let mut match_height_clicked = false;
    let now = std::time::Instant::now();
    if is_dragging {
        *hud_until = Some(now + std::time::Duration::from_millis(2400));
    }
    let show = is_dragging || hud_until.is_some_and(|until| now < until);
    if !show {
        *hud_until = None;
        return false;
    }

    if let Some(until) = *hud_until {
        if let Some(rem) = until.checked_duration_since(now) {
            wctx.request_repaint_after(rem.min(std::time::Duration::from_millis(250)));
        }
    }

    let w_i = size[0].round() as i32;
    let h_i = size[1].round() as i32;
    let at_min = size[0] <= min_size[0] + 2.0 || size[1] <= min_size[1] + 2.0;

    let screen = wctx.screen_rect();
    let max_w = (screen.width() - 20.0).max(200.0);
    let area_resp = egui::Area::new(egui::Id::new(("deskdo_widget_hud", id_salt)))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 10.0))
        .show(wctx, |ui| {
            egui::Frame::NONE
                .fill(Palette::with_alpha(p.card_bg, 0.96))
                .stroke(Stroke::new(
                    1.0_f32,
                    if snap_fb.snapped_to_other_widget {
                        p.accent
                    } else {
                        p.border
                    },
                ))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(9, 5))
                .show(ui, |ui| {
                    ui.set_max_width(max_w);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.spacing_mut().item_spacing.y = 3.0;

                        // 1. Live status / dimensions text
                        let status_text = if is_dragging {
                            if snap_fb.alt_bypassed {
                                if is_zh {
                                    "自由移动中（按住 Alt）".to_string()
                                } else {
                                    "Free move (Alt held)".to_string()
                                }
                            } else if snap_fb.snapped_to_other_widget {
                                if is_zh {
                                    "已对齐另一插件 · Alt 自由移动".to_string()
                                } else {
                                    "Snapped to peer · Alt free".to_string()
                                }
                            } else if *snap_enabled {
                                if is_zh {
                                    format!("{w_i}×{h_i} · 按住 Alt 不对齐")
                                } else {
                                    format!("{w_i}×{h_i} · Hold Alt free")
                                }
                            } else if is_zh {
                                format!("{w_i}×{h_i} · 自由移动")
                            } else {
                                format!("{w_i}×{h_i} · Free move")
                            }
                        } else if at_min {
                            if is_zh {
                                format!("{w_i}×{h_i} (最小)")
                            } else {
                                format!("{w_i}×{h_i} (min)")
                            }
                        } else {
                            format!("{w_i}×{h_i}")
                        };
                        ui.label(
                            RichText::new(status_text)
                                .size(11.5)
                                .strong()
                                .color(if snap_fb.snapped_to_other_widget {
                                    p.accent
                                } else {
                                    p.text
                                }),
                        );

                        // 2. When not mid-drag, allow 1-click toggle of alignment & peer height match right inside the ephemeral HUD!
                        if !is_dragging {
                            let snap_lbl = if *snap_enabled {
                                if is_zh { "移动对齐: 开" } else { "Snap: On" }
                            } else if is_zh {
                                "移动对齐: 关"
                            } else {
                                "Snap: Off"
                            };
                            if compact_chip_button(
                                ui,
                                None,
                                snap_lbl,
                                20.0,
                                10.0,
                                if *snap_enabled {
                                    p.accent_soft
                                } else {
                                    p.sidebar_bg
                                },
                                p.card_hover,
                                if *snap_enabled {
                                    p.accent
                                } else {
                                    p.text_secondary
                                },
                                Stroke::new(
                                    1.0_f32,
                                    if *snap_enabled {
                                        Palette::with_alpha(p.accent, 0.40)
                                    } else {
                                        p.hairline
                                    },
                                ),
                            )
                            .on_hover_text(if is_zh {
                                "开启后拖动两个插件时自动磁吸对齐（拖动时按住 Alt 可临时取消）"
                            } else {
                                "Magnetically snap the two desktop widgets when moving (hold Alt to bypass)"
                            })
                            .clicked()
                            {
                                *snap_enabled = !*snap_enabled;
                                *hud_until = Some(now + std::time::Duration::from_millis(2400));
                            }

                            if peer_enabled && cfg!(windows) {
                                let mh_lbl = if is_zh { "等高对齐" } else { "Match H" };
                                if compact_chip_button(
                                    ui,
                                    None,
                                    mh_lbl,
                                    20.0,
                                    10.0,
                                    p.sidebar_bg,
                                    p.card_hover,
                                    p.text_secondary,
                                    Stroke::new(1.0_f32, p.hairline),
                                )
                                .on_hover_text(if is_zh {
                                    "与另一桌面插件对齐顶部与高度"
                                } else {
                                    "Match top edge & height with the other widget"
                                })
                                .clicked()
                                {
                                    match_height_clicked = true;
                                    *hud_until = Some(now + std::time::Duration::from_millis(2200));
                                }
                            }
                        }
                    });
                });
        });

    if area_resp.response.hovered() {
        *hud_until = Some(now + std::time::Duration::from_millis(1800));
    }

    match_height_clicked
}

/// Enables smooth 8-direction edge & corner resizing on borderless (`with_decorations(false)`)
/// desktop widgets via `ViewportCommand::BeginResize`, plus draws a subtle bottom-right resize
/// grip when unlocked so users immediately see the widget is resizable.
pub fn handle_borderless_window_resize(
    wctx: &egui::Context,
    ui: &egui::Ui,
    locked: bool,
    p: Palette,
) {
    if locked {
        return;
    }
    let rect = wctx.screen_rect();
    let edge = 6.0_f32;
    let corner = 12.0_f32;

    // Draw subtle bottom-right diagonal resize grip (2 crisp hairlines)
    let br = rect.right_bottom();
    let grip_col = Palette::with_alpha(p.muted, 0.45);
    let painter = wctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        ui.id().with("resize_grip_paint"),
    ));
    painter.line_segment(
        [Pos2::new(br.x - 11.0, br.y - 3.0), Pos2::new(br.x - 3.0, br.y - 11.0)],
        Stroke::new(1.2_f32, grip_col),
    );
    painter.line_segment(
        [Pos2::new(br.x - 6.5, br.y - 3.0), Pos2::new(br.x - 3.0, br.y - 6.5)],
        Stroke::new(1.2_f32, grip_col),
    );

    let Some(pos) = wctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };

    let on_left = pos.x <= rect.left() + edge;
    let on_right = pos.x >= rect.right() - edge;
    let on_top = pos.y <= rect.top() + edge;
    let on_bottom = pos.y >= rect.bottom() - edge;

    let in_br_corner = pos.x >= rect.right() - corner && pos.y >= rect.bottom() - corner;
    let in_bl_corner = pos.x <= rect.left() + corner && pos.y >= rect.bottom() - corner;
    let in_tr_corner = pos.x >= rect.right() - corner && pos.y <= rect.top() + corner;
    let in_tl_corner = pos.x <= rect.left() + corner && pos.y <= rect.top() + corner;

    let dir = if in_br_corner {
        Some((egui::ResizeDirection::SouthEast, egui::CursorIcon::ResizeNwSe))
    } else if in_bl_corner {
        Some((egui::ResizeDirection::SouthWest, egui::CursorIcon::ResizeNeSw))
    } else if in_tr_corner {
        Some((egui::ResizeDirection::NorthEast, egui::CursorIcon::ResizeNeSw))
    } else if in_tl_corner {
        Some((egui::ResizeDirection::NorthWest, egui::CursorIcon::ResizeNwSe))
    } else if on_right {
        Some((egui::ResizeDirection::East, egui::CursorIcon::ResizeHorizontal))
    } else if on_left {
        Some((egui::ResizeDirection::West, egui::CursorIcon::ResizeHorizontal))
    } else if on_bottom {
        Some((egui::ResizeDirection::South, egui::CursorIcon::ResizeVertical))
    } else if on_top {
        Some((egui::ResizeDirection::North, egui::CursorIcon::ResizeVertical))
    } else {
        None
    };

    if let Some((resize_dir, cursor)) = dir {
        wctx.set_cursor_icon(cursor);
        if wctx.input(|i| i.pointer.primary_pressed()) {
            wctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(resize_dir));
        }
    }
}

/// Snaps scaled font sizes onto clean 1px integer buckets to keep the egui GPU glyph atlas
/// compact and prevent memory growth when adjusting widget font scales.
#[inline]
pub fn discrete_font_size(raw: f32) -> f32 {
    raw.round().clamp(10.0, 22.0)
}

/// Refined Linear / Things 3 empty state card with centered vector icon badge.
pub fn empty_state_card(
    ui: &mut egui::Ui,
    icon: Icon,
    title: &str,
    subtitle: &str,
    p: Palette,
) {
    ui.add_space(18.0);
    egui::Frame::NONE
        .fill(Palette::with_alpha(p.card_bg, 0.65))
        .stroke(Stroke::new(1.0_f32, p.hairline))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(24, 26))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                let (badge_rect, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                ui.painter()
                    .circle_filled(badge_rect.center(), 20.0, p.accent_soft);
                let icon_rect = Rect::from_center_size(badge_rect.center(), Vec2::splat(18.0));
                paint_icon(ui.painter(), icon_rect, icon, p.accent);
                ui.add_space(8.0);
                ui.label(RichText::new(title).size(14.5).strong().color(p.text));
                ui.add_space(3.0);
                ui.label(RichText::new(subtitle).size(12.0).color(p.muted));
            });
        });
}

/// Crisp Linear-style section divider with colored indicator dot and count pill.
pub fn section_group_header(
    ui: &mut egui::Ui,
    title: &str,
    count: usize,
    color: Color32,
    p: Palette,
) {
    ui.horizontal(|ui| {
        let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
        ui.painter().circle_filled(dot.center(), 3.2, color);
        ui.label(RichText::new(title).size(12.0).strong().color(color));
        egui::Frame::NONE
            .fill(Palette::with_alpha(color, 0.14))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(6, 1))
            .show(ui, |ui| {
                ui.label(RichText::new(count.to_string()).size(11.5).strong().color(color));
            });
        ui.add_space(4.0);
        let avail = ui.available_width().max(12.0);
        let (line, _) = ui.allocate_exact_size(Vec2::new(avail, 1.0), Sense::hover());
        ui.painter().rect_filled(line, CornerRadius::ZERO, p.hairline);
    });
}

/// Exact-height pill chip button so `< [今] >`, date chips, and time chips stay pixel-aligned
/// with adjacent `icon_button` controls regardless of egui horizontal row-height expansion.
#[allow(clippy::too_many_arguments)]
pub fn compact_chip_button(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    label: &str,
    height: f32,
    font_size: f32,
    fill: Color32,
    hover_fill: Color32,
    fg: Color32,
    stroke: Stroke,
) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), egui::FontId::proportional(font_size), fg);
    let icon_w = if icon.is_some() { 15.0 } else { 0.0 };
    let pad_x = if label.chars().count() <= 2 && icon.is_none() {
        7.0
    } else {
        8.0
    };
    let w = (pad_x * 2.0 + icon_w + galley.size().x).max(height);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, height), Sense::click());
    let bg = if resp.hovered() { hover_fill } else { fill };
    ui.painter()
        .rect(rect, CornerRadius::same(7), bg, stroke, StrokeKind::Inside);

    let mut cur_x = rect.left() + pad_x;
    if let Some(ic) = icon {
        let ir = Rect::from_center_size(Pos2::new(cur_x + 5.5, rect.center().y), Vec2::splat(11.5));
        paint_icon(ui.painter(), ir, ic, fg);
        cur_x += icon_w;
    }
    let text_x = if icon.is_none() {
        rect.center().x - galley.size().x * 0.5
    } else {
        cur_x
    };
    ui.painter().galley(
        Pos2::new(text_x, rect.center().y - galley.size().y * 0.5),
        galley,
        fg,
    );
    resp
}

/// Reusable popup mini-calendar Date Picker supporting arbitrary years/months (2020..2099),
/// quick Today/Tomorrow buttons, direct `YYYY-MM-DD` entry, and optional Clear (`无日期`).
/// Returns `true` when `*date` changed.
pub fn date_picker_popup_button(
    ui: &mut egui::Ui,
    id_salt: &str,
    date: &mut Option<chrono::NaiveDate>,
    allow_clear: bool,
    is_zh: bool,
    p: Palette,
) -> bool {
    use chrono::{Datelike, Duration, Local, NaiveDate};

    let today = Local::now().date_naive();
    let popup_id = ui.make_persistent_id(("deskdo_date_picker", id_salt));
    let month_id = ui.make_persistent_id(("deskdo_date_picker_ym", id_salt));
    let input_id = ui.make_persistent_id(("deskdo_date_picker_txt", id_salt));

    let label = match *date {
        Some(d) if d == today => {
            if is_zh {
                "今天".to_string()
            } else {
                "Today".to_string()
            }
        }
        Some(d) if d == today + Duration::days(1) => {
            if is_zh {
                "明天".to_string()
            } else {
                "Tomorrow".to_string()
            }
        }
        Some(d) => d.format("%Y-%m-%d").to_string(),
        None => {
            if is_zh {
                "日期选择".to_string()
            } else {
                "Pick Date".to_string()
            }
        }
    };
    let active = date.is_some();
    let btn = compact_chip_button(
        ui,
        Some(Icon::Calendar),
        &label,
        24.0,
        11.5,
        if active { p.accent_soft } else { p.card_bg },
        if active {
            Palette::with_alpha(p.accent, 0.22)
        } else {
            p.card_hover
        },
        if active { p.accent } else { p.text_secondary },
        Stroke::new(1.0_f32, if active { p.accent } else { p.hairline }),
    );
    if btn.clicked() {
        let base = date.unwrap_or(today);
        ui.memory_mut(|m| {
            m.data.insert_temp(month_id, (base.year(), base.month()));
            m.data.insert_temp(
                input_id,
                date.map(|d| d.format("%Y-%m-%d").to_string())
                    .unwrap_or_default(),
            );
        });
        egui::Popup::toggle_id(ui.ctx(), popup_id);
    }

    let mut changed = false;
    let mut should_close = false;
    show_popup_below(
        ui,
        popup_id,
        &btn,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(236.0);
            ui.set_max_width(248.0);
            let (mut yr, mut mo) = ui.memory(|m| {
                m.data
                    .get_temp::<(i32, u32)>(month_id)
                    .unwrap_or_else(|| {
                        let b = date.unwrap_or(today);
                        (b.year(), b.month())
                    })
            });

            // Quick Today / Tomorrow / Clear row
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if compact_chip_button(
                    ui,
                    None,
                    if is_zh { "今天" } else { "Today" },
                    22.0,
                    11.0,
                    p.accent_soft,
                    Palette::with_alpha(p.accent, 0.24),
                    p.accent,
                    Stroke::NONE,
                )
                .clicked()
                {
                    *date = Some(today);
                    changed = true;
                    should_close = true;
                }
                if compact_chip_button(
                    ui,
                    None,
                    if is_zh { "明天" } else { "Tmr" },
                    22.0,
                    11.0,
                    p.card_bg,
                    p.card_hover,
                    p.text_secondary,
                    Stroke::new(1.0_f32, p.hairline),
                )
                .clicked()
                {
                    *date = Some(today + Duration::days(1));
                    changed = true;
                    should_close = true;
                }
                if allow_clear
                    && compact_chip_button(
                        ui,
                        None,
                        if is_zh { "无日期" } else { "No Date" },
                        22.0,
                        11.0,
                        p.card_bg,
                        p.card_hover,
                        p.muted,
                        Stroke::new(1.0_f32, p.hairline),
                    )
                    .clicked()
                {
                    *date = None;
                    changed = true;
                    should_close = true;
                }
            });

            ui.add_space(6.0);
            // Year & Month navigation row (supports jumping across years effortlessly!)
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                if compact_chip_button(
                    ui,
                    None,
                    "«",
                    22.0,
                    11.5,
                    p.card_bg,
                    p.card_hover,
                    p.muted,
                    Stroke::NONE,
                )
                .on_hover_text(if is_zh { "上一年" } else { "Prev Year" })
                .clicked()
                {
                    yr = (yr - 1).max(2020);
                }
                if icon_button(
                    ui,
                    Icon::ChevronLeft,
                    22.0,
                    p.text_secondary,
                    p.card_hover,
                    if is_zh { "上一月" } else { "Prev Month" },
                )
                .clicked()
                {
                    if mo == 1 {
                        mo = 12;
                        yr = (yr - 1).max(2020);
                    } else {
                        mo -= 1;
                    }
                }
                let ym_label = if is_zh {
                    format!("{yr}年{mo:02}月")
                } else {
                    format!("{yr}-{mo:02}")
                };
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if compact_chip_button(
                        ui,
                        None,
                        "»",
                        22.0,
                        11.5,
                        p.card_bg,
                        p.card_hover,
                        p.muted,
                        Stroke::NONE,
                    )
                    .on_hover_text(if is_zh { "下一年" } else { "Next Year" })
                    .clicked()
                    {
                        yr = (yr + 1).min(2099);
                    }
                    if icon_button(
                        ui,
                        Icon::ChevronRight,
                        22.0,
                        p.text_secondary,
                        p.card_hover,
                        if is_zh { "下一月" } else { "Next Month" },
                    )
                    .clicked()
                    {
                        if mo == 12 {
                            mo = 1;
                            yr = (yr + 1).min(2099);
                        } else {
                            mo += 1;
                        }
                    }
                    ui.label(RichText::new(ym_label).size(12.0).strong().color(p.text));
                });
            });
            ui.memory_mut(|m| m.data.insert_temp(month_id, (yr, mo)));

            ui.add_space(4.0);
            // Weekday headers (Monday first)
            let wds = if is_zh {
                ["一", "二", "三", "四", "五", "六", "日"]
            } else {
                ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
            };
            let cell_w = 30.0_f32;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for wd in wds {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(cell_w, 16.0), Sense::hover());
                    ui.painter().text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        wd,
                        egui::FontId::proportional(10.5),
                        p.muted,
                    );
                }
            });

            // 6-row mini calendar grid
            let first = NaiveDate::from_ymd_opt(yr, mo, 1).unwrap_or(today);
            let lead = first.weekday().num_days_from_monday() as i64;
            let start = first - Duration::days(lead);
            for week in 0..6 {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for dow in 0..7 {
                        let d = start + Duration::days(week * 7 + dow);
                        let in_month = d.month() == mo;
                        let is_sel = *date == Some(d);
                        let is_today = d == today;
                        let (r, resp) =
                            ui.allocate_exact_size(Vec2::new(cell_w, 24.0), Sense::click());
                        if is_sel {
                            ui.painter().rect_filled(r, CornerRadius::same(7), p.accent);
                        } else if resp.hovered() {
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(7), p.card_hover);
                        } else if is_today {
                            ui.painter().rect(
                                r,
                                CornerRadius::same(7),
                                p.accent_soft,
                                Stroke::new(1.0_f32, p.accent),
                                StrokeKind::Inside,
                            );
                        }
                        let col = if is_sel {
                            Color32::WHITE
                        } else if is_today {
                            p.accent
                        } else if in_month {
                            p.text
                        } else {
                            p.muted
                        };
                        ui.painter().text(
                            r.center(),
                            egui::Align2::CENTER_CENTER,
                            d.day().to_string(),
                            egui::FontId::proportional(11.5),
                            col,
                        );
                        if resp.clicked() {
                            *date = Some(d);
                            changed = true;
                            should_close = true;
                        }
                    }
                });
            }

            ui.add_space(5.0);
            // Direct YYYY-MM-DD input for instant far-future jumping
            let mut txt = ui
                .memory(|m| m.data.get_temp::<String>(input_id))
                .unwrap_or_default();
            ui.horizontal(|ui| {
                let r = ui.add(
                    egui::TextEdit::singleline(&mut txt)
                        .desired_width(142.0)
                        .hint_text(soft_hint("YYYY-MM-DD", 11.5, p)),
                );
                let apply = (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    || compact_chip_button(
                        ui,
                        None,
                        if is_zh { "确定" } else { "Set" },
                        22.0,
                        11.0,
                        p.accent_soft,
                        Palette::with_alpha(p.accent, 0.24),
                        p.accent,
                        Stroke::NONE,
                    )
                    .clicked();
                if apply {
                    let t = txt.trim();
                    if t.is_empty() && allow_clear {
                        *date = None;
                        changed = true;
                        should_close = true;
                    } else if let Ok(parsed) = NaiveDate::parse_from_str(t, "%Y-%m-%d")
                        .or_else(|_| NaiveDate::parse_from_str(t, "%Y/%m/%d"))
                    {
                        *date = Some(parsed);
                        changed = true;
                        should_close = true;
                    }
                }
            });
            ui.memory_mut(|m| m.data.insert_temp(input_id, txt));
        },
    );
    if should_close {
        egui::Popup::close_id(ui.ctx(), popup_id);
    }
    changed
}

/// Reusable popup Time Picker offering Current Time (`当前时间`), Hour/Minute grid,
/// direct `HH:MM` input, and Clear (`不设时间` / `全天日程`).
/// Returns `true` when `*time` changed.
pub fn time_picker_popup_button(
    ui: &mut egui::Ui,
    id_salt: &str,
    time: &mut Option<chrono::NaiveTime>,
    clear_label: &str,
    is_zh: bool,
    p: Palette,
) -> bool {
    use chrono::{Local, NaiveTime, Timelike};

    let popup_id = ui.make_persistent_id(("deskdo_time_picker", id_salt));
    let input_id = ui.make_persistent_id(("deskdo_time_picker_txt", id_salt));

    let label = match *time {
        Some(t) => t.format("%H:%M").to_string(),
        None => {
            if is_zh {
                "时间选择".to_string()
            } else {
                "Pick Time".to_string()
            }
        }
    };
    let active = time.is_some();
    let btn = compact_chip_button(
        ui,
        Some(Icon::Clock),
        &label,
        24.0,
        12.0,
        if active {
            Palette::with_alpha(p.warning, 0.14)
        } else {
            p.card_bg
        },
        if active {
            Palette::with_alpha(p.warning, 0.24)
        } else {
            p.card_hover
        },
        if active { p.warning } else { p.text_secondary },
        Stroke::new(1.0_f32, if active { p.warning } else { p.hairline }),
    );
    if btn.clicked() {
        ui.memory_mut(|m| {
            m.data.insert_temp(
                input_id,
                time.map(|t| t.format("%H:%M").to_string())
                    .unwrap_or_default(),
            );
        });
        egui::Popup::toggle_id(ui.ctx(), popup_id);
    }

    let mut changed = false;
    let mut should_close = false;
    show_popup_below(
        ui,
        popup_id,
        &btn,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(226.0);
            ui.set_max_width(240.0);
            let now_t = Local::now().time();
            let now_hm = NaiveTime::from_hms_opt(now_t.hour(), now_t.minute(), 0).unwrap_or(now_t);

            // Top row: Current Time + Clear
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let now_lbl = if is_zh {
                    format!("当前时间 ({})", now_hm.format("%H:%M"))
                } else {
                    format!("Now ({})", now_hm.format("%H:%M"))
                };
                if compact_chip_button(
                    ui,
                    None,
                    &now_lbl,
                    22.0,
                    11.0,
                    p.accent_soft,
                    Palette::with_alpha(p.accent, 0.24),
                    p.accent,
                    Stroke::NONE,
                )
                .clicked()
                {
                    *time = Some(now_hm);
                    changed = true;
                    should_close = true;
                }
                if compact_chip_button(
                    ui,
                    None,
                    clear_label,
                    22.0,
                    11.0,
                    p.card_bg,
                    p.card_hover,
                    p.muted,
                    Stroke::new(1.0_f32, p.hairline),
                )
                .clicked()
                {
                    *time = None;
                    changed = true;
                    should_close = true;
                }
            });

            ui.add_space(6.0);
            let cur_h = time.map(|t| t.hour()).unwrap_or_else(|| now_hm.hour());
            let cur_m = time.map(|t| t.minute()).unwrap_or(0);

            ui.label(
                RichText::new(if is_zh { "小时" } else { "Hour" })
                    .size(11.5)
                    .color(p.muted),
            );
            for row in 0..4 {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    for col in 0..6 {
                        let h = row * 6 + col;
                        let sel = time.is_some() && cur_h == h;
                        if compact_chip_button(
                            ui,
                            None,
                            &format!("{h:02}"),
                            21.0,
                            11.0,
                            if sel { p.accent } else { p.card_bg },
                            if sel { p.accent } else { p.card_hover },
                            if sel { Color32::WHITE } else { p.text },
                            Stroke::NONE,
                        )
                        .clicked()
                        {
                            if let Some(nt) = NaiveTime::from_hms_opt(h, cur_m, 0) {
                                *time = Some(nt);
                                ui.memory_mut(|m| {
                                    m.data.insert_temp(input_id, nt.format("%H:%M").to_string())
                                });
                                changed = true;
                            }
                        }
                    }
                });
            }

            ui.add_space(4.0);
            ui.label(
                RichText::new(if is_zh { "分钟" } else { "Minute" })
                    .size(11.5)
                    .color(p.muted),
            );
            for row in 0..2 {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    for col in 0..6 {
                        let min = (row * 6 + col) * 5;
                        let sel = time.is_some() && cur_m == min;
                        if compact_chip_button(
                            ui,
                            None,
                            &format!("{min:02}"),
                            21.0,
                            11.0,
                            if sel { p.accent } else { p.card_bg },
                            if sel { p.accent } else { p.card_hover },
                            if sel { Color32::WHITE } else { p.text },
                            Stroke::NONE,
                        )
                        .clicked()
                        {
                            if let Some(nt) = NaiveTime::from_hms_opt(cur_h, min, 0) {
                                *time = Some(nt);
                                ui.memory_mut(|m| {
                                    m.data.insert_temp(input_id, nt.format("%H:%M").to_string())
                                });
                                changed = true;
                                should_close = true;
                            }
                        }
                    }
                });
            }

            ui.add_space(5.0);
            let mut txt = ui
                .memory(|m| m.data.get_temp::<String>(input_id))
                .unwrap_or_default();
            ui.horizontal(|ui| {
                let r = ui.add(
                    egui::TextEdit::singleline(&mut txt)
                        .desired_width(136.0)
                        .hint_text(soft_hint("HH:MM", 11.5, p)),
                );
                let apply = (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    || compact_chip_button(
                        ui,
                        None,
                        if is_zh { "确定" } else { "Set" },
                        22.0,
                        11.0,
                        p.accent_soft,
                        Palette::with_alpha(p.accent, 0.24),
                        p.accent,
                        Stroke::NONE,
                    )
                    .clicked();
                if apply {
                    let norm = txt.trim().replace('：', ":");
                    if norm.is_empty() {
                        *time = None;
                        changed = true;
                        should_close = true;
                    } else if let Ok(parsed) = NaiveTime::parse_from_str(&norm, "%H:%M") {
                        *time = Some(parsed);
                        changed = true;
                        should_close = true;
                    }
                }
            });
            ui.memory_mut(|m| m.data.insert_temp(input_id, txt));
        },
    );
    if should_close {
        egui::Popup::close_id(ui.ctx(), popup_id);
    }
    changed
}

/// Crisp 24px rounded capsule chip button (replaces boxy `ui.small_button` & `ui.selectable_label`).
pub fn pill_chip(ui: &mut egui::Ui, label: &str, selected: bool, p: Palette) -> Response {
    pill_chip_colored(ui, label, selected, None, p)
}

/// Crisp 24px rounded capsule chip button with optional custom foreground color when unselected.
pub fn pill_chip_colored(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    custom_fg: Option<Color32>,
    p: Palette,
) -> Response {
    let fill = if selected { p.accent_soft } else { p.card_bg };
    let hover = if selected {
        Palette::with_alpha(p.accent, 0.24)
    } else {
        p.card_hover
    };
    let fg = if selected {
        p.accent
    } else {
        custom_fg.unwrap_or(p.text_secondary)
    };
    let stroke = Stroke::new(
        1.0_f32,
        if selected {
            Palette::with_alpha(p.accent, 0.72)
        } else {
            p.border
        },
    );
    compact_chip_button(ui, None, label, 24.0, 11.5, fill, hover, fg, stroke)
}

/// Sleek modern slider: 4px rounded track, accent progress fill, crisp white circular thumb with
/// subtle hover ring, and a right-aligned value label pill.
pub fn modern_slider(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    step: Option<f32>,
    width: f32,
    value_label: &str,
    p: Palette,
) -> bool {
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(f32::EPSILON);
    let mut changed = false;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let track_w = width.max(100.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(track_w, 24.0), Sense::click_and_drag());
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let knob_r = 7.0_f32;
        let left_x = rect.left() + knob_r;
        let right_x = rect.right() - knob_r;
        let usable_w = (right_x - left_x).max(1.0);

        if resp.clicked() || resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let t = ((pos.x - left_x) / usable_w).clamp(0.0, 1.0);
                let mut next = min + t * span;
                if let Some(s) = step {
                    if s > 0.0 {
                        next = ((next - min) / s).round() * s + min;
                    }
                }
                next = next.clamp(min, max);
                if (next - *value).abs() > 1e-4 {
                    *value = next;
                    changed = true;
                }
            }
        }

        let t = ((*value - min) / span).clamp(0.0, 1.0);
        let cy = rect.center().y;
        let knob_x = left_x + t * usable_w;

        // Track background
        let track_rect = Rect::from_min_max(
            Pos2::new(left_x, cy - 2.0),
            Pos2::new(right_x, cy + 2.0),
        );
        ui.painter().rect_filled(
            track_rect,
            CornerRadius::same(2),
            Palette::with_alpha(p.border, if p.is_dark { 0.85 } else { 0.70 }),
        );

        // Active accent fill
        let active_rect = Rect::from_min_max(
            Pos2::new(left_x, cy - 2.0),
            Pos2::new(knob_x, cy + 2.0),
        );
        ui.painter()
            .rect_filled(active_rect, CornerRadius::same(2), p.accent);

        // Soft hover/drag halo
        if resp.hovered() || resp.dragged() {
            ui.painter().circle_filled(
                Pos2::new(knob_x, cy),
                knob_r + 3.5,
                Palette::with_alpha(p.accent, 0.18),
            );
        }

        // Crisp circular thumb
        let thumb_fill = if p.is_dark {
            Color32::from_rgb(245, 248, 252)
        } else {
            Color32::WHITE
        };
        ui.painter()
            .circle_filled(Pos2::new(knob_x, cy), knob_r, thumb_fill);
        ui.painter().circle_stroke(
            Pos2::new(knob_x, cy),
            knob_r,
            Stroke::new(1.6_f32, p.accent),
        );

        // Clean readout text
        ui.label(
            RichText::new(value_label)
                .size(11.5)
                .color(p.text_secondary),
        );
    });

    changed
}

/// Sleek rounded popup dropdown replacing boxy default `egui::ComboBox`.
/// Each option is `(id, label, optional_dot_color)`. Returns `Some(chosen_id)` when changed.
#[allow(clippy::too_many_arguments)]
pub fn modern_dropdown(
    ui: &mut egui::Ui,
    id_salt: &str,
    selected_id: &str,
    selected_label: &str,
    selected_dot: Option<Color32>,
    options: &[(String, String, Option<Color32>)],
    min_width: f32,
    p: Palette,
) -> Option<String> {
    let popup_id = ui.make_persistent_id(("deskdo_modern_dd", id_salt));
    let galley = ui.painter().layout_no_wrap(
        selected_label.to_string(),
        egui::FontId::proportional(12.0),
        p.text,
    );
    let dot_space = if selected_dot.is_some() { 14.0 } else { 0.0 };
    let w = (galley.size().x + dot_space + 34.0).max(min_width);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let is_open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let fill = if resp.hovered() || is_open {
        p.card_hover
    } else {
        p.card_bg
    };
    let border_col = if is_open { p.accent } else { p.border };
    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        fill,
        Stroke::new(1.0_f32, border_col),
        StrokeKind::Inside,
    );

    let mut cursor_x = rect.left() + 9.0;
    if let Some(col) = selected_dot {
        ui.painter()
            .circle_filled(Pos2::new(cursor_x + 3.5, rect.center().y), 3.8, col);
        cursor_x += 13.0;
    }
    ui.painter().galley(
        Pos2::new(cursor_x, rect.center().y - galley.size().y * 0.5),
        galley,
        p.text,
    );

    // Subtle downward chevron on right
    let cx = rect.right() - 12.0;
    let cy = rect.center().y;
    let chev_stroke = Stroke::new(1.3_f32, p.muted);
    ui.painter()
        .line_segment([Pos2::new(cx - 3.2, cy - 1.5), Pos2::new(cx, cy + 2.0)], chev_stroke);
    ui.painter()
        .line_segment([Pos2::new(cx, cy + 2.0), Pos2::new(cx + 3.2, cy - 1.5)], chev_stroke);

    if resp.clicked() {
        egui::Popup::toggle_id(ui.ctx(), popup_id);
    }

    let mut chosen: Option<String> = None;
    let mut should_close = false;
    show_popup_below(
        ui,
        popup_id,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(w.max(156.0));
            ui.spacing_mut().item_spacing.y = 2.0;
            for (opt_id, opt_label, opt_dot) in options {
                let is_sel = opt_id == selected_id;
                let (row_r, row_resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width().max(140.0), 26.0), Sense::click());
                if row_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let row_bg = if is_sel {
                    p.accent_soft
                } else if row_resp.hovered() {
                    p.card_hover
                } else {
                    Color32::TRANSPARENT
                };
                ui.painter().rect_filled(row_r, CornerRadius::same(7), row_bg);
                let mut rx = row_r.left() + 8.0;
                if let Some(col) = *opt_dot {
                    ui.painter()
                        .circle_filled(Pos2::new(rx + 3.5, row_r.center().y), 3.8, col);
                    rx += 13.0;
                }
                ui.painter().text(
                    Pos2::new(rx, row_r.center().y),
                    egui::Align2::LEFT_CENTER,
                    opt_label,
                    egui::FontId::proportional(12.5),
                    if is_sel { p.accent } else { p.text },
                );
                if row_resp.clicked() {
                    chosen = Some(opt_id.clone());
                    should_close = true;
                }
            }
        },
    );
    if should_close {
        egui::Popup::close_id(ui.ctx(), popup_id);
    }
    chosen
}

/// Clean card-styled collapsible section header replacing raw `egui::CollapsingHeader`.
pub fn modern_collapsing_header(
    ui: &mut egui::Ui,
    id_salt: &str,
    title: &str,
    default_open: bool,
    p: Palette,
    add_body: impl FnOnce(&mut egui::Ui),
) {
    let state_id = ui.make_persistent_id(("deskdo_collapse", id_salt));
    let mut open = ui
        .memory(|m| m.data.get_temp::<bool>(state_id))
        .unwrap_or(default_open);

    let (hdr_r, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter()
            .rect_filled(hdr_r, CornerRadius::same(7), p.card_hover);
    }
    let cx = hdr_r.left() + 10.0;
    let cy = hdr_r.center().y;
    let st = Stroke::new(1.3_f32, p.muted);
    if open {
        ui.painter()
            .line_segment([Pos2::new(cx - 3.0, cy - 1.5), Pos2::new(cx, cy + 2.0)], st);
        ui.painter()
            .line_segment([Pos2::new(cx, cy + 2.0), Pos2::new(cx + 3.0, cy - 1.5)], st);
    } else {
        ui.painter()
            .line_segment([Pos2::new(cx - 1.5, cy - 3.0), Pos2::new(cx + 2.0, cy)], st);
        ui.painter()
            .line_segment([Pos2::new(cx + 2.0, cy), Pos2::new(cx - 1.5, cy + 3.0)], st);
    }
    ui.painter().text(
        Pos2::new(hdr_r.left() + 22.0, cy),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(11.5),
        p.muted,
    );
    if resp.clicked() {
        open = !open;
        ui.memory_mut(|m| m.data.insert_temp(state_id, open));
    }

    if open {
        ui.add_space(4.0);
        egui::Frame::NONE
            .fill(p.bg)
            .stroke(Stroke::new(1.0_f32, p.hairline))
            .corner_radius(CornerRadius::same(9))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 6.0;
                add_body(ui);
            });
    }
}

/// Lightweight dimmed backdrop scrim behind floating modals.
/// Renders at `Order::Middle` so modal windows (`move_to_top`) stay above it while
/// popups (`Order::Foreground`) remain above the modal. Returns `true` when the user
/// clicks outside the modal (ignored if an egui popup is currently open).
pub fn modal_scrim(ctx: &egui::Context, id_salt: &str, p: Palette) -> bool {
    let screen = ctx.screen_rect();
    let had_popup = egui::Popup::is_any_open(ctx);
    let scrim_alpha = if p.is_dark { 112 } else { 64 };
    let mut dismissed = false;
    egui::Area::new(egui::Id::new(id_salt))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .movable(false)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(
                rect,
                CornerRadius::ZERO,
                Color32::from_black_alpha(scrim_alpha),
            );
            if resp.clicked() && !had_popup {
                dismissed = true;
            }
        });
    dismissed
}

/// Clean custom frameless modal header (icon + title + crisp close button) used across
/// Settings, Quick Add, Sync Status, and Pomodoro modals for unified Win11 Fluent styling.
/// Returns `true` when the user clicks the Close (`×`) button.
pub fn modal_header(
    ui: &mut egui::Ui,
    icon: Icon,
    title: &str,
    close_tooltip: &str,
    p: Palette,
) -> bool {
    let mut closed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
        paint_icon(ui.painter(), ir, icon, p.accent);
        ui.label(RichText::new(title).size(14.5).strong().color(p.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, Icon::Close, 24.0, p.muted, p.card_hover, close_tooltip).clicked() {
                closed = true;
            }
        });
    });
    closed
}



