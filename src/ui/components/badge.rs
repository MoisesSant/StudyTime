use gpui::Div;
use gpui::Hsla;
use gpui::ParentElement as _;
use gpui::SharedString;
use gpui::Styled as _;
use gpui::div;
use gpui::px;

use crate::ui::themes::theme::ThemePalette;

/// Renders a compact, rounded status or category pill badge.
#[must_use]
pub fn pill_badge(
    text: impl Into<SharedString>,
    text_color: Hsla,
    bg_color: Hsla,
    palette: &ThemePalette,
) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .px(px(7.0))
        .py(px(2.0))
        .rounded(px(999.0))
        .bg(bg_color)
        .text_size(px((palette.font_sm - 1.0).max(10.0)))
        .text_color(text_color)
        .child(text.into())
}

/// Renders a subtle category tag using the category's custom hex accent.
#[must_use]
pub fn category_badge(name: &str, color_hex: u32, palette: &ThemePalette) -> Div {
    let text_color: Hsla = gpui::rgb(color_hex).into();
    let bg_color = ThemePalette::soft_tint(color_hex, 0.14);
    pill_badge(name.to_owned(), text_color, bg_color, palette)
}
