use std::collections::HashMap;
use std::collections::HashSet;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;

use chrono::DateTime;
use chrono::Datelike as _;
use chrono::Local;
use gpui::AnyWindowHandle;
use gpui::App;
use gpui::Entity;
use gpui::PathPromptOptions;

use crate::domain::category::Category;
use crate::domain::category::MonitoringState;
use crate::domain::category::RecursiveMode;
use crate::domain::category::SyncHealth;
use crate::domain::category::WatchedDirectory;
use crate::domain::category::suggest_category_for_folder;
use crate::domain::progress::CategoryProgress;
use crate::domain::progress::DailyActivityPoint;
use crate::domain::progress::HistoryEntry;
use crate::domain::progress::HistoryEventKind;
use crate::domain::progress::ProductivityStats;
use crate::domain::schedule::TemporalIndicator;
use crate::domain::schedule::evaluate_temporal;
use crate::domain::schedule::task_target_datetime;
use crate::domain::settings::AppSettings;
use crate::domain::task::CancelTarget;
use crate::domain::task::TaskId;
use crate::domain::task::TaskItem;
use crate::domain::task::TaskSortOrder;
use crate::domain::task::TaskStatus;
use crate::domain::task::ToggleTarget;
use crate::domain::task::plan_task_cancel;
use crate::domain::task::plan_task_toggle;
use crate::infrastructure::filesystem::watcher::DirectoryWatcher;
use crate::infrastructure::filesystem::watcher::WatchEvent;
use crate::infrastructure::filesystem::watcher::canonical_or_owned;
use crate::infrastructure::filesystem::watcher::is_markdown_path;
use crate::infrastructure::filesystem::watcher::scan_markdown_files;
use crate::infrastructure::notifications::notifier::dispatch_toast_notification;
use crate::infrastructure::notifications::notifier::evaluate_due_notifications;
use crate::infrastructure::obsidian::parser::parse_markdown_file;
use crate::infrastructure::obsidian::writer::SelfWriteGuard;
use crate::infrastructure::obsidian::writer::open_in_obsidian;
use crate::infrastructure::obsidian::writer::update_checkboxes_in_file;
use crate::infrastructure::persistence::store::PersistenceStore;
use crate::infrastructure::windows::startup::set_start_with_windows;
use crate::ui::navigation::Route;

/// Selects whether the native file picker prompts for Obsidian folders or individual `.md` files.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SourcePickMode {
    Directories,
    MarkdownFiles,
}

/// Opens a non-blocking GPUI platform file/directory picker and adds selected Obsidian sources.
pub fn prompt_add_sources(
    state_entity: Entity<StudyTimeState>,
    mode: SourcePickMode,
    cx: &mut App,
) {
    let options = match mode {
        SourcePickMode::Directories => PathPromptOptions {
            files: false,
            directories: true,
            multiple: true,
            prompt: Some("Selecionar".into()),
        },
        SourcePickMode::MarkdownFiles => PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Selecionar".into()),
        },
    };

    let rx = cx.prompt_for_paths(options);
    cx.spawn(async move |cx| match rx.await {
        Ok(Ok(Some(paths))) if !paths.is_empty() => {
            cx.update(|cx| {
                state_entity.update(cx, |st, cx| {
                    for path in paths {
                        st.add_source_path(path);
                    }
                    cx.notify();
                });
            });
        }
        Ok(Err(err)) => {
            cx.update(|cx| {
                state_entity.update(cx, |st, cx| {
                    st.status_message = Some(format!("Erro ao abrir seletor: {err}"));
                    cx.notify();
                });
            });
        }
        _ => {}
    })
    .detach();
}

/// Central application state shared across Main Window and Mini Window.
pub struct StudyTimeState {
    store: PersistenceStore,
    pub settings: AppSettings,
    pub categories: Vec<Category>,
    pub directories: Vec<WatchedDirectory>,
    pub dir_health: HashMap<String, SyncHealth>,
    pub tasks: Vec<TaskItem>,
    file_tasks: HashMap<PathBuf, Vec<TaskItem>>,
    pub daily_focus: HashSet<TaskId>,
    pub collapsed_tasks: HashSet<TaskId>,
    pub recent_history: Vec<HistoryEntry>,
    pub daily_activity: Vec<DailyActivityPoint>,
    self_write_guard: Arc<SelfWriteGuard>,
    watcher: DirectoryWatcher,
    pub active_route: Route,
    pub status_message: Option<String>,
    pub main_window: Option<AnyWindowHandle>,
    pub mini_window: Option<AnyWindowHandle>,
    pub main_window_visible: bool,
    pub mini_window_visible: bool,
    pub search_query: String,
    pub selected_category_filter: Option<String>,
    pub renaming_directory_id: Option<String>,
}

impl StudyTimeState {
    /// Loads persisted data, scans configured Obsidian directories, and starts file watching.
    pub fn initialize() -> Result<Self, String> {
        let store = PersistenceStore::open_default().map_err(|err| err.to_string())?;
        Self::new_with_store(store)
    }

    pub(crate) fn new_with_store(store: PersistenceStore) -> Result<Self, String> {
        let settings = store.load_settings().map_err(|err| err.to_string())?;
        let categories = store.load_categories().map_err(|err| err.to_string())?;
        let directories = store.load_directories().map_err(|err| err.to_string())?;
        let today_iso = Local::now().date_naive().format("%Y-%m-%d").to_string();
        let daily_focus = store
            .load_daily_focus_for_date(&today_iso)
            .map_err(|err| err.to_string())?;
        let recent_history = store
            .load_recent_history(40)
            .map_err(|err| err.to_string())?;
        let daily_activity = store
            .load_daily_activity_points(7)
            .map_err(|err| err.to_string())?;

        let self_write_guard = Arc::new(SelfWriteGuard::new());
        let watcher = DirectoryWatcher::new(Arc::clone(&self_write_guard));

        let mut state = Self {
            store,
            settings,
            categories,
            directories,
            dir_health: HashMap::new(),
            tasks: Vec::new(),
            file_tasks: HashMap::new(),
            daily_focus,
            collapsed_tasks: HashSet::new(),
            recent_history,
            daily_activity,
            self_write_guard,
            watcher,
            active_route: Route::Dashboard,
            status_message: None,
            main_window: None,
            mini_window: None,
            main_window_visible: true,
            mini_window_visible: false,
            search_query: String::new(),
            selected_category_filter: None,
            renaming_directory_id: None,
        };

        state.full_rescan();
        Ok(state)
    }

    /// Performs a full scan of all enabled directories, deduplicating canonical file paths.
    pub fn full_rescan(&mut self) {
        self.file_tasks.clear();
        let mut seen_files: HashSet<PathBuf> = HashSet::new();
        let now_stamp = Local::now().format("%H:%M:%S").to_string();

        let mut ordered_dirs: Vec<WatchedDirectory> = self.directories.clone();
        ordered_dirs.sort_by(|left, right| {
            let ld = canonical_or_owned(&left.path).components().count();
            let rd = canonical_or_owned(&right.path).components().count();
            rd.cmp(&ld)
        });

        for dir in &ordered_dirs {
            if dir.monitoring == MonitoringState::Paused {
                self.dir_health.insert(dir.id.clone(), SyncHealth::Idle);
                continue;
            }

            match scan_markdown_files(dir) {
                Ok(files) => {
                    let mut parsed_file_count = 0usize;
                    for file in files {
                        let canonical = canonical_or_owned(&file);
                        if !seen_files.insert(canonical.clone()) {
                            continue;
                        }
                        match parse_markdown_file(
                            &file,
                            &dir.id,
                            &dir.category_id,
                            &self.settings.obsidian,
                        ) {
                            Ok(parsed) => {
                                parsed_file_count += 1;
                                self.file_tasks.insert(canonical, parsed);
                            }
                            Err(err) => {
                                tracing::warn!("Erro ao parsear '{}': {err}", file.display());
                            }
                        }
                    }
                    self.dir_health.insert(
                        dir.id.clone(),
                        SyncHealth::Synced {
                            file_count: parsed_file_count,
                            last_synced_at: now_stamp.clone(),
                        },
                    );
                }
                Err(err) => {
                    self.dir_health
                        .insert(dir.id.clone(), SyncHealth::Error(err));
                }
            }
        }

        self.rebuild_task_index();
        self.apply_default_collapse_state();

        if let Err(err) = self
            .watcher
            .configure(&self.directories, self.settings.obsidian.debounce_millis)
        {
            self.status_message = Some(err);
        }
    }

    /// Incrementally reloads only the files reported as modified by the filesystem watcher.
    pub fn reload_changed_files(&mut self, changed_paths: &[PathBuf]) {
        let now_stamp = Local::now().format("%H:%M:%S").to_string();
        let mut touched_dirs: HashSet<String> = HashSet::new();

        for path in changed_paths {
            if !is_markdown_path(path) {
                continue;
            }
            let canonical = canonical_or_owned(path);
            if !path.exists() {
                if let Some(removed) = self.file_tasks.remove(&canonical)
                    && let Some(first) = removed.first()
                {
                    touched_dirs.insert(first.directory_id.clone());
                }
                continue;
            }

            let Some(owner_dir) = self.find_owning_directory(&canonical) else {
                continue;
            };
            if owner_dir.monitoring == MonitoringState::Paused {
                continue;
            }

            match parse_markdown_file(
                path,
                &owner_dir.id,
                &owner_dir.category_id,
                &self.settings.obsidian,
            ) {
                Ok(parsed) => {
                    touched_dirs.insert(owner_dir.id.clone());
                    self.file_tasks.insert(canonical, parsed);
                }
                Err(err) => {
                    // Google Drive can temporarily lock a file mid-sync; log and preserve last good state.
                    tracing::warn!(
                        "Arquivo temporariamente indisponível '{}': {err}",
                        path.display()
                    );
                }
            }
        }

        for dir_id in touched_dirs {
            let file_count = self
                .file_tasks
                .values()
                .filter(|items| {
                    items
                        .first()
                        .is_some_and(|item| item.directory_id == dir_id)
                })
                .count();
            self.dir_health.insert(
                dir_id,
                SyncHealth::Synced {
                    file_count,
                    last_synced_at: now_stamp.clone(),
                },
            );
        }

        self.rebuild_task_index();
    }

    fn find_owning_directory(&self, canonical_file: &Path) -> Option<WatchedDirectory> {
        let mut best_match: Option<(usize, WatchedDirectory)> = None;
        for dir in &self.directories {
            if dir.monitoring == MonitoringState::Paused {
                continue;
            }
            let dir_canon = canonical_or_owned(&dir.path);
            let matches = if dir_canon.is_file() || is_markdown_path(&dir_canon) {
                canonical_file == dir_canon
            } else {
                match dir.recursive {
                    RecursiveMode::Recursive => canonical_file.starts_with(&dir_canon),
                    RecursiveMode::Flat => canonical_file.parent() == Some(dir_canon.as_path()),
                }
            };
            if matches {
                let depth = dir_canon.components().count();
                let replace = best_match
                    .as_ref()
                    .is_none_or(|(best_depth, _)| depth > *best_depth);
                if replace {
                    best_match = Some((depth, dir.clone()));
                }
            }
        }
        best_match.map(|(_, dir)| dir)
    }

    fn rebuild_task_index(&mut self) {
        let mut keys: Vec<PathBuf> = self.file_tasks.keys().cloned().collect();
        keys.sort();
        let mut combined = Vec::new();
        for key in keys {
            if let Some(items) = self.file_tasks.get(&key) {
                combined.extend(items.iter().cloned());
            }
        }
        self.tasks = combined;
    }

    fn apply_default_collapse_state(&mut self) {
        if !self.settings.task_behavior.default_expand_subtasks {
            for task in &self.tasks {
                if task.has_children() {
                    self.collapsed_tasks.insert(task.id.clone());
                }
            }
        }
    }

    /// Toggles a task's completion status according to the active `CompletionRule`,
    /// writing ONLY the affected checkboxes directly back into the Markdown source files.
    pub fn toggle_task(&mut self, task_id: &TaskId) {
        let rule = self.settings.task_behavior.completion_rule;
        let (target_state, affected_ids) = match plan_task_toggle(&self.tasks, task_id, rule) {
            Ok(plan) => plan,
            Err(reason) => {
                self.status_message = Some(reason);
                return;
            }
        };

        let next_status = match target_state {
            ToggleTarget::Complete => TaskStatus::Completed,
            ToggleTarget::Reopen => TaskStatus::Pending,
        };
        self.apply_task_status_update(&affected_ids, next_status);
    }

    /// Toggles a task between Cancelled (`[-]`) and Pending (`[ ]`),
    /// writing ONLY the affected checkboxes directly back into the Markdown source files.
    pub fn toggle_cancel_task(&mut self, task_id: &TaskId) {
        let rule = self.settings.task_behavior.completion_rule;
        let (target_state, affected_ids) = match plan_task_cancel(&self.tasks, task_id, rule) {
            Ok(plan) => plan,
            Err(reason) => {
                self.status_message = Some(reason);
                return;
            }
        };

        let next_status = match target_state {
            CancelTarget::Cancel => TaskStatus::Cancelled,
            CancelTarget::Reopen => TaskStatus::Pending,
        };
        self.apply_task_status_update(&affected_ids, next_status);
    }

    fn apply_task_status_update(&mut self, affected_ids: &[TaskId], next_status: TaskStatus) {
        let affected_set: HashSet<TaskId> = affected_ids.iter().cloned().collect();

        // Group tasks by file path so each file receives one localized atomic write.
        let mut by_file: HashMap<PathBuf, Vec<TaskItem>> = HashMap::new();
        for task in &self.tasks {
            if affected_set.contains(&task.id) {
                by_file
                    .entry(task.file_path.clone())
                    .or_default()
                    .push(task.clone());
            }
        }

        for (file_path, file_updates) in &by_file {
            let pairs: Vec<(&TaskItem, TaskStatus)> = file_updates
                .iter()
                .map(|item| (item, next_status))
                .collect();
            if let Err(err) = update_checkboxes_in_file(file_path, &pairs, &self.self_write_guard) {
                self.status_message = Some(err.to_string());
                return;
            }
        }

        // Apply in-memory update and refresh file cache immediately.
        let event_kind = match next_status {
            TaskStatus::Completed => HistoryEventKind::TaskCompleted,
            TaskStatus::Cancelled => HistoryEventKind::TaskCancelled,
            TaskStatus::Pending => HistoryEventKind::TaskReopened,
        };

        for task in &mut self.tasks {
            if affected_set.contains(&task.id) {
                task.status = next_status;
                if let Err(err) = self.store.record_history_event(
                    &task.id,
                    &task.title,
                    &task.category_id,
                    event_kind,
                ) {
                    tracing::warn!("Falha ao registrar histórico: {err}");
                }
            }
        }

        for canonical_path in by_file.keys().map(|path| canonical_or_owned(path)) {
            if let Some(cached) = self.file_tasks.get_mut(&canonical_path) {
                for item in cached.iter_mut() {
                    if affected_set.contains(&item.id) {
                        item.status = next_status;
                    }
                }
            }
        }

        self.refresh_history_cache();
        self.status_message = None;
    }

    fn refresh_history_cache(&mut self) {
        if let Ok(history) = self.store.load_recent_history(40) {
            self.recent_history = history;
        }
        if let Ok(points) = self.store.load_daily_activity_points(7) {
            self.daily_activity = points;
        }
    }

    pub fn toggle_task_expanded(&mut self, task_id: &TaskId) {
        if !self.collapsed_tasks.remove(task_id) {
            self.collapsed_tasks.insert(task_id.clone());
        }
    }

    #[must_use]
    pub fn is_task_expanded(&self, task_id: &TaskId) -> bool {
        !self.collapsed_tasks.contains(task_id)
    }

    pub fn toggle_daily_focus(&mut self, task_id: &TaskId) {
        let today_iso = Local::now().date_naive().format("%Y-%m-%d").to_string();
        let next_focused = !self.daily_focus.contains(task_id);
        if next_focused {
            self.daily_focus.insert(task_id.clone());
        } else {
            self.daily_focus.remove(task_id);
        }
        if let Err(err) = self
            .store
            .set_daily_focus(task_id, &today_iso, next_focused)
        {
            self.status_message = Some(format!("Erro ao salvar Daily Focus: {err}"));
        }
    }

    /// Adds either an Obsidian directory or an individual `.md` file to monitored sources.
    pub fn add_source_path(&mut self, path: PathBuf) {
        let normalized = canonical_or_owned(&path);
        if self
            .directories
            .iter()
            .any(|existing| canonical_or_owned(&existing.path) == normalized)
        {
            self.status_message = Some("Esta origem já está configurada.".to_owned());
            return;
        }

        let is_file = path.is_file();
        if is_file && !is_markdown_path(&path) {
            self.status_message = Some(format!(
                "Selecione um arquivo .md válido: {}",
                path.display()
            ));
            return;
        }

        let label = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(if is_file {
                "Nota.md"
            } else {
                "Obsidian Folder"
            })
            .to_owned();

        let suggested_from_label = suggest_category_for_folder(&label);
        let category_id = if suggested_from_label == "general_tasks" && is_file {
            path.parent()
                .and_then(|parent| parent.file_name())
                .and_then(|name| name.to_str())
                .map(suggest_category_for_folder)
                .unwrap_or(suggested_from_label)
                .to_owned()
        } else {
            suggested_from_label.to_owned()
        };

        let id = format!(
            "dir_{}",
            Local::now().timestamp_nanos_opt().unwrap_or_default()
        );

        let dir = WatchedDirectory {
            id,
            label,
            path,
            category_id,
            monitoring: MonitoringState::Enabled,
            recursive: if is_file {
                RecursiveMode::Flat
            } else {
                RecursiveMode::Recursive
            },
        };

        if let Err(err) = self.store.upsert_directory(&dir) {
            self.status_message = Some(err.to_string());
            return;
        }
        self.directories.push(dir);
        self.full_rescan();
        self.status_message = Some(if is_file {
            "Arquivo .md adicionado e sincronizado.".to_owned()
        } else {
            "Diretório adicionado e sincronizado.".to_owned()
        });
    }

    pub fn add_directory(&mut self, path: PathBuf) {
        self.add_source_path(path);
    }

    pub fn remove_directory(&mut self, directory_id: &str) {
        if let Err(err) = self.store.remove_directory(directory_id) {
            self.status_message = Some(err.to_string());
            return;
        }
        self.directories.retain(|dir| dir.id != directory_id);
        self.dir_health.remove(directory_id);
        if self.renaming_directory_id.as_deref() == Some(directory_id) {
            self.renaming_directory_id = None;
        }
        self.full_rescan();
    }

    pub fn set_directory_category(&mut self, directory_id: &str, category_id: String) {
        if let Some(dir) = self.directories.iter_mut().find(|d| d.id == directory_id) {
            dir.category_id = category_id;
            let cloned = dir.clone();
            if let Err(err) = self.store.upsert_directory(&cloned) {
                self.status_message = Some(err.to_string());
                return;
            }
            self.full_rescan();
        }
    }

    pub fn toggle_directory_monitoring(&mut self, directory_id: &str) {
        if let Some(dir) = self.directories.iter_mut().find(|d| d.id == directory_id) {
            dir.monitoring = match dir.monitoring {
                MonitoringState::Enabled => MonitoringState::Paused,
                MonitoringState::Paused => MonitoringState::Enabled,
            };
            let cloned = dir.clone();
            if let Err(err) = self.store.upsert_directory(&cloned) {
                self.status_message = Some(err.to_string());
                return;
            }
            self.full_rescan();
        }
    }

    pub fn toggle_directory_recursive(&mut self, directory_id: &str) {
        if let Some(dir) = self.directories.iter_mut().find(|d| d.id == directory_id) {
            if dir.path.is_file() {
                return;
            }
            dir.recursive = match dir.recursive {
                RecursiveMode::Recursive => RecursiveMode::Flat,
                RecursiveMode::Flat => RecursiveMode::Recursive,
            };
            let cloned = dir.clone();
            if let Err(err) = self.store.upsert_directory(&cloned) {
                self.status_message = Some(err.to_string());
                return;
            }
            self.full_rescan();
        }
    }

    pub fn rename_directory(&mut self, directory_id: &str, new_label: String) {
        let trimmed = new_label.trim();
        if trimmed.is_empty() {
            return;
        }
        if let Some(dir) = self.directories.iter_mut().find(|d| d.id == directory_id) {
            dir.label = trimmed.to_owned();
            let cloned = dir.clone();
            if let Err(err) = self.store.upsert_directory(&cloned) {
                self.status_message = Some(err.to_string());
            } else {
                self.renaming_directory_id = None;
            }
        }
    }

    pub fn add_custom_category(&mut self, name: String, color_hex: u32) {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return;
        }
        let slug = trimmed
            .to_ascii_lowercase()
            .chars()
            .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
            .collect::<String>();
        let id = if self.categories.iter().any(|cat| cat.id == slug) {
            format!("{slug}_{}", self.categories.len() + 1)
        } else {
            slug
        };
        let category = Category {
            id,
            name: trimmed.to_owned(),
            color_hex,
            is_builtin: false,
            notifications_muted: false,
        };
        let order = self.categories.len() as i64;
        if let Err(err) = self.store.upsert_category(&category, order) {
            self.status_message = Some(err.to_string());
            return;
        }
        self.categories.push(category);
    }

    pub fn toggle_category_muted(&mut self, category_id: &str) {
        if let Some(category) = self.categories.iter_mut().find(|cat| cat.id == category_id) {
            category.notifications_muted = !category.notifications_muted;
            let muted = category.notifications_muted;
            if let Err(err) = self.store.set_category_muted(category_id, muted) {
                self.status_message = Some(err.to_string());
            }
        }
    }

    pub fn update_settings<F>(&mut self, mutator: F)
    where
        F: FnOnce(&mut AppSettings),
    {
        let prev_startup = self.settings.application.start_with_windows;
        let prev_debounce = self.settings.obsidian.debounce_millis;
        let prev_date_prefix = self.settings.obsidian.date_token_prefix.clone();
        let prev_time_prefix = self.settings.obsidian.time_token_prefix.clone();
        let prev_yaml = self.settings.obsidian.parse_yaml_frontmatter;

        mutator(&mut self.settings);

        if let Err(err) = self.store.save_settings(&self.settings) {
            self.status_message = Some(err.to_string());
        }

        if self.settings.application.start_with_windows != prev_startup
            && let Err(err) = set_start_with_windows(self.settings.application.start_with_windows)
        {
            self.status_message = Some(err);
        }

        if self.settings.obsidian.debounce_millis != prev_debounce
            || self.settings.obsidian.date_token_prefix != prev_date_prefix
            || self.settings.obsidian.time_token_prefix != prev_time_prefix
            || self.settings.obsidian.parse_yaml_frontmatter != prev_yaml
        {
            self.full_rescan();
        }
    }

    pub fn open_task_in_obsidian(&mut self, file_path: &Path) {
        if let Err(err) = open_in_obsidian(file_path) {
            self.status_message = Some(err);
        }
    }

    /// Periodic 1-second tick: drains filesystem events and dispatches due notifications.
    ///
    /// Returns `true` if underlying task data changed or a status message appeared.
    pub fn tick_background(&mut self) -> bool {
        let mut changed_data = false;

        let events = self.watcher.drain_events();
        if !events.is_empty() {
            let mut modified_paths = Vec::new();
            for event in events {
                match event {
                    WatchEvent::FilesModified(paths) => modified_paths.extend(paths),
                    WatchEvent::WatcherError(err) => {
                        self.status_message = Some(err);
                        changed_data = true;
                    }
                }
            }
            if !modified_paths.is_empty() {
                self.reload_changed_files(&modified_paths);
                changed_data = true;
            }
        }

        let now = Local::now();
        let due = evaluate_due_notifications(
            &self.tasks,
            &self.categories,
            &self.settings.notifications,
            now,
            |dedup_key| {
                self.store
                    .has_notification_been_sent(dedup_key)
                    .unwrap_or(false)
            },
        );
        for notification in due {
            dispatch_toast_notification(&notification);
            let _ = self.store.mark_notification_sent(&notification.dedup_key);
        }

        changed_data
    }

    #[must_use]
    pub fn category_name(&self, category_id: &str) -> &str {
        self.categories
            .iter()
            .find(|cat| cat.id == category_id)
            .map(|cat| cat.name.as_str())
            .unwrap_or("General Tasks")
    }

    #[must_use]
    pub fn category_color(&self, category_id: &str) -> u32 {
        self.categories
            .iter()
            .find(|cat| cat.id == category_id)
            .map(|cat| cat.color_hex)
            .unwrap_or(0x94a3b8)
    }

    #[must_use]
    pub fn sorted_filtered_tasks(
        &self,
        category_filter: Option<&str>,
        query: &str,
        include_completed: bool,
    ) -> Vec<TaskItem> {
        let query_lower = query.trim().to_ascii_lowercase();
        let mut list: Vec<TaskItem> = self
            .tasks
            .iter()
            .filter(|task| {
                if !include_completed
                    && matches!(task.status, TaskStatus::Completed | TaskStatus::Cancelled)
                {
                    return false;
                }
                if let Some(cat) = category_filter
                    && task.category_id != cat
                {
                    return false;
                }
                if !query_lower.is_empty() {
                    let in_title = task.title.to_ascii_lowercase().contains(&query_lower);
                    let in_file = task.file_stem.to_ascii_lowercase().contains(&query_lower);
                    let in_heading = task
                        .section_heading
                        .as_ref()
                        .is_some_and(|h| h.to_ascii_lowercase().contains(&query_lower));
                    if !(in_title || in_file || in_heading) {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect();

        match self.settings.task_behavior.sort_order {
            TaskSortOrder::OriginalOrder => {}
            TaskSortOrder::ScheduledDateAsc => {
                list.sort_by_key(task_target_datetime);
            }
            TaskSortOrder::TitleAsc => {
                list.sort_by(|left, right| {
                    left.title
                        .to_ascii_lowercase()
                        .cmp(&right.title.to_ascii_lowercase())
                });
            }
            TaskSortOrder::PendingFirst => {
                list.sort_by_key(|task| match task.status {
                    TaskStatus::Pending => 0u8,
                    TaskStatus::Completed => 1u8,
                    TaskStatus::Cancelled => 2u8,
                });
            }
        }

        list
    }

    #[must_use]
    pub fn productivity_stats(&self, now: DateTime<Local>) -> ProductivityStats {
        let mut total_completed = 0usize;
        let mut total_pending = 0usize;
        let mut total_overdue = 0usize;
        let mut total_cancelled = 0usize;

        let today = now.date_naive();
        let current_week = today.iso_week();

        let mut daily_total = 0usize;
        let mut daily_done = 0usize;
        let mut weekly_total = 0usize;
        let mut weekly_done = 0usize;
        let mut monthly_total = 0usize;
        let mut monthly_done = 0usize;

        let mut by_cat_map: HashMap<String, CategoryProgress> = HashMap::new();
        for category in &self.categories {
            by_cat_map.insert(
                category.id.clone(),
                CategoryProgress {
                    category_id: category.id.clone(),
                    category_name: category.name.clone(),
                    color_hex: category.color_hex,
                    completed: 0,
                    pending: 0,
                    overdue: 0,
                    cancelled: 0,
                },
            );
        }

        let mut daily_focus_total = 0usize;
        let mut daily_focus_completed = 0usize;

        for task in &self.tasks {
            let is_overdue = matches!(
                evaluate_temporal(task, now, self.settings.notifications.lead_time_minutes),
                TemporalIndicator::Overdue { .. }
            );

            match task.status {
                TaskStatus::Completed => total_completed += 1,
                TaskStatus::Pending => {
                    total_pending += 1;
                    if is_overdue {
                        total_overdue += 1;
                    }
                }
                TaskStatus::Cancelled => total_cancelled += 1,
            }

            if self.daily_focus.contains(&task.id) {
                daily_focus_total += 1;
                if task.status == TaskStatus::Completed {
                    daily_focus_completed += 1;
                }
            }

            if let Some(date) = task.scheduled_date {
                if date == today && task.status != TaskStatus::Cancelled {
                    daily_total += 1;
                    if task.status == TaskStatus::Completed {
                        daily_done += 1;
                    }
                }
                if date.iso_week() == current_week && task.status != TaskStatus::Cancelled {
                    weekly_total += 1;
                    if task.status == TaskStatus::Completed {
                        weekly_done += 1;
                    }
                }
                if date.year() == today.year()
                    && date.month() == today.month()
                    && task.status != TaskStatus::Cancelled
                {
                    monthly_total += 1;
                    if task.status == TaskStatus::Completed {
                        monthly_done += 1;
                    }
                }
            }

            if let Some(entry) = by_cat_map.get_mut(&task.category_id) {
                match task.status {
                    TaskStatus::Completed => entry.completed += 1,
                    TaskStatus::Pending => {
                        entry.pending += 1;
                        if is_overdue {
                            entry.overdue += 1;
                        }
                    }
                    TaskStatus::Cancelled => entry.cancelled += 1,
                }
            }
        }

        // Fall back to overall daily_tasks category if no explicit dates are tagged for today.
        if daily_total == 0
            && let Some(daily_cat) = by_cat_map.get("daily_tasks")
        {
            daily_done = daily_cat.completed;
            daily_total = daily_cat.total_active();
        }
        if weekly_total == 0
            && let Some(weekly_cat) = by_cat_map.get("weekly_goals")
        {
            weekly_done = weekly_cat.completed;
            weekly_total = weekly_cat.total_active();
        }
        if monthly_total == 0
            && let Some(monthly_cat) = by_cat_map.get("monthly_goals")
        {
            monthly_done = monthly_cat.completed;
            monthly_total = monthly_cat.total_active();
        }

        let by_category: Vec<CategoryProgress> = self
            .categories
            .iter()
            .filter_map(|cat| by_cat_map.remove(&cat.id))
            .collect();

        ProductivityStats {
            total_completed,
            total_pending,
            total_overdue,
            total_cancelled,
            daily_completion_rate: ratio(daily_done, daily_total),
            weekly_completion_rate: ratio(weekly_done, weekly_total),
            monthly_completion_rate: ratio(monthly_done, monthly_total),
            daily_focus_completed,
            daily_focus_total,
            by_category,
            recent_days: self.daily_activity.clone(),
        }
    }
}

fn ratio(done: usize, total: usize) -> f32 {
    if total == 0 {
        0.0
    } else {
        done as f32 / total as f32
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use chrono::Local;
    use tempfile::NamedTempFile;
    use tempfile::tempdir;

    use crate::app::state::StudyTimeState;
    use crate::domain::progress::HistoryEventKind;
    use crate::domain::task::TaskStatus;
    use crate::infrastructure::persistence::store::PersistenceStore;

    #[test]
    fn deduplicates_overlapping_directories_and_prefers_deepest_category() {
        let vault = tempdir().expect("temp vault");
        let todo_dir = vault.path().join("TO DO");
        let studies_dir = todo_dir.join("Programming");
        fs::create_dir_all(&studies_dir).expect("create subdirs");

        fs::write(todo_dir.join("General.md"), "- [ ] Tarefa geral\n").expect("write general");
        let rust_md = studies_dir.join("Rust.md");
        fs::write(&rust_md, "- [ ] Estudar GPUI\n  - [ ] Layout\n").expect("write rust");

        let db = NamedTempFile::new().expect("temp db");
        let store = PersistenceStore::open_at(db.path()).expect("open db");
        let mut state = StudyTimeState::new_with_store(store).expect("init state");

        state.add_directory(todo_dir);
        state.add_directory(studies_dir);

        // Rust.md must appear once (no duplicates) and inherit `studies` from the deeper Programming dir.
        let rust_tasks: Vec<_> = state
            .tasks
            .iter()
            .filter(|t| t.file_stem == "Rust")
            .collect();
        assert_eq!(rust_tasks.len(), 2);
        assert!(rust_tasks.iter().all(|t| t.category_id == "studies"));

        let general_tasks: Vec<_> = state
            .tasks
            .iter()
            .filter(|t| t.file_stem == "General")
            .collect();
        assert_eq!(general_tasks.len(), 1);
        assert_eq!(general_tasks[0].category_id, "general_tasks");

        // Toggling a task updates the Markdown file, SQLite history, and productivity stats.
        let target_id = rust_tasks[0].id.clone();
        state.toggle_task(&target_id);
        let disk_content = fs::read_to_string(&rust_md).expect("read updated md");
        assert!(disk_content.contains("- [x] Estudar GPUI"));
        assert!(disk_content.contains("  - [ ] Layout"));

        assert_eq!(state.recent_history.len(), 1);
        assert_eq!(
            state.recent_history[0].kind,
            HistoryEventKind::TaskCompleted
        );

        let stats = state.productivity_stats(Local::now());
        assert_eq!(stats.total_completed, 1);
        assert_eq!(stats.total_pending, 2);
        assert_eq!(
            state
                .tasks
                .iter()
                .find(|t| t.id == target_id)
                .map(|t| t.status),
            Some(TaskStatus::Completed)
        );
    }

    #[test]
    fn adds_individual_markdown_file_and_deduplicates_with_parent_directory() {
        let vault = tempdir().expect("temp vault");
        let daily_md = vault.path().join("Daily.md");
        fs::write(&daily_md, "- [ ] Ler 1 capítulo\n").expect("write daily");

        let db = NamedTempFile::new().expect("temp db");
        let store = PersistenceStore::open_at(db.path()).expect("open db");
        let mut state = StudyTimeState::new_with_store(store).expect("init state");

        state.add_source_path(daily_md.clone());
        state.add_source_path(vault.path().to_path_buf());

        assert_eq!(state.directories.len(), 2);
        assert_eq!(state.tasks.len(), 1);
        assert_eq!(state.tasks[0].category_id, "daily_tasks");

        let id = state.tasks[0].id.clone();
        state.toggle_task(&id);
        let updated = fs::read_to_string(&daily_md).expect("read toggled md");
        assert!(updated.contains("- [x] Ler 1 capítulo"));
    }

    #[test]
    fn cancels_and_reopens_task_in_markdown_and_history() {
        let vault = tempdir().expect("temp vault");
        let daily_md = vault.path().join("Daily.md");
        fs::write(&daily_md, "- [ ] Estudar Rust 📅 2026-12-01 ⏰ 09:00\n").expect("write daily");

        let db = NamedTempFile::new().expect("temp db");
        let store = PersistenceStore::open_at(db.path()).expect("open db");
        let mut state = StudyTimeState::new_with_store(store).expect("init state");
        state.add_source_path(daily_md.clone());

        let id = state.tasks[0].id.clone();
        state.toggle_cancel_task(&id);

        let after_cancel = fs::read_to_string(&daily_md).expect("read cancelled md");
        assert!(after_cancel.contains("- [-] Estudar Rust"));
        assert_eq!(state.tasks[0].status, TaskStatus::Cancelled);
        assert_eq!(
            state.recent_history[0].kind,
            HistoryEventKind::TaskCancelled
        );
        assert!(state.sorted_filtered_tasks(None, "", false).is_empty());
        assert_eq!(state.sorted_filtered_tasks(None, "", true).len(), 1);

        state.toggle_cancel_task(&id);
        let after_reopen = fs::read_to_string(&daily_md).expect("read reopened md");
        assert!(after_reopen.contains("- [ ] Estudar Rust"));
        assert_eq!(state.tasks[0].status, TaskStatus::Pending);
        assert_eq!(state.recent_history[0].kind, HistoryEventKind::TaskReopened);
    }
}
