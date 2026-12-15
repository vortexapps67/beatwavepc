use std::time::Duration;

use beatwave_core::model::{PlaybackState, Track};

#[derive(Debug, Clone)]
pub enum AudioCommand {
    Play(Track),
    Pause,
    Resume,
    Stop,
    Seek(Duration),
    SetVolume(f32),
    SetSpeed(f32),
    SetEqBand(usize, f32),
    SetEqGains([f32; 10]),
    SetEqEnabled(bool),
    SetCrossfadeMode(u8),
    SetCrossfadeDuration(Duration),
    PrepareNext(Track),
    CrossfadeNow,
    ClearQueue,
    Shutdown,
}

#[derive(Debug, Clone)]
pub enum AudioResponse {
    Buffering,
    Started { track_id: String, duration: Duration },
    Playing,
    Paused,
    Resumed,
    Stopped,
    VolumeChanged(f32),
    SpeedChanged(f32),
    Error(String),
}

#[derive(Debug, Clone)]
pub struct PlaybackSnapshot {
    pub state: PlaybackState,
    pub position: Duration,
    pub duration: Duration,
    pub volume: f32,
    pub speed: f32,
    pub current_track: Option<Track>,
    pub next_track: Option<Track>,
    pub crossfade_active: bool,
    pub crossfade_progress: f32,
    pub eq_gains: [f32; 10],
    pub eq_enabled: bool,
}

impl Default for PlaybackSnapshot {
    fn default() -> Self {
        Self {
            state: PlaybackState::Stopped,
            position: Duration::ZERO,
            duration: Duration::ZERO,
            volume: 0.85,
            speed: 1.0,
            current_track: None,
            next_track: None,
            crossfade_active: false,
            crossfade_progress: 0.0,
            eq_gains: [0.0; 10],
            eq_enabled: false,
        }
    }
}
