//! BeatWave PC — Main Application Logic

use beatwave_core::config::AppConfig;
use beatwave_core::model::{PlaybackState, Track, TrackKey};
use beatwave_core::traits::EventBus;
use beatwave_audio::AudioEngine;
use beatwave_stream::StreamResolver;
use iced::{
    widget::{button, column, container, row, text},
    Element, Length, Task, Theme,
};
use std::sync::Arc;
use tracing::{info, warn};

/// Main application state
pub struct BeatWaveApp {
    config: AppConfig,
    audio_engine: AudioEngine,
    stream_resolver: Option<Arc<StreamResolver>>,
    current_track: Option<Track>,
    queue: Vec<Track>,
    queue_index: Option<usize>,
    playback_state: PlaybackState,
    volume: f32,
    position: std::time::Duration,
    duration: std::time::Duration,
}

#[derive(Debug, Clone)]
pub enum Message {
    // Playback controls
    PlayPause,
    NextTrack,
    PreviousTrack,
    Seek(f32),
    VolumeChanged(f32),

    // Navigation
    SwitchTab(Tab),

    // Track selection
    PlayTrack(Track),
    QueueTracks(Vec<Track>, usize),

    // Lifecycle
    Tick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Home,
    Search,
    Library,
    NowPlaying,
    Equalizer,
    Queue,
    Settings,
}

impl BeatWaveApp {
    pub fn new() -> (Self, Task<Message>) {
        let config = AppConfig::load().unwrap_or_default();
        let audio_engine = AudioEngine::new().expect("Failed to create audio engine");

        let app = Self {
            config,
            audio_engine,
            stream_resolver: None,
            current_track: None,
            queue: Vec::new(),
            queue_index: None,
            playback_state: PlaybackState::Stopped,
            volume: 0.85,
            position: std::time::Duration::ZERO,
            duration: std::time::Duration::ZERO,
        };

        let init_cmd = Task::perform(async {}, |_| Message::Tick);

        (app, init_cmd)
    }

    pub fn title(&self) -> String {
        if let Some(track) = &self.current_track {
            format!("{} — {} | BeatWave PC", track.title, track.artist)
        } else {
            "BeatWave PC".to_string()
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::PlayPause => {
                let snapshot = self.audio_engine.snapshot();
                match snapshot.state {
                    PlaybackState::Playing => {
                        self.audio_engine.send(beatwave_audio::AudioCommand::Pause);
                    }
                    PlaybackState::Paused => {
                        self.audio_engine.send(beatwave_audio::AudioCommand::Resume);
                    }
                    _ => {
                        if !self.queue.is_empty() {
                            let idx = self.queue_index.unwrap_or(0);
                            if let Some(track) = self.queue.get(idx).cloned() {
                                self.audio_engine.send(beatwave_audio::AudioCommand::Play(track));
                            }
                        }
                    }
                }
            }
            Message::NextTrack => {
                if !self.queue.is_empty() {
                    let next = match self.queue_index {
                        Some(i) => (i + 1) % self.queue.len(),
                        None => 0,
                    };
                    self.queue_index = Some(next);
                    if let Some(track) = self.queue.get(next).cloned() {
                        self.audio_engine.send(beatwave_audio::AudioCommand::Play(track));
                    }
                }
            }
            Message::PreviousTrack => {
                if !self.queue.is_empty() {
                    let prev = match self.queue_index {
                        Some(0) | None => self.queue.len() - 1,
                        Some(i) => i - 1,
                    };
                    self.queue_index = Some(prev);
                    if let Some(track) = self.queue.get(prev).cloned() {
                        self.audio_engine.send(beatwave_audio::AudioCommand::Play(track));
                    }
                }
            }
            Message::Seek(pos) => {
                self.audio_engine.send(beatwave_audio::AudioCommand::Seek(
                    std::time::Duration::from_secs_f32(pos)
                ));
            }
            Message::VolumeChanged(v) => {
                self.volume = v;
                self.audio_engine.send(beatwave_audio::AudioCommand::SetVolume(v));
            }
            Message::SwitchTab(tab) => {
                // Handle tab switching
            }
            Message::PlayTrack(track) => {
                self.queue = vec![track.clone()];
                self.queue_index = Some(0);
                self.audio_engine.send(beatwave_audio::AudioCommand::Play(track));
            }
            Message::QueueTracks(tracks, idx) => {
                self.queue = tracks;
                self.queue_index = Some(idx);
                if let Some(track) = self.queue.get(idx).cloned() {
                    self.audio_engine.send(beatwave_audio::AudioCommand::Play(track));
                }
            }
            Message::Tick => {
                // Update UI from audio engine snapshot
                let snapshot = self.audio_engine.snapshot();
                self.playback_state = snapshot.state;
                self.position = snapshot.position;
                self.duration = snapshot.duration;
                self.current_track = snapshot.current_track;
            }
        }

        Task::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let sidebar = self.view_sidebar();
        let content = self.view_content();

        let layout = row![
            sidebar,
            container(content)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(20),
        ]
        .height(Length::Fill);

        let player_bar = self.view_player_bar();

        column![layout, player_bar].into()
    }

    pub fn subscription(&self) -> iced::Subscription<Message> {
        iced::time::every(std::time::Duration::from_millis(100))
            .map(|_| Message::Tick)
    }

    pub fn theme(&self) -> Theme {
        Theme::Dark
    }
}

impl BeatWaveApp {
    fn view_sidebar(&self) -> Element<'_, Message> {
        let nav_btn = |label: &'static str, tab: Tab| {
            button(text(label).size(15))
                .width(Length::Fill)
                .padding([10, 14])
                .on_press(Message::SwitchTab(tab))
        };

        container(
            column![
                text("BeatWave").size(22),
                text("Native Rust").size(12).color(iced::Color::from_rgb(0.6, 0.6, 0.7)),
                iced::widget::vertical_space().height(16),
                nav_btn("Home", Tab::Home),
                nav_btn("Search", Tab::Search),
                nav_btn("Library", Tab::Library),
                nav_btn("Now Playing", Tab::NowPlaying),
                nav_btn("Equalizer", Tab::Equalizer),
                nav_btn("Queue", Tab::Queue),
                nav_btn("Settings", Tab::Settings),
                iced::widget::vertical_space(),
            ]
            .spacing(6),
        )
        .width(215)
        .height(Length::Fill)
        .padding(16)
        .into()
    }

    fn view_content(&self) -> Element<'_, Message> {
        container(
            column![
                text("Welcome to BeatWave PC").size(24),
                text("Native Rust Music Player").size(16).color(iced::Color::from_rgb(0.6, 0.6, 0.7)),
            ]
            .spacing(8)
        )
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
    }

    fn view_player_bar(&self) -> Element<'_, Message> {
        let (title, artist) = self.current_track
            .as_ref()
            .map(|t| (t.title.as_str(), t.artist.as_str()))
            .unwrap_or(("Nothing playing", "Select a track"));

        let play_label = if self.playback_state == PlaybackState::Playing {
            "Pause"
        } else {
            "Play"
        };

        let controls = row![
            button(text("Prev").size(13))
                .padding([8, 12])
                .on_press(Message::PreviousTrack),
            button(text(play_label).size(14))
                .padding([8, 18])
                .on_press(Message::PlayPause),
            button(text("Next").size(13))
                .padding([8, 12])
                .on_press(Message::NextTrack),
        ]
        .spacing(8);

        let pos_secs = self.position.as_secs_f32();
        let max_secs = self.duration.as_secs_f32().max(1.0);
        let seek = iced::widget::slider(0.0..=max_secs, pos_secs, Message::Seek)
            .step(0.1)
            .width(Length::Fill);

        let time_display = row![
            text(format_duration(pos_secs as u64)).size(11),
            seek,
            text(format_duration(self.duration.as_secs())).size(11),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);

        let volume = row![
            text("Vol").size(12),
            iced::widget::slider(0.0..=1.0, self.volume, Message::VolumeChanged)
                .step(0.01)
                .width(90),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);

        container(
            row![
                column![
                    text(title).size(14),
                    text(artist).size(12).color(iced::Color::from_rgb(0.6, 0.6, 0.7)),
                ]
                .spacing(2)
                .width(Length::FillPortion(2)),
                column![controls, time_display]
                    .spacing(6)
                    .width(Length::FillPortion(3))
                    .align_x(iced::Alignment::Center),
                volume.width(Length::FillPortion(2)),
            ]
            .spacing(16)
            .align_y(iced::Alignment::Center),
        )
        .width(Length::Fill)
        .padding([12, 20])
        .into()
    }
}

fn format_duration(secs: u64) -> String {
    let m = secs / 60;
    let s = secs % 60;
    format!("{m}:{s:02}")
}