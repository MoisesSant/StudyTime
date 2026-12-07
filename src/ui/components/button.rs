use gpui::Div;
use gpui::InteractiveElement as _;
use gpui::ParentElement as _;
use gpui::SharedString;
use gpui::Stateful;
use gpui::StatefulInteractiveElement as _;
use gpui::Styled as _;
use gpui::Window;
use gpui::div;
use gpui::px;

use crate::ui::themes::theme::ThemePalette;

/// Visual emphasis variants for reusable Study Time buttons.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ButtonTone {
    Primary,
    Secondary,
    Danger,
}

/// Builds a styled clickable pill button with consistent spacing and hover state.
#[must_use]
pub fn action_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    tone: ButtonTone,
    palette: &ThemePalette,
    on_click: impl Fn(&mut Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let (bg, border, text_color) = match tone {
        ButtonTone::Primary => (palette.accent, palette.accent, gpui::rgb(0x111114).into()),
        ButtonTone::Secondary => (
            palette.bg_surface_elevated,
            palette.border_strong,
            palette.text_primary,
        ),
        ButtonTone::Danger => (
            ThemePalette::soft_tint(0xf87171, 0.16),
            palette.danger,
            palette.danger,
        ),
    };

    let hover_bg = match tone {
        ButtonTone::Primary => palette.accent.opacity(0.88),
        ButtonTone::Secondary => palette.bg_surface_elevated,
        ButtonTone::Danger => ThemePalette::soft_tint(0xf87171, 0.25),
    };

    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .px(px(10.0))
        .py(px(5.0))
        .rounded(px(6.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_size(px(palette.font_sm))
        .text_color(text_color)
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg))
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(label.into())
}
