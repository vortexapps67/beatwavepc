//! BeatWave PC — Download Manager

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use beatwave_core::model::{AudioQuality, DownloadProgress, DownloadStatus, Track};
use tokio::sync::{Mutex, mpsc};
use tracing::{info, warn};

/// Download manager
pub struct DownloadManager {
    downloads: Arc<Mutex<HashMap<String, DownloadTask>>>,
    max_concurrent: usize,
    active_count: Arc<Mutex<usize>>,
    event_tx: mpsc::Sender<DownloadProgress>,
}

struct DownloadTask {
    progress: DownloadProgress,
    cancel_tx: tokio::sync::oneshot::Sender<()>,
}

impl DownloadManager {
    pub fn new(max_concurrent: usize) -> (Self, mpsc::Receiver<DownloadProgress>) {
        let (event_tx, event_rx) = mpsc::channel(100);

        let manager = Self {
            downloads: Arc::new(Mutex::new(HashMap::new())),
            max_concurrent,
            active_count: Arc::new(Mutex::new(0)),
            event_tx,
        };

        (manager, event_rx)
    }

    pub async fn add_download(&self, track: Track, quality: AudioQuality) -> Result<String> {
        let download_id = uuid::Uuid::new_v4().to_string();
        let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel();

        let progress = DownloadProgress {
            id: download_id.clone(),
            track: track.clone(),
            quality,
            bytes_downloaded: 0,
            total_bytes: None,
            status: DownloadStatus::Queued,
            speed_bps: 0,
            eta: None,
            file_path: None,
        };

        self.downloads.lock().await.insert(download_id.clone(), DownloadTask {
            progress: progress.clone(),
            cancel_tx,
        });

        self.event_tx.send(progress).await?;

        // Start download if slot available
        self.try_start_download(download_id.clone(), cancel_rx).await?;

        Ok(download_id)
    }

    async fn try_start_download(&self, id: String, cancel_rx: tokio::sync::oneshot::Receiver<()>) -> Result<()> {
        let mut active = self.active_count.lock().await;
        if *active >= self.max_concurrent {
            return Ok(()); // Will be started when slot frees
        }
        *active += 1;
        drop(active);

        let downloads = self.downloads.clone();
        let event_tx = self.event_tx.clone();
        let active_count = self.active_count.clone();

        tokio::spawn(async move {
            let result = Self::run_download(downloads.clone(), id.clone(), cancel_rx, event_tx).await;

            let mut active = active_count.lock().await;
            *active -= 1;

            // Try to start next queued download
            let queued = {
                let d = downloads.lock().await;
                d.iter()
                    .find(|(_, t)| t.progress.status == DownloadStatus::Queued)
                    .map(|(k, _)| k.clone())
            };

            if let Some(next_id) = queued {
                // Would need to restart - simplified
            }
        });

        Ok(())
    }

    async fn run_download(
        downloads: Arc<Mutex<HashMap<String, DownloadTask>>>,
        id: String,
        mut cancel_rx: tokio::sync::oneshot::Receiver<()>,
        event_tx: mpsc::Sender<DownloadProgress>,
    ) -> Result<()> {
        // Simplified download logic
        let mut progress = {
            let d = downloads.lock().await;
            d.get(&id).map(|t| t.progress.clone())
        };

        if let Some(mut p) = progress {
            p.status = DownloadStatus::Downloading;
            let _ = event_tx.send(p.clone()).await;

            // Simulate download
            for i in 0..10 {
                tokio::select! {
                    _ = &mut cancel_rx => {
                        p.status = DownloadStatus::Cancelled;
                        let _ = event_tx.send(p).await;
                        return Ok(());
                    }
                    _ = tokio::time::sleep(Duration::from_millis(500)) => {
                        p.bytes_downloaded = (i + 1) * 1024 * 1024;
                        p.speed_bps = 2 * 1024 * 1024;
                        let _ = event_tx.send(p.clone()).await;
                    }
                }
            }

            p.status = DownloadStatus::Completed;
            let _ = event_tx.send(p).await;
        }

        Ok(())
    }

    pub async fn pause(&self, id: &str) -> Result<()> {
        let mut downloads = self.downloads.lock().await;
        if let Some(task) = downloads.get_mut(id) {
            task.progress.status = DownloadStatus::Paused;
            let _ = self.event_tx.send(task.progress.clone()).await;
        }
        Ok(())
    }

    pub async fn resume(&self, id: &str) -> Result<()> {
        let mut downloads = self.downloads.lock().await;
        if let Some(task) = downloads.get_mut(id) {
            task.progress.status = DownloadStatus::Downloading;
            let _ = self.event_tx.send(task.progress.clone()).await;
        }
        Ok(())
    }

    pub async fn cancel(&self, id: &str) -> Result<()> {
        let mut downloads = self.downloads.lock().await;
        if let Some(task) = downloads.remove(id) {
            let _ = task.cancel_tx.send(());
        }
        Ok(())
    }

    pub async fn get_progress(&self, id: &str) -> Option<DownloadProgress> {
        let downloads = self.downloads.lock().await;
        downloads.get(id).map(|t| t.progress.clone())
    }

    pub async fn all_downloads(&self) -> Vec<DownloadProgress> {
        let downloads = self.downloads.lock().await;
        downloads.values().map(|t| t.progress.clone()).collect()
    }
}