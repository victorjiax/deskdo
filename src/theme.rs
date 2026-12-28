use crate::config::{AccentPreset, ThemePreset};
use egui::{Color32, CornerRadius, Margin, Stroke, Style, Visuals};

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub bg: Color32,
    pub sidebar_bg: Color32,
    pub card_bg: Color32,
    pub card_hover: Color32,
    pub input_bg: Color32,
    pub border: Color32,
    pub hairline: Color32,
    pub glass_rim: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub accent_hover: Color32,
    pub danger: Color32,
    pub warning: Color32,
    pub success: Color32,
}

impl Palette {
    pub fn from_config(theme: ThemePreset, accent: AccentPreset) -> Self {
        let effective_theme = match theme {
            ThemePreset::System => {
                if crate::platform::detect_system_dark_mode() {
                    ThemePreset::Dark
                } else {
                    ThemePreset::Light
                }
            }
            other => other,
        };

        let mut accent_color = match accent {
            AccentPreset::Emerald => Color32::from_rgb(16, 185, 129),
            AccentPreset::Ocean => Color32::from_rgb(56, 189, 248),
            AccentPreset::Amber => Color32::from_rgb(245, 158, 11),
            AccentPreset::Coral => Color32::from_rgb(244, 114, 182),
            AccentPreset::Violet => Color32::from_rgb(167, 139, 250),
            AccentPreset::Slate => Color32::from_rgb(148, 163, 184),
        };

        let is_light = matches!(effective_theme, ThemePreset::Light | ThemePreset::Paper);
        if is_light {
            accent_color = match accent {
                AccentPreset::Emerald => Color32::from_rgb(13, 148, 108),
                AccentPreset::Ocean => Color32::from_rgb(2, 132, 199),
                AccentPreset::Amber => Color32::from_rgb(217, 119, 6),
                AccentPreset::Coral => Color32::from_rgb(219, 39, 119),
                AccentPreset::Violet => Color32::from_rgb(124, 58, 237),
                AccentPreset::Slate => Color32::from_rgb(71, 85, 105),
            };
        }

        let accent_soft = Color32::from_rgba_unmultiplied(
            accent_color.r(),
            accent_color.g(),
            accent_color.b(),
            if is_light { 24 } else { 32 },
        );
        let accent_hover = Color32::from_rgba_unmultiplied(
            accent_color.r(),
            accent_color.g(),
            accent_color.b(),
            225,
        );

        match effective_theme {
            ThemePreset::System | ThemePreset::Dark => Self {
                is_dark: true,
                bg: Color32::from_rgb(12, 14, 18),
                sidebar_bg: Color32::from_rgb(17, 20, 26),
                card_bg: Color32::from_rgb(23, 27, 35),
                card_hover: Color32::from_rgb(31, 36, 47),
                input_bg: Color32::from_rgb(19, 22, 29),
                border: Color32::from_rgb(46, 53, 68),
                hairline: Color32::from_rgba_unmultiplied(255, 255, 255, 16),
                glass_rim: Color32::from_rgba_unmultiplied(255, 255, 255, 30),
                text: Color32::from_rgb(244, 247, 252),
                text_secondary: Color32::from_rgb(203, 213, 225),
                muted: Color32::from_rgb(138, 150, 170),
                accent: accent_color,
                accent_soft,
                accent_hover,
                danger: Color32::from_rgb(248, 113, 113),
                warning: Color32::from_rgb(251, 191, 36),
                success: Color32::from_rgb(52, 211, 153),
            },
            ThemePreset::Light => Self {
                is_dark: false,
                bg: Color32::from_rgb(248, 249, 252),
                sidebar_bg: Color32::from_rgb(242, 244, 249),
                card_bg: Color32::from_rgb(255, 255, 255),
                card_hover: Color32::from_rgb(245, 247, 252),
                input_bg: Color32::from_rgb(255, 255, 255),
                border: Color32::from_rgb(220, 226, 236),
                hairline: Color32::from_rgba_unmultiplied(15, 23, 42, 15),
                glass_rim: Color32::from_rgba_unmultiplied(255, 255, 255, 200),
                text: Color32::from_rgb(15, 23, 42),
                text_secondary: Color32::from_rgb(51, 65, 85),
                muted: Color32::from_rgb(100, 116, 139),
                accent: accent_color,
                accent_soft,
                accent_hover,
                danger: Color32::from_rgb(220, 38, 38),
                warning: Color32::from_rgb(217, 119, 6),
                success: Color32::from_rgb(22, 163, 74),
            },
            ThemePreset::Midnight => Self {
                is_dark: true,
                bg: Color32::from_rgb(10, 15, 28),
                sidebar_bg: Color32::from_rgb(14, 21, 38),
                card_bg: Color32::from_rgb(21, 31, 54),
                card_hover: Color32::from_rgb(28, 41, 70),
                input_bg: Color32::from_rgb(16, 24, 44),
                border: Color32::from_rgb(41, 57, 92),
                hairline: Color32::from_rgba_unmultiplied(186, 214, 255, 18),
                glass_rim: Color32::from_rgba_unmultiplied(186, 214, 255, 34),
                text: Color32::from_rgb(240, 246, 255),
                text_secondary: Color32::from_rgb(198, 212, 235),
                muted: Color32::from_rgb(138, 158, 192),
                accent: accent_color,
                accent_soft,
                accent_hover,
                danger: Color32::from_rgb(248, 113, 113),
                warning: Color32::from_rgb(251, 191, 36),
                success: Color32::from_rgb(52, 211, 153),
            },
            ThemePreset::Forest => Self {
                is_dark: true,
                bg: Color32::from_rgb(12, 20, 17),
                sidebar_bg: Color32::from_rgb(16, 27, 23),
                card_bg: Color32::from_rgb(22, 36, 31),
                card_hover: Color32::from_rgb(29, 47, 40),
                input_bg: Color32::from_rgb(18, 30, 26),
                border: Color32::from_rgb(42, 66, 56),
                hairline: Color32::from_rgba_unmultiplied(210, 255, 235, 16),
                glass_rim: Color32::from_rgba_unmultiplied(210, 255, 235, 30),
                text: Color32::from_rgb(236, 246, 241),
                text_secondary: Color32::from_rgb(190, 214, 202),
                muted: Color32::from_rgb(136, 166, 152),
                accent: accent_color,
                accent_soft,
                accent_hover,
                danger: Color32::from_rgb(248, 113, 113),
                warning: Color32::from_rgb(251, 191, 36),
                success: Color32::from_rgb(74, 222, 128),
            },
            ThemePreset::Rose => Self {
                is_dark: true,
                bg: Color32::from_rgb(24, 15, 20),
                sidebar_bg: Color32::from_rgb(31, 20, 26),
                card_bg: Color32::from_rgb(42, 27, 36),
                card_hover: Color32::from_rgb(53, 35, 46),
                input_bg: Color32::from_rgb(35, 22, 30),
                border: Color32::from_rgb(74, 48, 63),
                hairline: Color32::from_rgba_unmultiplied(255, 214, 234, 18),
                glass_rim: Color32::from_rgba_unmultiplied(255, 214, 234, 32),
                text: Color32::from_rgb(252, 241, 246),
                text_secondary: Color32::from_rgb(220, 192, 206),
                muted: Color32::from_rgb(176, 142, 160),
                accent: accent_color,
                accent_soft,
                accent_hover,
                danger: Color32::from_rgb(251, 113, 133),
                warning: Color32::from_rgb(251, 191, 36),
                success: Color32::from_rgb(52, 211, 153),
            },
            ThemePreset::Paper => Self {
                is_dark: false,
                bg: Color32::from_rgb(246, 243, 236),
                sidebar_bg: Color32::from_rgb(239, 235, 226),
                card_bg: Color32::from_rgb(253, 251, 247),
                card_hover: Color32::from_rgb(245, 241, 233),
                input_bg: Color32::from_rgb(253, 251, 247),
                border: Color32::from_rgb(218, 211, 199),
                hairline: Color32::from_rgba_unmultiplied(55, 45, 30, 18),
                glass_rim: Color32::from_rgba_unmultiplied(255, 255, 255, 190),
                text: Color32::from_rgb(33, 29, 24),
                text_secondary: Color32::from_rgb(76, 69, 60),
                muted: Color32::from_rgb(122, 114, 102),
                accent: accent_color,
                accent_soft,
                accent_hover,
                danger: Color32::from_rgb(196, 48, 43),
                warning: Color32::from_rgb(184, 110, 18),
                success: Color32::from_rgb(26, 138, 86),
            },
        }
    }

    pub fn with_alpha(color: Color32, opacity: f32) -> Color32 {
        let a = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
    }

    pub fn apply_to_ctx(&self, ctx: &egui::Context) {
        let mut style = Style::default();
        let mut visuals = if self.is_dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };

        visuals.panel_fill = self.bg;
        visuals.window_fill = self.card_bg;
        visuals.extreme_bg_color = self.input_bg;
        visuals.faint_bg_color = self.card_hover;
        visuals.window_stroke = Stroke::new(1.0_f32, self.border);
        visuals.window_corner_radius = CornerRadius::same(14);
        visuals.window_shadow = egui::epaint::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, if self.is_dark { 110 } else { 32 }),
        };
        visuals.popup_shadow = visuals.window_shadow;
        visuals.selection.bg_fill = self.accent_soft;
        visuals.selection.stroke = Stroke::new(1.2_f32, self.accent);
        visuals.hyperlink_color = self.accent;
        visuals.override_text_color = Some(self.text);

        // Soft, minimal widget strokes with crisp contrast in both Light and Dark themes
        let inactive_stroke = self.border;
        let control_fill = if self.is_dark {
            Color32::from_rgb(38, 45, 58)
        } else {
            Color32::from_rgb(230, 235, 243)
        };
        visuals.widgets.noninteractive.bg_fill = self.card_bg;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.hairline);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text_secondary);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(9);

        visuals.widgets.inactive.bg_fill = control_fill;
        visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, inactive_stroke);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(9);

        visuals.widgets.hovered.bg_fill = self.card_hover;
        visuals.widgets.hovered.weak_bg_fill = self.card_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.2_f32, self.text);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(9);

        visuals.widgets.active.bg_fill = self.accent_soft;
        visuals.widgets.active.weak_bg_fill = self.accent_soft;
        visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, self.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.4_f32, self.text);
        visuals.widgets.active.corner_radius = CornerRadius::same(9);

        visuals.widgets.open.bg_fill = self.card_hover;
        visuals.widgets.open.weak_bg_fill = self.card_hover;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, self.accent);
        visuals.widgets.open.fg_stroke = Stroke::new(1.2_f32, self.text);
        visuals.widgets.open.corner_radius = CornerRadius::same(9);

        style.visuals = visuals;
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        style.spacing.window_margin = Margin::same(16);
        style.spacing.scroll.bar_width = 5.0;
        style.spacing.scroll.floating = true;
        ctx.set_style(style);

        // Crisp, pixel-aligned text & borders (eliminates hazy subpixel blur at 125%/150% DPI)
        ctx.tessellation_options_mut(|opts| {
            opts.round_text_to_pixels = true;
            opts.feathering = true;
            opts.feathering_size_in_pixels = 0.75;
        });
    }
}

pub fn parse_hex_color(hex: &str) -> Color32 {
    let s = hex.trim().trim_start_matches('#');
    if s.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&s[0..2], 16),
            u8::from_str_radix(&s[2..4], 16),
            u8::from_str_radix(&s[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    Color32::from_rgb(16, 185, 129)
}
