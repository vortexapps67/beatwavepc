//! Stream extraction from InnerTube player response

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Result, anyhow};
use beatwave_core::error::BeatWaveError;
use beatwave_core::model::AudioQuality;
use serde_json::Value;
use tracing::{debug, warn};

use crate::client::InnerTubeClient;
use crate::cipher::{CipherSolver, PlayerConfig};
use crate::po_token::PoTokenProvider;
use crate::types::{ClientProfile, PlayerResponse, SelectedStream, StreamFormat, StreamInfo};

/// Stream extractor
pub struct StreamExtractor {
    client: Arc<InnerTubeClient>,
    cipher_solver: CipherSolver,
    po_token_provider: Option<Arc<dyn PoTokenProvider>>,
}

impl StreamExtractor {
    pub fn new(
        client: Arc<InnerTubeClient>,
        cipher_solver: CipherSolver,
        po_token_provider: Option<Arc<dyn PoTokenProvider>>,
    ) -> Self {
        Self {
            client,
            cipher_solver,
            po_token_provider,
        }
    }

    /// Extract streams for a video
    pub async fn extract(&self, video_id: &str, quality: AudioQuality) -> Result<SelectedStream> {
        // Get player response
        let player_response = self.get_player_response(video_id).await?;

        // Check playability
        self.check_playability(&player_response)?;

        // Extract streaming data
        let streaming_data = player_response.streaming_data
            .ok_or_else(|| anyhow!("No streaming data in response"))?;

        // Combine all formats
        let mut formats = streaming_data.formats;
        formats.extend(streaming_data.adaptive_formats);

        // Filter audio formats
        let audio_formats: Vec<StreamFormat> = formats
            .into_iter()
            .filter(|f| f.mime_type.starts_with("audio/"))
            .collect();

        if audio_formats.is_empty() {
            return Err(anyhow!("No audio formats found"));
        }

        // Select best format for quality
        let selected = self.select_format(&audio_formats, quality)?;

        // Resolve URL (handle signature/cipher)
        let url = self.resolve_url(&selected, &player_response).await?;

        // Build headers
        let headers = self.build_stream_headers(&selected);

        Ok(SelectedStream {
            url,
            headers,
            format: selected,
            quality,
        })
    }

    /// Get player response with PoToken if needed
    async fn get_player_response(&self, video_id: &str) -> Result<PlayerResponse> {
        let mut params = crate::client::PlayerParams {
            content_check_ok: true,
            racy_check_ok: true,
            playbackContext: None,
        };

        // Try to get PoToken if provider available
        if let Some(provider) = &self.po_token_provider {
            if let Some(token_result) = provider.get_po_token(video_id).await {
                params.playbackContext = Some(crate::client::PlaybackContextParams {
                    contentPlaybackContext: crate::client::ContentPlaybackContextParams {
                        vis: 0,
                        splay: false,
                        autoCaptionsDefaultOn: false,
                        autoplay: false,
                        html5PreferHtml5: true,
                        html5AutoplayWhenSignedIn: false,
                        html5Autoplay: false,
                        html5EnablePlayerLogging: false,
                        html5DisableLiveChat: true,
                    },
                });
                // PoToken would be added to request context
            }
        }

        self.client.player(video_id, Some(params)).await
    }

    /// Check if video is playable
    fn check_playability(&self, response: &PlayerResponse) -> Result<()> {
        let status = &response.playability_status;

        match status.status.as_str() {
            "OK" => Ok(()),
            "ERROR" => {
                if let Some(reason) = &status.reason {
                    Err(anyhow!("Video unavailable: {}", reason))
                } else {
                    Err(anyhow!("Video unavailable"))
                }
            }
            "UNPLAYABLE" => {
                Err(anyhow!("Video unplayable"))
            }
            "REQUIRES_PURCHASE" => {
                Err(BeatWaveError::Stream(crate::types::StreamError::PaidContent("Video requires purchase".into())).into())
            }
            "AGE_RESTRICTED" => {
                Err(BeatWaveError::Stream(crate::types::StreamError::AgeRestricted("Video is age restricted".into())).into())
            }
            "LOGIN_REQUIRED" => {
                Err(anyhow!("Login required"))
            }
            _ => {
                warn!("Unknown playability status: {}", status.status);
                Ok(())
            }
        }
    }

    /// Select best audio format for quality
    fn select_format(&self, formats: &[StreamFormat], quality: AudioQuality) -> Result<StreamFormat> {
        // Filter by quality preference
        let mut candidates: Vec<&StreamFormat> = formats.iter()
            .filter(|f| {
                // Prefer opus > aac > mp3
                f.mime_type.contains("opus") || f.mime_type.contains("mp4a") || f.mime_type.contains("mp3")
            })
            .collect();

        if candidates.is_empty() {
            candidates = formats.iter().collect();
        }

        // Sort by bitrate (prefer higher for quality, but respect max)
        candidates.sort_by(|a, b| {
            let a_score = self.format_score(a, quality);
            let b_score = self.format_score(b, quality);
            b_score.partial_cmp(&a_score).unwrap_or(std::cmp::Ordering::Equal)
        });

        candidates.first()
            .cloned()
            .cloned()
            .ok_or_else(|| anyhow!("No suitable format found"))
    }

    fn format_score(&self, format: &StreamFormat, quality: AudioQuality) -> f32 {
        let bitrate = format.bitrate as f32;
        let min_br = quality.min_bitrate() as f32;
        let max_br = quality.max_bitrate() as f32;

        // Prefer bitrates in the target range
        let in_range = if bitrate >= min_br && bitrate <= max_br { 1.0 } else { 0.0 };

        // Prefer opus
        let codec_bonus = if format.mime_type.contains("opus") { 10.0 }
            else if format.mime_type.contains("mp4a") { 5.0 }
            else { 0.0 };

        // Prefer no DRC
        let drc_bonus = if !format.is_drc { 2.0 } else { 0.0 };

        in_range * 100.0 + bitrate / 10.0 + codec_bonus + drc_bonus
    }

    /// Resolve stream URL (handle signature/cipher)
    async fn resolve_url(&self, format: &StreamFormat, response: &PlayerResponse) -> Result<String> {
        let mut url = format.url.clone();

        // Check if URL already has signature
        if url.contains("&sig=") || url.contains("&signature=") {
            return Ok(url);
        }

        // Check for n parameter (needs cipher)
        if let Some(n) = extract_n_param(&url) {
            debug!("Format has n parameter, solving cipher");

            // Get player config
            let player_config = self.extract_player_config(response)?;

            // Solve cipher
            let signature = self.cipher_solver.solve(&n, &player_config).await?;

            // Add signature to URL
            url = format!("{}&sig={}", url, signature);
        }
        // Check for s parameter (signature)
        else if let Some(s) = extract_s_param(&url) {
            debug!("Format has s parameter, solving signature");
            let player_config = self.extract_player_config(response)?;
            let signature = self.cipher_solver.solve_signature(&s, &player_config).await?;
            url = format!("{}&sig={}", url, signature);
        }

        Ok(url)
    }

    /// Extract player config from response
    fn extract_player_config(&self, response: &PlayerResponse) -> Result<PlayerConfig> {
        // In real implementation, this would extract from the HTML/JS
        // For now, return a default config
        Ok(PlayerConfig::default())
    }

    /// Build headers for stream request
    fn build_stream_headers(&self, format: &StreamFormat) -> HashMap<String, String> {
        let mut headers = HashMap::new();
        headers.insert("User-Agent".to_string(), self.client.profile().user_agent().to_string());

        if let Some(origin) = self.client.profile().origin() {
            headers.insert("Origin".to_string(), origin.to_string());
        }
        if let Some(referer) = self.client.profile().referer() {
            headers.insert("Referer".to_string(), referer);
        }

        // Range request header for seeking
        headers.insert("Accept".to_string(), "*/*");
        headers.insert("Accept-Encoding".to_string(), "identity;q=1, *;q=0");

        headers
    }
}

/// Extract n parameter from URL
fn extract_n_param(url: &str) -> Option<String> {
    url.split('&')
        .find(|p| p.starts_with("n="))
        .map(|p| p[2..].to_string())
}

/// Extract s parameter from URL
fn extract_s_param(url: &str) -> Option<String> {
    url.split('&')
        .find(|p| p.starts_with("s="))
        .map(|p| p[2..].to_string())
}

/// Pre-warm the extractor (initialize cipher solver, etc.)
pub async fn prewarm_extractor(
    client: Arc<InnerTubeClient>,
    cipher_solver: CipherSolver,
    po_token_provider: Option<Arc<dyn PoTokenProvider>>,
) -> Result<StreamExtractor> {
    let extractor = StreamExtractor::new(client, cipher_solver, po_token_provider);
    // Could pre-fetch player configs here
    Ok(extractor)
}