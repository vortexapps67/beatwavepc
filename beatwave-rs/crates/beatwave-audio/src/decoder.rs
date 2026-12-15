//! Audio decoding using Symphonia

use std::io::{BufReader, Cursor, Read, Seek};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use async_trait::async_trait;
use beatwave_core::error::{AudioError, BeatWaveError};
use beatwave_core::traits::AudioDecoder;
use symphonia::core::audio::{AudioBufferRef, Signal};
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::default::{get_codecs, get_probe};

use crate::source::{SymphoniaSource, SymphoniaSeekableSource};

/// Symphonia-based audio decoder
pub struct SymphoniaDecoder {
    supported_extensions: Vec<String>,
}

impl SymphoniaDecoder {
    pub fn new() -> Self {
        Self {
            supported_extensions: vec![
                "mp3".into(), "flac".into(), "wav".into(), "ogg".into(),
                "m4a".into(), "aac".into(), "opus".into(), "wma".into(),
                "alac".into(), "aiff".into(), "aif".into(), "ape".into(),
                "wv".into(), "tta".into(), "tak".into(),
            ],
        }
    }
}

impl Default for SymphoniaDecoder {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl AudioDecoder for SymphoniaDecoder {
    async fn decode(&self, path: &PathBuf) -> beatwave_core::error::Result<Box<dyn beatwave_core::traits::AudioSource>> {
        let file = std::fs::File::open(path)?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());

        let hint = Hint::new();
        let probed = get_probe().format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        ).map_err(|e| BeatWaveError::Audio(AudioError::Decoder(e.to_string())))?;

        let mut format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| BeatWaveError::Audio(AudioError::Decoder("No audio track found".into())))?;

        let decoder = get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .map_err(|e| BeatWaveError::Audio(AudioError::Decoder(e.to_string())))?;

        let sample_rate = track.codec_params.sample_rate.unwrap_or(44100);
        let channels = track.codec_params.channels.map(|c| c.count()).unwrap_or(2);
        let duration = track.codec_params.n_frames.map(|f| Duration::from_secs_f64(f as f64 / sample_rate as f64));

        // Check if format supports seeking
        let track_id = track.id;
        let seekable = format.tracks().iter().any(|t| t.codec_params.codec != CODEC_TYPE_NULL);

        let source: Box<dyn beatwave_core::traits::AudioSource> = if seekable {
            Box::new(SymphoniaSeekableSource::new(
                format,
                decoder,
                track_id,
                sample_rate,
                channels,
                duration,
            ))
        } else {
            Box::new(SymphoniaSource::new(
                format,
                decoder,
                track_id,
                sample_rate,
                channels,
                duration,
            ))
        };

        Ok(source)
    }

    fn can_decode(&self, path: &PathBuf) -> bool {
        path.extension()
            .and_then(|e| e.to_str())
            .map(|ext| self.supported_extensions.iter().any(|e| e.eq_ignore_ascii_case(ext)))
            .unwrap_or(false)
    }

    fn supported_extensions(&self) -> &[&str] {
        // Convert owned strings to borrowed
        static EXTS: &[&str] = &[
            "mp3", "flac", "wav", "ogg", "m4a", "aac", "opus", "wma", "alac", "aiff", "aif", "ape", "wv", "tta", "tak"
        ];
        EXTS
    }
}

/// Decode from memory buffer
pub async fn decode_from_memory(data: Vec<u8>) -> Result<Box<dyn beatwave_core::traits::AudioSource>> {
    let cursor = Cursor::new(data);
    let mss = MediaSourceStream::new(Box::new(cursor), Default::default());

    let hint = Hint::new();
    let probed = get_probe().format(
        &hint,
        mss,
        &FormatOptions::default(),
        &MetadataOptions::default(),
    )?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| BeatWaveError::Audio(AudioError::Decoder("No audio track found".into())))?;

    let track_id = track.id;
    let decoder = get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| BeatWaveError::Audio(AudioError::Decoder(e.to_string())))?;

    let sample_rate = track.codec_params.sample_rate.unwrap_or(44100);
    let channels = track.codec_params.channels.map(|c| c.count()).unwrap_or(2);
    let duration = track.codec_params.n_frames.map(|f| Duration::from_secs_f64(f as f64 / sample_rate as f64));

    Ok(Box::new(SymphoniaSource::new(
        format,
        decoder,
        track_id,
        sample_rate,
        channels,
        duration,
    )))
}

/// Probe audio file for metadata without full decode
pub async fn probe_file(path: &PathBuf) -> Result<AudioProbeInfo> {
    let file = std::fs::File::open(path)?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let hint = Hint::new();
    let probed = get_probe().format(
        &hint,
        mss,
        &FormatOptions::default(),
        &MetadataOptions::default(),
    ).map_err(|e| BeatWaveError::Audio(AudioError::Decoder(e.to_string())))?;

    let mut format = probed.format;
    let (sample_rate, channels, duration, bitrate, codec) = {
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| BeatWaveError::Audio(AudioError::Decoder("No audio track found".into())))?;

        let sample_rate = track.codec_params.sample_rate.unwrap_or(44100);
        let channels = track.codec_params.channels.map(|c| c.count()).unwrap_or(2);
        let duration = track.codec_params.n_frames.map(|f| Duration::from_secs_f64(f as f64 / sample_rate as f64));
        let bitrate = track.codec_params.bits_per_sample.map(|b| b as u64);
        let codec = track.codec_params.codec.to_string();
        (sample_rate, channels, duration, bitrate, codec)
    };

    // Read metadata
    let mut title = String::new();
    let mut artist = String::new();
    let mut album = String::new();
    let mut cover_art = None;

    if let Some(rev) = format.metadata().current() {
        for tag in rev.tags() {
            match tag.std_key {
                Some(symphonia::core::meta::StandardTagKey::TrackTitle) => title = tag.value.to_string(),
                Some(symphonia::core::meta::StandardTagKey::Artist) => artist = tag.value.to_string(),
                Some(symphonia::core::meta::StandardTagKey::Album) => album = tag.value.to_string(),
                _ => {}
            }
        }
        for v in rev.visuals() {
            if cover_art.is_none() {
                cover_art = Some(v.data.to_vec());
            }
        }
    }

    Ok(AudioProbeInfo {
        sample_rate,
        channels,
        duration,
        bitrate,
        codec,
        title,
        artist,
        album,
        cover_art,
    })
}

/// Probed audio info
#[derive(Debug, Clone)]
pub struct AudioProbeInfo {
    pub sample_rate: u32,
    pub channels: usize,
    pub duration: Option<Duration>,
    pub bitrate: Option<u64>,
    pub codec: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover_art: Option<Vec<u8>>,
}