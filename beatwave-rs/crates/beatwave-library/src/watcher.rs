//! File system watcher for local music library

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use beatwave_core::traits::EventBus;
use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use tokio::sync::mpsc;
use tokio::time::sleep;
use tracing::{debug, info, warn};

/// Start watching folders for changes
pub async fn start_watcher(
    folders: Vec<PathBuf>,
    event_bus: Arc<dyn EventBus>,
) -> Result<RecommendedWatcher> {
    let (tx, mut rx) = mpsc::channel(100);

    let mut watcher = RecommendedWatcher::new(
        move |res: Result<Event, notify::Error>| {
            if let Ok(event) = res {
                let _ = tx.blocking_send(event);
            }
        },
        Config::default().with_poll_interval(Duration::from_secs(2)),
    )?;

    // Watch each folder
    for folder in &folders {
        if folder.exists() {
            watcher.watch(folder, RecursiveMode::Recursive)?;
            info!("Watching folder: {:?}", folder);
        }
    }

    // Process events
    tokio::spawn(async move {
        let mut debounce = tokio::time::interval(Duration::from_millis(500));
        let mut pending = Vec::new();

        loop {
            tokio::select! {
                event = rx.recv() => {
                    if let Some(event) = event {
                        pending.push(event);
                    }
                }
                _ = debounce.tick() => {
                    if !pending.is_empty() {
                        // Process batched events
                        process_events(pending.drain(..).collect(), &event_bus).await;
                    }
                }
            }
        }
    });

    Ok(watcher)
}

async fn process_events(events: Vec<Event>, event_bus: &Arc<dyn EventBus>) {
    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut modified = Vec::new();

    for event in events {
        match event.kind {
            EventKind::Create(_) => {
                for path in event.paths {
                    if is_audio_file(&path) {
                        added.push(path);
                    }
                }
            }
            EventKind::Remove(_) => {
                for path in event.paths {
                    removed.push(path);
                }
            }
            EventKind::Modify(_) => {
                for path in event.paths {
                    if is_audio_file(&path) {
                        modified.push(path);
                    }
                }
            }
            _ => {}
        }
    }

    if !added.is_empty() {
        debug!("Files added: {:?}", added);
        // Publish library update event
        // event_bus.publish(beatwave_core::traits::AppEvent::LibraryUpdated).await;
    }

    if !removed.is_empty() {
        debug!("Files removed: {:?}", removed);
        // event_bus.publish(beatwave_core::traits::AppEvent::LibraryUpdated).await;
    }

    if !modified.is_empty() {
        debug!("Files modified: {:?}", modified);
        // event_bus.publish(beatwave_core::traits::AppEvent::LibraryUpdated).await;
    }
}

fn is_audio_file(path: &PathBuf) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| crate::scanner::AUDIO_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}