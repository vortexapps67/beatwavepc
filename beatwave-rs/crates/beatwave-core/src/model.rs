//! Core data models for BeatWave PC

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

/// Unique identifier for a track (local path or online video ID)
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrackKey {
    Local(String),      // Absolute path
    Online(String),     // Video ID
}

impl TrackKey {
    pub fn as_str(&self) -> &str {
        match self {
            TrackKey::Local(p) => p,
            TrackKey::Online(id) => id,
        }
    }
}

/// Source of a track
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TrackSource {
    Local {
        path: PathBuf,
    },
    Online {
        id: String,
        stream_url: String,
        image_url: String,
        #[serde(skip)]
        headers: Option<HashMap<String, String>>,
        quality_kbps: u32,
        mime_type: String,
        loudness_db: Option<f64>,
    },
}

impl TrackSource {
    pub fn is_local(&self) -> bool {
        matches!(self, TrackSource::Local { .. })
    }

    pub fn is_online(&self) -> bool {
        matches!(self, TrackSource::Online { .. })
    }

    pub fn online_id(&self) -> Option<&str> {
        match self {
            TrackSource::Online { id, .. } => Some(id),
            _ => None,
        }
    }

    pub fn stream_url(&self) -> Option<&str> {
        match self {
            TrackSource::Online { stream_url, .. } => Some(stream_url),
            _ => None,
        }
    }

    pub fn image_url(&self) -> Option<&str> {
        match self {
            TrackSource::Online { image_url, .. } => Some(image_url),
            _ => None,
        }
    }

    pub fn headers(&self) -> Option<&HashMap<String, String>> {
        match self {
            TrackSource::Online { headers, .. } => headers.as_ref(),
            _ => None,
        }
    }
}

/// A music track
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: TrackKey,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_id: Option<String>,
    pub duration: Duration,
    pub source: TrackSource,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub year: Option<u32>,
    pub genre: Option<String>,
    pub cover_art: Option<Vec<u8>>,
}

impl Track {
    pub fn key(&self) -> &TrackKey {
        &self.id
    }

    pub fn duration_secs(&self) -> u64 {
        self.duration.as_secs()
    }

    pub fn display_artist(&self) -> &str {
        if self.artist.is_empty() { "Unknown Artist" } else { &self.artist }
    }

    pub fn display_album(&self) -> &str {
        if self.album.is_empty() { "Unknown Album" } else { &self.album }
    }
}

/// Playlist
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub tracks: Vec<Track>,
    pub created_at: Option<u64>,
    pub updated_at: Option<u64>,
}

/// Equalizer preset
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EqPreset {
    pub name: &'static str,
    pub gains: [f32; 10],
}

/// Built-in EQ presets
pub const EQ_PRESETS: &[EqPreset] = &[
    EqPreset { name: "Flat", gains: [0.0; 10] },
    EqPreset { name: "Bass Boost", gains: [6.0, 5.0, 3.5, 1.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] },
    EqPreset { name: "Vocal", gains: [-2.0, -1.0, 0.0, 2.5, 4.0, 4.0, 3.0, 1.0, 0.0, -1.0] },
    EqPreset { name: "Electronic", gains: [4.5, 3.5, 1.0, 0.0, -1.5, 1.0, 2.5, 3.5, 4.0, 4.5] },
    EqPreset { name: "Rock", gains: [4.0, 3.0, 1.5, -1.0, -1.5, 0.5, 2.5, 3.5, 4.0, 4.0] },
    EqPreset { name: "Pop", gains: [2.0, 2.0, 1.0, 0.0, -1.0, 1.0, 2.0, 2.0, 1.5, 1.0] },
    EqPreset { name: "Classical", gains: [0.0, 0.0, 0.5, 1.0, 1.5, 1.5, 1.0, 0.5, 0.0, -0.5] },
    EqPreset { name: "Jazz", gains: [3.0, 2.0, 1.0, 0.0, -0.5, 0.5, 1.5, 2.0, 2.0, 1.5] },
];

/// Playback state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PlaybackState {
    #[default]
    Stopped,
    Playing,
    Paused,
    Buffering,
}

/// Playback snapshot for UI updates
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaybackSnapshot {
    pub state: PlaybackState,
    pub position: Duration,
    pub duration: Duration,
    pub volume: f32,
    pub speed: f32,
    pub current_track: Option<Track>,
    pub next_track: Option<Track>,
    pub crossfade_active: bool,
    pub crossfade_progress: f32,
    pub eq_gains: [f32; 10],
    pub eq_enabled: bool,
    pub error: Option<String>,
}

/// Crossfade mode
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CrossfadeMode {
    #[default]
    Off,
    Standard,
    Smart,
}

/// Automix performance mode
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AutomixPerformanceMode {
    #[default]
    Balanced,
    Performance,
    Quality,
}

/// Library data persisted to disk
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LibraryData {
    pub folders: Vec<PathBuf>,
    pub local_tracks: Vec<Track>,
    pub liked_tracks: Vec<Track>,
    pub history: Vec<Track>,
    pub playlists: Vec<Playlist>,
    pub eq_gains: [f32; 10],
    pub crossfade_mode: CrossfadeMode,
    pub crossfade_duration: f32,
    pub automix_enabled: bool,
    pub automix_performance_mode: AutomixPerformanceMode,
    pub discord_enabled: bool,
    pub lyrics_provider_priority: Vec<String>,
    pub translation_language: Option<String>,
}

/// Online track from search results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnlineTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_secs: u64,
    pub image_url: String,
    pub stream_url: Option<String>,
    pub quality_kbps: Option<u32>,
    pub mime_type: Option<String>,
}

/// Lyric line with optional timestamp
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricLine {
    pub timestamp: Option<Duration>,
    pub text: String,
    pub translation: Option<String>,
    pub romanization: Option<String>,
}

/// Complete lyrics for a track
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrackLyrics {
    pub synced: bool,
    pub lines: Vec<LyricLine>,
    pub source: String,
    pub language: Option<String>,
}

impl TrackLyrics {
    pub fn active_line_index(&self, position: Duration) -> Option<usize> {
        if !self.synced || self.lines.is_empty() {
            return None;
        }
        let mut active = None;
        for (i, line) in self.lines.iter().enumerate() {
            if let Some(ts) = line.timestamp {
                if ts <= position {
                    active = Some(i);
                } else {
                    break;
                }
            }
        }
        active
    }
}

/// YouTube Music client profiles
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientProfile {
    Android,
    AndroidMusic,
    WebRemix,
    Web,
    TvHtml5,
    Ios,
    IosRecent,
}

impl ClientProfile {
    pub fn client_name(&self) -> &'static str {
        match self {
            ClientProfile::Android => "ANDROID",
            ClientProfile::AndroidMusic => "ANDROID_MUSIC",
            ClientProfile::WebRemix => "WEB_REMIX",
            ClientProfile::Web => "WEB",
            ClientProfile::TvHtml5 => "TVHTML5",
            ClientProfile::Ios => "IOS",
            ClientProfile::IosRecent => "IOS",
        }
    }

    pub fn client_version(&self) -> &'static str {
        match self {
            ClientProfile::Android => "21.26.364",
            ClientProfile::AndroidMusic => "8.39.42",
            ClientProfile::WebRemix => "1.20260707.12.00",
            ClientProfile::Web => "2.20260708.00.00",
            ClientProfile::TvHtml5 => "7.20260707.07.00",
            ClientProfile::Ios => "21.26.4",
            ClientProfile::IosRecent => "21.29.1",
        }
    }

    pub fn user_agent(&self) -> &'static str {
        match self {
            ClientProfile::Android => "com.google.android.youtube/21.26.364 (Linux; U; Android 15; en_US; Pixel 9 Pro; Build/AP4A.250205.002; Cronet/132.0.6834.79) gzip",
            ClientProfile::AndroidMusic => "com.google.android.apps.youtube.music/8.39.42 (Linux; U; Android 15; en_US; Pixel 9 Pro; Build/AP4A.250205.002) gzip",
            ClientProfile::WebRemix | ClientProfile::Web => "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36",
            ClientProfile::TvHtml5 => "Mozilla/5.0 (SMART-TV; Linux; Tizen 4.0.0.2) AppleWebKit/605.1.15 (KHTML, like Gecko) SamsungBrowser/9.2 TV Safari/605.1.15",
            ClientProfile::Ios => "com.google.ios.youtube/21.26.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
            ClientProfile::IosRecent => "com.google.ios.youtube/21.29.1 (iPhone16,2; U; CPU iOS 18_5 like Mac OS X;)",
        }
    }

    pub fn origin(&self) -> Option<&'static str> {
        match self {
            ClientProfile::WebRemix => Some("https://music.youtube.com"),
            ClientProfile::Web | ClientProfile::TvHtml5 => Some("https://www.youtube.com"),
            _ => None,
        }
    }

    pub fn referer(&self) -> Option<String> {
        self.origin().map(|o| format!("{}/", o))
    }

    pub fn media_headers(&self) -> HashMap<String, String> {
        let mut headers = HashMap::new();
        headers.insert("User-Agent".to_string(), self.user_agent().to_string());
        if let Some(origin) = self.origin() {
            headers.insert("Origin".to_string(), origin.to_string());
        }
        if let Some(referer) = self.referer() {
            headers.insert("Referer".to_string(), referer);
        }
        headers
    }
}

/// Stream quality
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioQuality {
    Low,      // 48-128 kbps
    Medium,   // 128-192 kbps
    High,     // 256 kbps
    Lossless, // FLAC
}

impl AudioQuality {
    pub fn max_kbps(&self) -> u32 {
        match self {
            AudioQuality::Low => 128,
            AudioQuality::Medium => 192,
            AudioQuality::High => 256,
            AudioQuality::Lossless => 1411,
        }
    }
}

/// Search result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub tracks: Vec<OnlineTrack>,
    pub query: String,
    pub page_token: Option<String>,
}

/// Queue item for playback
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueItem {
    pub track: Track,
    pub added_at: u64,
    pub source: QueueSource,
}

/// Where a queue item came from
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QueueSource {
    UserAdded,
    AutoPlay,
    Playlist,
    Album,
    Radio,
    History,
}

/// Mix cue point for Automix transitions
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MixCuePoint {
    pub time: f64,
    pub score: f64,
    pub cue_type: String,
}

/// Offline audio analysis result for a track
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TrackAnalysis {
    pub track_id: String,
    pub duration: Option<f64>,
    pub bpm: Option<f64>,
    pub beat_interval: Option<f64>,
    pub beat_confidence: f64,
    pub downbeats: Vec<f64>,
    pub phrase_boundaries: Vec<f64>,
    pub first_beat: Option<f64>,
    pub key: Option<String>,
    pub key_confidence: f64,
    pub audible_start_time: Option<f64>,
    pub intro_end_time: Option<f64>,
    pub content_end_time: Option<f64>,
    pub outro_start_time: Option<f64>,
    pub mix_in_time: Option<f64>,
    pub mix_out_time: Option<f64>,
    pub mix_in_candidates: Vec<MixCuePoint>,
    pub mix_out_candidates: Vec<MixCuePoint>,
    pub energy_curve: Vec<f64>,
    pub low_energy_curve: Vec<f64>,
    pub mid_energy_curve: Vec<f64>,
    pub high_energy_curve: Vec<f64>,
    pub beats: Vec<f64>,
    pub loudness_lufs: f64,
    pub peak_dbfs: f64,
    pub dynamic_range_db: f64,
    pub vocal_activity_mask: Vec<f64>,
    pub vocal_probability: f64,
}

/// Transition rendering style
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TransitionStyle {
    Gapless,
    DjBlend,
    DjFilter,
    #[default]
    EqualPower,
}

/// Planned transition between outgoing and incoming tracks
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TransitionPlan {
    pub should_start: bool,
    pub marker_visible: bool,
    pub blocked: bool,
    pub reason: String,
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
}

/// Status of an offline download task
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DownloadStatus {
    #[default]
    Queued,
    Downloading,
    Paused,
    Completed,
    Failed,
    Cancelled,
}

/// Progress snapshot for an offline download task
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