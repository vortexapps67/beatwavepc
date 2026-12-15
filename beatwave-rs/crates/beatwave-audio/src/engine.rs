//! Audio engine - main playback coordinator

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::Result;
use beatwave_core::model::{PlaybackState, Track};
use crossbeam_channel::{unbounded, Receiver, Sender};
use beatwave_core::traits::AudioSource;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};
use rodio::{OutputStream, Sink};

use crate::commands::{AudioCommand, AudioResponse, PlaybackSnapshot};
use crate::crossfade::{CrossfadeController, CrossfadeProcessor};
use crate::decoder::SymphoniaDecoder;
use crate::dsp::{MultiBandEq, BiquadCoeffs, BiquadState};
use crate::eq::Equalizer;
use crate::source::{EqSource, SpeedSource, SymphoniaSource};

/// Main audio engine
pub struct AudioEngine {
    command_tx: Sender<AudioCommand>,
    response_rx: Receiver<AudioResponse>,
    snapshot: Arc<Mutex<PlaybackSnapshot>>,
    eq: Arc<Mutex<Equalizer>>,
    crossfade_controller: Arc<Mutex<CrossfadeController>>,
    sample_rate: u32,
    channels: usize,
}

impl AudioEngine {
    /// Create a new audio engine
    pub fn new() -> Result<Self> {
        let (cmd_tx, cmd_rx) = unbounded();
        let (resp_tx, resp_rx) = unbounded();

        let snapshot = Arc::new(Mutex::new(PlaybackSnapshot::default()));
        let eq = Arc::new(Mutex::new(Equalizer::new(48000.0, 2)));
        let crossfade_controller = Arc::new(Mutex::new(CrossfadeController::new(48000.0, 2)));

        let snapshot_clone = snapshot.clone();
        let eq_clone = eq.clone();
        let crossfade_clone = crossfade_controller.clone();

        // Spawn audio thread
        thread::Builder::new()
            .name("beatwave-audio".into())
            .spawn(move || {
                run_audio_thread(
                    cmd_rx,
                    resp_tx,
                    snapshot_clone,
                    eq_clone,
                    crossfade_clone,
                );
            })?;

        Ok(Self {
            command_tx: cmd_tx,
            response_rx: resp_rx,
            snapshot,
            eq,
            crossfade_controller,
            sample_rate: 48000,
            channels: 2,
        })
    }

    /// Send a command to the audio engine
    pub fn send(&self, cmd: AudioCommand) {
        let _ = self.command_tx.send(cmd);
    }

    /// Get current playback snapshot
    pub fn snapshot(&self) -> PlaybackSnapshot {
        self.snapshot.lock().unwrap().clone()
    }

    /// Set EQ band gain
    pub fn set_eq_band(&self, band: usize, db: f32) {
        if let Ok(mut eq) = self.eq.lock() {
            eq.set_band(band, db);
        }
    }

    /// Set all EQ gains
    pub fn set_eq_gains(&self, gains: [f32; 10]) {
        if let Ok(mut eq) = self.eq.lock() {
            eq.set_gains(gains);
        }
    }

    /// Enable/disable EQ
    pub fn set_eq_enabled(&self, enabled: bool) {
        if let Ok(mut eq) = self.eq.lock() {
            eq.set_enabled(enabled);
        }
    }

    /// Get current EQ gains
    pub fn eq_gains(&self) -> [f32; 10] {
        self.eq.lock().unwrap().gains()
    }

    /// Try to receive a response (non-blocking)
    pub fn try_recv_response(&self) -> Option<AudioResponse> {
        self.response_rx.try_recv().ok()
    }
}

/// Audio thread state
struct AudioThreadState {
    // Current track source
    current_source: Option<Box<dyn AudioSource + Send>>,

    // Next track source (for crossfade)
    next_source: Option<Box<dyn AudioSource + Send>>,

    // CPAL stream
    stream: Option<cpal::Stream>,

    // Output stream handle
    _output_stream: Option<OutputStream>,

    // Sink for rodio fallback
    sink: Option<Sink>,

    // Current track
    current_track: Option<Track>,

    // Next track (queued)
    next_track: Option<Track>,

    // Playback state
    state: PlaybackState,

    // Volume (0.0 - 1.0)
    volume: f32,

    // Speed (0.5 - 2.0)
    speed: f32,

    // Position
    position: Duration,

    // Duration
    duration: Duration,

    // Crossfade processor
    crossfade_processor: CrossfadeProcessor,

    // Crossfade controller
    crossfade_controller: Arc<Mutex<CrossfadeController>>,

    // EQ
    eq: Arc<Mutex<Equalizer>>,

    // Snapshot
    snapshot: Arc<Mutex<PlaybackSnapshot>>,

    // Response sender
    response_tx: Sender<AudioResponse>,

    // Sample rate
    sample_rate: u32,

    // Channels
    channels: usize,

    // Buffer for mixing
    mix_buffer_out: Vec<f32>,
    mix_buffer_in: Vec<f32>,

    // Last update time
    last_update: Instant,
}

fn run_audio_thread(
    cmd_rx: Receiver<AudioCommand>,
    resp_tx: Sender<AudioResponse>,
    snapshot: Arc<Mutex<PlaybackSnapshot>>,
    eq: Arc<Mutex<Equalizer>>,
    crossfade_controller: Arc<Mutex<CrossfadeController>>,
) {
    let mut state = AudioThreadState {
        current_source: None,
        next_source: None,
        stream: None,
        _output_stream: None,
        sink: None,
        current_track: None,
        next_track: None,
        state: PlaybackState::Stopped,
        volume: 0.85,
        speed: 1.0,
        position: Duration::ZERO,
        duration: Duration::ZERO,
        crossfade_processor: CrossfadeProcessor::new(48000.0, 2),
        crossfade_controller,
        eq,
        snapshot,
        response_tx: resp_tx,
        sample_rate: 48000,
        channels: 2,
        mix_buffer_out: vec![0.0; 4096],
        mix_buffer_in: vec![0.0; 4096],
        last_update: Instant::now(),
    };

    // Initialize CPAL output
    if let Err(e) = init_output(&mut state) {
        eprintln!("Failed to initialize audio output: {}", e);
        let _ = state.response_tx.send(AudioResponse::Error(e.to_string()));
        return;
    }

    // Main loop
    loop {
        // Process commands
        while let Ok(cmd) = cmd_rx.try_recv() {
            handle_command(&mut state, cmd);
        }

        // Process audio if playing
        if state.state == PlaybackState::Playing {
            process_audio(&mut state);
        }

        // Update snapshot
        update_snapshot(&mut state);

        // Small sleep to prevent busy loop
        thread::sleep(Duration::from_millis(10));
    }
}

fn init_output(state: &mut AudioThreadState) -> Result<()> {
    let host = cpal::default_host();
    let device = host.default_output_device()
        .ok_or_else(|| anyhow::anyhow!("No output device available"))?;

    let config = device.default_output_config()?;
    state.sample_rate = config.sample_rate().0;
    state.channels = config.channels() as usize;

    // Update EQ and crossfade with actual sample rate
    if let Ok(mut eq) = state.eq.lock() {
        *eq = crate::eq::Equalizer::new(state.sample_rate as f32, state.channels);
    }

    state.crossfade_processor = CrossfadeProcessor::new(state.sample_rate as f32, state.channels);

    if let Ok(mut cc) = state.crossfade_controller.lock() {
        *cc = CrossfadeController::new(state.sample_rate as f32, state.channels);
    }

    // Resize mix buffers
    let buffer_size = (state.sample_rate as usize / 100).max(512); // 10ms buffer
    state.mix_buffer_out.resize(buffer_size * state.channels, 0.0);
    state.mix_buffer_in.resize(buffer_size * state.channels, 0.0);

    // Build stream
    let err_fn = |err| eprintln!("Audio stream error: {}", err);

    let stream = match config.sample_format() {
        SampleFormat::F32 => build_stream::<f32>(&device, &config.into(), state, err_fn),
        SampleFormat::I16 => build_stream::<i16>(&device, &config.into(), state, err_fn),
        SampleFormat::U16 => build_stream::<u16>(&device, &config.into(), state, err_fn),
        _ => return Err(anyhow::anyhow!("Unsupported sample format")),
    }?;

    stream.play()?;
    state.stream = Some(stream);

    Ok(())
}

fn build_stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    state: &mut AudioThreadState,
    err_fn: impl Fn(cpal::StreamError) + Send + 'static,
) -> Result<cpal::Stream>
where
    T: cpal::Sample + cpal::SizedSample + Send + 'static,
{
    let channels = config.channels as usize;
    let sample_rate = config.sample_rate.0 as f32;

    // We need to move state into the closure, but we can't move the whole struct
    // Use a simpler approach with rodio for now
    // TODO: Implement proper CPAL callback with shared state

    // For now, use rodio as fallback
    let (_stream, handle) = OutputStream::try_default()?;
    state._output_stream = Some(_stream);
    state.sink = Some(Sink::try_new(&handle)?);

    // Create a dummy stream that we won't actually use
    // The real audio processing happens in process_audio()
    let stream = device.build_output_stream(
        config,
        move |_data: &mut [T], _: &cpal::OutputCallbackInfo| {
            // Actual processing in process_audio()
        },
        err_fn,
        None,
    )?;

    Ok(stream)
}

fn handle_command(state: &mut AudioThreadState, cmd: AudioCommand) {
    use AudioCommand::*;

    match cmd {
        Play(track) => {
            play_track(state, track);
        }
        Pause => {
            if state.state == PlaybackState::Playing {
                state.state = PlaybackState::Paused;
                if let Some(sink) = &state.sink {
                    sink.pause();
                }
                let _ = state.response_tx.send(AudioResponse::Paused);
            }
        }
        Resume => {
            if state.state == PlaybackState::Paused {
                state.state = PlaybackState::Playing;
                if let Some(sink) = &state.sink {
                    sink.play();
                }
                let _ = state.response_tx.send(AudioResponse::Resumed);
            }
        }
        Stop => {
            state.state = PlaybackState::Stopped;
            state.current_source = None;
            state.next_source = None;
            state.current_track = None;
            state.next_track = None;
            state.position = Duration::ZERO;
            if let Some(sink) = &state.sink {
                sink.stop();
            }
            let _ = state.response_tx.send(AudioResponse::Stopped);
        }
        Seek(pos) => {
            if let Some(source) = &mut state.current_source {
                let _ = source.seek(pos);
                state.position = pos;
            }
            if let Some(sink) = &state.sink {
                let _ = sink.try_seek(pos);
            }
        }
        SetVolume(v) => {
            state.volume = v.clamp(0.0, 1.0);
            if let Some(sink) = &state.sink {
                sink.set_volume(state.volume);
            }
            let _ = state.response_tx.send(AudioResponse::VolumeChanged(state.volume));
        }
        SetSpeed(s) => {
            state.speed = s.clamp(0.5, 2.0);
            if let Some(sink) = &state.sink {
                sink.set_speed(state.speed);
            }
            if let Some(source) = &mut state.current_source {
                // Would need SpeedSource wrapper
            }
            let _ = state.response_tx.send(AudioResponse::SpeedChanged(state.speed));
        }
        SetEqBand(band, db) => {
            if let Ok(mut eq) = state.eq.lock() {
                eq.set_band(band, db);
            }
        }
        SetEqGains(gains) => {
            if let Ok(mut eq) = state.eq.lock() {
                eq.set_gains(gains);
            }
        }
        SetEqEnabled(enabled) => {
            if let Ok(mut eq) = state.eq.lock() {
                eq.set_enabled(enabled);
            }
        }
        SetCrossfadeMode(mode) => {
            // Update crossfade controller
        }
        SetCrossfadeDuration(dur) => {
            // Update crossfade controller
        }
        PrepareNext(track) => {
            prepare_next_track(state, track);
        }
        CrossfadeNow => {
            trigger_crossfade(state);
        }
        ClearQueue => {
            state.next_track = None;
            state.next_source = None;
        }
        Shutdown => {
            // Stop everything
            let _ = state.response_tx.send(AudioResponse::Stopped);
            std::process::exit(0);
        }
    }
}

fn play_track(state: &mut AudioThreadState, track: Track) {
    state.state = PlaybackState::Buffering;
    let _ = state.response_tx.send(AudioResponse::Buffering);

    // Decode track in background (simplified - would use tokio)
    let decoder = SymphoniaDecoder::new();

    // For now, create a source directly
    // In real implementation, this would be async
    let path = match &track.source {
        beatwave_core::model::TrackSource::Local { path } => path.clone(),
        beatwave_core::model::TrackSource::Online { stream_url, .. } => PathBuf::from(stream_url),
    };
    match std::fs::File::open(&path) {
        Ok(file) => {
            let mss = symphonia::core::io::MediaSourceStream::new(Box::new(file), Default::default());

            let hint = symphonia::core::probe::Hint::new();
            let probed = symphonia::default::get_probe().format(
                &hint,
                mss,
                &symphonia::core::formats::FormatOptions::default(),
                &symphonia::core::meta::MetadataOptions::default(),
            );

            if let Ok(probed) = probed {
                let mut format = probed.format;
                let track_id = format.tracks().first().map(|t| t.id).unwrap_or(0);

                let decoder = symphonia::default::get_codecs().make(
                    &format.tracks()[0].codec_params,
                    &symphonia::core::codecs::DecoderOptions::default(),
                );

                if let Ok(decoder) = decoder {
                    let sample_rate = format.tracks()[0].codec_params.sample_rate.unwrap_or(44100);
                    let channels = format.tracks()[0].codec_params.channels
                        .map(|c| c.count()).unwrap_or(2);
                    let duration = format.tracks()[0].codec_params.n_frames.map(|f| {
                        Duration::from_secs_f64(f as f64 / sample_rate as f64)
                    });

                    let source = SymphoniaSource::new(
                        format,
                        decoder,
                        track_id,
                        sample_rate,
                        channels,
                        duration,
                    );

                    // Wrap with EQ
                    let eq_source = EqSource::new(source, state.sample_rate as f32, state.channels);

                    state.current_source = Some(Box::new(eq_source));
                    state.current_track = Some(track.clone());
                    state.duration = duration.unwrap_or(Duration::ZERO);
                    state.position = Duration::ZERO;
                    state.state = PlaybackState::Playing;

                    // Start playback via rodio sink
                    if let Some(sink) = &state.sink {
                        sink.play();
                    }

                    let _ = state.response_tx.send(AudioResponse::Started {
                        track_id: track.key().as_str().to_string(),
                        duration: state.duration,
                    });

                    return;
                }
            }
        }
        Err(e) => {
            let _ = state.response_tx.send(AudioResponse::Error(e.to_string()));
        }
    }

    state.state = PlaybackState::Stopped;
    let _ = state.response_tx.send(AudioResponse::Error("Failed to play track".into()));
}

fn prepare_next_track(state: &mut AudioThreadState, track: Track) {
    // Similar to play_track but for next track
    state.next_track = Some(track);
    // Would decode and prepare source
}

fn trigger_crossfade(state: &mut AudioThreadState) {
    if state.next_source.is_some() && state.current_source.is_some() {
        if let Some(plan) = state.crossfade_controller.lock().ok().and_then(|cc| cc.plan().cloned()) {
            state.crossfade_processor.configure(&plan);
            // Swap sources after crossfade
        }
    }
}

fn process_audio(state: &mut AudioThreadState) {
    // Generate audio samples
    let buffer_size = state.mix_buffer_out.len() / state.channels;

    // Fill output buffer from current source
    for i in 0..buffer_size {
        for ch in 0..state.channels {
            let idx = i * state.channels + ch;
            state.mix_buffer_out[idx] = state.current_source
                .as_mut()
                .and_then(|s| futures::executor::block_on(s.next_sample()))
                .unwrap_or(0.0);
        }
    }

    // Apply EQ
    if let Ok(mut eq) = state.eq.lock() {
        eq.process(&mut state.mix_buffer_out);
    }

    // Apply crossfade if active
    let crossfade_active = {
        let mut cc = state.crossfade_controller.lock().unwrap();
        if cc.is_active() {
            cc.update_positions(state.position.as_secs_f64(), 0.0);
            true
        } else {
            false
        }
    };

    if crossfade_active && state.next_source.is_some() {
        // Fill incoming buffer
        for i in 0..buffer_size {
            for ch in 0..state.channels {
                let idx = i * state.channels + ch;
                state.mix_buffer_in[idx] = state.next_source
                    .as_mut()
                    .and_then(|s| futures::executor::block_on(s.next_sample()))
                    .unwrap_or(0.0);
            }
        }

        // Process crossfade
        let dt = buffer_size as f32 / state.sample_rate as f32;
        let complete = state.crossfade_processor.process(
            &mut state.mix_buffer_out,
            &mut state.mix_buffer_in,
        );

        if complete {
            // Crossfade done, swap sources
            state.current_source = state.next_source.take();
            state.current_track = state.next_track.take();
            state.crossfade_processor.reset();
            let _ = state.crossfade_controller.lock().unwrap().reset();
        }
    }

    // Apply volume
    for sample in &mut state.mix_buffer_out {
        *sample *= state.volume;
    }

    // Send to output (via rodio sink for now)
    if let Some(sink) = &state.sink {
        // Convert to i16 for rodio
        let samples_i16: Vec<i16> = state.mix_buffer_out
            .iter()
            .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)
            .collect();

        // rodio doesn't support direct buffer writing easily
        // This is a simplified approach - real implementation would use CPAL callback
    }

    // Update position
    state.position += Duration::from_secs_f32(buffer_size as f32 / state.sample_rate as f32);
}

fn update_snapshot(state: &mut AudioThreadState) {
    let mut snapshot = state.snapshot.lock().unwrap();
    snapshot.state = state.state;
    snapshot.position = state.position;
    snapshot.duration = state.duration;
    snapshot.volume = state.volume;
    snapshot.speed = state.speed;
    snapshot.current_track = state.current_track.clone();
    snapshot.next_track = state.next_track.clone();
    snapshot.crossfade_active = state.crossfade_controller.lock().unwrap().is_active();
    snapshot.crossfade_progress = state.crossfade_processor.progress();
    snapshot.eq_gains = state.eq.lock().unwrap().gains();
    snapshot.eq_enabled = state.eq.lock().unwrap().is_enabled();
}