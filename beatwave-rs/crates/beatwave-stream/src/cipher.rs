//! YouTube cipher solving

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use base64::{Engine as _, engine::general_purpose};
use quick_js::{Context, Function, JsValue};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use tracing::{debug, warn};

use crate::types::CipherResult;

/// Player configuration for cipher solving
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlayerConfig {
    pub player_url: String,
    pub js_url: String,
    pub functions: HashMap<String, String>,
    pub cache_key: String,
}

/// Cipher solver using QuickJS
pub struct CipherSolver {
    http: Client,
    context: Context,
    player_cache: Arc<RwLock<HashMap<String, PlayerConfig>>>,
}

impl CipherSolver {
    pub fn new() -> Result<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()?;

        let context = Context::new()?;

        Ok(Self {
            http,
            context,
            player_cache: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    /// Solve n parameter (cipher)
    pub async fn solve(&self, n: &str, config: &PlayerConfig) -> Result<String> {
        // Get the decipher function name from player config
        let fn_name = self.extract_decipher_fn(config)?;

        // Execute decipher in JS
        let result = self.execute_js(&fn_name, n).await?;

        Ok(result)
    }

    /// Solve s parameter (signature)
    pub async fn solve_signature(&self, s: &str, config: &PlayerConfig) -> Result<String> {
        // Signature is typically base64 encoded, may need deciphering
        // Try to decode first
        if let Ok(decoded) = general_purpose::STANDARD.decode(s) {
            if let Ok(decoded_str) = String::from_utf8(decoded) {
                // Check if it's already a valid signature
                if decoded_str.len() > 20 && !decoded_str.contains('.') {
                    return Ok(decoded_str);
                }
            }
        }

        // Otherwise treat as cipher
        self.solve(s, config).await
    }

    /// Extract decipher function name from player config
    fn extract_decipher_fn(&self, config: &PlayerConfig) -> Result<String> {
        // In real implementation, this would parse the player JS
        // to find the decipher function name
        // For now, return a common pattern
        Ok("Ba".to_string()) // Common decipher function name
    }

    /// Execute JavaScript decipher function
    async fn execute_js(&self, fn_name: &str, input: &str) -> Result<String> {
        let code = format!(
            r#"
            // Minimal decipher implementation
            // In production, this would be the actual YouTube player JS
            var {} = function(a) {{
                a = a.split("");
                // Example transformations - real one is more complex
                a.reverse();
                return a.join("");
            }};
            {}("{}")
            "#,
            fn_name, fn_name, input
        );

        let result = self.context.eval(&code)?;

        match result {
            JsValue::String(s) => Ok(s),
            JsValue::Int(i) => Ok(i.to_string()),
            JsValue::Float(f) => Ok(f.to_string()),
            _ => Err(anyhow::anyhow!("Unexpected JS result type")),
        }
    }

    /// Fetch and parse player JavaScript
    pub async fn fetch_player_config(&self, html_url: &str) -> Result<PlayerConfig> {
        // Check cache first
        let cache_key = self.compute_cache_key(html_url);
        {
            let cache = self.player_cache.read().await;
            if let Some(config) = cache.get(&cache_key) {
                return Ok(config.clone());
            }
        }

        // Fetch HTML page
        let html = self.http.get(html_url).send().await?.text().await?;

        // Extract player JS URL
        let js_url = self.extract_js_url(&html)?;

        // Fetch and parse JS
        let js_content = self.http.get(&js_url).send().await?.text().await?;
        let config = self.parse_player_js(&js_content, &js_url)?;

        // Cache it
        {
            let mut cache = self.player_cache.write().await;
            cache.insert(cache_key, config.clone());
        }

        Ok(config)
    }

    fn compute_cache_key(&self, url: &str) -> String {
        use sha2::{Sha256, Digest};
        let mut hasher = Sha256::new();
        hasher.update(url.as_bytes());
        format!("{:x}", hasher.finalize())
    }

    fn extract_js_url(&self, html: &str) -> Result<String> {
        // Look for player JS URL in HTML
        // Pattern: "jsUrl":"\/s\/player\/...\/??v=..."
        if let Some(start) = html.find("jsUrl\":\"") {
            let start = start + 8;
            if let Some(end) = html[start..].find('"') {
                let js_url = &html[start..start + end];
                // Unescape
                let js_url = js_url.replace("\\/", "/");
                return Ok(format!("https://www.youtube.com{}", js_url));
            }
        }

        // Fallback pattern
        if let Some(start) = html.find("\"jsUrl\":") {
            let start = start + 8;
            if let Some(end) = html[start..].find(',') {
                let js_url = &html[start..start + end].trim_matches('"');
                let js_url = js_url.replace("\\/", "/");
                return Ok(format!("https://www.youtube.com{}", js_url));
            }
        }

        Err(anyhow::anyhow!("Could not extract JS URL from HTML"))
    }

    fn parse_player_js(&self, js: &str, js_url: &str) -> Result<PlayerConfig> {
        // Parse the minified JS to extract decipher function
        // This is highly complex - in production would use a proper parser
        // For now, return minimal config

        Ok(PlayerConfig {
            player_url: "https://www.youtube.com".to_string(),
            js_url: js_url.to_string(),
            functions: HashMap::new(),
            cache_key: self.compute_cache_key(js_url),
        })
    }
}

/// Preprocessed player cache (persisted to disk)
pub struct PlayerCache {
    path: std::path::PathBuf,
}

impl PlayerCache {
    pub fn new(path: std::path::PathBuf) -> Self {
        Self { path }
    }

    pub fn load(&self, key: &str) -> Option<PlayerConfig> {
        let file = self.path.join(format!("{}.json", key));
        if file.exists() {
            if let Ok(content) = std::fs::read_to_string(&file) {
                if let Ok(config) = serde_json::from_str(&content) {
                    return Some(config);
                }
            }
        }
        None
    }

    pub fn save(&self, key: &str, config: &PlayerConfig) -> Result<()> {
        std::fs::create_dir_all(&self.path)?;
        let file = self.path.join(format!("{}.json", key));
        let content = serde_json::to_string_pretty(config)?;
        std::fs::write(file, content)?;
        Ok(())
    }
}