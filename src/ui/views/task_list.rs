use std::collections::HashSet;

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

use crate::app::state::StudyTimeState;
use crate::domain::task::TaskId;
use crate::domain::task::TaskItem;
use crate::domain::task::TaskSortOrder;
use crate::domain::task::TaskStatus;
use crate::ui::components::badge::pill_badge;
use crate::ui::components::button::ButtonTone;
use crate::ui::components::button::action_button;
use crate::ui::components::task_row::TaskRowOptions;
use crate::ui::components::task_row::render_task_row;
use crate::ui::themes::theme::ThemePalette;

/// Renders the hierarchical Task List view for all tasks or a specific category.
#[must_use]
pub fn render_task_list_view(
    state: &StudyTimeState,
    state_entity: Entity<StudyTimeState>,
    category_scope: Option<&str>,
    now: DateTime<Local>,
    palette: &ThemePalette,
) -> Div {
    let effective_category = category_scope.or(state.selected_category_filter.as_deref());
    let show_completed = state.settings.task_behavior.show_completed_tasks;
    let visible_tasks =
        state.sorted_filtered_tasks(effective_category, &state.search_query, show_completed);

    let pending_count = visible_tasks
        .iter()
        .filter(|t| t.status == TaskStatus::Pending)
        .count();
    let completed_count = visible_tasks
        .iter()
        .filter(|t| t.status == TaskStatus::Completed)
        .count();

    let mut root = div().flex().flex_col().gap(px(12.0)).w_full();

    // Filter & sort toolbar
    let mut toolbar = div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .p(px(12.0))
        .rounded(px(8.0))
        .bg(palette.bg_surface)
        .border_1()
        .border_color(palette.border_subtle);

    let mut counts = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(pill_badge(
            format!("{pending_count} pendentes"),
            palette.text_primary,
            palette.bg_surface_elevated,
            palette,
        ))
        .child(pill_badge(
            format!("{completed_count} concluídas"),
            palette.success,
            ThemePalette::soft_tint(0x34d399, 0.14),
            palette,
        ));

    if category_scope.is_none() {
        let all_entity = state_entity.clone();
        let all_active = state.selected_category_filter.is_none();
        counts = counts.child(category_filter_chip(
            "Todas",
            all_active,
            palette,
            move |cx| {
                all_entity.update(cx, |st, cx| {
                    st.selected_category_filter = None;
                    cx.notify();
                });
            },
        ));

        for cat in &state.categories {
            let cat_entity = state_entity.clone();
            let cat_id = cat.id.clone();
            let active = state.selected_category_filter.as_deref() == Some(cat.id.as_str());
            counts = counts.child(category_filter_chip(
                &cat.name,
                active,
                palette,
                move |cx| {
                    let id = cat_id.clone();
                    cat_entity.update(cx, |st, cx| {
                        st.selected_category_filter = Some(id);
                        cx.notify();
                    });
                },
            ));
        }
    }

    toolbar = toolbar.child(counts);

    // Right toolbar controls: show/hide completed + cycle sort order
    let toggle_completed_entity = state_entity.clone();
    let sort_entity = state_entity.clone();
    let current_sort = state.settings.task_behavior.sort_order;
    let completed_label = if show_completed {
        "Ocultar concluídas"
    } else {
        "Mostrar concluídas"
    };

    toolbar = toolbar.child(
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(action_button(
                "toggle-show-completed",
                completed_label,
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    toggle_completed_entity.update(cx, |st, cx| {
                        st.update_settings(|cfg| {
                            cfg.task_behavior.show_completed_tasks =
                                !cfg.task_behavior.show_completed_tasks;
                        });
                        cx.notify();
                    });
                },
            ))
            .child(action_button(
                "cycle-sort-order",
                format!("Ordenar: {}", current_sort.label()),
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    sort_entity.update(cx, |st, cx| {
                        let all = TaskSortOrder::all();
                        let idx = all
                            .iter()
                            .position(|item| *item == st.settings.task_behavior.sort_order)
                            .unwrap_or(0);
                        let next = all[(idx + 1) % all.len()];
                        st.update_settings(|cfg| {
                            cfg.task_behavior.sort_order = next;
                        });
                        cx.notify();
                    });
                },
            )),
    );

    root = root.child(toolbar);

    // Task hierarchy panel
    let mut list_panel = div().flex().flex_col().gap(px(2.0)).w_full();

    if visible_tasks.is_empty() {
        list_panel = list_panel.child(
            div()
                .p(px(20.0))
                .rounded(px(8.0))
                .bg(palette.bg_surface)
                .border_1()
                .border_color(palette.border_subtle)
                .text_size(px(palette.font_base))
                .text_color(palette.text_muted)
                .child("Nenhuma tarefa encontrada para os filtros atuais."),
        );
    } else if current_sort == TaskSortOrder::OriginalOrder && state.search_query.trim().is_empty() {
        // Render true parent-child tree preserving original Markdown hierarchy
        let visible_ids: HashSet<TaskId> = visible_tasks.iter().map(|t| t.id.clone()).collect();
        let roots: Vec<&TaskItem> = visible_tasks
            .iter()
            .filter(|task| {
                task.parent_id
                    .as_ref()
                    .is_none_or(|pid| !visible_ids.contains(pid))
            })
            .collect();

        for root_task in roots {
            list_panel = append_task_subtree(
                list_panel,
                root_task,
                0,
                &visible_tasks,
                state,
                state_entity.clone(),
                now,
                palette,
                category_scope.is_none(),
            );
        }
    } else {
        for task in &visible_tasks {
            list_panel = list_panel.child(render_task_row(
                task,
                state,
                state_entity.clone(),
                now,
                palette,
                TaskRowOptions {
                    indent_level: 0,
                    show_category_badge: category_scope.is_none(),
                    show_obsidian_link: true,
                    compact: false,
                },
            ));
        }
    }

    root.child(list_panel)
}

#[allow(clippy::too_many_arguments)]
fn append_task_subtree(
    mut container: Div,
    task: &TaskItem,
    depth: usize,
    pool: &[TaskItem],
    state: &StudyTimeState,
    state_entity: Entity<StudyTimeState>,
    now: DateTime<Local>,
    palette: &ThemePalette,
    show_category_badge: bool,
) -> Div {
    container = container.child(render_task_row(
        task,
        state,
        state_entity.clone(),
        now,
        palette,
        TaskRowOptions {
            indent_level: depth.min(4),
            show_category_badge,
            show_obsidian_link: true,
            compact: false,
        },
    ));

    if state.is_task_expanded(&task.id) {
        for child_id in &task.child_ids {
            if let Some(child) = pool.iter().find(|item| &item.id == child_id) {
                container = append_task_subtree(
                    container,
                    child,
                    depth + 1,
                    pool,
                    state,
                    state_entity.clone(),
                    now,
                    palette,
                    show_category_badge,
                );
            }
        }
    }

    container
}

fn category_filter_chip(
    label: &str,
    active: bool,
    palette: &ThemePalette,
    on_click: impl Fn(&mut gpui::App) + 'static,
) -> gpui::Stateful<Div> {
    let bg = if active {
        palette.accent_soft
    } else {
        palette.bg_surface_elevated
    };
    let fg = if active {
        palette.accent
    } else {
        palette.text_secondary
    };

    div()
        .id(format!("filter-chip-{label}"))
        .px(px(8.0))
        .py(px(4.0))
        .rounded(px(999.0))
        .bg(bg)
        .text_size(px(palette.font_sm - 1.0))
        .text_color(fg)
        .cursor_pointer()
        .hover(|s| s.text_color(palette.text_primary))
        .on_click(move |_, _, cx| on_click(cx))
        .child(label.to_owned())
}
