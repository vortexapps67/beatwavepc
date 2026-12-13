//! Stream caching

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use anyhow::Result;
use beatwave_core::model::AudioQuality;
use serde::{Deserialize, Serialize};
use tokio::fs;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::RwLock;
use tracing::{debug, warn};

use crate::types::SelectedStream;

/// Stream cache entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEntry {
    pub video_id: String,
    pub stream: SelectedStream,
    pub created_at: u64,
    pub accessed_at: u64,
    pub file_path: Option<PathBuf>,
    pub size_bytes: u64,
}

/// Stream cache
pub struct StreamCache {
    path: PathBuf,
    max_size_mb: u64,
    index: Arc<RwLock<HashMap<String, CacheEntry>>>,
}

impl StreamCache {
    pub async fn new(max_size_mb: u64) -> Result<Self> {
        let path = dirs::data_local_dir()
            .ok_or_else(|| anyhow::anyhow!("No data directory"))?
            .join("beatwave-rs")
            .join("stream_cache");

        fs::create_dir_all(&path).await?;

        let mut cache = Self {
            path,
            max_size_mb,
            index: Arc::new(RwLock::new(HashMap::new())),
        };

        cache.load_index().await?;
        Ok(cache)
    }

    /// Initialize cache
    pub async fn init(&self) -> Result<()> {
        // Ensure directory exists
        fs::create_dir_all(&self.path).await?;
        Ok(())
    }

    /// Load cache index from disk
    async fn load_index(&mut self) -> Result<()> {
        let index_path = self.path.join("index.json");
        if index_path.exists() {
            let content = fs::read_to_string(&index_path).await?;
            let entries: HashMap<String, CacheEntry> = serde_json::from_str(&content)?;
            *self.index.write().await = entries;
        }
        Ok(())
    }

    /// Save cache index to disk
    async fn save_index(&self) -> Result<()> {
        let index_path = self.path.join("index.json");
        let entries = self.index.read().await;
        let content = serde_json::to_string_pretty(&*entries)?;
        fs::write(&index_path, content).await?;
        Ok(())
    }

    /// Get cached stream
    pub async fn get(&self, video_id: &str) -> Result<Option<SelectedStream>> {
        let mut index = self.index.write().await;

        if let Some(entry) = index.get_mut(video_id) {
            // Update access time
            entry.accessed_at = SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs();

            // Check if file still exists
            if let Some(file_path) = &entry.file_path {
                if file_path.exists() {
                    debug!("Cache hit for {}", video_id);
                    return Ok(Some(entry.stream.clone()));
                }
            }

            // Memory-only cache hit
            debug!("Memory cache hit for {}", video_id);
            return Ok(Some(entry.stream.clone()));
        }

        Ok(None)
    }

    /// Put stream in cache
    pub async fn put(&self, video_id: &str, stream: &SelectedStream) -> Result<()> {
        let now = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();

        let entry = CacheEntry {
            video_id: video_id.to_string(),
            stream: stream.clone(),
            created_at: now,
            accessed_at: now,
            file_path: None,
            size_bytes: 0,
        };

        self.index.write().await.insert(video_id.to_string(), entry);
        self.save_index().await?;

        // Enforce size limit
        self.enforce_size_limit().await?;

        Ok(())
    }

    /// Download stream to cache
    pub async fn download(
        &self,
        video_id: &str,
        stream: &SelectedStream,
        http: &reqwest::Client,
    ) -> Result<PathBuf> {
        let file_path = self.path.join(format!("{}.cache", video_id));

        // Check if already downloaded
        if file_path.exists() {
            let metadata = fs::metadata(&file_path).await?;
            if metadata.len() > 0 {
                return Ok(file_path);
            }
        }

        // Download with proper headers
        let mut req = http.get(&stream.url);
        for (k, v) in &stream.headers {
            req = req.header(k, v);
        }

        let mut resp = req.send().await?;
        if !resp.status().is_success() {
            return Err(anyhow::anyhow!("Download failed: {}", resp.status()));
        }

        // Write to temp file first
        let temp_path = self.path.join(format!("{}.tmp", video_id));
        let mut file = fs::File::create(&temp_path).await?;

        let mut downloaded = 0u64;
        while let Some(chunk) = resp.chunk().await? {
            file.write_all(&chunk).await?;
            downloaded += chunk.len() as u64;

            // Check size limit
            if downloaded > self.max_size_mb * 1024 * 1024 {
                break;
            }
        }

        file.flush().await?;
        fs::rename(&temp_path, &file_path).await?;

        // Update index
        let mut index = self.index.write().await;
        if let Some(entry) = index.get_mut(video_id) {
            entry.file_path = Some(file_path.clone());
            entry.size_bytes = downloaded;
            entry.accessed_at = SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs();
        } else {
            let now = SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs();
            index.insert(video_id.to_string(), CacheEntry {
                video_id: video_id.to_string(),
                stream: stream.clone(),
                created_at: now,
                accessed_at: now,
                file_path: Some(file_path.clone()),
                size_bytes: downloaded,
            });
        }

        self.save_index().await?;
        self.enforce_size_limit().await?;

        Ok(file_path)
    }

    /// Enforce cache size limit
    async fn enforce_size_limit(&self) -> Result<()> {
        let mut index = self.index.write().await;

        let max_bytes = self.max_size_mb * 1024 * 1024;
        let mut total_size: u64 = index.values().map(|e| e.size_bytes).sum();

        if total_size <= max_bytes {
            return Ok(());
        }

        // Sort by access time (oldest first)
        let mut entries: Vec<_> = index.iter()
            .map(|(k, v)| (k.clone(), v.accessed_at, v.size_bytes))
            .collect();
        entries.sort_by_key(|e| e.1);

        // Remove oldest until under limit
        for (key, _, size) in entries {
            if total_size <= max_bytes {
                break;
            }

            if let Some(entry) = index.remove(&key) {
                total_size -= entry.size_bytes;
                if let Some(file_path) = entry.file_path {
                    let _ = fs::remove_file(&file_path).await;
                }
                debug!("Evicted cache entry: {}", key);
            }
        }

        self.save_index().await?;
        Ok(())
    }

    /// Get cache statistics
    pub async fn stats(&self) -> super::resolver::CacheStats {
        let index = self.index.read().await;
        let total_size: u64 = index.values().map(|e| e.size_bytes).sum();

        super::resolver::CacheStats {
            entries: index.len(),
            total_size_mb: total_size / (1024 * 1024),
            max_size_mb: self.max_size_mb,
        }
    }

    /// Clear entire cache
    pub async fn clear(&self) -> Result<()> {
        let mut index = self.index.write().await;

        // Delete all files
        for entry in index.values() {
            if let Some(file_path) = &entry.file_path {
                let _ = fs::remove_file(file_path).await;
            }
        }

        index.clear();
        self.save_index().await?;
        Ok(())
    }

    /// Remove specific entry
    pub async fn remove(&self, video_id: &str) -> Result<()> {
        let mut index = self.index.write().await;
        if let Some(entry) = index.remove(video_id) {
            if let Some(file_path) = entry.file_path {
                let _ = fs::remove_file(&file_path).await;
            }
            self.save_index().await?;
        }
        Ok(())
    }
}