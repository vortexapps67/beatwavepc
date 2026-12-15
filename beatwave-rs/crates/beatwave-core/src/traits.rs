//! Core traits for BeatWave PC

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use crate::error::Result;
use crate::model::*;

/// Audio source trait - anything that can produce audio samples
#[async_trait]
pub trait AudioSource: Send + Sync {
    /// Get the next audio sample
    async fn next_sample(&mut self) -> Option<f32>;

    /// Seek to a position
    async fn seek(&mut self, pos: Duration) -> Result<()>;

    /// Get current position
    fn position(&self) -> Duration;

    /// Get total duration
    fn duration(&self) -> Option<Duration>;

    /// Get number of channels
    fn channels(&self) -> u16;

    /// Get sample rate
    fn sample_rate(&self) -> u32;

    /// Check if source is exhausted
    fn is_exhausted(&self) -> bool;
}

/// Audio decoder trait
#[async_trait]
pub trait AudioDecoder: Send + Sync {
    /// Decode a file into an audio source
    async fn decode(&self, path: &PathBuf) -> Result<Box<dyn AudioSource>>;

    /// Check if this decoder can handle the given file
    fn can_decode(&self, path: &PathBuf) -> bool;

    /// Get supported extensions
    fn supported_extensions(&self) -> &[&str];
}

/// Stream resolver trait - resolves a track ID to a playable stream
#[async_trait]
pub trait StreamResolver: Send + Sync {
    /// Resolve a video ID to a stream URL and metadata
    async fn resolve(&self, video_id: &str, quality: AudioQuality) -> Result<StreamInfo>;

    /// Probe a stream URL to verify it's playable
    async fn probe(&self, url: &str, headers: &HashMap<String, String>) -> Result<bool>;

    /// Get the resolver name
    fn name(&self) -> &str;
}

/// Information about a resolved stream
#[derive(Debug, Clone)]
pub struct StreamInfo {
    pub url: String,
    pub headers: HashMap<String, String>,
    pub quality_kbps: u32,
    pub mime_type: String,
    pub loudness_db: Option<f64>,
    pub duration: Option<Duration>,
    pub content_length: Option<u64>,
}

/// Lyrics provider trait
#[async_trait]
pub trait LyricsProvider: Send + Sync {
    /// Search for lyrics by track metadata
    async fn search(&self, title: &str, artist: &str, album: &str, duration: Duration) -> Result<TrackLyrics>;

    /// Get lyrics by provider-specific ID
    async fn get_by_id(&self, id: &str) -> Result<TrackLyrics>;

    /// Get provider name
    fn name(&self) -> &str;

    /// Get provider priority (lower = higher priority)
    fn priority(&self) -> u8;

    /// Whether this provider supports synced lyrics
    fn supports_synced(&self) -> bool;

    /// Whether this provider supports translations
    fn supports_translations(&self) -> bool;
}

/// Audio analyzer trait
#[async_trait]
pub trait AudioAnalyzer: Send + Sync {
    /// Analyze a full track
    async fn analyze(&self, path: &PathBuf) -> Result<TrackAnalysis>;

    /// Analyze audio samples directly
    async fn analyze_samples(&self, samples: &[f32], sample_rate: f64, duration: f64) -> Result<TrackAnalysis>;

    /// Quick tempo analysis only
    async fn analyze_tempo(&self, samples: &[f32], sample_rate: f64, duration: f64) -> Result<TempoAnalysis>;
}

/// Track analysis result
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrackAnalysis {
    pub duration: f64,
    pub bpm: Option<f64>,
    pub beat_interval: Option<f64>,
    pub first_beat: Option<f64>,
    pub beat_confidence: Option<f64>,
    pub beats: Vec<f64>,
    pub downbeats: Vec<f64>,
    pub phrase_boundaries: Vec<f64>,
    pub phrases: Vec<Phrase>,
    pub key: String,
    pub key_confidence: f64,
    pub chroma: Vec<f64>,
    pub audible_start_time: Option<f64>,
    pub pickup_time: Option<f64>,
    pub pickup_confidence: f64,
    pub mix_in_time: Option<f64>,
    pub mix_in_confidence: f64,
    pub intro_end_time: Option<f64>,
    pub outro_start_time: Option<f64>,
    pub content_end_time: Option<f64>,
    pub mix_out_time: Option<f64>,
    pub loudness_lufs: f64,
    pub peak_dbfs: f64,
    pub dynamic_range_db: f64,
    pub energy_curve: Vec<EnergyPoint>,
    pub low_energy_curve: Vec<EnergyPoint>,
    pub mid_energy_curve: Vec<EnergyPoint>,
    pub high_energy_curve: Vec<EnergyPoint>,
    pub vocal_activity_mask: Vec<f64>,
    pub mix_in_candidates: Vec<MixCuePoint>,
    pub mix_out_candidates: Vec<MixCuePoint>,
    pub vocal_probability: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Phrase {
    pub start: f64,
    pub end: f64,
    pub phrase_type: String,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnergyPoint {
    pub time: f64,
    pub energy: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MixCuePoint {
    pub time: f64,
    pub score: f64,
    pub cue_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TempoAnalysis {
    pub bpm: f64,
    pub beat_interval: f64,
    pub first_beat: f64,
    pub confidence: f64,
    pub beats: Vec<f64>,
    pub downbeats: Vec<f64>,
}

/// Crossfade controller trait
#[async_trait]
pub trait CrossfadeController: Send + Sync {
    /// Prepare a transition between two tracks
    async fn prepare_transition(&mut self, outgoing: &TrackAnalysis, incoming: &TrackAnalysis, plan: &TransitionPlan) -> Result<()>;

    /// Process the crossfade (called per sample)
    fn process(&mut self, out_sample: f32, in_sample: f32) -> (f32, f32);

    /// Check if transition is complete
    fn is_complete(&self) -> bool;

    /// Reset for next transition
    fn reset(&mut self);
}

/// Transition plan
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransitionPlan {
    pub should_start: bool,
    pub marker_visible: bool,
    pub transition_start: f64,
    pub transition_end: f64,
    pub fade_seconds: f64,
    pub transition_style: TransitionStyle,
    pub incoming_cue_time: f64,
    pub incoming_handoff_time: f64,
    pub incoming_playback_rate: f64,
    pub outgoing_playback_rate: f64,
    pub handoff_start_seconds: f64,
    pub handoff_duration: f64,
    pub pickup_seconds: f64,
    pub transition_beats: u32,
    pub bass_swap: bool,
    pub handoff_fraction: f64,
    pub bed_position: f64,
    pub bass_swap_fraction: f64,
    pub filter_sweep: f64,
    pub vocal_overlap: f64,
    pub outgoing_bpm: f64,
    pub incoming_bpm: f64,
    pub beat_seconds: f64,
    pub phase_lock: bool,
    pub echo_seconds: f64,
    pub filter_variant: FilterTransitionVariant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransitionStyle {
    EqualPower,
    Gapless,
    DjBlend,
    DjFilter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterTransitionVariant {
    Sweep,
    BassHandoff,
    EchoRide,
}

/// Download manager trait
#[async_trait]
pub trait DownloadManager: Send + Sync {
    /// Add a download to the queue
    async fn add_download(&self, track: Track, quality: AudioQuality) -> Result<String>;

    /// Get download progress
    fn progress(&self, id: &str) -> Option<DownloadProgress>;

    /// Pause a download
    async fn pause(&self, id: &str) -> Result<()>;

    /// Resume a download
    async fn resume(&self, id: &str) -> Result<()>;

    /// Cancel a download
    async fn cancel(&self, id: &str) -> Result<()>;

    /// Get all downloads
    fn all_downloads(&self) -> Vec<DownloadProgress>;
}

/// Download progress
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub id: String,
    pub track: Track,
    pub quality: AudioQuality,
    pub bytes_downloaded: u64,
    pub total_bytes: Option<u64>,
    pub status: DownloadStatus,
    pub speed_bps: u64,
    pub eta: Option<Duration>,
    pub file_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadStatus {
    Queued,
    Downloading,
    Paused,
    Completed,
    Failed,
    Cancelled,
}

/// Window manager trait (platform-specific)
#[async_trait]
pub trait WindowManager: Send + Sync {
    /// Set window title
    async fn set_title(&self, title: &str);

    /// Show/hide window
    async fn set_visible(&self, visible: bool);

    /// Minimize to tray
    async fn minimize_to_tray(&self);

    /// Set thumbnail toolbar buttons
    async fn set_thumbnail_toolbar(&self, buttons: Vec<ThumbnailButton>);

    /// Set taskbar progress
    async fn set_taskbar_progress(&self, progress: f32, state: TaskbarProgressState);
}

#[derive(Debug, Clone)]
pub struct ThumbnailButton {
    pub id: u32,
    pub tooltip: String,
    pub icon: Vec<u8>,
    pub enabled: bool,
    pub dismiss_on_click: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskbarProgressState {
    None,
    Indeterminate,
    Normal,
    Error,
    Paused,
}

/// System media transport controls trait
#[async_trait]
pub trait MediaSession: Send + Sync {
    /// Update now playing info
    async fn update_metadata(&self, title: &str, artist: &str, album: &str, artwork: Option<&[u8]>, duration: Duration);

    /// Update playback state
    async fn update_playback_state(&self, state: PlaybackState, position: Duration, speed: f32);

    /// Enable/disable controls
    async fn set_controls_enabled(&self, play: bool, pause: bool, next: bool, prev: bool, seek: bool);

    /// Handle media button events
    async fn on_media_button(&self, button: MediaButton) -> Result<()>;

    /// Close session
    async fn close(&self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaButton {
    Play,
    Pause,
    PlayPause,
    Next,
    Previous,
    Stop,
}

/// Settings storage trait
#[async_trait]
pub trait SettingsStore: Send + Sync {
    async fn get_string(&self, key: &str) -> Result<Option<String>>;
    async fn set_string(&self, key: &str, value: &str) -> Result<()>;
    async fn get_int(&self, key: &str) -> Result<Option<i64>>;
    async fn set_int(&self, key: &str, value: i64) -> Result<()>;
    async fn get_bool(&self, key: &str) -> Result<Option<bool>>;
    async fn set_bool(&self, key: &str, value: bool) -> Result<()>;
    async fn get_float(&self, key: &str) -> Result<Option<f64>>;
    async fn set_float(&self, key: &str, value: f64) -> Result<()>;
    async fn delete(&self, key: &str) -> Result<()>;
    async fn clear(&self) -> Result<()>;
}

/// Event bus for inter-component communication
#[async_trait]
pub trait EventBus: Send + Sync {
    async fn publish(&self, event: AppEvent);
    async fn subscribe(&self, event_type: EventType) -> Result<async_channel::Receiver<AppEvent>>;
}

#[derive(Debug, Clone)]
pub enum AppEvent {
    TrackChanged(Option<Track>),
    PlaybackStateChanged(PlaybackState),
    PositionChanged(Duration),
    VolumeChanged(f32),
    QueueChanged(Vec<Track>),
    LibraryUpdated,
    DownloadProgress(DownloadProgress),
    LyricsLoaded(TrackLyrics),
    Error(String),
    SettingsChanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventType {
    TrackChanged,
    PlaybackStateChanged,
    PositionChanged,
    VolumeChanged,
    QueueChanged,
    LibraryUpdated,
    DownloadProgress,
    LyricsLoaded,
    Error,
    SettingsChanged,
}