//! Core types for streaming

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

/// YouTube client profiles
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientProfile {
    Android,
    AndroidMusic,
    AndroidVR,
    AndroidVR_LEGACY,
    Web,
    WebRemix,
    TvHtml5,
    Ios,
    IosRecent,
    VisionOS,
}

impl ClientProfile {
    pub fn client_name(&self) -> &'static str {
        match self {
            ClientProfile::Android => "ANDROID",
            ClientProfile::AndroidMusic => "ANDROID_MUSIC",
            ClientProfile::AndroidVR | ClientProfile::AndroidVR_LEGACY => "ANDROID_VR",
            ClientProfile::Web => "WEB",
            ClientProfile::WebRemix => "WEB_REMIX",
            ClientProfile::TvHtml5 => "TVHTML5",
            ClientProfile::Ios | ClientProfile::IosRecent => "IOS",
            ClientProfile::VisionOS => "VISIONOS",
        }
    }

    pub fn client_version(&self) -> &'static str {
        match self {
            ClientProfile::Android => "21.26.364",
            ClientProfile::AndroidMusic => "8.39.42",
            ClientProfile::AndroidVR => "1.65.10",
            ClientProfile::AndroidVR_LEGACY => "1.43.32",
            ClientProfile::Web => "2.20260708.00.00",
            ClientProfile::WebRemix => "1.20260707.12.00",
            ClientProfile::TvHtml5 => "7.20260707.07.00",
            ClientProfile::Ios => "21.26.4",
            ClientProfile::IosRecent => "21.29.1",
            ClientProfile::VisionOS => "1.02",
        }
    }

    pub fn user_agent(&self) -> &'static str {
        match self {
            ClientProfile::Android => "com.google.android.youtube/21.26.364 (Linux; U; Android 15; en_US; Pixel 9 Pro; Build/AP4A.250205.002; Cronet/132.0.6834.79) gzip",
            ClientProfile::AndroidMusic => "com.google.android.apps.youtube.music/8.39.42 (Linux; U; Android 15; en_US; Pixel 9 Pro; Build/AP4A.250205.002) gzip",
            ClientProfile::AndroidVR => "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
            ClientProfile::AndroidVR_LEGACY => "com.google.android.apps.youtube.vr.oculus/1.43.32 (Linux; U; Android 12; en_US; Quest 3; Build/SQ3A.220605.009.A1; Cronet/107.0.5284.2) gzip",
            ClientProfile::Web | ClientProfile::WebRemix => "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36",
            ClientProfile::TvHtml5 => "Mozilla/5.0 (SMART-TV; Linux; Tizen 4.0.0.2) AppleWebKit/605.1.15 (KHTML, like Gecko) SamsungBrowser/9.2 TV Safari/605.1.15",
            ClientProfile::Ios => "com.google.ios.youtube/21.26.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
            ClientProfile::IosRecent => "com.google.ios.youtube/21.29.1 (iPhone16,2; U; CPU iOS 18_5 like Mac OS X;)",
            ClientProfile::VisionOS => "com.google.ios.youtube/1.02 (VisionOS; U; CPU iOS 18_0 like Mac OS X;)",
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

/// Audio quality tiers
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioQuality {
    Low,      // 48-128 kbps
    Medium,   // 128-192 kbps
    High,     // 256 kbps
    Lossless, // FLAC
}

impl AudioQuality {
    pub fn min_bitrate(&self) -> u32 {
        match self {
            AudioQuality::Low => 48,
            AudioQuality::Medium => 128,
            AudioQuality::High => 256,
            AudioQuality::Lossless => 1411,
        }
    }

    pub fn max_bitrate(&self) -> u32 {
        match self {
            AudioQuality::Low => 128,
            AudioQuality::Medium => 192,
            AudioQuality::High => 256,
            AudioQuality::Lossless => 1411,
        }
    }
}

/// Stream format info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamFormat {
    pub itag: i32,
    pub mime_type: String,
    pub bitrate: u32,
    pub audio_quality: String,
    pub container: String,
    pub codecs: String,
    pub url: String,
    pub size: Option<u64>,
    pub loudness_db: Option<f64>,
    pub is_drc: bool,
}

/// Stream info from InnerTube
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamInfo {
    pub video_id: String,
    pub formats: Vec<StreamFormat>,
    pub adaptive_formats: Vec<StreamFormat>,
    pub expires_in: Option<u64>,
    pub signature_timestamp: Option<u64>,
}

/// Selected stream
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectedStream {
    pub url: String,
    pub headers: HashMap<String, String>,
    pub format: StreamFormat,
    pub quality: AudioQuality,
}

/// Search result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub items: Vec<SearchItem>,
    pub continuation: Option<String>,
    pub estimated_results: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchItem {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration: Duration,
    pub thumbnails: Vec<Thumbnail>,
    pub result_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Thumbnail {
    pub url: String,
    pub width: u32,
    pub height: u32,
}

/// Player response from InnerTube
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerResponse {
    pub streaming_data: Option<StreamingData>,
    pub video_details: Option<VideoDetails>,
    pub playability_status: PlayabilityStatus,
    pub captions: Option<Captions>,
    #[serde(rename = "microformat")]
    pub microformat: Option<Microformat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamingData {
    pub formats: Vec<StreamFormat>,
    pub adaptive_formats: Vec<StreamFormat>,
    pub expires_in: Option<String>,
    pub signature_timestamp: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoDetails {
    pub video_id: String,
    pub title: String,
    pub length_seconds: String,
    pub channel_id: String,
    pub is_owner_viewing: bool,
    pub short_description: String,
    pub is_crawlable: bool,
    pub thumbnail: Thumbnails,
    pub allow_ratings: bool,
    pub view_count: String,
    pub author: String,
    pub is_private: bool,
    pub is_unplugged_corpus: bool,
    pub is_live_content: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Thumbnails {
    pub thumbnails: Vec<Thumbnail>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayabilityStatus {
    pub status: String,
    pub reason: Option<String>,
    pub error_screen: Option<ErrorScreen>,
    pub miniplayer: Option<Miniplayer>,
    pub context_params: Option<String>,
    pub playback_context: Option<PlaybackContext>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorScreen {
    pub player_error_message_renderer: Option<PlayerErrorMessageRenderer>,
    pub player_legacy_desktop_ypc_trailer_renderer: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerErrorMessageRenderer {
    pub reason: Option<Run>,
    pub proceed_button: Option<Button>,
    pub dismiss_button: Option<Button>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Run {
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Button {
    pub button_renderer: Option<ButtonRenderer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ButtonRenderer {
    pub style: String,
    pub size: String,
    pub is_disabled: bool,
    pub text: Run,
    pub navigation_endpoint: Option<NavigationEndpoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NavigationEndpoint {
    pub url_endpoint: Option<UrlEndpoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UrlEndpoint {
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Miniplayer {
    pub miniplayer_renderer: Option<MiniplayerRenderer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MiniplayerRenderer {
    pub play_button: Option<Button>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackContext {
    pub content_playback_context: Option<ContentPlaybackContext>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentPlaybackContext {
    pub vis: u32,
    pub splay: bool,
    pub auto_captions_default_on: bool,
    pub autoplay: bool,
    pub html5_prefer_html5: bool,
    pub html5_autoplay_when_signed_in: bool,
    pub html5_autoplay: bool,
    pub html5_enable_player_logging: bool,
    pub html5_disable_live_chat: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Captions {
    pub player_captions_tracklist_renderer: Option<PlayerCaptionsTracklistRenderer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerCaptionsTracklistRenderer {
    pub caption_tracks: Vec<CaptionTrack>,
    pub translation_languages: Vec<TranslationLanguage>,
    pub default_audio_track_index: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptionTrack {
    pub base_url: String,
    pub name: Run,
    pub vss_id: String,
    pub language_code: String,
    pub kind: String,
    pub is_translatable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationLanguage {
    pub language_code: String,
    pub language_name: Run,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Microformat {
    #[serde(rename = "playerMicroformatRenderer")]
    pub player_microformat_renderer: Option<PlayerMicroformatRenderer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerMicroformatRenderer {
    pub video_id: String,
    pub title: Run,
    pub length_seconds: String,
    pub owner_channel_name: String,
    pub owner_profile_url: String,
    pub owner_gplus_profile_url: String,
    pub category: String,
    pub publish_date: String,
    pub upload_date: String,
    pub is_family_safe: bool,
    pub is_unlisted: bool,
    pub view_count: String,
    pub category_name: String,
    pub available_countries: Vec<String>,
    pub is_crawlable: bool,
    pub thumbnail: Thumbnails,
    pub description: Run,
}

/// PoToken result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoTokenResult {
    pub token: String,
    pub client_version: String,
}

/// Cipher result
#[derive(Debug, Clone)]
pub struct CipherResult {
    pub signature: String,
    pub player_url: String,
}

/// InnerTube context
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InnerTubeContext {
    pub client: ClientContext,
    pub user: Option<UserContext>,
    pub request: RequestContext,
    pub click_tracking: ClickTrackingContext,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientContext {
    pub client_name: String,
    pub client_version: String,
    pub client_form_factor: String,
    pub client_screen: Option<ClientScreen>,
    pub main_app_web_info: Option<MainAppWebInfo>,
    pub browser_name: Option<String>,
    pub browser_version: Option<String>,
    pub os_name: Option<String>,
    pub os_version: Option<String>,
    pub device_make: Option<String>,
    pub device_model: Option<String>,
    pub user_agent: String,
    pub accept_header: Option<String>,
    pub device_experiments: Option<Vec<DeviceExperiment>>,
    pub utc_offset_minutes: i32,
    pub time_zone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientScreen {
    pub width_points: u32,
    pub height_points: u32,
    pub pixel_density: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MainAppWebInfo {
    pub graft_url: String,
    pub web_display_mode: String,
    pub is_web_native_share_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceExperiment {
    pub experiment_id: String,
    pub experiment_value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserContext {
    pub locked_safety_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestContext {
    pub use_ssl: bool,
    pub internal_experiment_flags: Vec<InternalExperimentFlag>,
    pub consistency_token_jars: Vec<ConsistencyTokenJar>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InternalExperimentFlag {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsistencyTokenJar {
    pub encrypted_token_jar: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClickTrackingContext {
    pub click_tracking_params: String,
}