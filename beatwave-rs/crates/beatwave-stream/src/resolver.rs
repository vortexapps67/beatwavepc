//! Stream resolver - high-level API for resolving streams

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use beatwave_core::error::BeatWaveError;
use beatwave_core::model::AudioQuality;
use reqwest::Client;
use tokio::sync::RwLock;
use tracing::{debug, info};

use crate::cache::StreamCache;
use crate::client::InnerTubeClient;
use crate::cipher::CipherSolver;
use crate::extractor::{StreamExtractor, prewarm_extractor};
use crate::newpipe::NewPipeFallback;
use crate::po_token::PoTokenProvider;
use crate::types::{ClientProfile, SelectedStream, SearchResult};

/// Stream resolver configuration
pub struct ResolverConfig {
    pub api_key: String,
    pub primary_profile: ClientProfile,
    pub fallback_profiles: Vec<ClientProfile>,
    pub quality: AudioQuality,
    pub cache_size_mb: u64,
    pub timeout_seconds: u64,
    pub enable_prefetch: bool,
}

impl Default for ResolverConfig {
    fn default() -> Self {
        Self {
            api_key: crate::client::DEFAULT_API_KEY.to_string(),
            primary_profile: ClientProfile::WebRemix,
            fallback_profiles: vec![
                ClientProfile::AndroidMusic,
                ClientProfile::Android,
                ClientProfile::Web,
                ClientProfile::TvHtml5,
                ClientProfile::Ios,
            ],
            quality: AudioQuality::High,
            cache_size_mb: 500,
            timeout_seconds: 30,
            enable_prefetch: true,
        }
    }
}

/// High-level stream resolver
pub struct StreamResolver {
    config: ResolverConfig,
    primary_client: Arc<InnerTubeClient>,
    fallback_clients: Vec<Arc<InnerTubeClient>>,
    cipher_solver: Arc<CipherSolver>,
    po_token_provider: Option<Arc<dyn PoTokenProvider>>,
    extractor: RwLock<Option<Arc<StreamExtractor>>>,
    cache: StreamCache,
    newpipe: NewPipeFallback,
    http: Client,
}

impl StreamResolver {
    /// Create a new stream resolver
    pub async fn new(config: ResolverConfig) -> Result<Self> {
        let cipher_solver = Arc::new(CipherSolver::new()?);
        let cache = StreamCache::new(config.cache_size_mb).await?;
        let newpipe = NewPipeFallback::new()?;
        let http = Client::builder()
            .timeout(Duration::from_secs(config.timeout_seconds))
            .build()?;

        // Create primary client
        let primary_client = Arc::new(InnerTubeClient::new(
            config.primary_profile,
            config.api_key.clone(),
        )?);

        // Create fallback clients
        let mut fallback_clients = Vec::new();
        for profile in &config.fallback_profiles {
            if *profile != config.primary_profile {
                if let Ok(client) = InnerTubeClient::new(*profile, config.api_key.clone()) {
                    fallback_clients.push(Arc::new(client));
                }
            }
        }

        Ok(Self {
            config,
            primary_client,
            fallback_clients,
            cipher_solver,
            po_token_provider: None,
            extractor: RwLock::new(None),
            cache,
            newpipe,
            http,
        })
    }

    /// Set PoToken provider
    pub fn set_po_token_provider(&mut self, provider: Arc<dyn PoTokenProvider>) {
        self.po_token_provider = Some(provider);
    }

    /// Initialize and warm up
    pub async fn initialize(&self) -> Result<()> {
        info!("Initializing stream resolver...");

        // Initialize cache
        self.cache.init().await?;

        // Create and warm up extractor
        let extractor = prewarm_extractor(
            self.primary_client.clone(),
            (*self.cipher_solver).clone(),
            self.po_token_provider.clone(),
        ).await?;

        *self.extractor.write().await = Some(Arc::new(extractor));

        info!("Stream resolver initialized");
        Ok(())
    }

    /// Resolve a video to a playable stream
    pub async fn resolve(&self, video_id: &str) -> Result<SelectedStream> {
        // Check cache first
        if let Some(cached) = self.cache.get(video_id).await? {
            debug!("Cache hit for {}", video_id);
            return Ok(cached);
        }

        // Try primary extractor
        let result = self.try_resolve_with_client(&self.primary_client, video_id).await;

        // If primary fails, try fallbacks
        let stream = match result {
            Ok(s) => s,
            Err(e) => {
                debug!("Primary resolver failed: {}, trying fallbacks", e);
                self.try_fallbacks(video_id).await?
            }
        };

        // Cache the result
        self.cache.put(video_id, &stream).await?;

        Ok(stream)
    }

    /// Try resolving with a specific client
    async fn try_resolve_with_client(&self, client: &Arc<InnerTubeClient>, video_id: &str) -> Result<SelectedStream> {
        let extractor = self.extractor.read().await;
        if let Some(extractor) = extractor.as_ref() {
            extractor.extract(video_id, self.config.quality).await
        } else {
            Err(anyhow::anyhow!("Extractor not initialized"))
        }
    }

    /// Try fallback clients
    async fn try_fallbacks(&self, video_id: &str) -> Result<SelectedStream> {
        for client in &self.fallback_clients {
            let cipher_solver = CipherSolver::new()?;
            let extractor = StreamExtractor::new(
                client.clone(),
                cipher_solver,
                self.po_token_provider.clone(),
            );

            match extractor.extract(video_id, self.config.quality).await {
                Ok(stream) => return Ok(stream),
                Err(e) => {
                    debug!("Fallback client failed: {}", e);
                    continue;
                }
            }
        }

        // Last resort: NewPipe fallback
        self.newpipe.extract(video_id, self.config.quality).await
    }

    /// Search for videos
    pub async fn search(&self, query: &str, limit: usize) -> Result<Vec<SearchResult>> {
        // Use primary client for search
        let response = self.primary_client.search(query, None).await?;

        // Parse search results
        // This is simplified - real implementation would parse the full response
        let mut results = Vec::new();

        // Extract items from response
        if let Some(contents) = response.get("contents") {
            // Parse search results
        }

        Ok(results)
    }

    /// Probe a stream URL to verify it's playable
    pub async fn probe(&self, url: &str, headers: &HashMap<String, String>) -> Result<bool> {
        let resp = self.http.head(url)
            .headers(
                headers.iter()
                    .fold(reqwest::header::HeaderMap::new(), |mut map, (k, v)| {
                        if let (Ok(key), Ok(val)) = (
                            k.parse::<reqwest::header::HeaderName>(),
                            v.parse::<reqwest::header::HeaderValue>(),
                        ) {
                            map.insert(key, val);
                        }
                        map
                    })
            )
            .send()
            .await?;

        Ok(resp.status().is_success() || resp.status().as_u16() == 206)
    }

    /// Download stream to cache
    pub async fn download_to_cache(&self, video_id: &str, stream: &SelectedStream) -> Result<PathBuf> {
        self.cache.download(video_id, stream, &self.http).await
    }

    /// Get cache stats
    pub async fn cache_stats(&self) -> CacheStats {
        self.cache.stats().await
    }

    /// Clear cache
    pub async fn clear_cache(&self) -> Result<()> {
        self.cache.clear().await
    }
}

/// Cache statistics
#[derive(Debug, Clone)]
pub struct CacheStats {
    pub entries: usize,
    pub total_size_mb: u64,
    pub max_size_mb: u64,
}