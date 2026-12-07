use gpui::Context;
use gpui::FocusHandle;
use gpui::Focusable;
use gpui::InteractiveElement as _;
use gpui::IntoElement;
use gpui::KeyDownEvent;
use gpui::ParentElement as _;
use gpui::Render;
use gpui::SharedString;
use gpui::Styled as _;
use gpui::Window;
use gpui::div;
use gpui::px;

use crate::ui::themes::theme::ThemePalette;

type TextChangeCallback = Box<dyn Fn(&str, &mut gpui::App) + 'static>;

/// Minimalist, reusable single-line GPUI text input component.
pub struct SimpleTextInput {
    focus_handle: FocusHandle,
    value: String,
    placeholder: SharedString,
    palette: ThemePalette,
    on_change: Option<TextChangeCallback>,
}

impl SimpleTextInput {
    #[must_use]
    pub fn new(
        placeholder: impl Into<SharedString>,
        palette: ThemePalette,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            value: String::new(),
            placeholder: placeholder.into(),
            palette,
            on_change: None,
        }
    }

    pub fn set_on_change(&mut self, callback: impl Fn(&str, &mut gpui::App) + 'static) {
        self.on_change = Some(Box::new(callback));
    }

    pub fn set_palette(&mut self, palette: ThemePalette) {
        self.palette = palette;
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.value
    }

    pub fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.value = text.into();
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.value.clear();
        if let Some(cb) = &self.on_change {
            cb(&self.value, cx);
        }
        cx.notify();
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let modifiers = &event.keystroke.modifiers;

        if modifiers.control && key.eq_ignore_ascii_case("v") {
            if let Some(item) = cx.read_from_clipboard()
                && let Some(text) = item.text()
            {
                let sanitized = text.replace(['\r', '\n'], " ");
                self.value.push_str(&sanitized);
                if let Some(cb) = &self.on_change {
                    cb(&self.value, cx);
                }
                cx.notify();
            }
            return;
        }

        if modifiers.control && key.eq_ignore_ascii_case("a") {
            return;
        }

        match key {
            "backspace" => {
                self.value.pop();
                if let Some(cb) = &self.on_change {
                    cb(&self.value, cx);
                }
                cx.notify();
            }
            "escape" => {
                if !self.value.is_empty() {
                    self.value.clear();
                    if let Some(cb) = &self.on_change {
                        cb(&self.value, cx);
                    }
                    cx.notify();
                }
            }
            "space" => {
                self.value.push(' ');
                if let Some(cb) = &self.on_change {
                    cb(&self.value, cx);
                }
                cx.notify();
            }
            _ => {
                if !modifiers.control && !modifiers.alt && !modifiers.platform {
                    if let Some(ch_str) = &event.keystroke.key_char {
                        self.value.push_str(ch_str);
                        if let Some(cb) = &self.on_change {
                            cb(&self.value, cx);
                        }
                        cx.notify();
                    } else if key.chars().count() == 1 {
                        self.value.push_str(key);
                        if let Some(cb) = &self.on_change {
                            cb(&self.value, cx);
                        }
                        cx.notify();
                    }
                }
            }
        }
    }
}

impl Focusable for SimpleTextInput {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for SimpleTextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_focused = self.focus_handle.is_focused(window);
        let border_color = if is_focused {
            self.palette.accent
        } else {
            self.palette.border_subtle
        };

        let display_text = if self.value.is_empty() {
            self.placeholder.clone()
        } else if is_focused {
            SharedString::from(format!("{}|", self.value))
        } else {
            SharedString::from(self.value.clone())
        };

        let text_color = if self.value.is_empty() {
            self.palette.text_muted
        } else {
            self.palette.text_primary
        };

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.focus_handle.focus(window, cx);
                    cx.notify();
                }),
            )
            .flex()
            .items_center()
            .w_full()
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(6.0))
            .bg(self.palette.bg_surface_elevated)
            .border_1()
            .border_color(border_color)
            .text_size(px(self.palette.font_sm))
            .text_color(text_color)
            .cursor_text()
            .child(display_text)
    }
}
