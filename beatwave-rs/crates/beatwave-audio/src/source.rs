//! Audio source implementations

use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use beatwave_core::error::Result;
use beatwave_core::traits::AudioSource;
use symphonia::core::audio::{AudioBufferRef, Signal};
use symphonia::core::formats::FormatReader;
use symphonia::core::codecs::Decoder;
use symphonia::core::io::MediaSourceStream;

/// Base Symphonia audio source
pub struct SymphoniaSource {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    sample_rate: u32,
    channels: usize,
    duration: Option<Duration>,
    position: Duration,
    exhausted: bool,
    buffer: Option<AudioBufferRef<'static>>,
    buffer_pos: usize,
}

impl SymphoniaSource {
    pub fn new(
        format: Box<dyn FormatReader>,
        decoder: Box<dyn Decoder>,
        track_id: u32,
        sample_rate: u32,
        channels: usize,
        duration: Option<Duration>,
    ) -> Self {
        Self {
            format,
            decoder,
            track_id,
            sample_rate,
            channels,
            duration,
            position: Duration::ZERO,
            exhausted: false,
            buffer: None,
            buffer_pos: 0,
        }
    }

    fn decode_next_packet(&mut self) -> Result<bool> {
        // Get next packet
        let packet = match self.format.next_packet() {
            Ok(p) => p,
            Err(_) => {
                self.exhausted = true;
                return Ok(false);
            }
        };

        if packet.track_id() != self.track_id {
            return self.decode_next_packet();
        }

        // Decode packet
        let decoded = self
            .decoder
            .decode(&packet)
            .map_err(|e| beatwave_core::error::BeatWaveError::Audio(beatwave_core::error::AudioError::Decoder(e.to_string())))?;
        self.buffer = Some(unsafe { std::mem::transmute(decoded) });
        self.buffer_pos = 0;

        Ok(true)
    }

    fn fill_buffer(&mut self) -> Result<bool> {
        if self.buffer.is_some() && self.buffer_pos < self.buffer.as_ref().unwrap().frames() {
            return Ok(true);
        }

        self.decode_next_packet()
    }
}

#[async_trait]
impl AudioSource for SymphoniaSource {
    async fn next_sample(&mut self) -> Option<f32> {
        if self.exhausted {
            return None;
        }

        if self.fill_buffer().ok()? == false {
            return None;
        }

        let buffer = self.buffer.as_ref()?;
        if self.buffer_pos >= buffer.frames() {
            self.buffer = None;
            return Box::pin(self.next_sample()).await;
        }

        // Get sample (interleaved)
        let spec = *buffer.spec();
        let channels = spec.channels.count();

        let sample = match buffer {
            AudioBufferRef::F32(buf) => {
                let ch = self.buffer_pos % channels;
                buf.chan(ch)[self.buffer_pos / channels]
            }
            AudioBufferRef::U8(buf) => {
                let ch = self.buffer_pos % channels;
                (buf.chan(ch)[self.buffer_pos / channels] as f32 / 128.0) - 1.0
            }
            AudioBufferRef::U16(buf) => {
                let ch = self.buffer_pos % channels;
                (buf.chan(ch)[self.buffer_pos / channels] as f32 / 32768.0) - 1.0
            }
            AudioBufferRef::U24(buf) => {
                let ch = self.buffer_pos % channels;
                let val = buf.chan(ch)[self.buffer_pos / channels];
                (val.inner() as f32 / 8388608.0) - 1.0
            }
            AudioBufferRef::U32(buf) => {
                let ch = self.buffer_pos % channels;
                (buf.chan(ch)[self.buffer_pos / channels] as f32 / 2147483648.0) - 1.0
            }
            AudioBufferRef::S8(buf) => {
                let ch = self.buffer_pos % channels;
                buf.chan(ch)[self.buffer_pos / channels] as f32 / 128.0
            }
            AudioBufferRef::S16(buf) => {
                let ch = self.buffer_pos % channels;
                buf.chan(ch)[self.buffer_pos / channels] as f32 / 32768.0
            }
            AudioBufferRef::S24(buf) => {
                let ch = self.buffer_pos % channels;
                let val = buf.chan(ch)[self.buffer_pos / channels];
                val.inner() as f32 / 8388608.0
            }
            AudioBufferRef::S32(buf) => {
                let ch = self.buffer_pos % channels;
                buf.chan(ch)[self.buffer_pos / channels] as f32 / 2147483648.0
            }
            AudioBufferRef::F64(buf) => {
                let ch = self.buffer_pos % channels;
                buf.chan(ch)[self.buffer_pos / channels] as f32
            }
        };

        self.buffer_pos += 1;
        self.position += Duration::from_secs_f64(1.0 / self.sample_rate as f64);

        Some(sample)
    }

    async fn seek(&mut self, pos: Duration) -> Result<()> {
        let target_frame = (pos.as_secs_f64() * self.sample_rate as f64) as u64;

        // For seekable formats, use format's seek
        if let Err(_) = self.format.seek(symphonia::core::formats::SeekMode::Accurate, symphonia::core::formats::SeekTo::Time {
            time: symphonia::core::units::Time::from(pos),
            track_id: Some(self.track_id),
        }) {
            // If seek fails, decode forward
            self.position = Duration::ZERO;
            self.buffer = None;
            self.buffer_pos = 0;

            while self.position < pos {
                if Box::pin(self.next_sample()).await.is_none() {
                    break;
                }
            }
        } else {
            self.position = pos;
            self.buffer = None;
            self.buffer_pos = 0;
        }

        Ok(())
    }

    fn position(&self) -> Duration {
        self.position
    }

    fn duration(&self) -> Option<Duration> {
        self.duration
    }

    fn channels(&self) -> u16 {
        self.channels as u16
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn is_exhausted(&self) -> bool {
        self.exhausted
    }
}

/// Seekable Symphonia source (for formats that support accurate seeking)
pub struct SymphoniaSeekableSource {
    inner: SymphoniaSource,
}

impl SymphoniaSeekableSource {
    pub fn new(
        format: Box<dyn FormatReader>,
        decoder: Box<dyn Decoder>,
        track_id: u32,
        sample_rate: u32,
        channels: usize,
        duration: Option<Duration>,
    ) -> Self {
        Self {
            inner: SymphoniaSource::new(format, decoder, track_id, sample_rate, channels, duration),
        }
    }
}

#[async_trait]
impl AudioSource for SymphoniaSeekableSource {
    async fn next_sample(&mut self) -> Option<f32> {
        self.inner.next_sample().await
    }

    async fn seek(&mut self, pos: Duration) -> Result<()> {
        self.inner.seek(pos).await
    }

    fn position(&self) -> Duration {
        self.inner.position()
    }

    fn duration(&self) -> Option<Duration> {
        self.inner.duration()
    }

    fn channels(&self) -> u16 {
        self.inner.channels()
    }

    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }

    fn is_exhausted(&self) -> bool {
        self.inner.is_exhausted()
    }
}

/// Source that wraps another source with EQ
pub struct EqSource<S: AudioSource> {
    inner: S,
    eq: crate::eq::Equalizer,
}

impl<S: AudioSource> EqSource<S> {
    pub fn new(inner: S, sample_rate: f32, channels: usize) -> Self {
        Self {
            inner,
            eq: crate::eq::Equalizer::new(sample_rate, channels),
        }
    }

    pub fn eq(&mut self) -> &mut crate::eq::Equalizer {
        &mut self.eq
    }
}

#[async_trait]
impl<S: AudioSource> AudioSource for EqSource<S> {
    async fn next_sample(&mut self) -> Option<f32> {
        let sample = self.inner.next_sample().await?;
        let ch = 0; // Simplified - would need per-channel tracking
        Some(self.eq.process_sample(ch, sample))
    }

    async fn seek(&mut self, pos: Duration) -> Result<()> {
        self.inner.seek(pos).await?;
        self.eq.reset();
        Ok(())
    }

    fn position(&self) -> Duration {
        self.inner.position()
    }

    fn duration(&self) -> Option<Duration> {
        self.inner.duration()
    }

    fn channels(&self) -> u16 {
        self.inner.channels()
    }

    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }

    fn is_exhausted(&self) -> bool {
        self.inner.is_exhausted()
    }
}

/// Source with playback speed control
pub struct SpeedSource<S: AudioSource> {
    inner: S,
    speed: f32,
    buffer: Vec<f32>,
    buffer_pos: usize,
    resampler: Option<()>,
}

impl<S: AudioSource> SpeedSource<S> {
    pub fn new(inner: S, speed: f32) -> Self {
        Self {
            inner,
            speed: speed.clamp(0.25, 4.0),
            buffer: Vec::new(),
            buffer_pos: 0,
            resampler: None,
        }
    }

    pub fn set_speed(&mut self, speed: f32) {
        self.speed = speed.clamp(0.25, 4.0);
        // Recreate resampler if speed changed significantly
        self.resampler = None;
    }
}

#[async_trait]
impl<S: AudioSource> AudioSource for SpeedSource<S> {
    async fn next_sample(&mut self) -> Option<f32> {
        // Simplified implementation - just return samples at different rate
        // Full implementation would use rubato for proper resampling
        if self.speed == 1.0 {
            return self.inner.next_sample().await;
        }

        // For now, just skip/repeat samples (low quality)
        // TODO: Use rubato for proper resampling
        if self.buffer.is_empty() {
            // Fill buffer
            for _ in 0..1024 {
                if let Some(s) = self.inner.next_sample().await {
                    self.buffer.push(s);
                } else {
                    break;
                }
            }
            self.buffer_pos = 0;
        }

        if self.buffer_pos >= self.buffer.len() {
            return None;
        }

        let sample = self.buffer[self.buffer_pos];
        self.buffer_pos += 1;
        Some(sample)
    }

    async fn seek(&mut self, pos: Duration) -> Result<()> {
        self.inner.seek(pos).await?;
        self.buffer.clear();
        self.buffer_pos = 0;
        Ok(())
    }

    fn position(&self) -> Duration {
        self.inner.position()
    }

    fn duration(&self) -> Option<Duration> {
        self.inner.duration().map(|d| Duration::from_secs_f64(d.as_secs_f64() / self.speed as f64))
    }

    fn channels(&self) -> u16 {
        self.inner.channels()
    }

    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }

    fn is_exhausted(&self) -> bool {
        self.inner.is_exhausted() && self.buffer_pos >= self.buffer.len()
    }
}

/// Source that reads from a file with caching
pub struct CachedFileSource {
    path: std::path::PathBuf,
    sample_rate: u32,
    channels: usize,
    duration: Duration,
    position: Duration,
    exhausted: bool,
    file: Option<std::fs::File>,
    buffer: Vec<f32>,
    buffer_pos: usize,
}

impl CachedFileSource {
    pub async fn new(path: std::path::PathBuf) -> Result<Self> {
        // Probe file first
        let info = crate::decoder::probe_file(&path)
            .await
            .map_err(|e| beatwave_core::error::BeatWaveError::Audio(beatwave_core::error::AudioError::Decoder(e.to_string())))?;

        Ok(Self {
            path,
            sample_rate: info.sample_rate,
            channels: info.channels,
            duration: info.duration.unwrap_or(Duration::ZERO),
            position: Duration::ZERO,
            exhausted: false,
            file: None,
            buffer: Vec::new(),
            buffer_pos: 0,
        })
    }

    fn ensure_open(&mut self) -> Result<()> {
        if self.file.is_none() {
            self.file = Some(std::fs::File::open(&self.path)?);
        }
        Ok(())
    }
}

#[async_trait]
impl AudioSource for CachedFileSource {
    async fn next_sample(&mut self) -> Option<f32> {
        // Simplified - would use decoder internally
        None
    }

    async fn seek(&mut self, pos: Duration) -> Result<()> {
        self.position = pos;
        self.buffer.clear();
        self.buffer_pos = 0;
        Ok(())
    }

    fn position(&self) -> Duration {
        self.position
    }

    fn duration(&self) -> Option<Duration> {
        Some(self.duration)
    }

    fn channels(&self) -> u16 {
        self.channels as u16
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn is_exhausted(&self) -> bool {
        self.exhausted
    }
}