use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::{Decoder, OutputStream, Sink, Source};
use std::f32::consts::PI;
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const EQ_BANDS: [f32; 10] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

pub const EQ_LABELS: [&str; 10] = [
    "31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];

#[derive(Debug, Clone)]
pub enum AudioCommand {
    Play(PathBuf),
    Pause,
    Resume,
    Seek(Duration),
    SetVolume(f32),
    SetSpeed(f32),
}

#[derive(Debug, Clone, Default)]
pub struct PlaybackSnapshot {
    pub is_playing: bool,
    pub is_paused: bool,
    pub position: Duration,
    pub finished: bool,
    pub error: Option<String>,
}

pub struct AudioEngine {
    tx: Sender<AudioCommand>,
    snapshot: Arc<Mutex<PlaybackSnapshot>>,
    eq_millibels: Arc<[AtomicI32; 10]>,
}

impl AudioEngine {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<AudioCommand>();
        let snapshot = Arc::new(Mutex::new(PlaybackSnapshot::default()));
        let eq_millibels = Arc::new(std::array::from_fn(|_| AtomicI32::new(0)));

        let snap_clone = Arc::clone(&snapshot);
        let eq_clone = Arc::clone(&eq_millibels);

        thread::Builder::new()
            .name("beatwave-audio".into())
            .spawn(move || audio_thread(rx, snap_clone, eq_clone))
            .expect("failed to spawn audio thread");

        Self {
            tx,
            snapshot,
            eq_millibels,
        }
    }

    pub fn send(&self, cmd: AudioCommand) {
        let _ = self.tx.send(cmd);
    }

    pub fn set_eq_band(&self, band: usize, db: f32) {
        if let Some(slot) = self.eq_millibels.get(band) {
            let mb = (db.clamp(-12.0, 12.0) * 100.0) as i32;
            slot.store(mb, Ordering::Relaxed);
        }
    }

    pub fn snapshot(&self) -> PlaybackSnapshot {
        self.snapshot
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }
}

pub fn list_output_devices() -> Vec<String> {
    let host = rodio::cpal::default_host();
    let Ok(devices) = host.output_devices() else {
        return vec!["Default Output".to_string()];
    };
    let names: Vec<String> = devices.filter_map(|d| d.name().ok()).collect();
    if names.is_empty() {
        vec!["Default Output".to_string()]
    } else {
        names
    }
}

#[derive(Clone, Copy, Default)]
struct BiquadState {
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

#[derive(Clone, Copy)]
struct BiquadCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl BiquadCoeffs {
    fn peaking(freq: f32, sample_rate: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 0.05 {
            return Self {
                b0: 1.0,
                b1: 0.0,
                b2: 0.0,
                a1: 0.0,
                a2: 0.0,
            };
        }
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * (freq.min(sample_rate * 0.45) / sample_rate);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * 1.414);

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    #[inline]
    fn process(&self, s: &mut BiquadState, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * s.x1 + self.b2 * s.x2 - self.a1 * s.y1 - self.a2 * s.y2;
        s.x2 = s.x1;
        s.x1 = x;
        s.y2 = s.y1;
        s.y1 = y;
        y
    }
}

struct EqSource<S> {
    inner: S,
    eq_millibels: Arc<[AtomicI32; 10]>,
    cached_mb: [i32; 10],
    coeffs: [BiquadCoeffs; 10],
    states: Vec<[BiquadState; 10]>,
    channel_idx: usize,
    channels: usize,
    sample_rate: f32,
}

impl<S> EqSource<S>
where
    S: Source<Item = f32>,
{
    fn new(inner: S, eq_millibels: Arc<[AtomicI32; 10]>) -> Self {
        let channels = (inner.channels() as usize).max(1);
        let sample_rate = inner.sample_rate() as f32;
        let cached_mb = [0; 10];
        let coeffs = std::array::from_fn(|i| BiquadCoeffs::peaking(EQ_BANDS[i], sample_rate, 0.0));
        let states = vec![[BiquadState::default(); 10]; channels];
        Self {
            inner,
            eq_millibels,
            cached_mb,
            coeffs,
            states,
            channel_idx: 0,
            channels,
            sample_rate,
        }
    }
}

impl<S> Iterator for EqSource<S>
where
    S: Source<Item = f32>,
{
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let mut sample = self.inner.next()?;
        let ch = self.channel_idx;
        self.channel_idx = (self.channel_idx + 1) % self.channels;

        if ch == 0 {
            for i in 0..10 {
                let mb = self.eq_millibels[i].load(Ordering::Relaxed);
                if mb != self.cached_mb[i] {
                    self.cached_mb[i] = mb;
                    self.coeffs[i] =
                        BiquadCoeffs::peaking(EQ_BANDS[i], self.sample_rate, mb as f32 / 100.0);
                }
            }
        }

        if let Some(ch_states) = self.states.get_mut(ch) {
            for i in 0..10 {
                if self.cached_mb[i] != 0 {
                    sample = self.coeffs[i].process(&mut ch_states[i], sample);
                }
            }
        }
        Some(sample.clamp(-1.0, 1.0))
    }
}

impl<S> Source for EqSource<S>
where
    S: Source<Item = f32>,
{
    fn current_frame_len(&self) -> Option<usize> {
        self.inner.current_frame_len()
    }
    fn channels(&self) -> u16 {
        self.inner.channels()
    }
    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        for ch in &mut self.states {
            *ch = [BiquadState::default(); 10];
        }
        self.inner.try_seek(pos)
    }
}

fn audio_thread(
    rx: Receiver<AudioCommand>,
    snapshot: Arc<Mutex<PlaybackSnapshot>>,
    eq_millibels: Arc<[AtomicI32; 10]>,
) {
    let mut stream_handle = OutputStream::try_default().ok();
    let mut sink: Option<Sink> = None;
    let mut volume: f32 = 0.85;
    let mut speed: f32 = 1.0;

    let mut elapsed_base = Duration::ZERO;
    let mut play_started_at: Option<Instant> = None;

    loop {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                AudioCommand::Play(path) => {
                    if let Some(old) = sink.take() {
                        old.stop();
                    }
                    elapsed_base = Duration::ZERO;
                    play_started_at = None;

                    if stream_handle.is_none() {
                        stream_handle = OutputStream::try_default().ok();
                    }

                    if let Some((_, handle)) = stream_handle.as_ref() {
                        match File::open(&path)
                            .map(BufReader::new)
                            .map_err(|e| e.to_string())
                            .and_then(|r| Decoder::new(r).map_err(|e| e.to_string()))
                        {
                            Ok(source) => match Sink::try_new(handle) {
                                Ok(new_sink) => {
                                    let eq_src = EqSource::new(
                                        source.convert_samples::<f32>(),
                                        Arc::clone(&eq_millibels),
                                    );
                                    new_sink.set_volume(volume);
                                    new_sink.set_speed(speed);
                                    new_sink.append(eq_src);
                                    new_sink.play();
                                    play_started_at = Some(Instant::now());
                                    sink = Some(new_sink);
                                    if let Ok(mut s) = snapshot.lock() {
                                        s.is_playing = true;
                                        s.is_paused = false;
                                        s.position = Duration::ZERO;
                                        s.finished = false;
                                        s.error = None;
                                    }
                                }
                                Err(e) => {
                                    if let Ok(mut s) = snapshot.lock() {
                                        s.error = Some(format!("Audio sink error: {e}"));
                                    }
                                }
                            },
                            Err(e) => {
                                if let Ok(mut s) = snapshot.lock() {
                                    s.error = Some(format!("Decode error: {e}"));
                                }
                            }
                        }
                    } else if let Ok(mut s) = snapshot.lock() {
                        s.error = Some("No audio output device available".into());
                    }
                }
                AudioCommand::Pause => {
                    if let Some(ref s_ref) = sink {
                        s_ref.pause();
                        if let Some(started) = play_started_at.take() {
                            elapsed_base += started.elapsed().mul_f32(speed);
                        }
                        if let Ok(mut s) = snapshot.lock() {
                            s.is_playing = false;
                            s.is_paused = true;
                        }
                    }
                }
                AudioCommand::Resume => {
                    if let Some(ref s_ref) = sink {
                        s_ref.play();
                        play_started_at = Some(Instant::now());
                        if let Ok(mut s) = snapshot.lock() {
                            s.is_playing = true;
                            s.is_paused = false;
                        }
                    }
                }
                AudioCommand::Seek(pos) => {
                    if let Some(ref s_ref) = sink {
                        if s_ref.try_seek(pos).is_ok() {
                            elapsed_base = pos;
                            if !s_ref.is_paused() {
                                play_started_at = Some(Instant::now());
                            }
                            if let Ok(mut s) = snapshot.lock() {
                                s.position = pos;
                            }
                        }
                    }
                }
                AudioCommand::SetVolume(v) => {
                    volume = v.clamp(0.0, 1.0);
                    if let Some(ref s_ref) = sink {
                        s_ref.set_volume(volume);
                    }
                }
                AudioCommand::SetSpeed(sp) => {
                    if let Some(started) = play_started_at {
                        elapsed_base += started.elapsed().mul_f32(speed);
                        play_started_at = Some(Instant::now());
                    }
                    speed = sp.clamp(0.5, 2.0);
                    if let Some(ref s_ref) = sink {
                        s_ref.set_speed(speed);
                    }
                }
            }
        }

        if let Some(ref s_ref) = sink {
            let current_pos = match play_started_at {
                Some(started) => elapsed_base + started.elapsed().mul_f32(speed),
                None => elapsed_base,
            };
            let empty = s_ref.empty();
            if let Ok(mut s) = snapshot.lock() {
                s.position = current_pos;
                if empty && s.is_playing {
                    s.is_playing = false;
                    s.finished = true;
                }
            }
        }

        thread::sleep(Duration::from_millis(33));
    }
}
