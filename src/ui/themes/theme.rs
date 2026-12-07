use gpui::Hsla;
use gpui::rgb;

use crate::domain::settings::AppearanceSettings;
use crate::domain::settings::ThemeMode;

/// Color, typography, and spacing tokens for the Study Time Design System.
#[derive(Clone, Debug)]
pub struct ThemePalette {
    pub bg_canvas: Hsla,
    pub bg_sidebar: Hsla,
    pub bg_surface: Hsla,
    pub bg_surface_elevated: Hsla,
    pub border_subtle: Hsla,
    pub border_strong: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    pub font_base: f32,
    pub font_sm: f32,
    pub font_lg: f32,
    pub font_xl: f32,
}

impl ThemePalette {
    /// Builds the active theme palette from persisted `AppearanceSettings`.
    #[must_use]
    pub fn from_appearance(appearance: &AppearanceSettings) -> Self {
        let accent_hex = appearance.accent.hex();
        let accent = rgb(accent_hex).into();
        let mut accent_soft: Hsla = rgb(accent_hex).into();
        accent_soft.a = 0.16;

        let font_base = appearance.base_font_size.clamp(12.0, 18.0);
        let font_sm = (font_base - 2.0).max(11.0);
        let font_lg = font_base + 3.0;
        let font_xl = font_base + 7.0;

        match appearance.theme {
            ThemeMode::DarkGray => Self {
                bg_canvas: rgb(0x141417).into(),
                bg_sidebar: rgb(0x18181c).into(),
                bg_surface: rgb(0x1f1f24).into(),
                bg_surface_elevated: rgb(0x28282f).into(),
                border_subtle: rgb(0x2e2e36).into(),
                border_strong: rgb(0x3f3f48).into(),
                text_primary: rgb(0xf4f4f5).into(),
                text_secondary: rgb(0xa1a1aa).into(),
                text_muted: rgb(0x71717a).into(),
                accent,
                accent_soft,
                success: rgb(0x34d399).into(),
                warning: rgb(0xfbbf24).into(),
                danger: rgb(0xf87171).into(),
                font_base,
                font_sm,
                font_lg,
                font_xl,
            },
            ThemeMode::Light => Self {
                bg_canvas: rgb(0xf4f4f6).into(),
                bg_sidebar: rgb(0xebebef).into(),
                bg_surface: rgb(0xffffff).into(),
                bg_surface_elevated: rgb(0xf0f0f4).into(),
                border_subtle: rgb(0xe2e2e8).into(),
                border_strong: rgb(0xcfd0da).into(),
                text_primary: rgb(0x18181b).into(),
                text_secondary: rgb(0x52525b).into(),
                text_muted: rgb(0x71717a).into(),
                accent,
                accent_soft,
                success: rgb(0x059669).into(),
                warning: rgb(0xd97706).into(),
                danger: rgb(0xdc2626).into(),
                font_base,
                font_sm,
                font_lg,
                font_xl,
            },
        }
    }

    /// Converts a raw 24-bit `0xRRGGBB` color into a soft translucent badge background.
    #[must_use]
    pub fn soft_tint(color_hex: u32, alpha: f32) -> Hsla {
        let mut color: Hsla = rgb(color_hex).into();
        color.a = alpha;
        color
    }
}
