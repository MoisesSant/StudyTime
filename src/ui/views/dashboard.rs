use chrono::DateTime;
use chrono::Local;
use gpui::Div;
use gpui::Entity;
use gpui::InteractiveElement as _;
use gpui::ParentElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::Styled as _;
use gpui::div;
use gpui::px;

use crate::app::state::SourcePickMode;
use crate::app::state::StudyTimeState;
use crate::app::state::prompt_add_sources;
use crate::domain::schedule::MyDayBucket;
use crate::domain::schedule::classify_my_day_bucket;
use crate::domain::task::TaskStatus;
use crate::ui::components::badge::pill_badge;
use crate::ui::components::button::ButtonTone;
use crate::ui::components::button::action_button;
use crate::ui::components::progress_bar::progress_bar;
use crate::ui::components::task_row::TaskRowOptions;
use crate::ui::components::task_row::render_task_row;
use crate::ui::navigation::Route;
use crate::ui::themes::theme::ThemePalette;

/// Renders the Dashboard view: today's summary, upcoming, overdue, goals, progress, categories, and recent activity.
#[must_use]
pub fn render_dashboard(
    state: &StudyTimeState,
    state_entity: Entity<StudyTimeState>,
    now: DateTime<Local>,
    palette: &ThemePalette,
) -> Div {
    let stats = state.productivity_stats(now);

    let mut root = div().flex().flex_col().gap(px(16.0)).w_full();

    // Onboarding banner when no Obsidian directory or .md file has been added yet
    if state.directories.is_empty() {
        let add_dir_entity = state_entity.clone();
        let add_file_entity = state_entity.clone();
        let settings_entity = state_entity.clone();
        root = root.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .p(px(14.0))
                .rounded(px(8.0))
                .bg(palette.bg_surface)
                .border_1()
                .border_color(palette.accent.opacity(0.5))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .text_size(px(palette.font_base + 1.0))
                                .text_color(palette.text_primary)
                                .child("Conecte seu vault do Obsidian"),
                        )
                        .child(
                            div()
                                .text_size(px(palette.font_sm))
                                .text_color(palette.text_secondary)
                                .child("Adicione diretórios locais ou arquivos .md individuais para sincronizar tarefas e subtarefas em tempo real."),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(action_button(
                            "dash-add-dir",
                            "Adicionar diretório",
                            ButtonTone::Primary,
                            palette,
                            move |_, cx| {
                                prompt_add_sources(
                                    add_dir_entity.clone(),
                                    SourcePickMode::Directories,
                                    cx,
                                );
                            },
                        ))
                        .child(action_button(
                            "dash-add-file",
                            "Adicionar arquivo .md",
                            ButtonTone::Secondary,
                            palette,
                            move |_, cx| {
                                prompt_add_sources(
                                    add_file_entity.clone(),
                                    SourcePickMode::MarkdownFiles,
                                    cx,
                                );
                            },
                        ))
                        .child(action_button(
                            "dash-open-settings",
                            "Configurações",
                            ButtonTone::Secondary,
                            palette,
                            move |_, cx| {
                                settings_entity.update(cx, |st, cx| {
                                    st.active_route = Route::Settings;
                                    cx.notify();
                                });
                            },
                        )),
                ),
        );
    }

    // KPI Summary Cards Row
    let summary_cards = div()
        .flex()
        .gap(px(12.0))
        .w_full()
        .child(kpi_card(
            "Pendentes",
            stats.total_pending.to_string(),
            "tarefas ativas",
            palette.text_primary,
            palette,
        ))
        .child(kpi_card(
            "Concluídas",
            stats.total_completed.to_string(),
            "nos arquivos Markdown",
            palette.success,
            palette,
        ))
        .child(kpi_card(
            "Atrasadas",
            stats.total_overdue.to_string(),
            "precisam de atenção",
            if stats.total_overdue > 0 {
                palette.danger
            } else {
                palette.text_secondary
            },
            palette,
        ))
        .child(kpi_card(
            "Daily Focus",
            format!(
                "{}/{}",
                stats.daily_focus_completed, stats.daily_focus_total
            ),
            "prioridades de hoje",
            palette.accent,
            palette,
        ));

    root = root.child(summary_cards);

    // Daily Progress & Goals Strip
    let goals_card = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .p(px(14.0))
        .rounded(px(8.0))
        .bg(palette.bg_surface)
        .border_1()
        .border_color(palette.border_subtle)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(palette.font_base + 1.0))
                        .text_color(palette.text_primary)
                        .child("Progresso & Metas Atuais"),
                )
                .child(
                    div()
                        .text_size(px(palette.font_sm))
                        .text_color(palette.text_secondary)
                        .child(format!(
                            "Diário: {:.0}%  •  Semanal: {:.0}%  •  Mensal: {:.0}%",
                            stats.daily_completion_rate * 100.0,
                            stats.weekly_completion_rate * 100.0,
                            stats.monthly_completion_rate * 100.0,
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .gap(px(14.0))
                .w_full()
                .child(goal_meter(
                    "Diário",
                    stats.daily_completion_rate,
                    palette.accent,
                    palette,
                ))
                .child(goal_meter(
                    "Semanal",
                    stats.weekly_completion_rate,
                    palette.success,
                    palette,
                ))
                .child(goal_meter(
                    "Mensal",
                    stats.monthly_completion_rate,
                    palette.warning,
                    palette,
                )),
        );

    root = root.child(goals_card);

    // Two-column operational area: Overdue + Upcoming | Categories + Recent Activity
    let upcoming_window = state.settings.task_behavior.upcoming_window_minutes;
    let overdue_tasks: Vec<_> = state
        .tasks
        .iter()
        .filter(|task| {
            task.status == TaskStatus::Pending
                && classify_my_day_bucket(task, now, upcoming_window) == MyDayBucket::Overdue
        })
        .take(5)
        .cloned()
        .collect();

    let upcoming_tasks: Vec<_> = state
        .tasks
        .iter()
        .filter(|task| {
            task.status == TaskStatus::Pending
                && matches!(
                    classify_my_day_bucket(task, now, upcoming_window),
                    MyDayBucket::Upcoming | MyDayBucket::Today
                )
        })
        .take(6)
        .cloned()
        .collect();

    let mut left_col = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.0))
        .gap(px(12.0));

    // Overdue Section
    let mut overdue_panel = section_panel("Tarefas Atrasadas", palette);
    if overdue_tasks.is_empty() {
        overdue_panel =
            overdue_panel.child(empty_hint("Nenhuma tarefa atrasada no momento.", palette));
    } else {
        for task in &overdue_tasks {
            overdue_panel = overdue_panel.child(render_task_row(
                task,
                state,
                state_entity.clone(),
                now,
                palette,
                TaskRowOptions {
                    indent_level: 0,
                    show_category_badge: true,
                    show_obsidian_link: false,
                    compact: false,
                },
            ));
        }
    }
    left_col = left_col.child(overdue_panel);

    // Upcoming & Today Section
    let mut upcoming_panel = section_panel("Próximas & Hoje", palette);
    if upcoming_tasks.is_empty() {
        upcoming_panel = upcoming_panel.child(empty_hint(
            "Nenhuma tarefa agendada para hoje ou próximos horários.",
            palette,
        ));
    } else {
        for task in &upcoming_tasks {
            upcoming_panel = upcoming_panel.child(render_task_row(
                task,
                state,
                state_entity.clone(),
                now,
                palette,
                TaskRowOptions {
                    indent_level: 0,
                    show_category_badge: true,
                    show_obsidian_link: false,
                    compact: false,
                },
            ));
        }
    }
    left_col = left_col.child(upcoming_panel);

    // Right column: Study Categories + Recent Activity
    let mut right_col = div()
        .flex()
        .flex_col()
        .w(px(330.0))
        .flex_none()
        .gap(px(12.0));

    let mut cat_panel = section_panel("Categorias", palette);
    for cat in &stats.by_category {
        let cat_entity = state_entity.clone();
        let cat_id = cat.category_id.clone();
        let cat_route = match cat_id.as_str() {
            "daily_tasks" => Route::DailyGoals,
            "weekly_goals" => Route::WeeklyGoals,
            "monthly_goals" => Route::MonthlyGoals,
            "studies" => Route::Studies,
            "projects" => Route::Projects,
            other => Route::Category(other.to_owned()),
        };

        cat_panel = cat_panel.child(
            div()
                .id(format!("dash-cat-{}", cat.category_id))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .p(px(8.0))
                .rounded(px(6.0))
                .bg(palette.bg_surface_elevated)
                .cursor_pointer()
                .hover(|s| s.border_1().border_color(palette.border_strong))
                .on_click(move |_, _, cx| {
                    let route = cat_route.clone();
                    cat_entity.update(cx, |st, cx| {
                        st.active_route = route;
                        cx.notify();
                    });
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(palette.font_sm))
                                .text_color(palette.text_primary)
                                .child(cat.category_name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(palette.font_sm - 1.0))
                                .text_color(palette.text_secondary)
                                .child(format!("{} pend. / {} concl.", cat.pending, cat.completed)),
                        ),
                )
                .child(progress_bar(
                    cat.completion_rate(),
                    gpui::rgb(cat.color_hex).into(),
                    5.0,
                    palette,
                )),
        );
    }
    right_col = right_col.child(cat_panel);

    let mut activity_panel = section_panel("Atividades Recentes", palette);
    if state.recent_history.is_empty() {
        activity_panel =
            activity_panel.child(empty_hint("Nenhuma atividade registrada ainda.", palette));
    } else {
        for entry in state.recent_history.iter().take(6) {
            let color = match entry.kind {
                crate::domain::progress::HistoryEventKind::TaskCompleted
                | crate::domain::progress::HistoryEventKind::GoalAchieved => palette.success,
                crate::domain::progress::HistoryEventKind::TaskReopened => palette.warning,
                crate::domain::progress::HistoryEventKind::TaskCancelled => palette.text_muted,
                crate::domain::progress::HistoryEventKind::GoalMissed => palette.danger,
            };
            activity_panel = activity_panel.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .py(px(4.0))
                    .child(
                        div()
                            .text_size(px(palette.font_sm))
                            .text_color(palette.text_primary)
                            .flex_1()
                            .min_w(px(0.0))
                            .child(entry.task_title.clone()),
                    )
                    .child(pill_badge(
                        entry.kind.label(),
                        color,
                        palette.bg_surface_elevated,
                        palette,
                    )),
            );
        }
    }
    right_col = right_col.child(activity_panel);

    root.child(
        div()
            .flex()
            .items_start()
            .gap(px(14.0))
            .w_full()
            .child(left_col)
            .child(right_col),
    )
}

fn kpi_card(
    title: &str,
    value: String,
    subtitle: &str,
    value_color: gpui::Hsla,
    palette: &ThemePalette,
) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .gap(px(4.0))
        .p(px(14.0))
        .rounded(px(8.0))
        .bg(palette.bg_surface)
        .border_1()
        .border_color(palette.border_subtle)
        .child(
            div()
                .text_size(px(palette.font_sm))
                .text_color(palette.text_secondary)
                .child(title.to_owned()),
        )
        .child(
            div()
                .text_size(px(palette.font_xl + 4.0))
                .text_color(value_color)
                .child(value),
        )
        .child(
            div()
                .text_size(px(palette.font_sm - 1.0))
                .text_color(palette.text_muted)
                .child(subtitle.to_owned()),
        )
}

fn goal_meter(label: &str, ratio: f32, color: gpui::Hsla, palette: &ThemePalette) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .gap(px(4.0))
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(palette.font_sm))
                .text_color(palette.text_secondary)
                .child(label.to_owned())
                .child(format!("{:.0}%", ratio * 100.0)),
        )
        .child(progress_bar(ratio, color, 6.0, palette))
}

fn section_panel(title: &str, palette: &ThemePalette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .p(px(14.0))
        .rounded(px(8.0))
        .bg(palette.bg_surface)
        .border_1()
        .border_color(palette.border_subtle)
        .child(
            div()
                .text_size(px(palette.font_base + 1.0))
                .text_color(palette.text_primary)
                .mb(px(4.0))
                .child(title.to_owned()),
        )
}

fn empty_hint(text: &str, palette: &ThemePalette) -> Div {
    div()
        .py(px(8.0))
        .text_size(px(palette.font_sm))
        .text_color(palette.text_muted)
        .child(text.to_owned())
}
