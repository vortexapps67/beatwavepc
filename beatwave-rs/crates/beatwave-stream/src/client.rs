//! InnerTube HTTP client

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use beatwave_core::error::BeatWaveError;
use reqwest::{Client, ClientBuilder, RequestBuilder, Response};
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use tracing::{debug, warn};

use crate::types::{ClientProfile, InnerTubeContext, PlayerResponse};

/// InnerTube API client
pub struct InnerTubeClient {
    http: Client,
    profile: ClientProfile,
    context: InnerTubeContext,
    visitor_data: Arc<RwLock<Option<String>>>,
    cookie: Arc<RwLock<Option<String>>>,
    api_key: String,
}

impl InnerTubeClient {
    /// Create a new InnerTube client
    pub fn new(profile: ClientProfile, api_key: String) -> Result<Self> {
        let http = ClientBuilder::new()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(15))
            .pool_max_idle_per_host(10)
            .build()?;

        let context = build_context(profile);

        Ok(Self {
            http,
            profile,
            context,
            visitor_data: Arc::new(RwLock::new(None)),
            cookie: Arc::new(RwLock::new(None)),
            api_key,
        })
    }

    /// Set visitor data
    pub async fn set_visitor_data(&self, data: String) {
        *self.visitor_data.write().await = Some(data);
    }

    /// Get visitor data
    pub async fn visitor_data(&self) -> Option<String> {
        self.visitor_data.read().await.clone()
    }

    /// Set cookie
    pub async fn set_cookie(&self, cookie: String) {
        *self.cookie.write().await = Some(cookie);
    }

    /// Get cookie
    pub async fn cookie(&self) -> Option<String> {
        self.cookie.read().await.clone()
    }

    /// Get the client profile
    pub fn profile(&self) -> ClientProfile {
        self.profile
    }

    /// Execute a player request
    pub async fn player(&self, video_id: &str, params: Option<PlayerParams>) -> Result<PlayerResponse> {
        let mut body = serde_json::json!({
            "videoId": video_id,
            "context": self.context,
        });

        if let Some(p) = params {
            body["params"] = serde_json::to_value(p)?;
        }

        // Add PoToken if available (handled by caller)

        let resp = self.post("player", &body).await?;
        let player_resp: PlayerResponse = resp.json().await?;
        Ok(player_resp)
    }

    /// Execute a next request (for related videos)
    pub async fn next(&self, video_id: &str, params: Option<serde_json::Value>) -> Result<serde_json::Value> {
        let mut body = serde_json::json!({
            "videoId": video_id,
            "context": self.context,
        });

        if let Some(p) = params {
            body["params"] = p;
        }

        let resp = self.post("next", &body).await?;
        Ok(resp.json().await?)
    }

    /// Execute a browse request (for home, search, etc.)
    pub async fn browse(&self, browse_id: &str, params: Option<serde_json::Value>) -> Result<serde_json::Value> {
        let mut body = serde_json::json!({
            "browseId": browse_id,
            "context": self.context,
        });

        if let Some(p) = params {
            body["params"] = p;
        }

        let resp = self.post("browse", &body).await?;
        Ok(resp.json().await?)
    }

    /// Execute a search request
    pub async fn search(&self, query: &str, params: Option<SearchParams>) -> Result<serde_json::Value> {
        let mut body = serde_json::json!({
            "query": query,
            "context": self.context,
        });

        if let Some(p) = params {
            body["params"] = serde_json::to_value(p)?;
        }

        let resp = self.post("search", &body).await?;
        Ok(resp.json().await?)
    }

    /// Generic POST request to InnerTube
    async fn post(&self, endpoint: &str, body: &serde_json::Value) -> Result<Response> {
        let url = format!("https://www.youtube.com/youtubei/v1/{}?key={}", endpoint, self.api_key);

        let mut req = self.http.post(&url).json(body);

        // Add headers
        req = req.header("User-Agent", self.profile.user_agent());
        if let Some(origin) = self.profile.origin() {
            req = req.header("Origin", origin);
        }
        if let Some(referer) = self.profile.referer() {
            req = req.header("Referer", referer);
        }

        // Add cookie if available
        if let Some(cookie) = self.cookie().await {
            req = req.header("Cookie", cookie);
        }

        debug!("InnerTube {} request: {}", endpoint, url);

        let resp = req.send().await?;

        if !resp.status().is_success() {
            warn!("InnerTube {} returned status: {}", endpoint, resp.status());
        }

        Ok(resp)
    }

    /// Download a stream with proper headers
    pub async fn download_stream(&self, url: &str, headers: &HashMap<String, String>) -> Result<Response> {
        let mut req = self.http.get(url);

        for (k, v) in headers {
            req = req.header(k, v);
        }

        // Add client headers
        req = req.header("User-Agent", self.profile.user_agent());
        if let Some(origin) = self.profile.origin() {
            req = req.header("Origin", origin);
        }
        if let Some(referer) = self.profile.referer() {
            req = req.header("Referer", referer);
        }

        let resp = req.send().await?;

        if !resp.status().is_success() {
            warn!("Stream download returned status: {}", resp.status());
        }

        Ok(resp)
    }
}

/// Player request parameters
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerParams {
    #[serde(rename = "contentCheckOk")]
    pub content_check_ok: bool,
    #[serde(rename = "racyCheckOk")]
    pub racy_check_ok: bool,
    pub playbackContext: Option<PlaybackContextParams>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackContextParams {
    pub contentPlaybackContext: ContentPlaybackContextParams,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentPlaybackContextParams {
    pub vis: u32,
    pub splay: bool,
    pub autoCaptionsDefaultOn: bool,
    pub autoplay: bool,
    pub html5PreferHtml5: bool,
    pub html5AutoplayWhenSignedIn: bool,
    pub html5Autoplay: bool,
    pub html5EnablePlayerLogging: bool,
    pub html5DisableLiveChat: bool,
}

/// Search parameters
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchParams {
    pub param: String,
}

/// Build InnerTube context for a client profile
fn build_context(profile: ClientProfile) -> InnerTubeContext {
    let client_name = profile.client_name();
    let client_version = profile.client_version();
    let user_agent = profile.user_agent();

    let client = match profile {
        ClientProfile::Web | ClientProfile::WebRemix => {
            serde_json::json!({
                "clientName": client_name,
                "clientVersion": client_version,
                "clientFormFactor": "UNKNOWN_FORM_FACTOR",
                "clientScreen": {
                    "widthPoints": 1240,
                    "heightPoints": 800,
                    "pixelDensity": 1.0
                },
                "mainAppWebInfo": {
                    "graftUrl": if profile == ClientProfile::WebRemix { "/music" } else { "/" },
                    "webDisplayMode": "WEB_DISPLAY_MODE_BROWSER",
                    "isWebNativeShareAvailable": true
                },
                "browserName": "Chrome",
                "browserVersion": "141.0.0.0",
                "osName": "Windows",
                "osVersion": "10.0",
                "deviceMake": "",
                "deviceModel": "",
                "userAgent": user_agent,
                "acceptHeader": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
                "utcOffsetMinutes": -480,
                "timeZone": "America/New_York"
            })
        }
        ClientProfile::Android | ClientProfile::AndroidMusic => {
            serde_json::json!({
                "clientName": client_name,
                "clientVersion": client_version,
                "clientFormFactor": "PHONE",
                "osName": "Android",
                "osVersion": "15",
                "deviceMake": "Google",
                "deviceModel": "Pixel 9 Pro",
                "userAgent": user_agent,
                "utcOffsetMinutes": -480,
                "timeZone": "America/New_York"
            })
        }
        ClientProfile::TvHtml5 => {
            serde_json::json!({
                "clientName": client_name,
                "clientVersion": client_version,
                "clientFormFactor": "TV",
                "osName": "Tizen",
                "osVersion": "4.0.0.2",
                "deviceMake": "Samsung",
                "deviceModel": "TV",
                "userAgent": user_agent,
                "utcOffsetMinutes": -480,
                "timeZone": "America/New_York"
            })
        }
        ClientProfile::Ios | ClientProfile::IosRecent => {
            serde_json::json!({
                "clientName": client_name,
                "clientVersion": client_version,
                "clientFormFactor": "PHONE",
                "osName": "iOS",
                "osVersion": "18.3.2",
                "deviceMake": "Apple",
                "deviceModel": "iPhone16,2",
                "userAgent": user_agent,
                "utcOffsetMinutes": -480,
                "timeZone": "America/New_York"
            })
        }
        _ => {
            serde_json::json!({
                "clientName": client_name,
                "clientVersion": client_version,
                "clientFormFactor": "UNKNOWN_FORM_FACTOR",
                "userAgent": user_agent,
                "utcOffsetMinutes": -480,
                "timeZone": "America/New_York"
            })
        }
    };

    InnerTubeContext {
        client: serde_json::from_value(client).unwrap(),
        user: Some(crate::types::UserContext { locked_safety_mode: false }),
        request: crate::types::RequestContext {
            use_ssl: true,
            internal_experiment_flags: vec![],
            consistency_token_jars: vec![],
        },
        click_tracking: crate::types::ClickTrackingContext {
            click_tracking_params: String::new(),
        },
    }
}

/// API key for InnerTube requests
pub const DEFAULT_API_KEY: &str = "AIzaSyAO_FJ2SlqU8Q4STEHLGCilw_Y9_11qcW8";