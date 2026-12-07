use gpui::Div;
use gpui::Hsla;
use gpui::ParentElement as _;
use gpui::Styled as _;
use gpui::div;
use gpui::px;
use gpui::relative;

use crate::domain::progress::DailyActivityPoint;
use crate::ui::themes::theme::ThemePalette;

/// Renders a horizontal progress bar (`ratio` clamped to `0.0..=1.0`).
#[must_use]
pub fn progress_bar(ratio: f32, fill_color: Hsla, height_px: f32, palette: &ThemePalette) -> Div {
    let clamped = ratio.clamp(0.0, 1.0);
    div()
        .w_full()
        .h(px(height_px))
        .rounded(px(height_px / 2.0))
        .bg(palette.bg_surface_elevated)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(relative(clamped))
                .rounded(px(height_px / 2.0))
                .bg(fill_color),
        )
}

/// Renders a minimalist 7-day activity bar chart for the Progress view.
#[must_use]
pub fn activity_bar_chart(points: &[DailyActivityPoint], palette: &ThemePalette) -> Div {
    let max_val = points
        .iter()
        .map(|pt| pt.completed_count)
        .max()
        .unwrap_or(1)
        .max(1);

    let mut row = div()
        .flex()
        .items_end()
        .justify_between()
        .gap(px(10.0))
        .w_full()
        .h(px(120.0))
        .pt(px(8.0));

    for point in points {
        let ratio = (point.completed_count as f32 / max_val as f32).clamp(0.08, 1.0);
        let bar_height = if point.completed_count == 0 {
            px(4.0)
        } else {
            px(80.0 * ratio)
        };
        let bar_color = if point.completed_count == 0 {
            palette.border_subtle
        } else {
            palette.accent
        };

        row = row.child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .items_center()
                .justify_end()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(palette.text_muted)
                        .child(point.completed_count.to_string()),
                )
                .child(
                    div()
                        .w(px(24.0))
                        .h(bar_height)
                        .rounded(px(4.0))
                        .bg(bar_color),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(palette.text_secondary)
                        .child(point.date_label.clone()),
                ),
        );
    }

    row
}
