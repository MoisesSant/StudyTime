use gpui::App;
use gpui::Div;
use gpui::Entity;
use gpui::InteractiveElement as _;
use gpui::ParentElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::Styled as _;
use gpui::Window;
use gpui::div;
use gpui::px;

use crate::app::state::StudyTimeState;
use crate::ui::navigation::Route;
use crate::ui::navigation::default_sidebar_items;
use crate::ui::themes::theme::ThemePalette;

/// Renders the collapsible modular navigation sidebar.
#[must_use]
pub fn render_sidebar(
    state: &StudyTimeState,
    state_entity: Entity<StudyTimeState>,
    palette: &ThemePalette,
    on_toggle_mini: impl Fn(&mut Window, &mut App) + Clone + 'static,
) -> Div {
    let collapsed = state.settings.appearance.sidebar_collapsed;
    let width = if collapsed { px(64.0) } else { px(220.0) };

    let mut container = div()
        .flex()
        .flex_col()
        .flex_none()
        .w(width)
        .h_full()
        .bg(palette.bg_sidebar)
        .border_r_1()
        .border_color(palette.border_subtle)
        .p(px(10.0))
        .gap(px(6.0));

    // Top header + collapse toggle
    let collapse_entity = state_entity.clone();
    let header_label = if collapsed { "ST" } else { "Study Time" };
    let toggle_label = if collapsed { ">" } else { "<" };

    container = container.child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .px(px(6.0))
            .py(px(6.0))
            .mb(px(6.0))
            .child(
                div()
                    .text_size(px(palette.font_base + 1.0))
                    .text_color(palette.text_primary)
                    .child(header_label),
            )
            .child(
                div()
                    .id("sidebar-collapse-btn")
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .bg(palette.bg_surface_elevated)
                    .text_size(px(palette.font_sm))
                    .text_color(palette.text_secondary)
                    .cursor_pointer()
                    .hover(|s| s.text_color(palette.text_primary))
                    .on_click(move |_, _, cx| {
                        collapse_entity.update(cx, |st, cx| {
                            st.update_settings(|cfg| {
                                cfg.appearance.sidebar_collapsed =
                                    !cfg.appearance.sidebar_collapsed;
                            });
                            cx.notify();
                        });
                    })
                    .child(toggle_label),
            ),
    );

    // Modular navigation items
    let mut nav_list = div().flex().flex_col().flex_1().gap(px(2.0));
    for item in default_sidebar_items() {
        let is_active = state.active_route == item.route;
        let nav_entity = state_entity.clone();
        let target_route = item.route.clone();
        let bg = if is_active {
            palette.accent_soft
        } else {
            gpui::Hsla::transparent_black()
        };
        let fg = if is_active {
            palette.accent
        } else {
            palette.text_secondary
        };
        let hover_bg = palette.bg_surface_elevated;

        let display_text = if collapsed {
            item.short_badge
        } else {
            item.label
        };

        nav_list = nav_list.child(
            div()
                .id(format!("nav-{}", item.label))
                .flex()
                .items_center()
                .justify_between()
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(6.0))
                .bg(bg)
                .text_size(px(palette.font_base))
                .text_color(fg)
                .cursor_pointer()
                .hover(move |style| style.bg(hover_bg))
                .on_click(move |_, _, cx| {
                    let route_clone = target_route.clone();
                    nav_entity.update(cx, |st, cx| {
                        st.active_route = route_clone;
                        cx.notify();
                    });
                })
                .child(display_text),
        );
    }

    // Custom categories appended dynamically under modular navigation
    for category in state.categories.iter().filter(|cat| !cat.is_builtin) {
        let custom_route = Route::Category(category.id.clone());
        let is_active = state.active_route == custom_route;
        let nav_entity = state_entity.clone();
        let bg = if is_active {
            palette.accent_soft
        } else {
            gpui::Hsla::transparent_black()
        };
        let fg = if is_active {
            palette.accent
        } else {
            palette.text_secondary
        };
        let hover_bg = palette.bg_surface_elevated;
        let label = if collapsed {
            category.name.chars().take(2).collect::<String>()
        } else {
            category.name.clone()
        };

        nav_list = nav_list.child(
            div()
                .id(format!("nav-cat-{}", category.id))
                .flex()
                .items_center()
                .gap(px(8.0))
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(6.0))
                .bg(bg)
                .text_size(px(palette.font_sm))
                .text_color(fg)
                .cursor_pointer()
                .hover(move |style| style.bg(hover_bg))
                .on_click(move |_, _, cx| {
                    let next_route = custom_route.clone();
                    nav_entity.update(cx, |st, cx| {
                        st.active_route = next_route;
                        cx.notify();
                    });
                })
                .child(label),
        );
    }

    container = container.child(nav_list);

    // Bottom quick mode switch -> Mini Window Mode
    let mini_label = if collapsed {
        "Mini"
    } else {
        "Mini Window Mode"
    };
    container.child(
        div()
            .id("sidebar-mini-mode-btn")
            .flex()
            .items_center()
            .justify_center()
            .px(px(10.0))
            .py(px(8.0))
            .rounded(px(6.0))
            .bg(palette.bg_surface_elevated)
            .border_1()
            .border_color(palette.border_subtle)
            .text_size(px(palette.font_sm))
            .text_color(palette.text_primary)
            .cursor_pointer()
            .hover(|s| s.border_color(palette.accent))
            .on_click(move |_, window, cx| on_toggle_mini(window, cx))
            .child(mini_label),
    )
}
