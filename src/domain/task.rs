use std::fmt;
use std::path::PathBuf;

use chrono::NaiveDate;
use chrono::NaiveTime;
use serde::Deserialize;
use serde::Serialize;

/// Stable identifier for a task derived from its canonical file, heading path, and text.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub struct TaskId(pub String);

impl fmt::Display for TaskId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Completion state of a Markdown checkbox task.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    #[default]
    Pending,
    Completed,
    Cancelled,
}

impl TaskStatus {
    /// Returns the single character used inside `[...]` in Markdown.
    #[must_use]
    pub fn checkbox_char(self) -> char {
        match self {
            Self::Pending => ' ',
            Self::Completed => 'x',
            Self::Cancelled => '-',
        }
    }

    /// Parses the character inside `[...]` into a `TaskStatus`.
    #[must_use]
    pub fn from_checkbox_char(ch: char) -> Option<Self> {
        match ch {
            ' ' => Some(Self::Pending),
            'x' | 'X' => Some(Self::Completed),
            '-' => Some(Self::Cancelled),
            _ => None,
        }
    }
}

/// Configurable behavior when completing or reopening a parent task with subtasks.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompletionRule {
    /// Toggle only the selected task, leaving its subtasks unchanged.
    #[default]
    OnlyMainTask,
    /// Toggle the selected task and recursively cascade to all descendants.
    CascadeSubtasks,
    /// Allow completing a parent task only when all subtasks are completed;
    /// when reopening a subtask under a completed parent, also reopen the parent.
    RequireAllSubtasksCompleted,
}

impl CompletionRule {
    /// Human-readable label for UI selectors.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::OnlyMainTask => "Concluir somente a tarefa principal",
            Self::CascadeSubtasks => "Concluir tarefa principal e todas as subtarefas",
            Self::RequireAllSubtasksCompleted => {
                "Exigir todas as subtarefas concluídas antes de concluir a principal"
            }
        }
    }

    /// All available completion rule variants in display order.
    #[must_use]
    pub fn all() -> &'static [Self] {
        &[
            Self::OnlyMainTask,
            Self::CascadeSubtasks,
            Self::RequireAllSubtasksCompleted,
        ]
    }
}

/// Sorting options for task lists.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskSortOrder {
    #[default]
    OriginalOrder,
    ScheduledDateAsc,
    TitleAsc,
    PendingFirst,
}

impl TaskSortOrder {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::OriginalOrder => "Ordem original do arquivo",
            Self::ScheduledDateAsc => "Data / horário mais próximo",
            Self::TitleAsc => "Ordem alfabética",
            Self::PendingFirst => "Pendentes primeiro",
        }
    }

    #[must_use]
    pub fn all() -> &'static [Self] {
        &[
            Self::OriginalOrder,
            Self::ScheduledDateAsc,
            Self::TitleAsc,
            Self::PendingFirst,
        ]
    }
}

/// A parsed task item from an Obsidian Markdown file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskItem {
    pub id: TaskId,
    pub parent_id: Option<TaskId>,
    pub file_path: PathBuf,
    pub file_stem: String,
    pub directory_id: String,
    pub category_id: String,
    pub section_heading: Option<String>,
    pub line_number: usize,
    pub indent_columns: usize,
    pub raw_line: String,
    pub title: String,
    pub status: TaskStatus,
    pub scheduled_date: Option<NaiveDate>,
    pub scheduled_time: Option<NaiveTime>,
    pub child_ids: Vec<TaskId>,
}

impl TaskItem {
    /// Returns true if the task has any subtasks.
    #[must_use]
    pub fn has_children(&self) -> bool {
        !self.child_ids.is_empty()
    }
}

/// Target state when requesting a task toggle operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ToggleTarget {
    Complete,
    Reopen,
}

/// Target state when requesting a task cancel/reopen operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CancelTarget {
    Cancel,
    Reopen,
}

/// Computes which task IDs should be updated when toggling completion according to `rule`.
///
/// Returns an `Err` message if the rule forbids the transition (e.g. incomplete subtasks).
pub fn plan_task_toggle(
    tasks: &[TaskItem],
    target_id: &TaskId,
    rule: CompletionRule,
) -> Result<(ToggleTarget, Vec<TaskId>), String> {
    let Some(target) = tasks.iter().find(|task| &task.id == target_id) else {
        return Err("Tarefa não encontrada.".to_owned());
    };

    let desired = match target.status {
        TaskStatus::Pending | TaskStatus::Cancelled => ToggleTarget::Complete,
        TaskStatus::Completed => ToggleTarget::Reopen,
    };

    match (rule, desired) {
        (CompletionRule::OnlyMainTask, _) => Ok((desired, vec![target.id.clone()])),
        (CompletionRule::CascadeSubtasks, _) => {
            let mut affected = Vec::new();
            collect_descendants(tasks, &target.id, &mut affected);
            Ok((desired, affected))
        }
        (CompletionRule::RequireAllSubtasksCompleted, ToggleTarget::Complete) => {
            let mut descendants = Vec::new();
            collect_descendants(tasks, &target.id, &mut descendants);
            let has_incomplete_child = descendants
                .iter()
                .skip(1)
                .filter_map(|id| tasks.iter().find(|task| &task.id == id))
                .any(|child| child.status == TaskStatus::Pending);
            if has_incomplete_child {
                return Err(
                    "Conclua todas as subtarefas antes de concluir a tarefa principal.".to_owned(),
                );
            }
            Ok((ToggleTarget::Complete, vec![target.id.clone()]))
        }
        (CompletionRule::RequireAllSubtasksCompleted, ToggleTarget::Reopen) => {
            let mut affected = vec![target.id.clone()];
            collect_completed_ancestors(tasks, target, &mut affected);
            Ok((ToggleTarget::Reopen, affected))
        }
    }
}

/// Computes which task IDs should be updated when toggling cancellation (`[-]`) vs pending (`[ ]`).
pub fn plan_task_cancel(
    tasks: &[TaskItem],
    target_id: &TaskId,
    rule: CompletionRule,
) -> Result<(CancelTarget, Vec<TaskId>), String> {
    let Some(target) = tasks.iter().find(|task| &task.id == target_id) else {
        return Err("Tarefa não encontrada.".to_owned());
    };

    let desired = match target.status {
        TaskStatus::Cancelled => CancelTarget::Reopen,
        TaskStatus::Pending | TaskStatus::Completed => CancelTarget::Cancel,
    };

    match (rule, desired) {
        (CompletionRule::OnlyMainTask, _) => Ok((desired, vec![target.id.clone()])),
        (CompletionRule::CascadeSubtasks, _) => {
            let mut affected = Vec::new();
            collect_descendants(tasks, &target.id, &mut affected);
            Ok((desired, affected))
        }
        (CompletionRule::RequireAllSubtasksCompleted, CancelTarget::Cancel) => {
            Ok((CancelTarget::Cancel, vec![target.id.clone()]))
        }
        (CompletionRule::RequireAllSubtasksCompleted, CancelTarget::Reopen) => {
            let mut affected = vec![target.id.clone()];
            collect_completed_ancestors(tasks, target, &mut affected);
            Ok((CancelTarget::Reopen, affected))
        }
    }
}

fn collect_completed_ancestors(tasks: &[TaskItem], target: &TaskItem, affected: &mut Vec<TaskId>) {
    let mut current_parent = target.parent_id.clone();
    while let Some(parent_id) = current_parent {
        if let Some(parent) = tasks.iter().find(|task| task.id == parent_id) {
            if parent.status == TaskStatus::Completed {
                affected.push(parent.id.clone());
            }
            current_parent = parent.parent_id.clone();
        } else {
            break;
        }
    }
}

fn collect_descendants(tasks: &[TaskItem], root_id: &TaskId, out: &mut Vec<TaskId>) {
    out.push(root_id.clone());
    if let Some(root) = tasks.iter().find(|task| &task.id == root_id) {
        for child_id in &root.child_ids {
            collect_descendants(tasks, child_id, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::domain::task::CancelTarget;
    use crate::domain::task::CompletionRule;
    use crate::domain::task::TaskId;
    use crate::domain::task::TaskItem;
    use crate::domain::task::TaskStatus;
    use crate::domain::task::ToggleTarget;
    use crate::domain::task::plan_task_cancel;
    use crate::domain::task::plan_task_toggle;

    fn sample_task(
        id: &str,
        parent_id: Option<&str>,
        status: TaskStatus,
        children: &[&str],
    ) -> TaskItem {
        TaskItem {
            id: TaskId(id.to_owned()),
            parent_id: parent_id.map(|value| TaskId(value.to_owned())),
            file_path: PathBuf::from("test.md"),
            file_stem: "test".to_owned(),
            directory_id: "dir1".to_owned(),
            category_id: "studies".to_owned(),
            section_heading: None,
            line_number: 1,
            indent_columns: 0,
            raw_line: "- [ ] sample".to_owned(),
            title: id.to_owned(),
            status,
            scheduled_date: None,
            scheduled_time: None,
            child_ids: children
                .iter()
                .map(|child| TaskId((*child).to_owned()))
                .collect(),
        }
    }

    #[test]
    fn require_all_subtasks_blocks_incomplete_parent() {
        let tasks = vec![
            sample_task("p", None, TaskStatus::Pending, &["c1", "c2"]),
            sample_task("c1", Some("p"), TaskStatus::Completed, &[]),
            sample_task("c2", Some("p"), TaskStatus::Pending, &[]),
        ];

        let result = plan_task_toggle(
            &tasks,
            &TaskId("p".to_owned()),
            CompletionRule::RequireAllSubtasksCompleted,
        );
        assert!(result.is_err());
    }

    #[test]
    fn cascade_collects_all_descendants() {
        let tasks = vec![
            sample_task("p", None, TaskStatus::Pending, &["c1"]),
            sample_task("c1", Some("p"), TaskStatus::Pending, &["g1"]),
            sample_task("g1", Some("c1"), TaskStatus::Pending, &[]),
        ];

        let (target, affected) = plan_task_toggle(
            &tasks,
            &TaskId("p".to_owned()),
            CompletionRule::CascadeSubtasks,
        )
        .expect("cascade plan should succeed");
        assert_eq!(target, ToggleTarget::Complete);
        assert_eq!(affected.len(), 3);
    }

    #[test]
    fn reopening_subtask_reopens_completed_parent_when_required() {
        let tasks = vec![
            sample_task("p", None, TaskStatus::Completed, &["c1"]),
            sample_task("c1", Some("p"), TaskStatus::Completed, &[]),
        ];

        let (target, affected) = plan_task_toggle(
            &tasks,
            &TaskId("c1".to_owned()),
            CompletionRule::RequireAllSubtasksCompleted,
        )
        .expect("reopen plan should succeed");
        assert_eq!(target, ToggleTarget::Reopen);
        assert_eq!(
            affected,
            vec![TaskId("c1".to_owned()), TaskId("p".to_owned())]
        );
    }

    #[test]
    fn cancel_plan_toggles_between_cancelled_and_pending() {
        let tasks = vec![
            sample_task("p", None, TaskStatus::Pending, &["c1"]),
            sample_task("c1", Some("p"), TaskStatus::Cancelled, &[]),
        ];

        let (target, affected) = plan_task_cancel(
            &tasks,
            &TaskId("p".to_owned()),
            CompletionRule::CascadeSubtasks,
        )
        .expect("cancel cascade should succeed");
        assert_eq!(target, CancelTarget::Cancel);
        assert_eq!(affected.len(), 2);

        let (reopen_target, reopen_affected) = plan_task_cancel(
            &tasks,
            &TaskId("c1".to_owned()),
            CompletionRule::OnlyMainTask,
        )
        .expect("reopen cancelled task should succeed");
        assert_eq!(reopen_target, CancelTarget::Reopen);
        assert_eq!(reopen_affected, vec![TaskId("c1".to_owned())]);
    }
}
