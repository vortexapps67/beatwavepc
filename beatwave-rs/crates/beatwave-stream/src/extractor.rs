use std::sync::Arc;

use anyhow::Result;
use beatwave_core::model::AudioQuality;

use crate::cipher::CipherSolver;
use crate::client::InnerTubeClient;
use crate::po_token::PoTokenProvider;
use crate::types::{AudioQuality as StreamAudioQuality, SelectedStream, StreamFormat};

pub struct StreamExtractor {
    client: Arc<InnerTubeClient>,
    _cipher_solver: CipherSolver,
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
            _cipher_solver: cipher_solver,
            po_token_provider,
        }
    }

    pub async fn extract(&self, video_id: &str, quality: AudioQuality) -> Result<SelectedStream> {
        if let Some(provider) = &self.po_token_provider {
            let _ = provider.get_po_token(video_id).await;
        }

        let response = self.client.player(video_id, None).await?;
        let streaming = response
            .streaming_data
            .ok_or_else(|| anyhow::anyhow!("Missing streamingData in player response"))?;

        let target_kbps = quality.max_kbps();
        let mut best: Option<StreamFormat> = None;

        for fmt in streaming
            .adaptive_formats
            .into_iter()
            .chain(streaming.formats.into_iter())
        {
            if !fmt.mime_type.starts_with("audio/") || fmt.url.is_empty() {
                continue;
            }
            let replace = match &best {
                None => true,
                Some(cur) => {
                    let cur_kbps = cur.bitrate / 1000;
                    let new_kbps = fmt.bitrate / 1000;
                    new_kbps <= target_kbps && new_kbps > cur_kbps
                }
            };
            if replace {
                best = Some(fmt);
            }
        }

        let format = best.ok_or_else(|| anyhow::anyhow!("No playable audio format found"))?;
        let mapped_quality = match quality {
            AudioQuality::Low => StreamAudioQuality::Low,
            AudioQuality::Medium => StreamAudioQuality::Medium,
            AudioQuality::High => StreamAudioQuality::High,
            AudioQuality::Lossless => StreamAudioQuality::Lossless,
        };

        Ok(SelectedStream {
            url: format.url.clone(),
            headers: self.client.profile().media_headers(),
            format,
            quality: mapped_quality,
        })
    }
}

pub async fn prewarm_extractor(
    client: Arc<InnerTubeClient>,
    cipher_solver: CipherSolver,
    po_token_provider: Option<Arc<dyn PoTokenProvider>>,
) -> Result<StreamExtractor> {
    Ok(StreamExtractor::new(client, cipher_solver, po_token_provider))
}
