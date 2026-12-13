//! InnerTube integration

pub use crate::client::InnerTubeClient;
pub use crate::extractor::StreamExtractor;
pub use crate::resolver::StreamResolver;
pub use crate::types::*;

/// High-level function to create a resolver with default config
pub async fn create_resolver() -> anyhow::Result<StreamResolver> {
    let config = crate::resolver::ResolverConfig::default();
    let resolver = StreamResolver::new(config).await?;
    resolver.initialize().await?;
    Ok(resolver)
}

/// Quick stream resolution for a video ID
pub async fn resolve_stream(
    video_id: &str,
    quality: crate::types::AudioQuality,
) -> anyhow::Result<crate::types::SelectedStream> {
    let resolver = create_resolver().await?;
    resolver.resolve(video_id).await
}