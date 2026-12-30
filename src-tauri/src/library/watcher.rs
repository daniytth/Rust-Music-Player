use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use parking_lot::Mutex;
use rusqlite::Connection;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

use super::scan_folder;

const AUDIO_EXTS: &[&str] = &["mp3", "m4a", "aac", "flac", "wav", "ogg", "opus"];

/// Debounce window — filesystem events for the same path within this window
/// are collapsed into one scan.
const DEBOUNCE_MS: u64 = 2000;

pub struct FolderWatcher {
    /// Currently active watcher. None when disabled or not yet started.
    active: Mutex<Option<ActiveWatcher>>,
    /// Debounce buffer — path → earliest time a scan can fire.
    pending: Arc<Mutex<HashMap<PathBuf, Instant>>>,
    shutdown: Mutex<Option<Sender<()>>>,
}

struct ActiveWatcher {
    _watcher: RecommendedWatcher,
    folder: PathBuf,
}

impl FolderWatcher {
    pub fn new() -> Self {
        Self {
            active: Mutex::new(None),
            pending: Arc::new(Mutex::new(HashMap::new())),
            shutdown: Mutex::new(None),
        }
    }

    pub fn is_watching(&self) -> bool {
        self.active.lock().is_some()
    }

    pub fn watched_folder(&self) -> Option<PathBuf> {
        self.active.lock().as_ref().map(|a| a.folder.clone())
    }

    /// Start watching `folder`. If a watcher is already active on the same
    /// folder, this is a no-op. If watching a different folder, the old
    /// watcher is stopped first.
    pub fn start(
        &self,
        folder: &Path,
        app: AppHandle,
        db: Arc<Mutex<Connection>>,
    ) -> Result<(), String> {
        // Stop any existing watcher first
        self.stop();

        if !folder.exists() || !folder.is_dir() {
            return Err(format!("Folder does not exist: {}", folder.display()));
        }

        let app_clone = app.clone();
        let db_clone = db.clone();
        let pending = self.pending.clone();

        // Channel for notify events → dedicated worker thread
        let (event_tx, event_rx) = mpsc::channel::<Event>();
        // Channel for shutdown signal → worker thread
        let (shutdown_tx, shutdown_rx) = mpsc::channel::<()>();

        // Notify watcher
        let watcher_result = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
            if let Ok(event) = res {
                let _ = event_tx.send(event);
            }
        });

        let mut watcher = watcher_result.map_err(|e| format!("watcher error: {}", e))?;
        watcher
            .configure(Config::default().with_poll_interval(Duration::from_secs(2)))
            .map_err(|e| format!("watcher config: {}", e))?;
        watcher
            .watch(folder, RecursiveMode::Recursive)
            .map_err(|e| format!("watcher watch: {}", e))?;

        // Worker thread: debounce events and trigger scans
        std::thread::spawn(move || {
            let debounce = Duration::from_millis(DEBOUNCE_MS);
            let mut last_scan: Option<Instant> = None;

            loop {
                // Check for shutdown (non-blocking peek)
                if shutdown_rx.try_recv().is_ok() {
                    return;
                }

                match event_rx.recv_timeout(Duration::from_millis(250)) {
                    Ok(event) => {
                        // Only care about create/modify/remove on audio files
                        let is_relevant = matches!(
                            event.kind,
                            EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
                        );
                        if !is_relevant {
                            continue;
                        }

                        let mut touched = false;
                        for path in &event.paths {
                            if path
                                .extension()
                                .and_then(|e| e.to_str())
                                .map(|e| AUDIO_EXTS.contains(&e.to_ascii_lowercase().as_str()))
                                .unwrap_or(false)
                            {
                                pending.lock().insert(path.clone(), Instant::now() + debounce);
                                touched = true;
                            }
                        }

                        if !touched {
                            continue;
                        }

                        // Debounce: wait until the quiet period expires before scanning
                        // Check if there's another event before the earliest deadline
                        let earliest = pending.lock().values().copied().min();
                        if let Some(target) = earliest {
                            let now = Instant::now();
                            if target > now {
                                // Wait more
                                continue;
                            }
                        }

                        // Scan
                        if let Some(last) = last_scan {
                            if last.elapsed() < debounce {
                                continue; // too soon — wait for next event
                            }
                        }
                        last_scan = Some(Instant::now());
                        pending.lock().clear();

                        // Perform a lightweight re-scan of the changed file(s) only.
                        // Full folder rescan is expensive for big libraries — we
                        // just re-index the specific files that changed.
                        let conn = db_clone.lock();
                        let app_ref = &app_clone;
                        let _ = app_ref.emit("library:auto-scan-start", ());

                        for entry in pending.lock().iter() {
                            let _ = entry; // read-only iteration
                        }

                        // Actually iterate the paths from the event
                        for path in &event.paths {
                            if !path.exists() {
                                // File removed — delete from DB
                                let path_str = path.to_string_lossy().into_owned();
                                let _ = conn.execute(
                                    "DELETE FROM tracks WHERE path = ?1",
                                    [&path_str],
                                );
                                continue;
                            }

                            // File created/modified — insert or update
                            if let Ok(meta) = super::import_one(&conn, path) {
                                let _ = meta;
                            }
                        }

                        let _ = app_ref.emit("library:auto-scan-done", ());
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        // No events — clear pending if debounce elapsed
                        let mut p = pending.lock();
                        let now = Instant::now();
                        p.retain(|_, deadline| *deadline > now);
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        return;
                    }
                }
            }
        });

        *self.active.lock() = Some(ActiveWatcher {
            _watcher: watcher,
            folder: folder.to_path_buf(),
        });
        *self.shutdown.lock() = Some(shutdown_tx);

        Ok(())
    }

    pub fn stop(&self) {
        if let Some(tx) = self.shutdown.lock().take() {
            let _ = tx.send(());
        }
        *self.active.lock() = None;
        self.pending.lock().clear();
    }
}