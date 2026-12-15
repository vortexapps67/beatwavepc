//! NewPipe fallback extractor

use std::collections::HashMap;
use std::time::Duration;

use anyhow::Result;
use beatwave_core::model::AudioQuality;
use reqwest::Client;
use serde_json::Value;
use tracing::{debug, warn};

use crate::types::{ClientProfile, SelectedStream, StreamFormat};

/// NewPipe fallback extractor
pub struct NewPipeFallback {
    http: Client,
}

impl NewPipeFallback {
    pub fn new() -> Result<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::limited(10))
            .build()?;

        Ok(Self { http })
    }

    /// Extract stream using NewPipe method
    pub async fn extract(&self, video_id: &str, quality: AudioQuality) -> Result<SelectedStream> {
        // Fetch watch page
        let watch_url = format!("https://www.youtube.com/watch?v={}", video_id);
        let html = self.http.get(&watch_url)
            .header("User-Agent", ClientProfile::Web.user_agent())
            .send()
            .await?
            .text()
            .await?;

        // Extract ytInitialData
        let yt_data = self.extract_yt_initial_data(&html)?;
        if yt_data.is_null() {
            return Err(anyhow::anyhow!("Could not extract ytInitialData"));
        }

        // Extract player response from ytInitialData
        let player_response = self.extract_player_response(&yt_data)?;
        if player_response.is_null() {
            return Err(anyhow::anyhow!("Could not extract player response"));
        }

        // Parse streaming data
        let streaming_data = self.parse_streaming_data(&player_response)?;

        // Select best format
        let format = self.select_best_format(&streaming_data, quality)?;

        // Resolve URL (handle signature)
        let url = self.resolve_url(&format, &player_response).await?;

        // Build headers
        let headers = self.build_headers();

        let mapped_quality = match quality {
            AudioQuality::Low => crate::types::AudioQuality::Low,
            AudioQuality::Medium => crate::types::AudioQuality::Medium,
            AudioQuality::High => crate::types::AudioQuality::High,
            AudioQuality::Lossless => crate::types::AudioQuality::Lossless,
        };

        Ok(SelectedStream {
            url,
            headers,
            format,
            quality: mapped_quality,
        })
    }

    /// Extract ytInitialData from HTML
    fn extract_yt_initial_data(&self, html: &str) -> Result<Value> {
        // Look for ytInitialData
        let patterns = [
            "var ytInitialData = ",
            "window[\"ytInitialData\"] = ",
            "ytInitialData\":",
        ];

        for pattern in &patterns {
            if let Some(start) = html.find(pattern) {
                let start = start + pattern.len();
                // Find the end of the JSON object
                let mut brace_count = 0;
                let mut in_string = false;
                let mut escaped = false;

                for (i, ch) in html[start..].char_indices() {
                    if escaped {
                        escaped = false;
                        continue;
                    }

                    match ch {
                        '"' => in_string = !in_string,
                        '\\' => escaped = true,
                        '{' | '[' if !in_string => brace_count += 1,
                        '}' | ']' if !in_string => {
                            brace_count -= 1;
                            if brace_count == 0 {
                                let json_str = &html[start..start + i + 1];
                                return Ok(serde_json::from_str(json_str)?);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        Ok(Value::Null)
    }

    /// Extract player response from ytInitialData
    fn extract_player_response(&self, yt_data: &Value) -> Result<Value> {
        // Navigate through the structure to find player response
        // This is highly dependent on YouTube's page structure
        if let Some(contents) = yt_data.get("contents") {
            // Try various paths
            let paths = [
                "twoColumnWatchNextResults.results.results.contents",
                "twoColumnWatchNextResults.results.results.contents.0.videoPrimaryInfoRenderer",
            ];

            for path in &paths {
                if let Some(val) = self.json_path(contents, path) {
                    if let Some(player_response) = val.get("playerResponse") {
                        return Ok(player_response.clone());
                    }
                }
            }
        }

        Ok(Value::Null)
    }

    /// Simple JSON path extraction
    fn json_path<'a>(&self, value: &'a Value, path: &str) -> Option<&'a Value> {
        let parts: Vec<&str> = path.split('.').collect();
        let mut current = value;

        for part in parts {
            if let Some(index) = part.parse::<usize>().ok() {
                current = current.get(index)?;
            } else {
                current = current.get(part)?;
            }
        }

        Some(current)
    }

    /// Parse streaming data from player response
    fn parse_streaming_data(&self, player_response: &Value) -> Result<Vec<StreamFormat>> {
        let mut formats = Vec::new();

        if let Some(streaming_data) = player_response.get("streamingData") {
            // Formats
            if let Some(fmt_array) = streaming_data.get("formats").and_then(|v| v.as_array()) {
                for fmt in fmt_array {
                    if let Some(format) = self.parse_format(fmt) {
                        formats.push(format);
                    }
                }
            }

            // Adaptive formats
            if let Some(fmt_array) = streaming_data.get("adaptiveFormats").and_then(|v| v.as_array()) {
                for fmt in fmt_array {
                    if let Some(format) = self.parse_format(fmt) {
                        formats.push(format);
                    }
                }
            }
        }

        Ok(formats)
    }

    /// Parse a single format
    fn parse_format(&self, fmt: &Value) -> Option<StreamFormat> {
        let itag = fmt.get("itag")?.as_i64()? as i32;
        let mime_type = fmt.get("mimeType")?.as_str()?.to_string();
        let bitrate = fmt.get("bitrate").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        let url = fmt.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();

        if url.is_empty() {
            return None;
        }

        Some(StreamFormat {
            itag,
            mime_type: mime_type.clone(),
            bitrate,
            audio_quality: fmt.get("audioQuality").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            container: self.container_from_mime(&mime_type),
            codecs: fmt.get("mimeType").and_then(|v| v.as_str())
                .and_then(|m| m.split("codecs=\"").nth(1))
                .and_then(|c| c.split('"').next())
                .unwrap_or("")
                .to_string(),
            url,
            size: fmt.get("contentLength").and_then(|v| v.as_str())
                .and_then(|s| s.parse().ok()),
            loudness_db: fmt.get("loudnessDb").and_then(|v| v.as_f64()),
            is_drc: fmt.get("isDrc").and_then(|v| v.as_bool()).unwrap_or(false),
        })
    }

    fn container_from_mime(&self, mime: &str) -> String {
        if mime.contains("mp4") { "mp4".to_string() }
        else if mime.contains("webm") { "webm".to_string() }
        else if mime.contains("ogg") { "ogg".to_string() }
        else { "unknown".to_string() }
    }

    /// Select best format for quality
    fn select_best_format(&self, formats: &[StreamFormat], quality: AudioQuality) -> Result<StreamFormat> {
        let mut candidates: Vec<&StreamFormat> = formats.iter()
            .filter(|f| f.mime_type.starts_with("audio/"))
            .collect();

        if candidates.is_empty() {
            return Err(anyhow::anyhow!("No audio formats"));
        }

        // Sort by preference
        candidates.sort_by(|a, b| {
            let a_score = self.format_score(a, quality);
            let b_score = self.format_score(b, quality);
            b_score.partial_cmp(&a_score).unwrap_or(std::cmp::Ordering::Equal)
        });

        Ok(candidates[0].clone())
    }

    fn format_score(&self, format: &StreamFormat, quality: AudioQuality) -> f32 {
        let bitrate = format.bitrate as f32;
        let (min_br, max_br) = match quality {
            AudioQuality::Low => (48.0, 128.0),
            AudioQuality::Medium => (128.0, 192.0),
            AudioQuality::High => (192.0, 256.0),
            AudioQuality::Lossless => (256.0, 1411.0),
        };

        let in_range = if bitrate >= min_br && bitrate <= max_br { 1.0 } else { 0.0 };
        let codec_bonus = if format.mime_type.contains("opus") { 10.0 }
            else if format.mime_type.contains("mp4a") { 5.0 }
            else { 0.0 };

        in_range * 100.0 + bitrate / 10.0 + codec_bonus
    }

    /// Resolve URL (handle signature)
    async fn resolve_url(&self, format: &StreamFormat, player_response: &Value) -> Result<String> {
        let mut url = format.url.clone();

        // Check for signature
        if url.contains("&sig=") || url.contains("&signature=") {
            return Ok(url);
        }

        // Check for n parameter
        if let Some(n) = self.extract_param(&url, "n") {
            // Would need cipher solving here
            warn!("NewPipe fallback: cipher solving not implemented");
            // For now, return URL as-is
        }

        // Check for s parameter
        if let Some(s) = self.extract_param(&url, "s") {
            // Would need signature solving
        }

        Ok(url)
    }

    fn extract_param(&self, url: &str, param: &str) -> Option<String> {
        let prefix = format!("{}= ", param);
        url.split('&')
            .find(|p| p.starts_with(&format!("{}=", param)))
            .map(|p| p[param.len() + 1..].to_string())
    }

    /// Build headers for stream request
    fn build_headers(&self) -> HashMap<String, String> {
        let mut headers = HashMap::new();
        headers.insert("User-Agent".to_string(), ClientProfile::Web.user_agent().to_string());
        headers.insert("Origin".to_string(), "https://www.youtube.com".to_string());
        headers.insert("Referer".to_string(), "https://www.youtube.com/".to_string());
        headers.insert("Accept".to_string(), "*/*".to_string());
        headers.insert("Accept-Encoding".to_string(), "identity;q=1, *;q=0".to_string());
        headers
    }
}