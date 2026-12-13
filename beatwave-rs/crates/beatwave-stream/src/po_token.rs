//! PoToken (BotGuard) provider

use async_trait::async_trait;
use std::sync::Arc;

use crate::types::PoTokenResult;

/// PoToken provider trait
#[async_trait]
pub trait PoTokenProvider: Send + Sync {
    /// Get a PoToken for a video
    async fn get_po_token(&self, video_id: &str) -> Option<PoTokenResult>;

    /// Get provider capabilities
    fn capabilities(&self) -> PoTokenCapabilities;

    /// Close provider
    async fn close(&self);
}

/// PoToken provider capabilities
#[derive(Debug, Clone, Default)]
pub struct PoTokenCapabilities {
    pub providers: Vec<PoTokenProviderKind>,
    pub uses_webview: bool,
}

/// PoToken provider kind
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoTokenProviderKind {
    WebView,
    Embedded,
    External,
}

/// WebView-based PoToken provider (Android)
pub struct WebViewPoTokenProvider {
    // In real implementation, this would communicate with a WebView
    // running the BotGuard JavaScript
}

impl WebViewPoTokenProvider {
    pub fn new() -> Self {
        Self {}
    }
}

#[async_trait]
impl PoTokenProvider for WebViewPoTokenProvider {
    async fn get_po_token(&self, video_id: &str) -> Option<PoTokenResult> {
        // In real implementation, this would:
        // 1. Load BotGuard JS in WebView
        // 2. Execute generatePoToken with video_id and visitor_data
        // 3. Return the token
        None
    }

    fn capabilities(&self) -> PoTokenCapabilities {
        PoTokenCapabilities {
            providers: vec![PoTokenProviderKind::WebView],
            uses_webview: true,
        }
    }

    async fn close(&self) {
        // Cleanup WebView
    }
}

/// Embedded PoToken provider (using quick-js to run BotGuard)
pub struct EmbeddedPoTokenProvider {
    botguard_js: String,
}

impl EmbeddedPoTokenProvider {
    pub fn new(botguard_js: String) -> Self {
        Self { botguard_js }
    }
}

#[async_trait]
impl PoTokenProvider for EmbeddedPoTokenProvider {
    async fn get_po_token(&self, video_id: &str) -> Option<PoTokenResult> {
        // In real implementation, this would:
        // 1. Execute BotGuard JS in quick-js
        // 2. Call generatePoToken with required parameters
        // 3. Return token
        None
    }

    fn capabilities(&self) -> PoTokenCapabilities {
        PoTokenCapabilities {
            providers: vec![PoTokenProviderKind::Embedded],
            uses_webview: false,
        }
    }

    async fn close(&self) {}
}

/// No-op PoToken provider (when not available)
pub struct NoPoTokenProvider;

#[async_trait]
impl PoTokenProvider for NoPoTokenProvider {
    async fn get_po_token(&self, _video_id: &str) -> Option<PoTokenResult> {
        None
    }

    fn capabilities(&self) -> PoTokenCapabilities {
        PoTokenCapabilities::default()
    }

    async fn close(&self) {}
}