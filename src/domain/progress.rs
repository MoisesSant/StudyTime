use serde::Deserialize;
use serde::Serialize;

/// Kind of persistent productivity event stored in SQLite.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryEventKind {
    TaskCompleted,
    TaskReopened,
    TaskCancelled,
    GoalAchieved,
    GoalMissed,
}

impl HistoryEventKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TaskCompleted => "task_completed",
            Self::TaskReopened => "task_reopened",
            Self::TaskCancelled => "task_cancelled",
            Self::GoalAchieved => "goal_achieved",
            Self::GoalMissed => "goal_missed",
        }
    }

    #[must_use]
    pub fn from_db_str(value: &str) -> Self {
        match value {
            "task_completed" => Self::TaskCompleted,
            "task_reopened" => Self::TaskReopened,
            "task_cancelled" => Self::TaskCancelled,
            "goal_achieved" => Self::GoalAchieved,
            "goal_missed" => Self::GoalMissed,
            _ => Self::TaskCompleted,
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::TaskCompleted => "Concluída",
            Self::TaskReopened => "Reaberta",
            Self::TaskCancelled => "Cancelada",
            Self::GoalAchieved => "Meta alcançada",
            Self::GoalMissed => "Meta não alcançada",
        }
    }
}

/// A recorded productivity activity entry.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub task_id: String,
    pub task_title: String,
    pub category_id: String,
    pub kind: HistoryEventKind,
    pub occurred_at: String,
}

/// Progress breakdown for a single category.
#[derive(Clone, Debug, PartialEq)]
pub struct CategoryProgress {
    pub category_id: String,
    pub category_name: String,
    pub color_hex: u32,
    pub completed: usize,
    pub pending: usize,
    pub overdue: usize,
    pub cancelled: usize,
}

impl CategoryProgress {
    #[must_use]
    pub fn total_active(&self) -> usize {
        self.completed + self.pending
    }

    #[must_use]
    pub fn completion_rate(&self) -> f32 {
        let total = self.total_active();
        if total == 0 {
            0.0
        } else {
            self.completed as f32 / total as f32
        }
    }
}

/// Daily historical bucket for charts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DailyActivityPoint {
    pub date_label: String,
    pub completed_count: usize,
    pub reopened_count: usize,
}

/// Aggregated productivity snapshot displayed in Dashboard & Progress views.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProductivityStats {
    pub total_completed: usize,
    pub total_pending: usize,
    pub total_overdue: usize,
    pub total_cancelled: usize,
    pub daily_completion_rate: f32,
    pub weekly_completion_rate: f32,
    pub monthly_completion_rate: f32,
    pub daily_focus_completed: usize,
    pub daily_focus_total: usize,
    pub by_category: Vec<CategoryProgress>,
    pub recent_days: Vec<DailyActivityPoint>,
}
