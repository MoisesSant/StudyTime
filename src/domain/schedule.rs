use chrono::DateTime;
use chrono::Duration;
use chrono::Local;
use chrono::NaiveDate;
use chrono::NaiveDateTime;
use chrono::NaiveTime;

use crate::domain::task::TaskItem;
use crate::domain::task::TaskStatus;

/// Bucket classification for the My Day planning workspace.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MyDayBucket {
    Overdue,
    Upcoming,
    Today,
    Unscheduled,
}

impl MyDayBucket {
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Overdue => "Overdue",
            Self::Upcoming => "Upcoming",
            Self::Today => "Today",
            Self::Unscheduled => "Unscheduled",
        }
    }
}

/// Temporal evaluation of a task against the current local clock.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TemporalIndicator {
    NoSchedule,
    CompletedOnTime,
    Future {
        date_display: String,
        countdown_display: String,
        is_imminent: bool,
        seconds_until: i64,
    },
    Overdue {
        date_display: String,
        overdue_display: String,
        seconds_overdue: i64,
    },
}

/// Default time used when a task specifies a date without an explicit clock time.
const DEFAULT_DATE_ONLY_HOUR: u32 = 23;
const DEFAULT_DATE_ONLY_MINUTE: u32 = 59;
const DEFAULT_DATE_ONLY_SECOND: u32 = 59;

/// Computes the effective scheduled local timestamp for a task, if it has a scheduled date.
#[must_use]
pub fn task_target_datetime(task: &TaskItem) -> Option<NaiveDateTime> {
    let date = task.scheduled_date?;
    let time = task.scheduled_time.unwrap_or_else(|| {
        NaiveTime::from_hms_opt(
            DEFAULT_DATE_ONLY_HOUR,
            DEFAULT_DATE_ONLY_MINUTE,
            DEFAULT_DATE_ONLY_SECOND,
        )
        .expect("constant time is valid")
    });
    Some(NaiveDateTime::new(date, time))
}

/// Formats a scheduled date and optional time as `DD/MM/YYYY — HH:MM` or `DD/MM/YYYY`.
#[must_use]
pub fn format_schedule_stamp(date: NaiveDate, time: Option<NaiveTime>) -> String {
    match time {
        Some(clock) => format!("{} — {}", date.format("%d/%m/%Y"), clock.format("%H:%M")),
        None => date.format("%d/%m/%Y").to_string(),
    }
}

/// Formats a duration in seconds as `HH:MM:SS` (or `Xd HH:MM:SS` when >= 24 hours).
#[must_use]
pub fn format_hms(total_seconds: i64) -> String {
    let abs_secs = total_seconds.max(0);
    let days = abs_secs / 86_400;
    let hours = (abs_secs % 86_400) / 3_600;
    let minutes = (abs_secs % 3_600) / 60;
    let seconds = abs_secs % 60;
    if days > 0 {
        format!("{days}d {hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    }
}

/// Evaluates the temporal state of a task relative to `now` and `imminent_minutes`.
#[must_use]
pub fn evaluate_temporal(
    task: &TaskItem,
    now: DateTime<Local>,
    imminent_minutes: i64,
) -> TemporalIndicator {
    let Some(date) = task.scheduled_date else {
        return TemporalIndicator::NoSchedule;
    };

    if task.status == TaskStatus::Completed || task.status == TaskStatus::Cancelled {
        return TemporalIndicator::CompletedOnTime;
    }

    let Some(target) = task_target_datetime(task) else {
        return TemporalIndicator::NoSchedule;
    };

    let now_naive = now.naive_local();
    let delta: Duration = target.signed_duration_since(now_naive);
    let seconds = delta.num_seconds();
    let date_display = format_schedule_stamp(date, task.scheduled_time);

    if seconds >= 0 {
        let is_imminent = seconds <= imminent_minutes.saturating_mul(60);
        TemporalIndicator::Future {
            date_display,
            countdown_display: format!("Faltam {}", format_hms(seconds)),
            is_imminent,
            seconds_until: seconds,
        }
    } else {
        let overdue_secs = seconds.abs();
        TemporalIndicator::Overdue {
            date_display,
            overdue_display: format!("Atrasada há {}", format_hms(overdue_secs)),
            seconds_overdue: overdue_secs,
        }
    }
}

/// Classifies a task into a `MyDayBucket` for the My Day organizer.
#[must_use]
pub fn classify_my_day_bucket(
    task: &TaskItem,
    now: DateTime<Local>,
    upcoming_window_minutes: i64,
) -> MyDayBucket {
    let today = now.date_naive();
    let Some(date) = task.scheduled_date else {
        return MyDayBucket::Unscheduled;
    };

    if task.status == TaskStatus::Pending
        && let Some(target) = task_target_datetime(task)
    {
        let diff_seconds = target
            .signed_duration_since(now.naive_local())
            .num_seconds();
        if diff_seconds < 0 {
            return MyDayBucket::Overdue;
        }
        if date == today && diff_seconds <= upcoming_window_minutes.saturating_mul(60) {
            return MyDayBucket::Upcoming;
        }
        if date == today {
            return MyDayBucket::Today;
        }
        return MyDayBucket::Upcoming;
    }

    if date < today {
        MyDayBucket::Overdue
    } else if date == today {
        MyDayBucket::Today
    } else {
        MyDayBucket::Upcoming
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use chrono::Local;
    use chrono::NaiveDate;
    use chrono::NaiveTime;
    use chrono::TimeZone as _;

    use crate::domain::schedule::MyDayBucket;
    use crate::domain::schedule::TemporalIndicator;
    use crate::domain::schedule::classify_my_day_bucket;
    use crate::domain::schedule::evaluate_temporal;
    use crate::domain::schedule::format_hms;
    use crate::domain::task::TaskId;
    use crate::domain::task::TaskItem;
    use crate::domain::task::TaskStatus;

    fn scheduled_task(date: (i32, u32, u32), time: Option<(u32, u32)>) -> TaskItem {
        TaskItem {
            id: TaskId("t1".to_owned()),
            parent_id: None,
            file_path: PathBuf::from("daily.md"),
            file_stem: "daily".to_owned(),
            directory_id: "dir".to_owned(),
            category_id: "daily_tasks".to_owned(),
            section_heading: None,
            line_number: 1,
            indent_columns: 0,
            raw_line: "- [ ] Study".to_owned(),
            title: "Study".to_owned(),
            status: TaskStatus::Pending,
            scheduled_date: NaiveDate::from_ymd_opt(date.0, date.1, date.2),
            scheduled_time: time.and_then(|(h, m)| NaiveTime::from_hms_opt(h, m, 0)),
            child_ids: Vec::new(),
        }
    }

    #[test]
    fn formats_hms_with_and_without_days() {
        assert_eq!(format_hms(1935), "00:32:15");
        assert_eq!(format_hms(90_061), "1d 01:01:01");
    }

    #[test]
    fn evaluates_future_and_overdue_accurately() {
        let now = Local
            .with_ymd_and_hms(2026, 12, 4, 8, 27, 45)
            .single()
            .expect("valid local datetime");
        let future = scheduled_task((2026, 12, 4), Some((9, 0)));
        match evaluate_temporal(&future, now, 45) {
            TemporalIndicator::Future {
                date_display,
                countdown_display,
                is_imminent,
                ..
            } => {
                assert_eq!(date_display, "04/12/2026 — 09:00");
                assert_eq!(countdown_display, "Faltam 00:32:15");
                assert!(is_imminent);
            }
            other => panic!("unexpected indicator: {other:?}"),
        }

        let overdue = scheduled_task((2026, 12, 4), Some((8, 0)));
        assert_eq!(
            classify_my_day_bucket(&overdue, now, 120),
            MyDayBucket::Overdue
        );
    }
}
