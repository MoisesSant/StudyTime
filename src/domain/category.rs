use std::path::PathBuf;

use serde::Deserialize;
use serde::Serialize;

/// Controls whether a monitored directory watches nested subdirectories.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecursiveMode {
    #[default]
    Recursive,
    Flat,
}

/// Controls whether monitoring is active for a configured Obsidian directory.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonitoringState {
    #[default]
    Enabled,
    Paused,
}

/// Synchronization health state of a monitored Obsidian directory.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum SyncHealth {
    #[default]
    Idle,
    Synced {
        file_count: usize,
        last_synced_at: String,
    },
    Syncing,
    Error(String),
}

/// User-defined or built-in task category.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub color_hex: u32,
    pub is_builtin: bool,
    pub notifications_muted: bool,
}

/// A configured local directory (Obsidian vault folder or subfolder) to watch.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct WatchedDirectory {
    pub id: String,
    pub label: String,
    pub path: PathBuf,
    pub category_id: String,
    pub monitoring: MonitoringState,
    pub recursive: RecursiveMode,
}

/// Returns the initial default categories specified for Study Time.
#[must_use]
pub fn default_categories() -> Vec<Category> {
    vec![
        Category {
            id: "daily_tasks".to_owned(),
            name: "Daily Tasks".to_owned(),
            color_hex: 0x60a5fa,
            is_builtin: true,
            notifications_muted: false,
        },
        Category {
            id: "weekly_goals".to_owned(),
            name: "Weekly Goals".to_owned(),
            color_hex: 0x34d399,
            is_builtin: true,
            notifications_muted: false,
        },
        Category {
            id: "monthly_goals".to_owned(),
            name: "Monthly Goals".to_owned(),
            color_hex: 0xfbbf24,
            is_builtin: true,
            notifications_muted: false,
        },
        Category {
            id: "studies".to_owned(),
            name: "Studies".to_owned(),
            color_hex: 0xa78bfa,
            is_builtin: true,
            notifications_muted: false,
        },
        Category {
            id: "projects".to_owned(),
            name: "Projects".to_owned(),
            color_hex: 0xf472b6,
            is_builtin: true,
            notifications_muted: false,
        },
        Category {
            id: "general_tasks".to_owned(),
            name: "General Tasks".to_owned(),
            color_hex: 0x94a3b8,
            is_builtin: true,
            notifications_muted: false,
        },
    ]
}

/// Infers a reasonable initial category id from a folder name when the user adds a new directory.
#[must_use]
pub fn suggest_category_for_folder(folder_name: &str) -> &'static str {
    let lower = folder_name.to_ascii_lowercase();
    if lower.contains("daily") || lower.contains("diari") {
        "daily_tasks"
    } else if lower.contains("weekly") || lower.contains("semana") {
        "weekly_goals"
    } else if lower.contains("monthly") || lower.contains("mes") || lower.contains("mês") {
        "monthly_goals"
    } else if lower.contains("study")
        || lower.contains("stud")
        || lower.contains("program")
        || lower.contains("bible")
        || lower.contains("biblia")
    {
        "studies"
    } else if lower.contains("project") || lower.contains("projeto") {
        "projects"
    } else {
        "general_tasks"
    }
}
