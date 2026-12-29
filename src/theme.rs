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

        let is_light = matches!(effective_theme, ThemePreset::Light | ThemePreset::Paper);
        let accent_color = match accent {
            AccentPreset::Wallpaper => {
                let (r, g, b) = crate::platform::detect_system_accent_color()
                    .unwrap_or(if is_light { (13, 148, 108) } else { (16, 185, 129) });
                adapt_accent_for_surface(r, g, b, is_light)
            }
            AccentPreset::Emerald => {
                if is_light {
                    Color32::from_rgb(13, 148, 108)
                } else {
                    Color32::from_rgb(16, 185, 129)
                }
            }
            AccentPreset::Ocean => {
                if is_light {
                    Color32::from_rgb(2, 132, 199)
                } else {
                    Color32::from_rgb(56, 189, 248)
                }
            }
            AccentPreset::Amber => {
                if is_light {
                    Color32::from_rgb(217, 119, 6)
                } else {
                    Color32::from_rgb(245, 158, 11)
                }
            }
            AccentPreset::Coral => {
                if is_light {
                    Color32::from_rgb(219, 39, 119)
                } else {
                    Color32::from_rgb(244, 114, 182)
                }
            }
            AccentPreset::Violet => {
                if is_light {
                    Color32::from_rgb(124, 58, 237)
                } else {
                    Color32::from_rgb(167, 139, 250)
                }
            }
            AccentPreset::Slate => {
                if is_light {
                    Color32::from_rgb(71, 85, 105)
                } else {
                    Color32::from_rgb(148, 163, 184)
                }
            }
        };

        let accent_soft = accent_color.gamma_multiply(if is_light { 0.11 } else { 0.16 });
        let accent_hover = accent_color.gamma_multiply(0.88);

        match effective_theme {
            ThemePreset::System | ThemePreset::Dark => Self {
                is_dark: true,
                // Soft Charcoal Glass Islands (harmonious, airy, never pitch-black)
                bg: Color32::from_rgb(29, 32, 38),         // #1D2026
                sidebar_bg: Color32::from_rgb(38, 42, 50), // #262A32
                card_bg: Color32::from_rgb(45, 50, 60),    // #2D323C
                card_hover: Color32::from_rgb(54, 60, 72), // #363C48
                input_bg: Color32::from_rgb(34, 38, 46),   // #22262E
                border: Color32::from_rgb(62, 70, 84),     // #3E4654
                hairline: Color32::WHITE.gamma_multiply(0.08),
                glass_rim: Color32::WHITE.gamma_multiply(0.14),
                text: Color32::from_rgb(241, 245, 249),
                text_secondary: Color32::from_rgb(203, 213, 225),
                muted: Color32::from_rgb(148, 163, 184),
                accent: accent_color,
                accent_soft,
                accent_hover,
                danger: Color32::from_rgb(248, 113, 113),
                warning: Color32::from_rgb(251, 191, 36),
                success: Color32::from_rgb(52, 211, 153),
            },
            ThemePreset::Light => Self {
                is_dark: false,
                // Soft Mist Canvas + Pure White Floating Islands
                bg: Color32::from_rgb(242, 244, 248),      // #F2F4F8
                sidebar_bg: Color32::from_rgb(255, 255, 255),
                card_bg: Color32::from_rgb(255, 255, 255),
                card_hover: Color32::from_rgb(246, 248, 252),
                input_bg: Color32::from_rgb(248, 250, 252),
                border: Color32::from_rgb(222, 228, 238),
                hairline: Color32::from_rgb(15, 23, 42).gamma_multiply(0.08),
                glass_rim: Color32::from_rgb(15, 23, 42).gamma_multiply(0.10),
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
                bg: Color32::from_rgb(21, 27, 42),
                sidebar_bg: Color32::from_rgb(28, 36, 56),
                card_bg: Color32::from_rgb(35, 45, 69),
                card_hover: Color32::from_rgb(44, 56, 84),
                input_bg: Color32::from_rgb(25, 33, 52),
                border: Color32::from_rgb(58, 74, 108),
                hairline: Color32::from_rgb(186, 214, 255).gamma_multiply(0.09),
                glass_rim: Color32::from_rgb(186, 214, 255).gamma_multiply(0.16),
                text: Color32::from_rgb(240, 246, 255),
                text_secondary: Color32::from_rgb(198, 212, 235),
                muted: Color32::from_rgb(142, 162, 196),
                accent: accent_color,
                accent_soft,
                accent_hover,
                danger: Color32::from_rgb(248, 113, 113),
                warning: Color32::from_rgb(251, 191, 36),
                success: Color32::from_rgb(52, 211, 153),
            },
            ThemePreset::Forest => Self {
                is_dark: true,
                bg: Color32::from_rgb(22, 31, 28),
                sidebar_bg: Color32::from_rgb(29, 41, 36),
                card_bg: Color32::from_rgb(36, 51, 45),
                card_hover: Color32::from_rgb(45, 63, 55),
                input_bg: Color32::from_rgb(26, 37, 33),
                border: Color32::from_rgb(57, 82, 71),
                hairline: Color32::from_rgb(210, 255, 235).gamma_multiply(0.08),
                glass_rim: Color32::from_rgb(210, 255, 235).gamma_multiply(0.14),
                text: Color32::from_rgb(236, 246, 241),
                text_secondary: Color32::from_rgb(194, 218, 206),
                muted: Color32::from_rgb(142, 172, 158),
                accent: accent_color,
                accent_soft,
                accent_hover,
                danger: Color32::from_rgb(248, 113, 113),
                warning: Color32::from_rgb(251, 191, 36),
                success: Color32::from_rgb(74, 222, 128),
            },
            ThemePreset::Rose => Self {
                is_dark: true,
                bg: Color32::from_rgb(34, 24, 30),
                sidebar_bg: Color32::from_rgb(44, 32, 39),
                card_bg: Color32::from_rgb(55, 40, 49),
                card_hover: Color32::from_rgb(66, 48, 59),
                input_bg: Color32::from_rgb(39, 28, 35),
                border: Color32::from_rgb(86, 61, 76),
                hairline: Color32::from_rgb(255, 214, 234).gamma_multiply(0.09),
                glass_rim: Color32::from_rgb(255, 214, 234).gamma_multiply(0.15),
                text: Color32::from_rgb(252, 241, 246),
                text_secondary: Color32::from_rgb(224, 198, 212),
                muted: Color32::from_rgb(180, 148, 166),
                accent: accent_color,
                accent_soft,
                accent_hover,
                danger: Color32::from_rgb(251, 113, 133),
                warning: Color32::from_rgb(251, 191, 36),
                success: Color32::from_rgb(52, 211, 153),
            },
            ThemePreset::Paper => Self {
                is_dark: false,
                bg: Color32::from_rgb(245, 242, 235),
                sidebar_bg: Color32::from_rgb(253, 251, 247),
                card_bg: Color32::from_rgb(255, 254, 250),
                card_hover: Color32::from_rgb(247, 244, 237),
                input_bg: Color32::from_rgb(252, 250, 245),
                border: Color32::from_rgb(220, 213, 201),
                hairline: Color32::from_rgb(55, 45, 30).gamma_multiply(0.09),
                glass_rim: Color32::from_rgb(55, 45, 30).gamma_multiply(0.11),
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
        color.gamma_multiply(opacity.clamp(0.0, 1.0))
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
        visuals.window_corner_radius = CornerRadius::same(18);
        visuals.window_shadow = egui::epaint::Shadow {
            offset: [0, 10],
            blur: 28,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, if self.is_dark { 105 } else { 28 }),
        };
        visuals.popup_shadow = visuals.window_shadow;
        visuals.selection.bg_fill = self.accent_soft;
        visuals.selection.stroke = Stroke::new(1.2_f32, self.accent);
        visuals.hyperlink_color = self.accent;
        visuals.override_text_color = Some(self.text);

        let inactive_stroke = self.border;
        let control_fill = if self.is_dark {
            Color32::from_rgb(50, 56, 68)
        } else {
            Color32::from_rgb(236, 240, 247)
        };
        visuals.widgets.noninteractive.bg_fill = self.card_bg;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.hairline);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text_secondary);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(11);

        visuals.widgets.inactive.bg_fill = control_fill;
        visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, inactive_stroke);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(11);

        visuals.widgets.hovered.bg_fill = self.card_hover;
        visuals.widgets.hovered.weak_bg_fill = self.card_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.2_f32, self.text);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(11);

        visuals.widgets.active.bg_fill = self.accent_soft;
        visuals.widgets.active.weak_bg_fill = self.accent_soft;
        visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, self.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.4_f32, self.text);
        visuals.widgets.active.corner_radius = CornerRadius::same(11);

        visuals.widgets.open.bg_fill = self.card_hover;
        visuals.widgets.open.weak_bg_fill = self.card_hover;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, self.accent);
        visuals.widgets.open.fg_stroke = Stroke::new(1.2_f32, self.text);
        visuals.widgets.open.corner_radius = CornerRadius::same(11);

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

/// Ensures Windows DWM wallpaper accent colors always have crisp legibility on Dark & Light surfaces.
fn adapt_accent_for_surface(r: u8, g: u8, b: u8, is_light: bool) -> Color32 {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let luma = 0.2126 * rf + 0.7152 * gf + 0.0722 * bf;
    if !is_light && luma < 0.36 {
        // Lift dark accents on dark surfaces so icons/pills pop softly
        let boost = (0.48 - luma).clamp(0.12, 0.35);
        Color32::from_rgb(
            ((rf + (1.0 - rf) * boost) * 255.0).round() as u8,
            ((gf + (1.0 - gf) * boost) * 255.0).round() as u8,
            ((bf + (1.0 - bf) * boost) * 255.0).round() as u8,
        )
    } else if is_light && luma > 0.62 {
        // Deepen bright accents on light surfaces for AA contrast
        let scale = 0.68;
        Color32::from_rgb(
            (rf * scale * 255.0).round() as u8,
            (gf * scale * 255.0).round() as u8,
            (bf * scale * 255.0).round() as u8,
        )
    } else {
        Color32::from_rgb(r, g, b)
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
