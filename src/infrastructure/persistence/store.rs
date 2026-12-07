use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

use chrono::Local;
use rusqlite::Connection;
use rusqlite::OptionalExtension as _;
use rusqlite::params;
use thiserror::Error;

use crate::domain::category::Category;
use crate::domain::category::MonitoringState;
use crate::domain::category::RecursiveMode;
use crate::domain::category::WatchedDirectory;
use crate::domain::category::default_categories;
use crate::domain::progress::DailyActivityPoint;
use crate::domain::progress::HistoryEntry;
use crate::domain::progress::HistoryEventKind;
use crate::domain::settings::AppSettings;
use crate::domain::task::TaskId;

#[derive(Debug, Error)]
pub enum PersistenceError {
    #[error("erro ao preparar diretório de dados: {0}")]
    Directory(#[from] std::io::Error),
    #[error("erro no SQLite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("erro de serialização JSON: {0}")]
    Json(#[from] serde_json::Error),
}

/// SQLite-backed supplementary persistence store.
///
/// Markdown files remain the single source of truth for task completion states;
/// SQLite stores settings, categories, directory configs, Daily Focus priorities,
/// productivity history, and notification deduplication keys.
pub struct PersistenceStore {
    conn: Connection,
}

impl PersistenceStore {
    /// Opens or creates the database in `%LOCALAPPDATA%\StudyTime\study_time.db`.
    pub fn open_default() -> Result<Self, PersistenceError> {
        let base_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("StudyTime");
        fs::create_dir_all(&base_dir)?;
        let db_path = base_dir.join("study_time.db");
        Self::open_at(&db_path)
    }

    /// Opens or creates the database at a specific path (useful for tests).
    pub fn open_at(db_path: &Path) -> Result<Self, PersistenceError> {
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS app_settings (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                json_payload TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS categories (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                color_hex INTEGER NOT NULL,
                is_builtin INTEGER NOT NULL,
                notifications_muted INTEGER NOT NULL DEFAULT 0,
                sort_order INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS watched_directories (
                id TEXT PRIMARY KEY,
                label TEXT NOT NULL,
                path TEXT NOT NULL,
                category_id TEXT NOT NULL,
                monitoring_enabled INTEGER NOT NULL DEFAULT 1,
                recursive INTEGER NOT NULL DEFAULT 1
            );

            CREATE TABLE IF NOT EXISTS daily_focus (
                task_id TEXT PRIMARY KEY,
                focus_date TEXT NOT NULL,
                added_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS history_events (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                task_id TEXT NOT NULL,
                task_title TEXT NOT NULL,
                category_id TEXT NOT NULL,
                kind TEXT NOT NULL,
                occurred_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_history_occurred_at
                ON history_events (occurred_at DESC);

            CREATE TABLE IF NOT EXISTS notification_log (
                dedup_key TEXT PRIMARY KEY,
                sent_at TEXT NOT NULL
            );
            ",
        )?;

        let store = Self { conn };
        store.seed_default_categories()?;
        Ok(store)
    }

    fn seed_default_categories(&self) -> Result<(), PersistenceError> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM categories", [], |row| row.get(0))?;
        if count > 0 {
            return Ok(());
        }
        for (idx, category) in default_categories().into_iter().enumerate() {
            self.upsert_category(&category, idx as i64)?;
        }
        Ok(())
    }

    pub fn load_settings(&self) -> Result<AppSettings, PersistenceError> {
        let payload: Option<String> = self
            .conn
            .query_row(
                "SELECT json_payload FROM app_settings WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        match payload {
            Some(json) => Ok(serde_json::from_str(&json)?),
            None => {
                let defaults = AppSettings::default();
                self.save_settings(&defaults)?;
                Ok(defaults)
            }
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), PersistenceError> {
        let json = serde_json::to_string(settings)?;
        self.conn.execute(
            "INSERT INTO app_settings (id, json_payload) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET json_payload = excluded.json_payload",
            params![json],
        )?;
        Ok(())
    }

    pub fn load_categories(&self) -> Result<Vec<Category>, PersistenceError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, color_hex, is_builtin, notifications_muted
             FROM categories
             ORDER BY sort_order ASC, name ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let color: i64 = row.get(2)?;
            let is_builtin: i64 = row.get(3)?;
            let muted: i64 = row.get(4)?;
            Ok(Category {
                id: row.get(0)?,
                name: row.get(1)?,
                color_hex: color as u32,
                is_builtin: is_builtin != 0,
                notifications_muted: muted != 0,
            })
        })?;

        let mut categories = Vec::new();
        for item in rows {
            categories.push(item?);
        }
        Ok(categories)
    }

    pub fn upsert_category(
        &self,
        category: &Category,
        sort_order: i64,
    ) -> Result<(), PersistenceError> {
        self.conn.execute(
            "INSERT INTO categories (id, name, color_hex, is_builtin, notifications_muted, sort_order)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                color_hex = excluded.color_hex,
                notifications_muted = excluded.notifications_muted",
            params![
                category.id,
                category.name,
                i64::from(category.color_hex),
                i64::from(category.is_builtin),
                i64::from(category.notifications_muted),
                sort_order
            ],
        )?;
        Ok(())
    }

    pub fn set_category_muted(
        &self,
        category_id: &str,
        muted: bool,
    ) -> Result<(), PersistenceError> {
        self.conn.execute(
            "UPDATE categories SET notifications_muted = ?2 WHERE id = ?1",
            params![category_id, i64::from(muted)],
        )?;
        Ok(())
    }

    pub fn load_directories(&self) -> Result<Vec<WatchedDirectory>, PersistenceError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, label, path, category_id, monitoring_enabled, recursive
             FROM watched_directories
             ORDER BY label ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let path_str: String = row.get(2)?;
            let monitoring_flag: i64 = row.get(4)?;
            let recursive_flag: i64 = row.get(5)?;
            Ok(WatchedDirectory {
                id: row.get(0)?,
                label: row.get(1)?,
                path: PathBuf::from(path_str),
                category_id: row.get(3)?,
                monitoring: if monitoring_flag != 0 {
                    MonitoringState::Enabled
                } else {
                    MonitoringState::Paused
                },
                recursive: if recursive_flag != 0 {
                    RecursiveMode::Recursive
                } else {
                    RecursiveMode::Flat
                },
            })
        })?;

        let mut dirs = Vec::new();
        for item in rows {
            dirs.push(item?);
        }
        Ok(dirs)
    }

    pub fn upsert_directory(&self, directory: &WatchedDirectory) -> Result<(), PersistenceError> {
        self.conn.execute(
            "INSERT INTO watched_directories (id, label, path, category_id, monitoring_enabled, recursive)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
                label = excluded.label,
                path = excluded.path,
                category_id = excluded.category_id,
                monitoring_enabled = excluded.monitoring_enabled,
                recursive = excluded.recursive",
            params![
                directory.id,
                directory.label,
                directory.path.to_string_lossy().as_ref(),
                directory.category_id,
                i64::from(directory.monitoring == MonitoringState::Enabled),
                i64::from(directory.recursive == RecursiveMode::Recursive),
            ],
        )?;
        Ok(())
    }

    pub fn remove_directory(&self, directory_id: &str) -> Result<(), PersistenceError> {
        self.conn.execute(
            "DELETE FROM watched_directories WHERE id = ?1",
            params![directory_id],
        )?;
        Ok(())
    }

    pub fn load_daily_focus_for_date(
        &self,
        date_iso: &str,
    ) -> Result<HashSet<TaskId>, PersistenceError> {
        let mut stmt = self
            .conn
            .prepare("SELECT task_id FROM daily_focus WHERE focus_date = ?1")?;
        let rows = stmt.query_map(params![date_iso], |row| {
            let id: String = row.get(0)?;
            Ok(TaskId(id))
        })?;
        let mut set = HashSet::new();
        for item in rows {
            set.insert(item?);
        }
        Ok(set)
    }

    pub fn set_daily_focus(
        &self,
        task_id: &TaskId,
        date_iso: &str,
        focused: bool,
    ) -> Result<(), PersistenceError> {
        if focused {
            let now = Local::now().to_rfc3339();
            self.conn.execute(
                "INSERT INTO daily_focus (task_id, focus_date, added_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(task_id) DO UPDATE SET
                    focus_date = excluded.focus_date,
                    added_at = excluded.added_at",
                params![task_id.0, date_iso, now],
            )?;
        } else {
            self.conn.execute(
                "DELETE FROM daily_focus WHERE task_id = ?1",
                params![task_id.0],
            )?;
        }
        Ok(())
    }

    pub fn record_history_event(
        &self,
        task_id: &TaskId,
        task_title: &str,
        category_id: &str,
        kind: HistoryEventKind,
    ) -> Result<(), PersistenceError> {
        let now = Local::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO history_events (task_id, task_title, category_id, kind, occurred_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![task_id.0, task_title, category_id, kind.as_str(), now],
        )?;
        Ok(())
    }

    pub fn load_recent_history(&self, limit: usize) -> Result<Vec<HistoryEntry>, PersistenceError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, task_id, task_title, category_id, kind, occurred_at
             FROM history_events
             ORDER BY id DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            let kind_str: String = row.get(4)?;
            Ok(HistoryEntry {
                id: row.get(0)?,
                task_id: row.get(1)?,
                task_title: row.get(2)?,
                category_id: row.get(3)?,
                kind: HistoryEventKind::from_db_str(&kind_str),
                occurred_at: row.get(5)?,
            })
        })?;
        let mut items = Vec::new();
        for item in rows {
            items.push(item?);
        }
        Ok(items)
    }

    pub fn load_daily_activity_points(
        &self,
        days_back: i64,
    ) -> Result<Vec<DailyActivityPoint>, PersistenceError> {
        let today = Local::now().date_naive();
        let mut points = Vec::new();
        for offset in (0..days_back).rev() {
            let date = today - chrono::Duration::days(offset);
            let prefix = format!("{}%", date.format("%Y-%m-%d"));
            let completed: i64 = self.conn.query_row(
                "SELECT COUNT(*) FROM history_events
                 WHERE occurred_at LIKE ?1 AND kind = 'task_completed'",
                params![prefix],
                |row| row.get(0),
            )?;
            let reopened: i64 = self.conn.query_row(
                "SELECT COUNT(*) FROM history_events
                 WHERE occurred_at LIKE ?1 AND kind = 'task_reopened'",
                params![prefix],
                |row| row.get(0),
            )?;
            points.push(DailyActivityPoint {
                date_label: date.format("%d/%m").to_string(),
                completed_count: completed.max(0) as usize,
                reopened_count: reopened.max(0) as usize,
            });
        }
        Ok(points)
    }

    pub fn has_notification_been_sent(&self, dedup_key: &str) -> Result<bool, PersistenceError> {
        let exists: Option<String> = self
            .conn
            .query_row(
                "SELECT dedup_key FROM notification_log WHERE dedup_key = ?1",
                params![dedup_key],
                |row| row.get(0),
            )
            .optional()?;
        Ok(exists.is_some())
    }

    pub fn mark_notification_sent(&self, dedup_key: &str) -> Result<(), PersistenceError> {
        let now = Local::now().to_rfc3339();
        self.conn.execute(
            "INSERT OR IGNORE INTO notification_log (dedup_key, sent_at) VALUES (?1, ?2)",
            params![dedup_key, now],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use tempfile::NamedTempFile;

    use crate::domain::progress::HistoryEventKind;
    use crate::domain::settings::AppSettings;
    use crate::domain::settings::ThemeMode;
    use crate::domain::task::TaskId;
    use crate::infrastructure::persistence::store::PersistenceStore;

    #[test]
    fn persists_settings_focus_and_history_across_reopen() {
        let temp = NamedTempFile::new().expect("temp db file");
        {
            let store = PersistenceStore::open_at(temp.path()).expect("open db");
            let mut settings = AppSettings::default();
            settings.appearance.theme = ThemeMode::Light;
            store.save_settings(&settings).expect("save settings");

            store
                .set_daily_focus(&TaskId("t1".to_owned()), "2026-12-04", true)
                .expect("save focus");
            store
                .record_history_event(
                    &TaskId("t1".to_owned()),
                    "Estudar Rust",
                    "studies",
                    HistoryEventKind::TaskCompleted,
                )
                .expect("record history");
        }

        let reopened = PersistenceStore::open_at(temp.path()).expect("reopen db");
        let loaded_settings = reopened.load_settings().expect("load settings");
        assert_eq!(loaded_settings.appearance.theme, ThemeMode::Light);
        let focus = reopened
            .load_daily_focus_for_date("2026-12-04")
            .expect("load focus");
        assert!(focus.contains(&TaskId("t1".to_owned())));
        let history = reopened.load_recent_history(10).expect("load history");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].task_title, "Estudar Rust");
    }
}
