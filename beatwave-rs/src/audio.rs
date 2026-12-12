use rodio::{Decoder, OutputStream, Sink};
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub enum AudioCommand {
    Play(PathBuf),
    Pause,
    Resume,
    Stop,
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
}

impl AudioEngine {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<AudioCommand>();
        let snapshot = Arc::new(Mutex::new(PlaybackSnapshot::default()));
        let snap_clone = Arc::clone(&snapshot);

        thread::Builder::new()
            .name("beatwave-audio".into())
            .spawn(move || audio_thread(rx, snap_clone))
            .expect("failed to spawn audio thread");

        Self { tx, snapshot }
    }

    pub fn send(&self, cmd: AudioCommand) {
        let _ = self.tx.send(cmd);
    }

    pub fn snapshot(&self) -> PlaybackSnapshot {
        self.snapshot
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }
}

fn audio_thread(rx: Receiver<AudioCommand>, snapshot: Arc<Mutex<PlaybackSnapshot>>) {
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
                                    new_sink.set_volume(volume);
                                    new_sink.set_speed(speed);
                                    new_sink.append(source);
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
                AudioCommand::Stop => {
                    if let Some(old) = sink.take() {
                        old.stop();
                    }
                    elapsed_base = Duration::ZERO;
                    play_started_at = None;
                    if let Ok(mut s) = snapshot.lock() {
                        s.is_playing = false;
                        s.is_paused = false;
                        s.position = Duration::ZERO;
                        s.finished = false;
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
