use std::collections::HashMap;
use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use std::time::Instant;

use thiserror::Error;

use crate::domain::task::TaskItem;
use crate::domain::task::TaskStatus;

#[derive(Debug, Error)]
pub enum WriteError {
    #[error("falha de E/S ao atualizar '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("tarefa não localizada na linha esperada em '{path}' (linha {line})")]
    TargetLineMismatch { path: String, line: usize },
}

/// Tracks recent localized writes performed by Study Time so the filesystem watcher
/// can suppress redundant self-triggered reload events.
#[derive(Debug, Default)]
pub struct SelfWriteGuard {
    entries: Mutex<HashMap<PathBuf, Instant>>,
}

impl SelfWriteGuard {
    const SUPPRESS_WINDOW: Duration = Duration::from_millis(1800);

    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_write(&self, path: &Path) {
        let key = canonical_or_owned(path);
        if let Ok(mut guard) = self.entries.lock() {
            guard.insert(key, Instant::now());
        }
    }

    #[must_use]
    pub fn should_ignore_event(&self, path: &Path) -> bool {
        let key = canonical_or_owned(path);
        let Ok(mut guard) = self.entries.lock() else {
            return false;
        };
        guard.retain(|_, timestamp| timestamp.elapsed() < Self::SUPPRESS_WINDOW);
        guard.contains_key(&key)
    }
}

/// Applies localized checkbox status updates for one or more tasks belonging to the same file.
///
/// Only the `[ ]` / `[x]` / `[-]` marker character on each matched line is modified;
/// all surrounding Markdown, YAML frontmatter, comments, and line endings are preserved.
pub fn update_checkboxes_in_file(
    file_path: &Path,
    updates: &[(&TaskItem, TaskStatus)],
    guard: &SelfWriteGuard,
) -> Result<(), WriteError> {
    if updates.is_empty() {
        return Ok(());
    }

    let raw = fs::read_to_string(file_path).map_err(|source| WriteError::Io {
        path: file_path.display().to_string(),
        source,
    })?;

    let updated_content = apply_checkbox_updates(&raw, file_path, updates)?;
    if updated_content == raw {
        return Ok(());
    }

    guard.record_write(file_path);
    write_file_safely(file_path, &updated_content)?;
    guard.record_write(file_path);
    Ok(())
}

fn apply_checkbox_updates(
    raw: &str,
    file_path: &Path,
    updates: &[(&TaskItem, TaskStatus)],
) -> Result<String, WriteError> {
    let line_ending = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let had_trailing_newline = raw.ends_with('\n');
    let has_bom = raw.starts_with('\u{feff}');
    let body = raw.strip_prefix('\u{feff}').unwrap_or(raw);

    let mut lines: Vec<String> = body.lines().map(str::to_owned).collect();
    if body.ends_with('\n') && raw.ends_with("\n\n") {
        // `str::lines()` strips one trailing newline; preserve any extra blank lines if needed.
        lines.push(String::new());
    }

    for (task, next_status) in updates {
        let target_idx =
            locate_task_line(&lines, task).ok_or_else(|| WriteError::TargetLineMismatch {
                path: file_path.display().to_string(),
                line: task.line_number,
            })?;
        lines[target_idx] =
            replace_checkbox_marker(&lines[target_idx], *next_status).ok_or_else(|| {
                WriteError::TargetLineMismatch {
                    path: file_path.display().to_string(),
                    line: target_idx + 1,
                }
            })?;
    }

    let mut result = String::with_capacity(raw.len() + 8);
    if has_bom {
        result.push('\u{feff}');
    }
    result.push_str(&lines.join(line_ending));
    if had_trailing_newline && !result.ends_with('\n') {
        result.push_str(line_ending);
    }
    Ok(result)
}

fn locate_task_line(lines: &[String], task: &TaskItem) -> Option<usize> {
    let expected_idx = task.line_number.saturating_sub(1);
    if let Some(line) = lines.get(expected_idx)
        && line_matches_task(line, task)
    {
        return Some(expected_idx);
    }

    // Fallback scan if external edits shifted line numbers slightly.
    lines
        .iter()
        .enumerate()
        .find(|(_, line)| line_matches_task(line, task))
        .map(|(idx, _)| idx)
}

fn line_matches_task(line: &str, task: &TaskItem) -> bool {
    if line == task.raw_line {
        return true;
    }
    let trimmed = line.trim_start_matches([' ', '\t']);
    let Some(after_bullet) = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
        .or_else(|| trimmed.strip_prefix("+ "))
    else {
        return false;
    };
    let Some(after_bracket) = after_bullet.strip_prefix('[') else {
        return false;
    };
    let mut chars = after_bracket.chars();
    let Some(_) = chars.next() else {
        return false;
    };
    let Some(body) = chars.as_str().strip_prefix("] ") else {
        return false;
    };
    body.trim().contains(&task.title)
}

fn replace_checkbox_marker(line: &str, status: TaskStatus) -> Option<String> {
    let leading_len = line.len() - line.trim_start_matches([' ', '\t']).len();
    let after_indent = &line[leading_len..];
    if !(after_indent.starts_with("- [")
        || after_indent.starts_with("* [")
        || after_indent.starts_with("+ ["))
    {
        return None;
    }

    let marker_byte_idx = leading_len + 3;
    let marker_char = line[marker_byte_idx..].chars().next()?;
    let marker_len = marker_char.len_utf8();
    if line.as_bytes().get(marker_byte_idx + marker_len) != Some(&b']') {
        return None;
    }

    let mut updated = String::with_capacity(line.len());
    updated.push_str(&line[..marker_byte_idx]);
    updated.push(status.checkbox_char());
    updated.push_str(&line[marker_byte_idx + marker_len..]);
    Some(updated)
}

fn write_file_safely(file_path: &Path, content: &str) -> Result<(), WriteError> {
    let parent = file_path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = file_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("note.md");
    let temp_path = parent.join(format!(".{file_name}.studytime.tmp"));

    let temp_write = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&temp_path)
        .and_then(|mut file| {
            file.write_all(content.as_bytes())?;
            file.sync_all()
        });

    if temp_write.is_ok() {
        if fs::rename(&temp_path, file_path).is_ok() {
            return Ok(());
        }
        let _ = fs::remove_file(&temp_path);
    }

    // Fallback for cloud-synced folders (e.g. Google Drive File Stream) that disallow atomic replace.
    fs::write(file_path, content.as_bytes()).map_err(|source| WriteError::Io {
        path: file_path.display().to_string(),
        source,
    })
}

fn canonical_or_owned(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Opens a Markdown note directly in Obsidian using its URI protocol, falling back to the OS handler.
pub fn open_in_obsidian(file_path: &Path) -> Result<(), String> {
    let resolved = canonical_or_owned(file_path);
    let raw = resolved.to_string_lossy();
    let cleaned = raw.strip_prefix(r"\\?\").unwrap_or(&raw).replace('\\', "/");
    let encoded = percent_encode_uri_component(&cleaned);
    let uri = format!("obsidian://open?path={encoded}");

    if open::that(&uri).is_ok() {
        return Ok(());
    }
    open::that(file_path).map_err(|err| format!("Não foi possível abrir o arquivo: {err}"))
}

fn percent_encode_uri_component(input: &str) -> String {
    let mut encoded = String::with_capacity(input.len() * 2);
    for byte in input.as_bytes() {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(*byte as char);
            }
            _ => {
                use std::fmt::Write as _;
                let _ = write!(encoded, "%{byte:02X}");
            }
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use tempfile::NamedTempFile;

    use crate::domain::settings::ObsidianSettings;
    use crate::domain::task::TaskStatus;
    use crate::infrastructure::obsidian::parser::parse_markdown_file;
    use crate::infrastructure::obsidian::parser::parse_markdown_str;
    use crate::infrastructure::obsidian::writer::SelfWriteGuard;
    use crate::infrastructure::obsidian::writer::apply_checkbox_updates;
    use crate::infrastructure::obsidian::writer::update_checkboxes_in_file;

    #[test]
    fn preserves_crlf_frontmatter_and_comments_on_checkbox_toggle() {
        let original = "---\r\ntags: [rust]\r\n---\r\n# Study\r\n\r\n<!-- keep comment -->\r\n- [ ] Estudar ownership 📅 2026-12-04\r\n  - [ ] Entender borrowing\r\n";
        let tasks = parse_markdown_str(
            original,
            Path::new("Rust.md"),
            "d1",
            "studies",
            &ObsidianSettings::default(),
        );
        let updated = apply_checkbox_updates(
            original,
            Path::new("Rust.md"),
            &[(&tasks[0], TaskStatus::Completed)],
        )
        .expect("localized update should succeed");

        assert_eq!(
            updated,
            "---\r\ntags: [rust]\r\n---\r\n# Study\r\n\r\n<!-- keep comment -->\r\n- [x] Estudar ownership 📅 2026-12-04\r\n  - [ ] Entender borrowing\r\n"
        );
    }

    #[test]
    fn round_trip_disk_write_suppresses_self_event_and_reparses_cleanly() {
        let temp = NamedTempFile::new().expect("temp md");
        let initial = "# Goals\r\n- [ ] Estudar GPUI 📅 2026-12-04 ⏰ 09:00\r\n  - [ ] Layout\r\n";
        fs::write(temp.path(), initial).expect("write initial");

        let parsed =
            parse_markdown_file(temp.path(), "d1", "studies", &ObsidianSettings::default())
                .expect("parse initial");
        let guard = SelfWriteGuard::new();
        update_checkboxes_in_file(temp.path(), &[(&parsed[0], TaskStatus::Completed)], &guard)
            .expect("update checkbox on disk");

        assert!(guard.should_ignore_event(temp.path()));
        let reparsed =
            parse_markdown_file(temp.path(), "d1", "studies", &ObsidianSettings::default())
                .expect("reparse updated");
        assert_eq!(reparsed[0].status, TaskStatus::Completed);
        assert_eq!(reparsed[1].status, TaskStatus::Pending);
    }
}
