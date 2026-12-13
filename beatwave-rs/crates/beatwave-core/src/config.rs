//! Configuration management

use figment::providers::{Format, Toml, Env};
use figment::Figment;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::error::{BeatWaveError, Result};

/// Application configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub audio: AudioConfig,
    pub library: LibraryConfig,
    pub network: NetworkConfig,
    pub ui: UIConfig,
    #[serde(skip)]
    pub config_path: Option<PathBuf>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            audio: AudioConfig::default(),
            library: LibraryConfig::default(),
            network: NetworkConfig::default(),
            ui: UIConfig::default(),
            config_path: None,
        }
    }
}

impl AppConfig {
    /// Load configuration from file and environment
    pub fn load() -> Result<Self> {
        let config_dir = dirs::config_dir()
            .ok_or_else(|| BeatWaveError::Config("Could not find config directory".into()))?
            .join("beatwave-rs");

        let config_path = config_dir.join("config.toml");

        let figment = Figment::new()
            .merge(Toml::file(&config_path))
            .merge(Env::prefixed("BEATWAVE_").global())
            .select(std::env::var("BEATWAVE_PROFILE").unwrap_or_else(|_| "default".into()));

        let mut config: AppConfig = figment.extract()?;
        config.config_path = Some(config_path);
        Ok(config)
    }

    /// Save configuration to file
    pub fn save(&self) -> Result<()> {
        if let Some(path) = &self.config_path {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let toml = toml::to_string_pretty(self)
                .map_err(|e| BeatWaveError::Internal(format!("TOML serialization error: {}", e)))?;
            std::fs::write(path, toml)?;
        }
        Ok(())
    }

    /// Get the config directory
    pub fn config_dir() -> Result<PathBuf> {
        Ok(dirs::config_dir()
            .ok_or_else(|| BeatWaveError::Config("Could not find config directory".into()))?
            .join("beatwave-rs"))
    }

    /// Get the data directory
    pub fn data_dir() -> Result<PathBuf> {
        Ok(dirs::data_local_dir()
            .ok_or_else(|| BeatWaveError::Config("Could not find data directory".into()))?
            .join("beatwave-rs"))
    }

    /// Get the cache directory
    pub fn cache_dir() -> Result<PathBuf> {
        let dir = Self::data_dir()?.join("cache");
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    /// Get the models directory
    pub fn models_dir() -> Result<PathBuf> {
        let dir = Self::data_dir()?.join("models");
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }
}

/// Audio configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioConfig {
    pub output_device: Option<String>,
    pub sample_rate: u32,
    pub buffer_size: u32,
    pub volume: f32,
    pub crossfade_mode: super::model::CrossfadeMode,
    pub crossfade_duration: f32,
    pub automix_enabled: bool,
    pub automix_performance_mode: super::model::AutomixPerformanceMode,
    pub eq_enabled: bool,
    pub eq_gains: [f32; 10],
    pub spatial_audio_enabled: bool,
    pub spatial_profile: Option<String>,
    pub normalize_volume: bool,
    pub target_loudness: f32,
    pub gapless_playback: bool,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            output_device: None,
            sample_rate: 48000,
            buffer_size: 1024,
            volume: 0.85,
            crossfade_mode: super::model::CrossfadeMode::Smart,
            crossfade_duration: 8.0,
            automix_enabled: true,
            automix_performance_mode: super::model::AutomixPerformanceMode::Balanced,
            eq_enabled: true,
            eq_gains: [0.0; 10],
            spatial_audio_enabled: false,
            spatial_profile: None,
            normalize_volume: true,
            target_loudness: -14.0,
            gapless_playback: true,
        }
    }
}

/// Library configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryConfig {
    pub folders: Vec<PathBuf>,
    pub auto_scan: bool,
    pub scan_on_startup: bool,
    pub watch_folders: bool,
    pub supported_extensions: Vec<String>,
}

impl Default for LibraryConfig {
    fn default() -> Self {
        Self {
            folders: Vec::new(),
            auto_scan: true,
            scan_on_startup: true,
            watch_folders: true,
            supported_extensions: vec![
                "mp3".into(), "flac".into(), "wav".into(), "ogg".into(),
                "m4a".into(), "aac".into(), "opus".into(), "wma".into(),
                "alac".into(), "aiff".into(),
            ],
        }
    }
}

/// Network configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConfig {
    pub proxy_url: Option<String>,
    pub timeout_seconds: u64,
    pub max_concurrent_downloads: usize,
    pub cache_size_mb: u64,
    pub prefetch_next: bool,
    pub quality_preference: super::model::AudioQuality,
    pub allow_cellular: bool,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            proxy_url: None,
            timeout_seconds: 30,
            max_concurrent_downloads: 3,
            cache_size_mb: 500,
            prefetch_next: true,
            quality_preference: super::model::AudioQuality::High,
            allow_cellular: false,
        }
    }
}

/// UI configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UIConfig {
    pub theme: String,
    pub accent_color: String,
    pub sidebar_width: f32,
    pub show_lyrics: bool,
    pub lyrics_font_size: f32,
    pub translation_language: Option<String>,
    pub lyrics_provider_priority: Vec<String>,
    pub minimize_to_tray: bool,
    pub close_to_tray: bool,
    pub show_notifications: bool,
    pub compact_mode: bool,
    pub animations_enabled: bool,
}

impl Default for UIConfig {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            accent_color: "#6B8EFF".into(),
            sidebar_width: 215.0,
            show_lyrics: true,
            lyrics_font_size: 15.0,
            translation_language: None,
            lyrics_provider_priority: vec![
                "lrclib".into(),
                "genius".into(),
                "youtube".into(),
                "musixmatch".into(),
                "embedded".into(),
            ],
            minimize_to_tray: true,
            close_to_tray: false,
            show_notifications: true,
            compact_mode: false,
            animations_enabled: true,
        }
    }
}