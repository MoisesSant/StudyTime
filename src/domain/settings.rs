use serde::Deserialize;
use serde::Serialize;

use crate::domain::task::CompletionRule;
use crate::domain::task::TaskSortOrder;

/// UI theme variant.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    DarkGray,
    Light,
}

impl ThemeMode {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::DarkGray => "Dark Gray",
            Self::Light => "Light",
        }
    }
}

/// Accent color presets for subtle interactive highlights.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccentPreset {
    #[default]
    Indigo,
    Emerald,
    Amber,
    Sky,
    Rose,
}

impl AccentPreset {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Indigo => "Indigo",
            Self::Emerald => "Emerald",
            Self::Amber => "Amber",
            Self::Sky => "Sky",
            Self::Rose => "Rose",
        }
    }

    #[must_use]
    pub fn hex(self) -> u32 {
        match self {
            Self::Indigo => 0x818cf8,
            Self::Emerald => 0x34d399,
            Self::Amber => 0xfbbf24,
            Self::Sky => 0x38bdf8,
            Self::Rose => 0xfb7185,
        }
    }

    #[must_use]
    pub fn all() -> &'static [Self] {
        &[
            Self::Indigo,
            Self::Emerald,
            Self::Amber,
            Self::Sky,
            Self::Rose,
        ]
    }
}

/// Controls what happens when the user clicks the main window close button.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloseAction {
    #[default]
    MinimizeToTray,
    QuitApplication,
}

/// Controls whether a window stays above other desktop windows.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TopmostPreference {
    #[default]
    AlwaysOnTop,
    Standard,
}

/// Notification configuration.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct NotificationSettings {
    pub enabled: bool,
    pub lead_time_minutes: i64,
    pub notify_at_due_time: bool,
    pub overdue_alerts_enabled: bool,
    pub overdue_repeat_minutes: i64,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            lead_time_minutes: 15,
            notify_at_due_time: true,
            overdue_alerts_enabled: true,
            overdue_repeat_minutes: 30,
        }
    }
}

/// Appearance preferences.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppearanceSettings {
    pub theme: ThemeMode,
    pub accent: AccentPreset,
    pub base_font_size: f32,
    pub sidebar_collapsed: bool,
    pub mini_window_topmost: TopmostPreference,
    pub mini_window_compact: bool,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::DarkGray,
            accent: AccentPreset::Indigo,
            base_font_size: 14.0,
            sidebar_collapsed: false,
            mini_window_topmost: TopmostPreference::AlwaysOnTop,
            mini_window_compact: false,
        }
    }
}

/// Task management behavior preferences.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct TaskBehaviorSettings {
    pub completion_rule: CompletionRule,
    pub show_completed_tasks: bool,
    pub default_expand_subtasks: bool,
    pub sort_order: TaskSortOrder,
    pub upcoming_window_minutes: i64,
}

impl Default for TaskBehaviorSettings {
    fn default() -> Self {
        Self {
            completion_rule: CompletionRule::OnlyMainTask,
            show_completed_tasks: true,
            default_expand_subtasks: true,
            sort_order: TaskSortOrder::OriginalOrder,
            upcoming_window_minutes: 120,
        }
    }
}

/// Application and Windows lifecycle preferences.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ApplicationSettings {
    pub start_with_windows: bool,
    pub start_minimized: bool,
    pub close_action: CloseAction,
    pub run_in_background: bool,
}

impl Default for ApplicationSettings {
    fn default() -> Self {
        Self {
            start_with_windows: false,
            start_minimized: false,
            close_action: CloseAction::MinimizeToTray,
            run_in_background: true,
        }
    }
}

/// Obsidian sync and syntax preferences.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ObsidianSettings {
    pub date_token_prefix: String,
    pub time_token_prefix: String,
    pub debounce_millis: u64,
    pub parse_yaml_frontmatter: bool,
}

impl Default for ObsidianSettings {
    fn default() -> Self {
        Self {
            date_token_prefix: "📅".to_owned(),
            time_token_prefix: "⏰".to_owned(),
            debounce_millis: 500,
            parse_yaml_frontmatter: true,
        }
    }
}

/// Complete persisted application configuration.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    pub appearance: AppearanceSettings,
    pub notifications: NotificationSettings,
    pub task_behavior: TaskBehaviorSettings,
    pub application: ApplicationSettings,
    pub obsidian: ObsidianSettings,
}
