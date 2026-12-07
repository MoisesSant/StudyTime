use chrono::Local;
use gpui::AppContext as _;
use gpui::Context;
use gpui::Entity;
use gpui::InteractiveElement as _;
use gpui::IntoElement;
use gpui::ParentElement as _;
use gpui::Render;
use gpui::StatefulInteractiveElement as _;
use gpui::Styled as _;
use gpui::Subscription;
use gpui::Window;
use gpui::div;
use gpui::px;

use crate::app::state::StudyTimeState;
use crate::domain::settings::CloseAction;
use crate::infrastructure::windows::window_control::hide_native_window;
use crate::ui::components::button::ButtonTone;
use crate::ui::components::button::action_button;
use crate::ui::components::sidebar::render_sidebar;
use crate::ui::components::text_input::SimpleTextInput;
use crate::ui::navigation::Route;
use crate::ui::themes::theme::ThemePalette;
use crate::ui::views::dashboard::render_dashboard;
use crate::ui::views::my_day::render_my_day;
use crate::ui::views::progress_view::render_progress_view;
use crate::ui::views::settings_view::render_settings_view;
use crate::ui::views::task_list::render_task_list_view;

/// Main desktop productivity window with collapsible sidebar and modular routes.
pub struct MainWindowView {
    state: Entity<StudyTimeState>,
    search_input: Entity<SimpleTextInput>,
    category_input: Entity<SimpleTextInput>,
    dir_label_input: Entity<SimpleTextInput>,
    overdue_repeat_input: Entity<SimpleTextInput>,
    _subscription: Subscription,
}

impl MainWindowView {
    #[must_use]
    pub fn new(state: Entity<StudyTimeState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let initial_palette = ThemePalette::from_appearance(&state.read(cx).settings.appearance);
        let initial_repeat = state
            .read(cx)
            .settings
            .notifications
            .overdue_repeat_minutes
            .to_string();

        let search_state = state.clone();
        let search_input = cx.new(|cx| {
            let mut input = SimpleTextInput::new(
                "Buscar tarefas, arquivos ou seções...",
                initial_palette.clone(),
                cx,
            );
            input.set_on_change(move |text, cx| {
                let query = text.to_owned();
                search_state.update(cx, |st, cx| {
                    st.search_query = query;
                    cx.notify();
                });
            });
            input
        });

        let category_input =
            cx.new(|cx| SimpleTextInput::new("Nome da categoria...", initial_palette.clone(), cx));
        let dir_label_input =
            cx.new(|cx| SimpleTextInput::new("Nome personalizado...", initial_palette.clone(), cx));
        let overdue_repeat_input = cx.new(|cx| {
            let mut input = SimpleTextInput::new("Min", initial_palette, cx);
            input.set_text(initial_repeat, cx);
            input
        });

        let close_state = state.clone();
        window.on_window_should_close(cx, move |window, cx| {
            let close_action = close_state.read(cx).settings.application.close_action;
            match close_action {
                CloseAction::MinimizeToTray => {
                    hide_native_window(window);
                    close_state.update(cx, |st, _| {
                        st.main_window_visible = false;
                    });
                    false
                }
                CloseAction::QuitApplication => {
                    close_state.update(cx, |st, _| {
                        st.main_window = None;
                        st.main_window_visible = false;
                    });
                    cx.spawn(async move |cx| {
                        cx.update(|cx| cx.quit());
                    })
                    .detach();
                    true
                }
            }
        });

        let subscription = cx.observe(&state, |this, state_entity, cx| {
            let next_palette =
                ThemePalette::from_appearance(&state_entity.read(cx).settings.appearance);
            this.search_input
                .update(cx, |input, _| input.set_palette(next_palette.clone()));
            this.category_input
                .update(cx, |input, _| input.set_palette(next_palette.clone()));
            this.dir_label_input
                .update(cx, |input, _| input.set_palette(next_palette.clone()));
            this.overdue_repeat_input
                .update(cx, |input, _| input.set_palette(next_palette));
            cx.notify();
        });

        Self {
            state,
            search_input,
            category_input,
            dir_label_input,
            overdue_repeat_input,
            _subscription: subscription,
        }
    }
}

impl Render for MainWindowView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Local::now();
        let st = self.state.read(cx);
        let palette = ThemePalette::from_appearance(&st.settings.appearance);

        let route_title = match &st.active_route {
            Route::Category(cat_id) => st.category_name(cat_id).to_owned(),
            other => other.title().to_owned(),
        };

        let mini_handler_state = self.state.clone();
        let sync_entity = self.state.clone();

        let sidebar = render_sidebar(st, self.state.clone(), &palette, move |_win, cx| {
            crate::toggle_mini_window(mini_handler_state.clone(), cx);
        });

        let content_view = match &st.active_route {
            Route::Dashboard => render_dashboard(st, self.state.clone(), now, &palette),
            Route::MyDay => render_my_day(st, self.state.clone(), now, &palette),
            Route::Tasks => render_task_list_view(st, self.state.clone(), None, now, &palette),
            Route::DailyGoals
            | Route::WeeklyGoals
            | Route::MonthlyGoals
            | Route::Studies
            | Route::Projects
            | Route::Category(_) => {
                let scope = st.active_route.category_id();
                render_task_list_view(st, self.state.clone(), scope, now, &palette)
            }
            Route::Progress => render_progress_view(st, self.state.clone(), now, &palette),
            Route::Settings => render_settings_view(
                st,
                self.state.clone(),
                &self.category_input,
                &self.dir_label_input,
                &self.overdue_repeat_input,
                &palette,
            ),
        };

        let date_label = now.format("%d/%m/%Y • %H:%M").to_string();

        let mut main_area = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .bg(palette.bg_canvas);

        // Top header bar
        main_area = main_area.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .px(px(20.0))
                .py(px(12.0))
                .border_b_1()
                .border_color(palette.border_subtle)
                .bg(palette.bg_sidebar)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(palette.font_xl))
                                .text_color(palette.text_primary)
                                .child(route_title),
                        )
                        .child(
                            div()
                                .text_size(px(palette.font_sm - 1.0))
                                .text_color(palette.text_muted)
                                .child(date_label),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().w(px(270.0)).child(self.search_input.clone()))
                        .child(action_button(
                            "header-sync-btn",
                            "Sincronizar",
                            ButtonTone::Secondary,
                            &palette,
                            move |_, cx| {
                                sync_entity.update(cx, |st, cx| {
                                    st.full_rescan();
                                    cx.notify();
                                });
                            },
                        )),
                ),
        );

        // Optional status / error banner
        if let Some(msg) = &st.status_message {
            let dismiss_entity = self.state.clone();
            main_area = main_area.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(20.0))
                    .py(px(8.0))
                    .bg(palette.bg_surface_elevated)
                    .border_b_1()
                    .border_color(palette.border_subtle)
                    .child(
                        div()
                            .text_size(px(palette.font_sm))
                            .text_color(palette.warning)
                            .child(msg.clone()),
                    )
                    .child(
                        div()
                            .id("dismiss-banner")
                            .px(px(8.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .text_size(px(palette.font_sm))
                            .text_color(palette.text_secondary)
                            .cursor_pointer()
                            .on_click(move |_, _, cx| {
                                dismiss_entity.update(cx, |st, cx| {
                                    st.status_message = None;
                                    cx.notify();
                                });
                            })
                            .child("Fechar"),
                    ),
            );
        }

        // Scrollable route body
        main_area = main_area.child(
            div()
                .id("main-content-scroll")
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .overflow_y_scroll()
                .p(px(20.0))
                .child(content_view),
        );

        div()
            .flex()
            .size_full()
            .bg(palette.bg_canvas)
            .text_color(palette.text_primary)
            .child(sidebar)
            .child(main_area)
    }
}
