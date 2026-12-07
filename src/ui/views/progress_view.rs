use chrono::DateTime;
use chrono::Local;
use gpui::Div;
use gpui::Entity;
use gpui::ParentElement as _;
use gpui::Styled as _;
use gpui::div;
use gpui::px;

use crate::app::state::StudyTimeState;
use crate::domain::progress::HistoryEventKind;
use crate::ui::components::badge::pill_badge;
use crate::ui::components::progress_bar::activity_bar_chart;
use crate::ui::components::progress_bar::progress_bar;
use crate::ui::themes::theme::ThemePalette;

/// Renders the Progress & History analytics view.
#[must_use]
pub fn render_progress_view(
    state: &StudyTimeState,
    _state_entity: Entity<StudyTimeState>,
    now: DateTime<Local>,
    palette: &ThemePalette,
) -> Div {
    let stats = state.productivity_stats(now);

    let mut root = div().flex().flex_col().gap(px(14.0)).w_full();

    // Top KPI row
    root = root.child(
        div()
            .flex()
            .gap(px(12.0))
            .w_full()
            .child(stat_tile(
                "Concluídas",
                stats.total_completed,
                palette.success,
                palette,
            ))
            .child(stat_tile(
                "Pendentes",
                stats.total_pending,
                palette.text_primary,
                palette,
            ))
            .child(stat_tile(
                "Atrasadas",
                stats.total_overdue,
                palette.danger,
                palette,
            ))
            .child(stat_tile(
                "Canceladas",
                stats.total_cancelled,
                palette.text_muted,
                palette,
            )),
    );

    // Rates + 7-day chart
    root = root.child(
        div()
            .flex()
            .gap(px(14.0))
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap(px(12.0))
                    .p(px(14.0))
                    .rounded(px(8.0))
                    .bg(palette.bg_surface)
                    .border_1()
                    .border_color(palette.border_subtle)
                    .child(
                        div()
                            .text_size(px(palette.font_base + 1.0))
                            .text_color(palette.text_primary)
                            .child("Taxas de Conclusão"),
                    )
                    .child(rate_row(
                        "Taxa diária",
                        stats.daily_completion_rate,
                        palette.accent,
                        palette,
                    ))
                    .child(rate_row(
                        "Taxa semanal",
                        stats.weekly_completion_rate,
                        palette.success,
                        palette,
                    ))
                    .child(rate_row(
                        "Taxa mensal",
                        stats.monthly_completion_rate,
                        palette.warning,
                        palette,
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap(px(8.0))
                    .p(px(14.0))
                    .rounded(px(8.0))
                    .bg(palette.bg_surface)
                    .border_1()
                    .border_color(palette.border_subtle)
                    .child(
                        div()
                            .text_size(px(palette.font_base + 1.0))
                            .text_color(palette.text_primary)
                            .child("Evolução dos Últimos 7 Dias"),
                    )
                    .child(activity_bar_chart(&stats.recent_days, palette)),
            ),
    );

    // Category progress breakdown
    let mut cat_panel = div()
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
                .text_size(px(palette.font_base + 1.0))
                .text_color(palette.text_primary)
                .child("Progresso por Categoria"),
        );

    for cat in &stats.by_category {
        cat_panel = cat_panel.child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(palette.font_sm))
                        .child(
                            div()
                                .text_color(palette.text_primary)
                                .child(cat.category_name.clone()),
                        )
                        .child(div().text_color(palette.text_secondary).child(format!(
                            "{} concluídas • {} pendentes • {} atrasadas ({:.0}%)",
                            cat.completed,
                            cat.pending,
                            cat.overdue,
                            cat.completion_rate() * 100.0
                        ))),
                )
                .child(progress_bar(
                    cat.completion_rate(),
                    gpui::rgb(cat.color_hex).into(),
                    6.0,
                    palette,
                )),
        );
    }
    root = root.child(cat_panel);

    // Persistent activity history log
    let mut history_panel = div()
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
                .child("Histórico de Atividades (SQLite)"),
        );

    if state.recent_history.is_empty() {
        history_panel = history_panel.child(
            div()
                .py(px(8.0))
                .text_size(px(palette.font_sm))
                .text_color(palette.text_muted)
                .child("Nenhum evento registrado ainda. Conclua, cancele ou reabra uma tarefa para iniciar o histórico."),
        );
    } else {
        for entry in &state.recent_history {
            let (badge_color, badge_bg) = match entry.kind {
                HistoryEventKind::TaskCompleted | HistoryEventKind::GoalAchieved => {
                    (palette.success, ThemePalette::soft_tint(0x34d399, 0.14))
                }
                HistoryEventKind::TaskReopened => {
                    (palette.warning, ThemePalette::soft_tint(0xfbbf24, 0.14))
                }
                HistoryEventKind::TaskCancelled => {
                    (palette.text_muted, palette.bg_surface_elevated)
                }
                HistoryEventKind::GoalMissed => {
                    (palette.danger, ThemePalette::soft_tint(0xf87171, 0.14))
                }
            };
            let timestamp_short = entry.occurred_at.get(0..16).unwrap_or(&entry.occurred_at);
            history_panel = history_panel.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .py(px(5.0))
                    .border_b_1()
                    .border_color(palette.border_subtle)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .text_size(px(palette.font_sm))
                                    .text_color(palette.text_primary)
                                    .child(entry.task_title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(palette.font_sm - 1.0))
                                    .text_color(palette.text_muted)
                                    .child(format!(
                                        "{} • {}",
                                        state.category_name(&entry.category_id),
                                        timestamp_short
                                    )),
                            ),
                    )
                    .child(pill_badge(
                        entry.kind.label(),
                        badge_color,
                        badge_bg,
                        palette,
                    )),
            );
        }
    }

    root.child(history_panel)
}

fn stat_tile(label: &str, value: usize, color: gpui::Hsla, palette: &ThemePalette) -> Div {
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
                .child(label.to_owned()),
        )
        .child(
            div()
                .text_size(px(palette.font_xl + 4.0))
                .text_color(color)
                .child(value.to_string()),
        )
}

fn rate_row(label: &str, ratio: f32, color: gpui::Hsla, palette: &ThemePalette) -> Div {
    div()
        .flex()
        .flex_col()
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
        .child(progress_bar(ratio, color, 7.0, palette))
}
