//! Lyrics providers

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use beatwave_core::error::Result;
use async_trait::async_trait;
use beatwave_core::model::{LyricLine, TrackLyrics};
use beatwave_core::traits::LyricsProvider;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tracing::{debug, warn};

/// LrcLib provider
pub struct LrcLibProvider {
    client: Client,
}

impl LrcLibProvider {
    pub fn new() -> Self {
        Self {
            client: Client::new(),
        }
    }
}

#[async_trait]
impl LyricsProvider for LrcLibProvider {
    async fn search(
        &self,
        title: &str,
        artist: &str,
        album: &str,
        duration: Duration,
    ) -> Result<TrackLyrics> {
        let resp = self.client
            .get("https://lrclib.net/api/get")
            .query(&[
                ("track_name", title),
                ("artist_name", artist),
                ("album_name", album),
                ("duration", &duration.as_secs().to_string()),
            ])
            .send()
            .await?;

        if !resp.status().is_success() {
            return Ok(TrackLyrics::default());
        }

        #[derive(Deserialize)]
        struct LrcLibResponse {
            #[serde(rename = "syncedLyrics")]
            synced_lyrics: Option<String>,
            #[serde(rename = "plainLyrics")]
            plain_lyrics: Option<String>,
        }

        let data: LrcLibResponse = resp.json().await?;

        if let Some(synced) = data.synced_lyrics.filter(|s| !s.trim().is_empty()) {
            return Ok(crate::parser::parse_lrc(&synced));
        }

        if let Some(plain) = data.plain_lyrics.filter(|s| !s.trim().is_empty()) {
            return Ok(crate::parser::parse_plain(&plain));
        }

        Ok(TrackLyrics::default())
    }

    async fn get_by_id(&self, id: &str) -> Result<TrackLyrics> {
        // LrcLib doesn't support ID-based lookup directly
        Ok(TrackLyrics::default())
    }

    fn name(&self) -> &str {
        "lrclib"
    }

    fn priority(&self) -> u8 {
        10
    }

    fn supports_synced(&self) -> bool {
        true
    }

    fn supports_translations(&self) -> bool {
        false
    }
}

/// Genius provider (web scraping)
pub struct GeniusProvider {
    client: Client,
    access_token: Option<String>,
}

impl GeniusProvider {
    pub fn new(access_token: Option<String>) -> Self {
        Self {
            client: Client::new(),
            access_token,
        }
    }
}

#[async_trait]
impl LyricsProvider for GeniusProvider {
    async fn search(
        &self,
        title: &str,
        artist: &str,
        _album: &str,
        _duration: Duration,
    ) -> Result<TrackLyrics> {
        // Search Genius API
        let query = format!("{} {}", title, artist);
        let url = format!("https://api.genius.com/search?q={}", urlencoding::encode(&query));

        let mut req = self.client.get(&url);
        if let Some(token) = &self.access_token {
            req = req.header("Authorization", format!("Bearer {}", token));
        }

        let resp = req.send().await?;
        if !resp.status().is_success() {
            return Ok(TrackLyrics::default());
        }

        #[derive(Deserialize)]
        struct GeniusResponse {
            response: GeniusResponseBody,
        }

        #[derive(Deserialize)]
        struct GeniusResponseBody {
            hits: Vec<GeniusHit>,
        }

        #[derive(Deserialize)]
        struct GeniusHit {
            result: GeniusSong,
        }

        #[derive(Deserialize)]
        struct GeniusSong {
            id: u64,
            title: String,
            primary_artist: GeniusArtist,
            url: String,
        }

        #[derive(Deserialize)]
        struct GeniusArtist {
            name: String,
        }

        let data: GeniusResponse = resp.json().await?;

        if let Some(hit) = data.response.hits.first() {
            // Fetch lyrics page
            return self.fetch_lyrics_page(&hit.result.url).await;
        }

        Ok(TrackLyrics::default())
    }

    async fn get_by_id(&self, id: &str) -> Result<TrackLyrics> {
        // Fetch by song ID
        let url = format!("https://api.genius.com/songs/{}", id);
        let mut req = self.client.get(&url);
        if let Some(token) = &self.access_token {
            req = req.header("Authorization", format!("Bearer {}", token));
        }
        // Parse response and fetch lyrics
        Ok(TrackLyrics::default())
    }

    fn name(&self) -> &str {
        "genius"
    }

    fn priority(&self) -> u8 {
        20
    }

    fn supports_synced(&self) -> bool {
        false
    }

    fn supports_translations(&self) -> bool {
        false
    }
}

impl GeniusProvider {
    async fn fetch_lyrics_page(&self, url: &str) -> Result<TrackLyrics> {
        let resp = self.client.get(url).send().await?;
        let html = resp.text().await?;

        // Parse lyrics from HTML (simplified)
        // Real implementation would use scraper to extract from .lyrics container
        Ok(TrackLyrics::default())
    }
}

/// YouTube timed lyrics provider
pub struct YouTubeLyricsProvider {
    client: Client,
}

impl YouTubeLyricsProvider {
    pub fn new() -> Self {
        Self { client: Client::new() }
    }
}

#[async_trait]
impl LyricsProvider for YouTubeLyricsProvider {
    async fn search(
        &self,
        title: &str,
        artist: &str,
        _album: &str,
        _duration: Duration,
    ) -> Result<TrackLyrics> {
        // Would use InnerTube to get timed lyrics
        // This requires the video ID
        Ok(TrackLyrics::default())
    }

    async fn get_by_id(&self, video_id: &str) -> Result<TrackLyrics> {
        // Fetch timed lyrics from YouTube
        // Uses the caption tracks from player response
        Ok(TrackLyrics::default())
    }

    fn name(&self) -> &str {
        "youtube"
    }

    fn priority(&self) -> u8 {
        30
    }

    fn supports_synced(&self) -> bool {
        true
    }

    fn supports_translations(&self) -> bool {
        true
    }
}

/// Musixmatch provider
pub struct MusixmatchProvider {
    client: Client,
    api_key: Option<String>,
}

impl MusixmatchProvider {
    pub fn new(api_key: Option<String>) -> Self {
        Self { client: Client::new(), api_key }
    }
}

#[async_trait]
impl LyricsProvider for MusixmatchProvider {
    async fn search(
        &self,
        title: &str,
        artist: &str,
        _album: &str,
        _duration: Duration,
    ) -> Result<TrackLyrics> {
        if self.api_key.is_none() {
            return Ok(TrackLyrics::default());
        }

        // Search Musixmatch API
        Ok(TrackLyrics::default())
    }

    async fn get_by_id(&self, id: &str) -> Result<TrackLyrics> {
        Ok(TrackLyrics::default())
    }

    fn name(&self) -> &str {
        "musixmatch"
    }

    fn priority(&self) -> u8 {
        40
    }

    fn supports_synced(&self) -> bool {
        true
    }

    fn supports_translations(&self) -> bool {
        true
    }
}

/// Embedded lyrics provider
pub struct EmbeddedLyricsProvider;

#[async_trait]
impl LyricsProvider for EmbeddedLyricsProvider {
    async fn search(
        &self,
        _title: &str,
        _artist: &str,
        _album: &str,
        _duration: Duration,
    ) -> Result<TrackLyrics> {
        // This provider doesn't search - it extracts from file
        Ok(TrackLyrics::default())
    }

    async fn get_by_id(&self, path: &str) -> Result<TrackLyrics> {
        Ok(crate::parser::extract_embedded_lyrics(std::path::Path::new(path)))
    }

    fn name(&self) -> &str {
        "embedded"
    }

    fn priority(&self) -> u8 {
        5
    }

    fn supports_synced(&self) -> bool {
        true
    }

    fn supports_translations(&self) -> bool {
        false
    }
}

/// Lyrics manager that chains providers
pub struct LyricsManager {
    providers: Vec<Arc<dyn LyricsProvider>>,
}

impl LyricsManager {
    pub fn new() -> Self {
        let providers: Vec<Arc<dyn LyricsProvider>> = vec![
            Arc::new(EmbeddedLyricsProvider),
            Arc::new(LrcLibProvider::new()),
            Arc::new(GeniusProvider::new(None)),
            Arc::new(YouTubeLyricsProvider::new()),
        ];

        // Sort by priority
        let mut providers = providers;
        providers.sort_by_key(|p| p.priority());

        Self { providers }
    }

    pub async fn get_lyrics(
        &self,
        title: &str,
        artist: &str,
        album: &str,
        duration: Duration,
        file_path: Option<&str>,
    ) -> TrackLyrics {
        // Try embedded first if file path provided
        if let Some(path) = file_path {
            if let Ok(lyrics) = self.providers.last().unwrap().get_by_id(path).await {
                if !lyrics.lines.is_empty() {
                    return lyrics;
                }
            }
        }

        // Try each provider in order
        for provider in &self.providers {
            debug!("Trying lyrics provider: {}", provider.name());
            if let Ok(lyrics) = provider.search(title, artist, album, duration).await {
                if !lyrics.lines.is_empty() {
                    debug!("Found lyrics from {}", provider.name());
                    return lyrics;
                }
            }
        }

        TrackLyrics::default()
    }
}