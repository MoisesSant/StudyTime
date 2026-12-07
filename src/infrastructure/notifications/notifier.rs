use chrono::DateTime;
use chrono::Local;

use crate::domain::category::Category;
use crate::domain::schedule::TemporalIndicator;
use crate::domain::schedule::evaluate_temporal;
use crate::domain::schedule::task_target_datetime;
use crate::domain::settings::NotificationSettings;
use crate::domain::task::TaskItem;
use crate::domain::task::TaskStatus;

/// A scheduled notification ready to be dispatched to the user.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNotification {
    pub dedup_key: String,
    pub title: String,
    pub body: String,
    pub category_id: String,
}

/// Evaluates all tasks and collects deduplicated notifications that should fire at `now`.
#[must_use]
pub fn evaluate_due_notifications<F>(
    tasks: &[TaskItem],
    categories: &[Category],
    settings: &NotificationSettings,
    now: DateTime<Local>,
    mut already_sent: F,
) -> Vec<PendingNotification>
where
    F: FnMut(&str) -> bool,
{
    if !settings.enabled {
        return Vec::new();
    }

    let mut pending = Vec::new();

    for task in tasks {
        if task.status != TaskStatus::Pending || task.scheduled_date.is_none() {
            continue;
        }

        let is_muted = categories
            .iter()
            .find(|category| category.id == task.category_id)
            .is_some_and(|category| category.notifications_muted);
        if is_muted {
            continue;
        }

        let Some(target_dt) = task_target_datetime(task) else {
            continue;
        };
        let target_stamp = target_dt.format("%Y-%m-%dT%H:%M").to_string();

        match evaluate_temporal(task, now, settings.lead_time_minutes) {
            TemporalIndicator::Future {
                date_display,
                countdown_display,
                seconds_until,
                ..
            } => {
                // Lead-time reminder window (e.g., 15 minutes before due time)
                if settings.lead_time_minutes > 0
                    && seconds_until > 60
                    && seconds_until <= settings.lead_time_minutes.saturating_mul(60)
                {
                    let key = format!(
                        "lead:{}:{}:{}",
                        task.id.0, target_stamp, settings.lead_time_minutes
                    );
                    if !already_sent(&key) {
                        pending.push(PendingNotification {
                            dedup_key: key,
                            title: format!("Lembrete: {}", task.title),
                            body: format!("{date_display} • {countdown_display}"),
                            category_id: task.category_id.clone(),
                        });
                    }
                }

                // At-due-time notification (within final 60s)
                if settings.notify_at_due_time && seconds_until <= 60 {
                    let key = format!("due:{}:{}", task.id.0, target_stamp);
                    if !already_sent(&key) {
                        pending.push(PendingNotification {
                            dedup_key: key,
                            title: format!("Horário da tarefa: {}", task.title),
                            body: format!("Programada para {date_display}"),
                            category_id: task.category_id.clone(),
                        });
                    }
                }
            }
            TemporalIndicator::Overdue {
                date_display,
                overdue_display,
                seconds_overdue,
            } => {
                if settings.overdue_alerts_enabled {
                    let repeat_minutes = settings.overdue_repeat_minutes.max(1);
                    let interval_secs = repeat_minutes.saturating_mul(60);
                    let bucket = seconds_overdue / interval_secs;
                    let key = format!(
                        "overdue:{}:{}:{}:{}",
                        task.id.0, target_stamp, repeat_minutes, bucket
                    );
                    if !already_sent(&key) {
                        pending.push(PendingNotification {
                            dedup_key: key,
                            title: format!("Tarefa atrasada: {}", task.title),
                            body: format!("{date_display} • {overdue_display}"),
                            category_id: task.category_id.clone(),
                        });
                    }
                }
            }
            TemporalIndicator::NoSchedule | TemporalIndicator::CompletedOnTime => {}
        }
    }

    pending
}

/// Sends a native Windows Toast notification (or logs if running in a headless environment).
pub fn dispatch_toast_notification(notification: &PendingNotification) {
    #[cfg(windows)]
    {
        if let Err(err) = send_windows_toast(&notification.title, &notification.body) {
            tracing::warn!("Falha ao enviar notificação nativa do Windows: {err}");
        }
    }
    #[cfg(not(windows))]
    {
        tracing::info!(
            "Notification: {} - {}",
            notification.title,
            notification.body
        );
    }
}

#[cfg(windows)]
fn send_windows_toast(title: &str, body: &str) -> Result<(), String> {
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::ToastNotification;
    use windows::UI::Notifications::ToastNotificationManager;
    use windows::core::HSTRING;

    ensure_aumid_registered();

    let escaped_title = escape_xml(title);
    let escaped_body = escape_xml(body);
    let xml_payload = format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{escaped_title}</text><text>{escaped_body}</text></binding></visual></toast>"
    );

    let doc = XmlDocument::new().map_err(|err| err.to_string())?;
    doc.LoadXml(&HSTRING::from(xml_payload))
        .map_err(|err| err.to_string())?;

    let toast = ToastNotification::CreateToastNotification(&doc).map_err(|err| err.to_string())?;
    let notifier =
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from("StudyTime.Desktop"))
            .map_err(|err| err.to_string())?;
    notifier.Show(&toast).map_err(|err| err.to_string())?;
    Ok(())
}

#[cfg(windows)]
fn ensure_aumid_registered() {
    use std::sync::Once;
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        use windows::Win32::System::Registry::HKEY_CURRENT_USER;
        use windows::Win32::System::Registry::REG_SZ;
        use windows::Win32::System::Registry::RegSetKeyValueW;
        use windows::core::HSTRING;

        let subkey = HSTRING::from("Software\\Classes\\AppUserModelId\\StudyTime.Desktop");
        let name = HSTRING::from("DisplayName");
        let value = HSTRING::from("Study Time");
        let bytes = unsafe {
            std::slice::from_raw_parts(
                value.as_ptr().cast::<u8>(),
                (value.len() + 1) * std::mem::size_of::<u16>(),
            )
        };
        unsafe {
            let _ = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &subkey,
                &name,
                REG_SZ.0,
                Some(bytes.as_ptr().cast()),
                bytes.len() as u32,
            );
        }
    });
}

#[cfg(windows)]
fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::path::PathBuf;

    use chrono::Local;
    use chrono::NaiveDate;
    use chrono::NaiveTime;
    use chrono::TimeZone as _;

    use crate::domain::category::default_categories;
    use crate::domain::settings::NotificationSettings;
    use crate::domain::task::TaskId;
    use crate::domain::task::TaskItem;
    use crate::domain::task::TaskStatus;
    use crate::infrastructure::notifications::notifier::evaluate_due_notifications;

    fn overdue_sample_task(status: TaskStatus) -> TaskItem {
        TaskItem {
            id: TaskId("overdue_rust".to_owned()),
            parent_id: None,
            file_path: PathBuf::from("rust.md"),
            file_stem: "rust".to_owned(),
            directory_id: "d1".to_owned(),
            category_id: "studies".to_owned(),
            section_heading: None,
            line_number: 1,
            indent_columns: 0,
            raw_line: "- [ ] Revisar borrow checker".to_owned(),
            title: "Revisar borrow checker".to_owned(),
            status,
            scheduled_date: NaiveDate::from_ymd_opt(2026, 12, 4),
            scheduled_time: NaiveTime::from_hms_opt(9, 0, 0),
            child_ids: Vec::new(),
        }
    }

    #[test]
    fn deduplicates_lead_notifications_and_respects_muted_category() {
        let now = Local
            .with_ymd_and_hms(2026, 12, 4, 8, 50, 0)
            .single()
            .expect("valid local time");
        let mut categories = default_categories();
        categories[0].notifications_muted = true; // daily_tasks muted

        let tasks = vec![
            TaskItem {
                id: TaskId("muted_task".to_owned()),
                parent_id: None,
                file_path: PathBuf::from("daily.md"),
                file_stem: "daily".to_owned(),
                directory_id: "d1".to_owned(),
                category_id: "daily_tasks".to_owned(),
                section_heading: None,
                line_number: 1,
                indent_columns: 0,
                raw_line: "- [ ] Muted".to_owned(),
                title: "Muted".to_owned(),
                status: TaskStatus::Pending,
                scheduled_date: NaiveDate::from_ymd_opt(2026, 12, 4),
                scheduled_time: NaiveTime::from_hms_opt(9, 0, 0),
                child_ids: Vec::new(),
            },
            TaskItem {
                id: TaskId("rust_task".to_owned()),
                parent_id: None,
                file_path: PathBuf::from("rust.md"),
                file_stem: "rust".to_owned(),
                directory_id: "d2".to_owned(),
                category_id: "studies".to_owned(),
                section_heading: None,
                line_number: 2,
                indent_columns: 0,
                raw_line: "- [ ] Estudar Rust".to_owned(),
                title: "Estudar Rust".to_owned(),
                status: TaskStatus::Pending,
                scheduled_date: NaiveDate::from_ymd_opt(2026, 12, 4),
                scheduled_time: NaiveTime::from_hms_opt(9, 0, 0),
                child_ids: Vec::new(),
            },
        ];

        let settings = NotificationSettings::default();
        let mut sent = HashSet::new();
        let first = evaluate_due_notifications(&tasks, &categories, &settings, now, |key| {
            sent.contains(key)
        });
        assert_eq!(first.len(), 1);
        assert!(first[0].title.contains("Estudar Rust"));

        sent.insert(first[0].dedup_key.clone());
        let second = evaluate_due_notifications(&tasks, &categories, &settings, now, |key| {
            sent.contains(key)
        });
        assert!(second.is_empty());
    }

    #[test]
    fn repeats_overdue_notifications_at_custom_interval_and_stops_when_done_or_cancelled() {
        let categories = default_categories();
        let settings = NotificationSettings {
            overdue_alerts_enabled: true,
            overdue_repeat_minutes: 2,
            ..NotificationSettings::default()
        };
        let mut sent = HashSet::new();

        // 09:00:30 -> bucket 0 fires
        let t0 = Local
            .with_ymd_and_hms(2026, 12, 4, 9, 0, 30)
            .single()
            .expect("valid time");
        let pending_task = vec![overdue_sample_task(TaskStatus::Pending)];
        let n0 = evaluate_due_notifications(&pending_task, &categories, &settings, t0, |k| {
            sent.contains(k)
        });
        assert_eq!(n0.len(), 1);
        assert!(n0[0].title.contains("Tarefa atrasada"));
        sent.insert(n0[0].dedup_key.clone());

        // 09:01:45 -> still bucket 0, should not repeat yet
        let t1 = Local
            .with_ymd_and_hms(2026, 12, 4, 9, 1, 45)
            .single()
            .expect("valid time");
        let n1 = evaluate_due_notifications(&pending_task, &categories, &settings, t1, |k| {
            sent.contains(k)
        });
        assert!(n1.is_empty());

        // 09:02:05 -> bucket 1 fires
        let t2 = Local
            .with_ymd_and_hms(2026, 12, 4, 9, 2, 5)
            .single()
            .expect("valid time");
        let n2 = evaluate_due_notifications(&pending_task, &categories, &settings, t2, |k| {
            sent.contains(k)
        });
        assert_eq!(n2.len(), 1);
        sent.insert(n2[0].dedup_key.clone());

        // Once completed or cancelled, later intervals (09:04:10) must stay silent.
        let t3 = Local
            .with_ymd_and_hms(2026, 12, 4, 9, 4, 10)
            .single()
            .expect("valid time");
        let completed_task = vec![overdue_sample_task(TaskStatus::Completed)];
        let n_completed =
            evaluate_due_notifications(&completed_task, &categories, &settings, t3, |k| {
                sent.contains(k)
            });
        assert!(n_completed.is_empty());

        let cancelled_task = vec![overdue_sample_task(TaskStatus::Cancelled)];
        let n_cancelled =
            evaluate_due_notifications(&cancelled_task, &categories, &settings, t3, |k| {
                sent.contains(k)
            });
        assert!(n_cancelled.is_empty());
    }

    #[test]
    fn disabled_overdue_alerts_never_fire() {
        let categories = default_categories();
        let settings = NotificationSettings {
            overdue_alerts_enabled: false,
            overdue_repeat_minutes: 1,
            ..NotificationSettings::default()
        };
        let t_late = Local
            .with_ymd_and_hms(2026, 12, 4, 9, 10, 0)
            .single()
            .expect("valid time");
        let pending_task = vec![overdue_sample_task(TaskStatus::Pending)];
        let out =
            evaluate_due_notifications(&pending_task, &categories, &settings, t_late, |_| false);
        assert!(out.is_empty());
    }
}
