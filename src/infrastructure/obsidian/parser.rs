use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::Hash as _;
use std::hash::Hasher as _;
use std::path::Path;

use chrono::NaiveDate;
use chrono::NaiveTime;
use thiserror::Error;

use crate::domain::settings::ObsidianSettings;
use crate::domain::task::TaskId;
use crate::domain::task::TaskItem;
use crate::domain::task::TaskStatus;

#[derive(Debug, Error)]
pub enum ParseError {
    #[error("falha ao ler arquivo '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

/// Metadata extracted from YAML frontmatter at the top of an Obsidian note.
#[derive(Clone, Debug, Default)]
struct FrontmatterMeta {
    default_date: Option<NaiveDate>,
    default_time: Option<NaiveTime>,
}

/// Parses an Obsidian Markdown file on disk into hierarchical `TaskItem`s.
pub fn parse_markdown_file(
    file_path: &Path,
    directory_id: &str,
    category_id: &str,
    settings: &ObsidianSettings,
) -> Result<Vec<TaskItem>, ParseError> {
    let content = fs::read_to_string(file_path).map_err(|source| ParseError::Io {
        path: file_path.display().to_string(),
        source,
    })?;
    Ok(parse_markdown_str(
        &content,
        file_path,
        directory_id,
        category_id,
        settings,
    ))
}

/// Parses Markdown text into a flat list of `TaskItem`s with parent/child links.
#[must_use]
pub fn parse_markdown_str(
    raw_content: &str,
    file_path: &Path,
    directory_id: &str,
    category_id: &str,
    settings: &ObsidianSettings,
) -> Vec<TaskItem> {
    let content = raw_content.strip_prefix('\u{feff}').unwrap_or(raw_content);
    let canonical_key = normalize_path_key(file_path);
    let file_stem = file_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("note")
        .to_owned();

    let lines: Vec<&str> = content.lines().collect();
    let (start_index, frontmatter) = if settings.parse_yaml_frontmatter {
        extract_frontmatter(&lines)
    } else {
        (0, FrontmatterMeta::default())
    };

    let mut tasks: Vec<TaskItem> = Vec::new();
    let mut heading_stack: Vec<(usize, String)> = Vec::new();
    let mut indent_stack: Vec<(usize, usize)> = Vec::new();
    let mut occurrence_counts: HashMap<String, usize> = HashMap::new();
    let mut in_fenced_code = false;

    for (zero_idx, line) in lines.iter().enumerate().skip(start_index) {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fenced_code = !in_fenced_code;
            continue;
        }
        if in_fenced_code {
            continue;
        }

        if let Some((level, heading_text)) = parse_heading(trimmed) {
            while let Some((last_level, _)) = heading_stack.last() {
                if *last_level >= level {
                    heading_stack.pop();
                } else {
                    break;
                }
            }
            heading_stack.push((level, heading_text.to_owned()));
            indent_stack.clear();
            continue;
        }

        let Some(parsed_line) = parse_checkbox_line(line) else {
            // Non-empty, non-indented prose resets task indentation context.
            if !trimmed.is_empty() && count_indent_columns(line) == 0 {
                indent_stack.clear();
            }
            continue;
        };

        let (mut scheduled_date, mut scheduled_time, clean_title) =
            extract_schedule_and_title(parsed_line.body, settings);

        if scheduled_date.is_none() {
            scheduled_date = frontmatter.default_date;
        }
        if scheduled_time.is_none() && scheduled_date.is_some() {
            scheduled_time = frontmatter.default_time;
        }

        let section_heading = if heading_stack.is_empty() {
            None
        } else {
            Some(
                heading_stack
                    .iter()
                    .map(|(_, text)| text.as_str())
                    .collect::<Vec<_>>()
                    .join(" / "),
            )
        };

        while let Some((last_indent, _)) = indent_stack.last() {
            if *last_indent >= parsed_line.indent_columns {
                indent_stack.pop();
            } else {
                break;
            }
        }

        let parent_index = indent_stack.last().map(|(_, idx)| *idx);
        let parent_id = parent_index.map(|idx| tasks[idx].id.clone());

        let base_identity = format!(
            "{canonical_key}|{}|{clean_title}",
            section_heading.as_deref().unwrap_or("")
        );
        let occurrence = occurrence_counts
            .entry(base_identity.clone())
            .and_modify(|count| *count += 1)
            .or_insert(0);
        let task_id = compute_task_id(&base_identity, *occurrence);

        let task_index = tasks.len();
        tasks.push(TaskItem {
            id: task_id.clone(),
            parent_id,
            file_path: file_path.to_path_buf(),
            file_stem: file_stem.clone(),
            directory_id: directory_id.to_owned(),
            category_id: category_id.to_owned(),
            section_heading,
            line_number: zero_idx + 1,
            indent_columns: parsed_line.indent_columns,
            raw_line: (*line).to_owned(),
            title: clean_title,
            status: parsed_line.status,
            scheduled_date,
            scheduled_time,
            child_ids: Vec::new(),
        });

        if let Some(p_idx) = parent_index {
            tasks[p_idx].child_ids.push(task_id);
        }

        indent_stack.push((parsed_line.indent_columns, task_index));
    }

    tasks
}

fn normalize_path_key(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let trimmed = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    trimmed.replace('\\', "/").to_ascii_lowercase()
}

fn compute_task_id(base_identity: &str, occurrence: usize) -> TaskId {
    let mut hasher = DefaultHasher::new();
    base_identity.hash(&mut hasher);
    occurrence.hash(&mut hasher);
    TaskId(format!("task_{:016x}", hasher.finish()))
}

fn extract_frontmatter(lines: &[&str]) -> (usize, FrontmatterMeta) {
    if lines.first().map(|line| line.trim()) != Some("---") {
        return (0, FrontmatterMeta::default());
    }

    let mut meta = FrontmatterMeta::default();
    for (idx, line) in lines.iter().enumerate().skip(1) {
        let trimmed = line.trim();
        if trimmed == "---" || trimmed == "..." {
            return (idx + 1, meta);
        }
        if let Some((key, value)) = trimmed.split_once(':') {
            let key_lower = key.trim().to_ascii_lowercase();
            let val_clean = value.trim().trim_matches(|ch| ch == '"' || ch == '\'');
            match key_lower.as_str() {
                "date" | "due" | "scheduled" if meta.default_date.is_none() => {
                    meta.default_date = parse_date_token(val_clean);
                }
                "time" | "hour" if meta.default_time.is_none() => {
                    meta.default_time = parse_time_token(val_clean);
                }
                _ => {}
            }
        }
    }

    (0, FrontmatterMeta::default())
}

fn parse_heading(trimmed: &str) -> Option<(usize, &str)> {
    let hashes = trimmed.bytes().take_while(|byte| *byte == b'#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = trimmed[hashes..].strip_prefix(' ')?;
    let title = rest.trim();
    if title.is_empty() {
        None
    } else {
        Some((hashes, title))
    }
}

struct ParsedCheckboxLine<'a> {
    indent_columns: usize,
    status: TaskStatus,
    body: &'a str,
}

fn parse_checkbox_line(line: &str) -> Option<ParsedCheckboxLine<'_>> {
    let indent_columns = count_indent_columns(line);
    let trimmed = line.trim_start_matches([' ', '\t']);
    let after_bullet = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
        .or_else(|| trimmed.strip_prefix("+ "))?;
    let after_open = after_bullet.strip_prefix('[')?;
    let mut chars = after_open.chars();
    let status_char = chars.next()?;
    let status = TaskStatus::from_checkbox_char(status_char)?;
    let rest = chars.as_str();
    let body = rest.strip_prefix("] ")?;
    Some(ParsedCheckboxLine {
        indent_columns,
        status,
        body: body.trim_end(),
    })
}

fn count_indent_columns(line: &str) -> usize {
    let mut columns = 0;
    for ch in line.chars() {
        match ch {
            ' ' => columns += 1,
            '\t' => columns += 4,
            _ => break,
        }
    }
    columns
}

fn extract_schedule_and_title(
    body: &str,
    settings: &ObsidianSettings,
) -> (Option<NaiveDate>, Option<NaiveTime>, String) {
    let mut working = body.to_owned();
    let mut found_date: Option<NaiveDate> = None;
    let mut found_time: Option<NaiveTime> = None;

    // 1. Check configurable prefixes first (e.g. 📅 2026-12-04, ⏰ 09:00)
    let mut date_prefixes = vec![
        settings.date_token_prefix.as_str(),
        "📅",
        "🗓️",
        "🗓",
        "⏳",
        "🛫",
        "@due",
    ];
    date_prefixes.dedup();

    for prefix in date_prefixes {
        if prefix.is_empty() {
            continue;
        }
        if let Some((date, updated)) = strip_prefixed_date(&working, prefix) {
            if found_date.is_none() {
                found_date = Some(date);
            }
            working = updated;
        }
    }

    let mut time_prefixes = vec![
        settings.time_token_prefix.as_str(),
        "⏰",
        "🕒",
        "🕐",
        "@time",
    ];
    time_prefixes.dedup();

    for prefix in time_prefixes {
        if prefix.is_empty() {
            continue;
        }
        if let Some((time, updated)) = strip_prefixed_time(&working, prefix) {
            if found_time.is_none() {
                found_time = Some(time);
            }
            working = updated;
        }
    }

    // 2. Check Obsidian Dataview inline fields: [due:: 2026-12-04], [scheduled:: 2026-12-04], [time:: 09:00]
    for field in ["due::", "scheduled::", "date::"] {
        if let Some((val, updated)) = strip_dataview_field(&working, field) {
            if found_date.is_none() {
                found_date = parse_date_token(&val);
            }
            working = updated;
        }
    }
    for field in ["time::", "at::"] {
        if let Some((val, updated)) = strip_dataview_field(&working, field) {
            if found_time.is_none() {
                found_time = parse_time_token(&val);
            }
            working = updated;
        }
    }

    // 3. Check `@YYYY-MM-DD` and `@HH:MM` shorthand tokens
    let mut kept_tokens: Vec<String> = Vec::new();
    let tokens: Vec<&str> = working.split_whitespace().collect();
    let mut index = 0;
    while index < tokens.len() {
        let token = tokens[index];
        if let Some(at_body) = token.strip_prefix('@') {
            if let Some(date) = parse_date_token(at_body) {
                if found_date.is_none() {
                    found_date = Some(date);
                }
                if let Some(next_token) = tokens.get(index + 1)
                    && let Some(time) = parse_time_token(next_token)
                {
                    if found_time.is_none() {
                        found_time = Some(time);
                    }
                    index += 2;
                    continue;
                }
                index += 1;
                continue;
            }
            if let Some(time) = parse_time_token(at_body) {
                if found_time.is_none() {
                    found_time = Some(time);
                }
                index += 1;
                continue;
            }
        }
        kept_tokens.push(token.to_owned());
        index += 1;
    }

    let clean_title = kept_tokens.join(" ").trim().to_owned();
    let final_title = if clean_title.is_empty() {
        body.trim().to_owned()
    } else {
        clean_title
    };

    (found_date, found_time, final_title)
}

fn strip_prefixed_date(input: &str, prefix: &str) -> Option<(NaiveDate, String)> {
    let pos = input.find(prefix)?;
    let after_prefix = &input[pos + prefix.len()..];
    let trimmed_after = after_prefix.trim_start();
    let token_end = trimmed_after
        .find(char::is_whitespace)
        .unwrap_or(trimmed_after.len());
    let candidate = &trimmed_after[..token_end];
    let date = parse_date_token(candidate)?;

    let consumed_len = (after_prefix.len() - trimmed_after.len()) + token_end;
    let mut updated = String::with_capacity(input.len());
    updated.push_str(&input[..pos]);
    updated.push_str(&after_prefix[consumed_len..]);
    Some((date, updated))
}

fn strip_prefixed_time(input: &str, prefix: &str) -> Option<(NaiveTime, String)> {
    let pos = input.find(prefix)?;
    let after_prefix = &input[pos + prefix.len()..];
    let trimmed_after = after_prefix.trim_start();
    let token_end = trimmed_after
        .find(char::is_whitespace)
        .unwrap_or(trimmed_after.len());
    let candidate = &trimmed_after[..token_end];
    let time = parse_time_token(candidate)?;

    let consumed_len = (after_prefix.len() - trimmed_after.len()) + token_end;
    let mut updated = String::with_capacity(input.len());
    updated.push_str(&input[..pos]);
    updated.push_str(&after_prefix[consumed_len..]);
    Some((time, updated))
}

fn strip_dataview_field(input: &str, field_prefix: &str) -> Option<(String, String)> {
    let lower = input.to_ascii_lowercase();
    let needle = format!("[{field_prefix}");
    let start = lower.find(&needle)?;
    let close_rel = input[start..].find(']')?;
    let end = start + close_rel + 1;
    let value = input[start + needle.len()..start + close_rel]
        .trim()
        .to_owned();
    let mut updated = String::with_capacity(input.len());
    updated.push_str(&input[..start]);
    updated.push_str(&input[end..]);
    Some((value, updated))
}

fn parse_date_token(token: &str) -> Option<NaiveDate> {
    let clean = token.trim().trim_end_matches([',', ';', '.']);
    NaiveDate::parse_from_str(clean, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(clean, "%d/%m/%Y"))
        .ok()
}

fn parse_time_token(token: &str) -> Option<NaiveTime> {
    let clean = token.trim().trim_end_matches([',', ';', '.']);
    NaiveTime::parse_from_str(clean, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(clean, "%H:%M:%S"))
        .ok()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use chrono::NaiveDate;
    use chrono::NaiveTime;

    use crate::domain::settings::ObsidianSettings;
    use crate::domain::task::TaskStatus;
    use crate::infrastructure::obsidian::parser::parse_markdown_str;

    #[test]
    fn parses_hierarchy_dates_times_and_ignores_code_blocks() {
        let md = "\
---
date: 2026-12-05
---
# Rust

- [ ] Estudar ownership 📅 2026-12-04 ⏰ 09:00
  - [x] Entender borrowing
  - [ ] Estudar referências mutáveis
    - [ ] Praticar lifetimes

```markdown
- [ ] Não deve ser parseado
```

- [ ] Revisar notas
";
        let tasks = parse_markdown_str(
            md,
            Path::new("G:/Vault/Studies/Rust.md"),
            "dir1",
            "studies",
            &ObsidianSettings::default(),
        );

        assert_eq!(tasks.len(), 5);
        assert_eq!(tasks[0].title, "Estudar ownership");
        assert_eq!(
            tasks[0].scheduled_date,
            NaiveDate::from_ymd_opt(2026, 12, 4)
        );
        assert_eq!(tasks[0].scheduled_time, NaiveTime::from_hms_opt(9, 0, 0));
        assert_eq!(tasks[0].child_ids.len(), 2);
        assert_eq!(tasks[1].status, TaskStatus::Completed);
        assert_eq!(tasks[1].parent_id, Some(tasks[0].id.clone()));
        assert_eq!(tasks[3].parent_id, Some(tasks[2].id.clone()));
        // Inherits YAML date when line has no explicit date.
        assert_eq!(
            tasks[4].scheduled_date,
            NaiveDate::from_ymd_opt(2026, 12, 5)
        );
        assert_eq!(tasks[4].section_heading.as_deref(), Some("Rust"));
    }
}
