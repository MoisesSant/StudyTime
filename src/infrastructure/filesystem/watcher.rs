use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use notify::RecommendedWatcher;
use notify::RecursiveMode as NotifyRecursiveMode;
use notify_debouncer_mini::DebouncedEventKind;
use notify_debouncer_mini::Debouncer;
use notify_debouncer_mini::new_debouncer;

use crate::domain::category::MonitoringState;
use crate::domain::category::RecursiveMode;
use crate::domain::category::WatchedDirectory;
use crate::infrastructure::obsidian::writer::SelfWriteGuard;

/// Event emitted by the background filesystem watcher after debouncing.
#[derive(Clone, Debug)]
pub enum WatchEvent {
    FilesModified(Vec<PathBuf>),
    WatcherError(String),
}

/// Manages event-based file watching across multiple Obsidian directories and files.
pub struct DirectoryWatcher {
    debouncer: Option<Debouncer<RecommendedWatcher>>,
    receiver: mpsc::Receiver<WatchEvent>,
    sender: mpsc::Sender<WatchEvent>,
    self_write_guard: Arc<SelfWriteGuard>,
}

impl DirectoryWatcher {
    /// Creates a new `DirectoryWatcher` backed by `notify_debouncer_mini`.
    #[must_use]
    pub fn new(self_write_guard: Arc<SelfWriteGuard>) -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            debouncer: None,
            receiver,
            sender,
            self_write_guard,
        }
    }

    /// Reconfigures the underlying watcher to watch all enabled `directories`.
    pub fn configure(
        &mut self,
        directories: &[WatchedDirectory],
        debounce_millis: u64,
    ) -> Result<(), String> {
        self.debouncer = None;

        let enabled: Vec<&WatchedDirectory> = directories
            .iter()
            .filter(|dir| dir.monitoring == MonitoringState::Enabled && dir.path.exists())
            .collect();

        if enabled.is_empty() {
            return Ok(());
        }

        let tx = self.sender.clone();
        let guard = Arc::clone(&self.self_write_guard);
        let debounce = Duration::from_millis(debounce_millis.clamp(150, 5000));

        let mut debouncer = new_debouncer(
            debounce,
            move |result: Result<Vec<notify_debouncer_mini::DebouncedEvent>, notify::Error>| {
                match result {
                    Ok(events) => {
                        let mut changed = Vec::new();
                        let mut seen = HashSet::new();
                        for event in events {
                            if !matches!(
                                event.kind,
                                DebouncedEventKind::Any | DebouncedEventKind::AnyContinuous
                            ) {
                                continue;
                            }
                            if !is_markdown_path(&event.path) {
                                continue;
                            }
                            if guard.should_ignore_event(&event.path) {
                                continue;
                            }
                            let canonical = canonical_or_owned(&event.path);
                            if seen.insert(canonical) {
                                changed.push(event.path);
                            }
                        }
                        if !changed.is_empty() {
                            let _ = tx.send(WatchEvent::FilesModified(changed));
                        }
                    }
                    Err(err) => {
                        let _ = tx.send(WatchEvent::WatcherError(err.to_string()));
                    }
                }
            },
        )
        .map_err(|err| format!("Erro ao inicializar monitor de arquivos: {err}"))?;

        let mut registered_watches: HashSet<(PathBuf, bool)> = HashSet::new();
        for dir in enabled {
            let (watch_target, is_recursive) = if dir.path.is_file() {
                let Some(parent) = dir.path.parent() else {
                    continue;
                };
                (parent.to_path_buf(), false)
            } else {
                (dir.path.clone(), dir.recursive == RecursiveMode::Recursive)
            };

            let canonical_target = canonical_or_owned(&watch_target);
            if !registered_watches.insert((canonical_target, is_recursive)) {
                continue;
            }

            let mode = if is_recursive {
                NotifyRecursiveMode::Recursive
            } else {
                NotifyRecursiveMode::NonRecursive
            };
            if let Err(err) = debouncer.watcher().watch(&watch_target, mode) {
                let _ = self.sender.send(WatchEvent::WatcherError(format!(
                    "Falha ao monitorar '{}': {err}",
                    watch_target.display()
                )));
            }
        }

        self.debouncer = Some(debouncer);
        Ok(())
    }

    /// Drains all pending debounced watch events without blocking.
    #[must_use]
    pub fn drain_events(&self) -> Vec<WatchEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.receiver.try_recv() {
            events.push(event);
        }
        events
    }
}

/// Scans a watched directory or individual `.md` file while skipping hidden Obsidian/Git folders.
pub fn scan_markdown_files(directory: &WatchedDirectory) -> Result<Vec<PathBuf>, String> {
    if !directory.path.exists() {
        return Err(format!(
            "Caminho não encontrado: {}",
            directory.path.display()
        ));
    }

    if directory.path.is_file() {
        if is_markdown_path(&directory.path) {
            return Ok(vec![directory.path.clone()]);
        }
        return Err(format!(
            "Arquivo não é Markdown (.md): {}",
            directory.path.display()
        ));
    }

    let mut files = Vec::new();
    collect_markdown_files(&directory.path, directory.recursive, &mut files)?;
    files.sort();
    Ok(files)
}

fn collect_markdown_files(
    dir: &Path,
    recursive: RecursiveMode,
    out: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let entries = fs::read_dir(dir)
        .map_err(|err| format!("Falha ao ler diretório '{}': {err}", dir.display()))?;

    for entry_res in entries {
        let Ok(entry) = entry_res else {
            continue;
        };
        let path = entry.path();
        let file_name = entry.file_name();
        let name_str = file_name.to_string_lossy();
        if name_str.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            if recursive == RecursiveMode::Recursive {
                collect_markdown_files(&path, recursive, out)?;
            }
        } else if is_markdown_path(&path) {
            out.push(path);
        }
    }

    Ok(())
}

#[must_use]
pub fn is_markdown_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
}

#[must_use]
pub fn canonical_or_owned(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}
