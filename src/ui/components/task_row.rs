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
use crate::domain::schedule::TemporalIndicator;
use crate::domain::schedule::evaluate_temporal;
use crate::domain::task::TaskItem;
use crate::domain::task::TaskStatus;
use crate::ui::components::badge::category_badge;
use crate::ui::components::badge::pill_badge;
use crate::ui::themes::theme::ThemePalette;

/// Configuration controlling optional metadata shown on a task row.
#[derive(Clone, Copy, Debug)]
pub struct TaskRowOptions {
    pub indent_level: usize,
    pub show_category_badge: bool,
    pub show_obsidian_link: bool,
    pub compact: bool,
}

/// Renders a single task row with checkbox, hierarchy controls, temporal indicator,
/// Daily Focus toggle, Cancel/Reopen toggle, and Obsidian link.
#[must_use]
pub fn render_task_row(
    task: &TaskItem,
    state: &StudyTimeState,
    state_entity: Entity<StudyTimeState>,
    now: DateTime<Local>,
    palette: &ThemePalette,
    options: TaskRowOptions,
) -> Div {
    let is_completed = task.status == TaskStatus::Completed;
    let is_cancelled = task.status == TaskStatus::Cancelled;
    let is_focused = state.daily_focus.contains(&task.id);
    let is_expanded = state.is_task_expanded(&task.id);

    let temporal = evaluate_temporal(task, now, state.settings.notifications.lead_time_minutes);

    let left_pad = if options.compact {
        px((options.indent_level * 14) as f32)
    } else {
        px((options.indent_level * 22) as f32)
    };

    let mut row = div()
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .pl(left_pad)
        .child({
            let mut card = div()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .gap(px(8.0))
                .px(px(10.0))
                .py(px(if options.compact { 6.0 } else { 8.0 }))
                .rounded(px(6.0))
                .bg(palette.bg_surface)
                .border_1()
                .border_color(if is_focused {
                    palette.accent.opacity(0.6)
                } else {
                    palette.border_subtle
                });

            // Left cluster: expand/collapse + checkbox + title + subtitle
            let mut left = div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .flex_1()
                .min_w(px(0.0));

            if task.has_children() {
                let expand_entity = state_entity.clone();
                let expand_id = task.id.clone();
                let arrow = if is_expanded { "▾" } else { "▸" };
                left = left.child(
                    div()
                        .id(format!("exp-{}", task.id.0))
                        .px(px(4.0))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .text_size(px(palette.font_sm))
                        .text_color(palette.text_muted)
                        .cursor_pointer()
                        .hover(|s| s.text_color(palette.text_primary))
                        .on_click(move |_, _, cx| {
                            let id = expand_id.clone();
                            expand_entity.update(cx, |st, cx| {
                                st.toggle_task_expanded(&id);
                                cx.notify();
                            });
                        })
                        .child(arrow),
                );
            } else if !options.compact {
                left = left.child(div().w(px(14.0)));
            }

            // Checkbox button
            let toggle_entity = state_entity.clone();
            let toggle_id = task.id.clone();
            let check_bg = if is_completed {
                palette.accent
            } else {
                gpui::Hsla::transparent_black()
            };
            let check_border = if is_completed {
                palette.accent
            } else {
                palette.border_strong
            };
            let check_glyph = if is_completed {
                "✓"
            } else if is_cancelled {
                "—"
            } else {
                ""
            };
            let check_text_color = if is_cancelled {
                palette.text_muted
            } else {
                gpui::rgb(0x111114).into()
            };

            left = left.child(
                div()
                    .id(format!("chk-{}", task.id.0))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(18.0))
                    .rounded(px(4.0))
                    .bg(check_bg)
                    .border_1()
                    .border_color(check_border)
                    .text_size(px(11.0))
                    .text_color(check_text_color)
                    .cursor_pointer()
                    .hover(|s| s.border_color(palette.accent))
                    .on_click(move |_, _, cx| {
                        let id = toggle_id.clone();
                        toggle_entity.update(cx, |st, cx| {
                            st.toggle_task(&id);
                            cx.notify();
                        });
                    })
                    .child(check_glyph),
            );

            // Title + optional location context
            let title_color = if is_completed || is_cancelled {
                palette.text_muted
            } else {
                palette.text_primary
            };

            let mut text_col = div().flex().flex_col().flex_1().min_w(px(0.0)).gap(px(2.0));
            text_col = text_col.child(
                div()
                    .text_size(px(if options.compact {
                        palette.font_sm
                    } else {
                        palette.font_base
                    }))
                    .text_color(title_color)
                    .child(task.title.clone()),
            );

            if !options.compact {
                let meta_text = match &task.section_heading {
                    Some(section) => format!("{}.md • {section}", task.file_stem),
                    None => format!("{}.md", task.file_stem),
                };
                text_col = text_col.child(
                    div()
                        .text_size(px(palette.font_sm - 1.0))
                        .text_color(palette.text_muted)
                        .child(meta_text),
                );
            }

            left = left.child(text_col);
            card = card.child(left);

            // Right cluster: temporal indicator, status badge, category badge, focus, cancel/reopen, Obsidian link
            let mut right = div().flex().flex_none().items_center().gap(px(6.0));

            if is_cancelled && !options.compact {
                right = right.child(pill_badge(
                    "Cancelada",
                    palette.text_muted,
                    palette.bg_surface_elevated,
                    palette,
                ));
            }

            match temporal {
                TemporalIndicator::Future {
                    date_display,
                    countdown_display,
                    is_imminent,
                    ..
                } => {
                    let badge_color = if is_imminent {
                        palette.warning
                    } else {
                        palette.text_secondary
                    };
                    let badge_bg = if is_imminent {
                        ThemePalette::soft_tint(0xfbbf24, 0.16)
                    } else {
                        palette.bg_surface_elevated
                    };
                    let text = if options.compact {
                        countdown_display
                    } else {
                        format!("{date_display} • {countdown_display}")
                    };
                    right = right.child(pill_badge(text, badge_color, badge_bg, palette));
                }
                TemporalIndicator::Overdue {
                    date_display,
                    overdue_display,
                    ..
                } => {
                    let text = if options.compact {
                        overdue_display
                    } else {
                        format!("{date_display} • {overdue_display}")
                    };
                    right = right.child(pill_badge(
                        text,
                        palette.danger,
                        ThemePalette::soft_tint(0xf87171, 0.16),
                        palette,
                    ));
                }
                TemporalIndicator::NoSchedule | TemporalIndicator::CompletedOnTime => {}
            }

            if options.show_category_badge && !options.compact {
                let cat_name = state.category_name(&task.category_id);
                let cat_color = state.category_color(&task.category_id);
                right = right.child(category_badge(cat_name, cat_color, palette));
            }

            // Daily Focus star toggle
            let focus_entity = state_entity.clone();
            let focus_id = task.id.clone();
            let star_glyph = if is_focused { "★" } else { "☆" };
            let star_color = if is_focused {
                palette.warning
            } else {
                palette.text_muted
            };
            right = right.child(
                div()
                    .id(format!("focus-{}", task.id.0))
                    .px(px(5.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .text_size(px(palette.font_base))
                    .text_color(star_color)
                    .cursor_pointer()
                    .hover(|s| s.bg(palette.bg_surface_elevated))
                    .on_click(move |_, _, cx| {
                        let id = focus_id.clone();
                        focus_entity.update(cx, |st, cx| {
                            st.toggle_daily_focus(&id);
                            cx.notify();
                        });
                    })
                    .child(star_glyph),
            );

            // Cancel / Reopen task status button (writes [-] or [ ] directly to Obsidian .md)
            let cancel_entity = state_entity.clone();
            let cancel_id = task.id.clone();
            let cancel_label = if is_cancelled {
                if options.compact { "↺" } else { "Reabrir" }
            } else if options.compact {
                "✕"
            } else {
                "Cancelar"
            };
            let cancel_hover_color = if is_cancelled {
                palette.accent
            } else {
                palette.danger
            };
            right = right.child(
                div()
                    .id(format!("cancel-{}", task.id.0))
                    .px(px(if options.compact { 5.0 } else { 7.0 }))
                    .py(px(if options.compact { 2.0 } else { 3.0 }))
                    .rounded(px(4.0))
                    .bg(palette.bg_surface_elevated)
                    .text_size(px(palette.font_sm - 1.0))
                    .text_color(palette.text_secondary)
                    .cursor_pointer()
                    .hover(move |s| s.text_color(cancel_hover_color))
                    .on_click(move |_, _, cx| {
                        let id = cancel_id.clone();
                        cancel_entity.update(cx, |st, cx| {
                            st.toggle_cancel_task(&id);
                            cx.notify();
                        });
                    })
                    .child(cancel_label),
            );

            if options.show_obsidian_link && !options.compact {
                let obs_entity = state_entity.clone();
                let file_path = task.file_path.clone();
                right = right.child(
                    div()
                        .id(format!("obs-{}", task.id.0))
                        .px(px(7.0))
                        .py(px(3.0))
                        .rounded(px(4.0))
                        .bg(palette.bg_surface_elevated)
                        .text_size(px(palette.font_sm - 1.0))
                        .text_color(palette.text_secondary)
                        .cursor_pointer()
                        .hover(|s| s.text_color(palette.text_primary))
                        .on_click(move |_, _, cx| {
                            let path = file_path.clone();
                            obs_entity.update(cx, |st, cx| {
                                st.open_task_in_obsidian(&path);
                                cx.notify();
                            });
                        })
                        .child("Obsidian"),
                );
            }

            card.child(right)
        });

    row = row.mt(px(3.0));
    row
}
