use chrono::DateTime;
use chrono::Local;
use gpui::Div;
use gpui::Entity;
use gpui::ParentElement as _;
use gpui::Styled as _;
use gpui::div;
use gpui::px;

use crate::app::state::StudyTimeState;
use crate::domain::schedule::MyDayBucket;
use crate::domain::schedule::classify_my_day_bucket;
use crate::domain::task::TaskItem;
use crate::domain::task::TaskStatus;
use crate::ui::components::badge::pill_badge;
use crate::ui::components::progress_bar::progress_bar;
use crate::ui::components::task_row::TaskRowOptions;
use crate::ui::components::task_row::render_task_row;
use crate::ui::themes::theme::ThemePalette;

/// Renders the My Day planning workspace with Daily Focus and temporal buckets.
#[must_use]
pub fn render_my_day(
    state: &StudyTimeState,
    state_entity: Entity<StudyTimeState>,
    now: DateTime<Local>,
    palette: &ThemePalette,
) -> Div {
    let mut root = div().flex().flex_col().gap(px(16.0)).w_full();

    // Daily Focus Section
    let focus_tasks: Vec<TaskItem> = state
        .tasks
        .iter()
        .filter(|task| state.daily_focus.contains(&task.id))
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

    let mut focus_panel = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .p(px(14.0))
        .rounded(px(8.0))
        .bg(palette.bg_surface)
        .border_1()
        .border_color(palette.accent.opacity(0.45))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(palette.font_lg))
                                .text_color(palette.text_primary)
                                .child("Daily Focus"),
                        )
                        .child(pill_badge(
                            format!("{focus_done}/{}", focus_tasks.len()),
                            palette.accent,
                            palette.accent_soft,
                            palette,
                        )),
                )
                .child(
                    div()
                        .text_size(px(palette.font_sm))
                        .text_color(palette.text_secondary)
                        .child("Clique na estrela (☆) em qualquer tarefa para destacá-la aqui e na Mini Janela"),
                ),
        )
        .child(progress_bar(focus_ratio, palette.accent, 6.0, palette));

    if focus_tasks.is_empty() {
        focus_panel = focus_panel.child(
            div()
                .py(px(8.0))
                .text_size(px(palette.font_sm))
                .text_color(palette.text_muted)
                .child("Nenhuma tarefa prioritária selecionada para hoje."),
        );
    } else {
        for task in &focus_tasks {
            focus_panel = focus_panel.child(render_task_row(
                task,
                state,
                state_entity.clone(),
                now,
                palette,
                TaskRowOptions {
                    indent_level: 0,
                    show_category_badge: true,
                    show_obsidian_link: true,
                    compact: false,
                },
            ));
        }
    }

    root = root.child(focus_panel);

    // Organize active tasks across all watched directories into My Day buckets
    let upcoming_window = state.settings.task_behavior.upcoming_window_minutes;
    let show_completed = state.settings.task_behavior.show_completed_tasks;
    let filtered = state.sorted_filtered_tasks(None, &state.search_query, show_completed);

    let mut overdue = Vec::new();
    let mut upcoming = Vec::new();
    let mut today = Vec::new();
    let mut unscheduled = Vec::new();

    for task in filtered {
        match classify_my_day_bucket(&task, now, upcoming_window) {
            MyDayBucket::Overdue => overdue.push(task),
            MyDayBucket::Upcoming => upcoming.push(task),
            MyDayBucket::Today => today.push(task),
            MyDayBucket::Unscheduled => unscheduled.push(task),
        }
    }

    root = root
        .child(render_bucket(
            MyDayBucket::Overdue.title(),
            &overdue,
            palette.danger,
            state,
            state_entity.clone(),
            now,
            palette,
        ))
        .child(render_bucket(
            MyDayBucket::Upcoming.title(),
            &upcoming,
            palette.warning,
            state,
            state_entity.clone(),
            now,
            palette,
        ))
        .child(render_bucket(
            MyDayBucket::Today.title(),
            &today,
            palette.accent,
            state,
            state_entity.clone(),
            now,
            palette,
        ))
        .child(render_bucket(
            MyDayBucket::Unscheduled.title(),
            &unscheduled,
            palette.text_secondary,
            state,
            state_entity,
            now,
            palette,
        ));

    root
}

fn render_bucket(
    title: &str,
    items: &[TaskItem],
    badge_color: gpui::Hsla,
    state: &StudyTimeState,
    state_entity: Entity<StudyTimeState>,
    now: DateTime<Local>,
    palette: &ThemePalette,
) -> Div {
    let mut panel = div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .p(px(14.0))
        .rounded(px(8.0))
        .bg(palette.bg_surface)
        .border_1()
        .border_color(palette.border_subtle)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .mb(px(4.0))
                .child(
                    div()
                        .text_size(px(palette.font_base + 1.0))
                        .text_color(palette.text_primary)
                        .child(title.to_owned()),
                )
                .child(pill_badge(
                    items.len().to_string(),
                    badge_color,
                    palette.bg_surface_elevated,
                    palette,
                )),
        );

    if items.is_empty() {
        panel = panel.child(
            div()
                .py(px(6.0))
                .text_size(px(palette.font_sm))
                .text_color(palette.text_muted)
                .child("Nenhuma tarefa nesta seção."),
        );
    } else {
        for task in items {
            panel = panel.child(render_task_row(
                task,
                state,
                state_entity.clone(),
                now,
                palette,
                TaskRowOptions {
                    indent_level: 0,
                    show_category_badge: true,
                    show_obsidian_link: true,
                    compact: false,
                },
            ));
        }
    }

    panel
}
