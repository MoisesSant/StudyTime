use chrono::Local;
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
use crate::domain::schedule::MyDayBucket;
use crate::domain::schedule::classify_my_day_bucket;
use crate::domain::settings::TopmostPreference;
use crate::domain::task::TaskItem;
use crate::domain::task::TaskStatus;
use crate::infrastructure::windows::window_control::set_window_topmost;
use crate::ui::components::badge::pill_badge;
use crate::ui::components::button::ButtonTone;
use crate::ui::components::button::action_button;
use crate::ui::components::progress_bar::progress_bar;
use crate::ui::components::task_row::TaskRowOptions;
use crate::ui::components::task_row::render_task_row;
use crate::ui::themes::theme::ThemePalette;

/// Compact productivity window displaying Daily Focus priorities, countdowns, and overdue tasks.
pub struct MiniWindowView {
    state: Entity<StudyTimeState>,
    _subscription: Subscription,
}

impl MiniWindowView {
    #[must_use]
    pub fn new(state: Entity<StudyTimeState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let topmost = state.read(cx).settings.appearance.mini_window_topmost;
        set_window_topmost(window, topmost);

        let sub_state = state.clone();
        window.on_window_should_close(cx, move |_window, cx| {
            sub_state.update(cx, |st, _| {
                st.mini_window = None;
                st.mini_window_visible = false;
            });
            true
        });

        let subscription = cx.observe(&state, |_, _, cx| {
            cx.notify();
        });

        Self {
            state,
            _subscription: subscription,
        }
    }
}

impl Render for MiniWindowView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Local::now();
        let st = self.state.read(cx);
        let palette = ThemePalette::from_appearance(&st.settings.appearance);
        let compact = st.settings.appearance.mini_window_compact;
        let is_topmost =
            st.settings.appearance.mini_window_topmost == TopmostPreference::AlwaysOnTop;

        let focus_tasks: Vec<TaskItem> = st
            .tasks
            .iter()
            .filter(|task| st.daily_focus.contains(&task.id))
            .cloned()
            .collect();
        let focus_done = focus_tasks
            .iter()
            .filter(|task| task.status == TaskStatus::Completed)
            .count();
        let focus_ratio = if focus_tasks.is_empty() {
            0.0
        } else {
            focus_done as f32 / focus_tasks.len() as f32
        };

        let upcoming_window = st.settings.task_behavior.upcoming_window_minutes;
        let urgent_tasks: Vec<TaskItem> = st
            .tasks
            .iter()
            .filter(|task| {
                task.status == TaskStatus::Pending
                    && !st.daily_focus.contains(&task.id)
                    && matches!(
                        classify_my_day_bucket(task, now, upcoming_window),
                        MyDayBucket::Overdue | MyDayBucket::Upcoming | MyDayBucket::Today
                    )
            })
            .take(8)
            .cloned()
            .collect();

        let pin_entity = self.state.clone();
        let open_main_state = self.state.clone();
        let open_main_btn = action_button(
            "mini-open-main",
            "Principal",
            ButtonTone::Primary,
            &palette,
            move |_, cx| {
                crate::show_or_open_main_window(open_main_state.clone(), cx);
            },
        );

        let mut body = div()
            .id("mini-scroll-body")
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .gap(px(if compact { 6.0 } else { 10.0 }))
            .p(px(if compact { 8.0 } else { 12.0 }));

        // Daily Focus block
        let mut focus_block = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(palette.font_sm))
                            .text_color(palette.text_secondary)
                            .child("DAILY FOCUS"),
                    )
                    .child(pill_badge(
                        format!("{focus_done}/{}", focus_tasks.len()),
                        palette.accent,
                        palette.accent_soft,
                        &palette,
                    )),
            )
            .child(progress_bar(focus_ratio, palette.accent, 4.0, &palette));

        if focus_tasks.is_empty() {
            focus_block = focus_block.child(
                div()
                    .py(px(6.0))
                    .text_size(px(palette.font_sm))
                    .text_color(palette.text_muted)
                    .child("Marque tarefas com ★ no My Day para acompanhar aqui."),
            );
        } else {
            for task in &focus_tasks {
                focus_block = append_mini_task_tree(
                    focus_block,
                    task,
                    0,
                    &st.tasks,
                    st,
                    self.state.clone(),
                    now,
                    &palette,
                );
            }
        }
        body = body.child(focus_block);

        // Upcoming & Overdue block
        let mut upcoming_block = div().flex().flex_col().gap(px(4.0)).child(
            div()
                .text_size(px(palette.font_sm))
                .text_color(palette.text_secondary)
                .child("PRÓXIMAS & ATRASADAS"),
        );

        if urgent_tasks.is_empty() {
            upcoming_block = upcoming_block.child(
                div()
                    .py(px(6.0))
                    .text_size(px(palette.font_sm))
                    .text_color(palette.text_muted)
                    .child("Tudo em dia!"),
            );
        } else {
            for task in &urgent_tasks {
                upcoming_block = append_mini_task_tree(
                    upcoming_block,
                    task,
                    0,
                    &st.tasks,
                    st,
                    self.state.clone(),
                    now,
                    &palette,
                );
            }
        }
        body = body.child(upcoming_block);

        // Root Mini Window frame
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(palette.bg_canvas)
            .text_color(palette.text_primary)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(12.0))
                    .py(px(8.0))
                    .bg(palette.bg_sidebar)
                    .border_b_1()
                    .border_color(palette.border_subtle)
                    .child(
                        div()
                            .text_size(px(palette.font_base))
                            .text_color(palette.text_primary)
                            .child("Study Time"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(action_button(
                                "mini-pin-toggle",
                                if is_topmost { "Fixo" } else { "Normal" },
                                if is_topmost {
                                    ButtonTone::Primary
                                } else {
                                    ButtonTone::Secondary
                                },
                                &palette,
                                move |win, cx| {
                                    let next_pref = pin_entity.update(cx, |state, cx| {
                                        let next =
                                            match state.settings.appearance.mini_window_topmost {
                                                TopmostPreference::AlwaysOnTop => {
                                                    TopmostPreference::Standard
                                                }
                                                TopmostPreference::Standard => {
                                                    TopmostPreference::AlwaysOnTop
                                                }
                                            };
                                        state.update_settings(|cfg| {
                                            cfg.appearance.mini_window_topmost = next;
                                        });
                                        cx.notify();
                                        next
                                    });
                                    set_window_topmost(win, next_pref);
                                },
                            ))
                            .child(open_main_btn),
                    ),
            )
            .child(body)
            .when_some(st.status_message.clone(), |el, msg| {
                let clear_entity = self.state.clone();
                el.child(
                    div()
                        .id("mini-status-bar")
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(10.0))
                        .py(px(6.0))
                        .bg(palette.bg_surface_elevated)
                        .border_t_1()
                        .border_color(palette.border_subtle)
                        .text_size(px(palette.font_sm - 1.0))
                        .text_color(palette.warning)
                        .on_click(move |_, _, cx| {
                            clear_entity.update(cx, |st, cx| {
                                st.status_message = None;
                                cx.notify();
                            });
                        })
                        .child(msg),
                )
            })
    }
}

#[allow(clippy::too_many_arguments)]
fn append_mini_task_tree(
    mut container: gpui::Div,
    task: &TaskItem,
    depth: usize,
    pool: &[TaskItem],
    state: &StudyTimeState,
    state_entity: Entity<StudyTimeState>,
    now: chrono::DateTime<Local>,
    palette: &ThemePalette,
) -> gpui::Div {
    container = container.child(render_task_row(
        task,
        state,
        state_entity.clone(),
        now,
        palette,
        TaskRowOptions {
            indent_level: depth.min(2),
            show_category_badge: false,
            show_obsidian_link: false,
            compact: true,
        },
    ));

    if state.is_task_expanded(&task.id) {
        for child_id in &task.child_ids {
            if let Some(child) = pool.iter().find(|item| &item.id == child_id) {
                container = append_mini_task_tree(
                    container,
                    child,
                    depth + 1,
                    pool,
                    state,
                    state_entity.clone(),
                    now,
                    palette,
                );
            }
        }
    }

    container
}

trait DivWhenSomeExt: Sized {
    fn when_some<T>(self, option: Option<T>, f: impl FnOnce(Self, T) -> Self) -> Self {
        match option {
            Some(val) => f(self, val),
            None => self,
        }
    }
}

impl DivWhenSomeExt for gpui::Div {}
