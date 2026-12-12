use crate::audio::{AudioCommand, AudioEngine, PlaybackSnapshot};
use crate::discord::DiscordRpc;
use crate::library::{
    extract_cover_art, format_duration, load_library, save_library, scan_folders, LibraryData,
    Playlist, Track,
};
use crate::lyrics::{active_lyric_index, load_embedded_lyrics, TrackLyrics};
use crate::theme::{
    accent_button_style, card_style, nav_button_style, player_bar_style, sidebar_style,
    track_row_style, ACCENT, BG_BASE, TEXT_MUTED, TEXT_PRIMARY,
};
use iced::keyboard;
use iced::widget::{
    button, column, container, horizontal_space, image, row, scrollable, slider, text, text_input,
    vertical_space,
};
use iced::{Alignment, Element, Length, Subscription, Task, Theme};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewTab {
    Library,
    NowPlaying,
    Playlists,
    Queue,
    Settings,
}

#[derive(Debug, Clone)]
pub enum Message {
    SwitchTab(ViewTab),
    SearchChanged(String),
    AddFolderPressed,
    FolderPicked(Option<PathBuf>),
    RescanLibrary,
    ScanFinished(Vec<Track>),
    PlayTrack(usize),
    TogglePlayPause,
    NextTrack,
    PrevTrack,
    SeekChanged(f32),
    VolumeChanged(f32),
    CycleSpeed,
    ToggleShuffle,
    ToggleRepeat,
    CreatePlaylistNameChanged(String),
    CreatePlaylist,
    ToggleDiscordRpc(bool),
    Tick,
    KeyPressed(keyboard::Key),
}

pub struct BeatWaveApp {
    audio: AudioEngine,
    discord: DiscordRpc,
    discord_enabled: bool,
    library: LibraryData,
    active_tab: ViewTab,
    search_query: String,
    current_index: Option<usize>,
    current_cover: Option<image::Handle>,
    current_lyrics: TrackLyrics,
    snapshot: PlaybackSnapshot,
    volume: f32,
    speed: f32,
    shuffle: bool,
    repeat: bool,
    is_scanning: bool,
    new_playlist_name: String,
}

impl BeatWaveApp {
    pub fn new() -> (Self, Task<Message>) {
        let library = load_library();
        let audio = AudioEngine::new();
        let app = Self {
            audio,
            discord: DiscordRpc::new(true),
            discord_enabled: true,
            library,
            active_tab: ViewTab::Library,
            search_query: String::new(),
            current_index: None,
            current_cover: None,
            current_lyrics: TrackLyrics::default(),
            snapshot: PlaybackSnapshot::default(),
            volume: 0.85,
            speed: 1.0,
            shuffle: false,
            repeat: false,
            is_scanning: false,
            new_playlist_name: String::new(),
        };
        (app, Task::none())
    }

    pub fn title(&self) -> String {
        if let Some(track) = self.current_track() {
            format!("{} — {} | BeatWave PC", track.title, track.artist)
        } else {
            "BeatWave PC".to_string()
        }
    }

    pub fn theme(&self) -> Theme {
        Theme::Dark
    }

    fn current_track(&self) -> Option<&Track> {
        self.current_index.and_then(|i| self.library.tracks.get(i))
    }

    fn play_index(&mut self, idx: usize) {
        if let Some(track) = self.library.tracks.get(idx).cloned() {
            self.current_index = Some(idx);
            self.current_cover = extract_cover_art(&track.path).map(image::Handle::from_bytes);
            self.current_lyrics = load_embedded_lyrics(&track.path);
            self.discord
                .update_now_playing(&track.title, &track.artist, track.duration_secs);
            self.audio.send(AudioCommand::Play(track.path));
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SwitchTab(tab) => {
                self.active_tab = tab;
            }
            Message::SearchChanged(q) => {
                self.search_query = q;
            }
            Message::AddFolderPressed => {
                return Task::perform(
                    async { rfd::FileDialog::new().pick_folder() },
                    Message::FolderPicked,
                );
            }
            Message::FolderPicked(Some(folder)) => {
                if !self.library.folders.contains(&folder) {
                    self.library.folders.push(folder);
                    save_library(&self.library);
                }
                return self.update(Message::RescanLibrary);
            }
            Message::FolderPicked(None) => {}
            Message::RescanLibrary => {
                if !self.is_scanning && !self.library.folders.is_empty() {
                    self.is_scanning = true;
                    let folders = self.library.folders.clone();
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || scan_folders(&folders))
                                .await
                                .unwrap_or_default()
                        },
                        Message::ScanFinished,
                    );
                }
            }
            Message::ScanFinished(tracks) => {
                self.is_scanning = false;
                self.library.tracks = tracks;
                save_library(&self.library);
            }
            Message::PlayTrack(idx) => {
                self.play_index(idx);
            }
            Message::TogglePlayPause => {
                if self.snapshot.is_playing {
                    self.audio.send(AudioCommand::Pause);
                } else if self.snapshot.is_paused {
                    self.audio.send(AudioCommand::Resume);
                } else if !self.library.tracks.is_empty() {
                    let idx = self.current_index.unwrap_or(0);
                    self.play_index(idx);
                }
            }
            Message::NextTrack => {
                let len = self.library.tracks.len();
                if len > 0 {
                    let next = match self.current_index {
                        Some(i) if self.shuffle => (i + 7) % len,
                        Some(i) => (i + 1) % len,
                        None => 0,
                    };
                    self.play_index(next);
                }
            }
            Message::PrevTrack => {
                let len = self.library.tracks.len();
                if len > 0 {
                    let prev = match self.current_index {
                        Some(0) | None => len - 1,
                        Some(i) => i - 1,
                    };
                    self.play_index(prev);
                }
            }
            Message::SeekChanged(secs) => {
                self.audio
                    .send(AudioCommand::Seek(Duration::from_secs_f32(secs)));
            }
            Message::VolumeChanged(v) => {
                self.volume = v;
                self.audio.send(AudioCommand::SetVolume(v));
            }
            Message::CycleSpeed => {
                self.speed = match self.speed {
                    s if (s - 1.0).abs() < 0.05 => 1.25,
                    s if (s - 1.25).abs() < 0.05 => 1.5,
                    s if (s - 1.5).abs() < 0.05 => 0.75,
                    _ => 1.0,
                };
                self.audio.send(AudioCommand::SetSpeed(self.speed));
            }
            Message::ToggleShuffle => {
                self.shuffle = !self.shuffle;
            }
            Message::ToggleRepeat => {
                self.repeat = !self.repeat;
            }
            Message::CreatePlaylistNameChanged(name) => {
                self.new_playlist_name = name;
            }
            Message::CreatePlaylist => {
                let trimmed = self.new_playlist_name.trim().to_string();
                if !trimmed.is_empty() {
                    self.library.playlists.push(Playlist {
                        name: trimmed,
                        track_paths: Vec::new(),
                    });
                    self.new_playlist_name.clear();
                    save_library(&self.library);
                }
            }
            Message::ToggleDiscordRpc(enabled) => {
                self.discord_enabled = enabled;
                self.discord.set_enabled(enabled);
            }
            Message::Tick => {
                self.snapshot = self.audio.snapshot();
                if self.snapshot.finished {
                    if self.repeat {
                        if let Some(idx) = self.current_index {
                            self.play_index(idx);
                        }
                    } else {
                        return self.update(Message::NextTrack);
                    }
                }
            }
            Message::KeyPressed(key) => match key {
                keyboard::Key::Named(keyboard::key::Named::Space) => {
                    return self.update(Message::TogglePlayPause);
                }
                keyboard::Key::Named(keyboard::key::Named::ArrowRight) => {
                    let target = self.snapshot.position.as_secs_f32() + 5.0;
                    self.audio
                        .send(AudioCommand::Seek(Duration::from_secs_f32(target)));
                }
                keyboard::Key::Named(keyboard::key::Named::ArrowLeft) => {
                    let target = (self.snapshot.position.as_secs_f32() - 5.0).max(0.0);
                    self.audio
                        .send(AudioCommand::Seek(Duration::from_secs_f32(target)));
                }
                keyboard::Key::Named(keyboard::key::Named::ArrowUp) => {
                    return self.update(Message::VolumeChanged((self.volume + 0.05).min(1.0)));
                }
                keyboard::Key::Named(keyboard::key::Named::ArrowDown) => {
                    return self.update(Message::VolumeChanged((self.volume - 0.05).max(0.0)));
                }
                _ => {}
            },
        }
        Task::none()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let tick = iced::time::every(Duration::from_millis(100)).map(|_| Message::Tick);
        let keys = keyboard::on_key_press(|key, _modifiers| Some(Message::KeyPressed(key)));
        Subscription::batch([tick, keys])
    }

    pub fn view(&self) -> Element<'_, Message> {
        let sidebar = self.view_sidebar();
        let main_content = match self.active_tab {
            ViewTab::Library => self.view_library(),
            ViewTab::NowPlaying => self.view_now_playing(),
            ViewTab::Playlists => self.view_playlists(),
            ViewTab::Queue => self.view_queue(),
            ViewTab::Settings => self.view_settings(),
        };

        let body = row![
            sidebar,
            container(main_content)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(20)
                .style(|_| container::Style {
                    background: Some(BG_BASE.into()),
                    ..Default::default()
                }),
        ]
        .height(Length::Fill);

        let player_bar = self.view_player_bar();

        column![body, player_bar].into()
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        let nav_btn = |label: &'static str, tab: ViewTab| {
            button(text(label).size(15))
                .width(Length::Fill)
                .padding([10, 14])
                .style(nav_button_style(self.active_tab == tab))
                .on_press(Message::SwitchTab(tab))
        };

        container(
            column![
                text("BeatWave").size(22).color(ACCENT),
                text("Native Rust").size(12).color(TEXT_MUTED),
                vertical_space().height(16),
                nav_btn("Library", ViewTab::Library),
                nav_btn("Now Playing", ViewTab::NowPlaying),
                nav_btn("Playlists", ViewTab::Playlists),
                nav_btn("Queue", ViewTab::Queue),
                nav_btn("Settings", ViewTab::Settings),
                vertical_space(),
                text(format!("{} tracks", self.library.tracks.len()))
                    .size(12)
                    .color(TEXT_MUTED),
            ]
            .spacing(6),
        )
        .width(210)
        .height(Length::Fill)
        .padding(16)
        .style(sidebar_style)
        .into()
    }

    fn view_library(&self) -> Element<'_, Message> {
        let header = row![
            text_input("Search tracks, artists, albums...", &self.search_query)
                .on_input(Message::SearchChanged)
                .padding(10)
                .width(Length::Fill),
            button(text("Add Folder").size(14))
                .padding([10, 16])
                .style(accent_button_style)
                .on_press(Message::AddFolderPressed),
            button(text(if self.is_scanning { "Scanning..." } else { "Rescan" }).size(14))
                .padding([10, 16])
                .on_press(Message::RescanLibrary),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let query = self.search_query.to_lowercase();
        let mut list = column![].spacing(4);

        if self.library.tracks.is_empty() {
            list = list.push(
                container(
                    column![
                        text("Your library is empty").size(18).color(TEXT_PRIMARY),
                        text("Click 'Add Folder' to scan your local music collection.")
                            .size(14)
                            .color(TEXT_MUTED),
                    ]
                    .spacing(6),
                )
                .padding(24)
                .style(card_style),
            );
        } else {
            for (idx, track) in self.library.tracks.iter().enumerate() {
                if !query.is_empty()
                    && !track.title.to_lowercase().contains(&query)
                    && !track.artist.to_lowercase().contains(&query)
                    && !track.album.to_lowercase().contains(&query)
                {
                    continue;
                }
                let is_active = self.current_index == Some(idx);
                let row_btn = button(
                    row![
                        column![
                            text(&track.title).size(14),
                            text(format!("{} • {}", track.artist, track.album))
                                .size(12)
                                .color(TEXT_MUTED),
                        ]
                        .width(Length::Fill),
                        text(format_duration(track.duration_secs))
                            .size(13)
                            .color(TEXT_MUTED),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(12),
                )
                .width(Length::Fill)
                .padding([10, 14])
                .style(track_row_style(is_active))
                .on_press(Message::PlayTrack(idx));

                list = list.push(row_btn);
            }
        }

        column![header, scrollable(list).height(Length::Fill)]
            .spacing(16)
            .into()
    }

    fn view_now_playing(&self) -> Element<'_, Message> {
        let (title, artist, album) = match self.current_track() {
            Some(t) => (t.title.as_str(), t.artist.as_str(), t.album.as_str()),
            None => ("Nothing playing", "Select a track from Library", ""),
        };

        let art_box: Element<'_, Message> = if let Some(ref handle) = self.current_cover {
            image(handle.clone()).width(240).height(240).into()
        } else {
            container(text("♪").size(64).color(ACCENT))
                .width(240)
                .height(240)
                .center_x(240)
                .center_y(240)
                .style(card_style)
                .into()
        };

        let left_panel = column![
            art_box,
            vertical_space().height(12),
            text(title).size(22).color(TEXT_PRIMARY),
            text(artist).size(15).color(ACCENT),
            text(album).size(13).color(TEXT_MUTED),
        ]
        .spacing(4)
        .width(280);

        let active_idx = active_lyric_index(&self.current_lyrics, self.snapshot.position);
        let mut lyrics_col = column![].spacing(10);
        if self.current_lyrics.lines.is_empty() {
            lyrics_col = lyrics_col.push(
                text("No embedded lyrics found for this track.")
                    .size(15)
                    .color(TEXT_MUTED),
            );
        } else {
            for (i, line) in self.current_lyrics.lines.iter().enumerate() {
                let is_active = active_idx == Some(i);
                lyrics_col = lyrics_col.push(
                    text(&line.text)
                        .size(if is_active { 20 } else { 15 })
                        .color(if is_active { TEXT_PRIMARY } else { TEXT_MUTED }),
                );
            }
        }

        let right_panel = container(scrollable(lyrics_col).height(Length::Fill))
            .padding(20)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(card_style);

        row![left_panel, right_panel]
            .spacing(24)
            .height(Length::Fill)
            .into()
    }

    fn view_playlists(&self) -> Element<'_, Message> {
        let create_row = row![
            text_input("New playlist name...", &self.new_playlist_name)
                .on_input(Message::CreatePlaylistNameChanged)
                .on_submit(Message::CreatePlaylist)
                .padding(10)
                .width(Length::Fill),
            button(text("Create").size(14))
                .padding([10, 16])
                .style(accent_button_style)
                .on_press(Message::CreatePlaylist),
        ]
        .spacing(10);

        let mut list = column![].spacing(8);
        for pl in &self.library.playlists {
            list = list.push(
                container(
                    row![
                        text(&pl.name).size(15).color(TEXT_PRIMARY),
                        horizontal_space(),
                        text(format!("{} tracks", pl.track_paths.len()))
                            .size(13)
                            .color(TEXT_MUTED),
                    ]
                    .align_y(Alignment::Center),
                )
                .padding(14)
                .width(Length::Fill)
                .style(card_style),
            );
        }

        column![
            text("Playlists").size(22).color(TEXT_PRIMARY),
            create_row,
            scrollable(list).height(Length::Fill),
        ]
        .spacing(14)
        .into()
    }

    fn view_queue(&self) -> Element<'_, Message> {
        let mut list = column![].spacing(4);
        let start = self.current_index.unwrap_or(0);
        for (offset, track) in self.library.tracks.iter().enumerate().skip(start).take(50) {
            let is_active = self.current_index == Some(offset);
            list = list.push(
                button(
                    row![
                        text(&track.title).size(14).width(Length::Fill),
                        text(&track.artist).size(13).color(TEXT_MUTED),
                    ]
                    .spacing(12),
                )
                .width(Length::Fill)
                .padding([10, 14])
                .style(track_row_style(is_active))
                .on_press(Message::PlayTrack(offset)),
            );
        }

        column![
            text("Up Next").size(22).color(TEXT_PRIMARY),
            scrollable(list).height(Length::Fill),
        ]
        .spacing(14)
        .into()
    }

    fn view_settings(&self) -> Element<'_, Message> {
        let mut folders_col = column![].spacing(6);
        for folder in &self.library.folders {
            folders_col = folders_col.push(
                text(folder.display().to_string())
                    .size(13)
                    .color(TEXT_MUTED),
            );
        }

        column![
            text("Settings").size(22).color(TEXT_PRIMARY),
            container(
                column![
                    text("Music Folders").size(16).color(TEXT_PRIMARY),
                    folders_col,
                    button(text("Add Music Folder").size(14))
                        .padding([10, 16])
                        .style(accent_button_style)
                        .on_press(Message::AddFolderPressed),
                ]
                .spacing(10),
            )
            .padding(18)
            .width(Length::Fill)
            .style(card_style),
            container(
                column![
                    text("Discord Rich Presence").size(16).color(TEXT_PRIMARY),
                    row![
                        text(if self.discord_enabled {
                            "Discord RPC: Enabled"
                        } else {
                            "Discord RPC: Disabled"
                        })
                        .size(13)
                        .color(TEXT_MUTED),
                        horizontal_space(),
                        button(text(if self.discord_enabled { "Disable" } else { "Enable" }).size(13))
                            .padding([8, 14])
                            .on_press(Message::ToggleDiscordRpc(!self.discord_enabled)),
                    ]
                    .align_y(Alignment::Center),
                ]
                .spacing(10),
            )
            .padding(18)
            .width(Length::Fill)
            .style(card_style),
            container(
                column![
                    text("Keyboard Shortcuts").size(16).color(TEXT_PRIMARY),
                    text("Space: Play / Pause   •   Left / Right: Seek ±5s   •   Up / Down: Volume ±5%")
                        .size(13)
                        .color(TEXT_MUTED),
                ]
                .spacing(6),
            )
            .padding(18)
            .width(Length::Fill)
            .style(card_style),
        ]
        .spacing(16)
        .into()
    }

    fn view_player_bar(&self) -> Element<'_, Message> {
        let (title, artist, duration_secs) = match self.current_track() {
            Some(t) => (t.title.as_str(), t.artist.as_str(), t.duration_secs),
            None => ("Nothing playing", "Select a track", 0),
        };

        let art_widget: Element<'_, Message> = if let Some(ref handle) = self.current_cover {
            image(handle.clone())
                .width(52)
                .height(52)
                .into()
        } else {
            container(text("♪").size(22).color(ACCENT))
                .width(52)
                .height(52)
                .center_x(52)
                .center_y(52)
                .style(card_style)
                .into()
        };

        let track_info = row![
            art_widget,
            column![
                text(title).size(14).color(TEXT_PRIMARY),
                text(artist).size(12).color(TEXT_MUTED),
            ]
            .spacing(2),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::FillPortion(2));

        let play_label = if self.snapshot.is_playing { "Pause" } else { "Play" };
        let controls_row = row![
            button(text(if self.shuffle { "Shuf*" } else { "Shuf" }).size(12))
                .padding([6, 10])
                .on_press(Message::ToggleShuffle),
            button(text("Prev").size(13))
                .padding([8, 12])
                .on_press(Message::PrevTrack),
            button(text(play_label).size(14))
                .padding([8, 18])
                .style(accent_button_style)
                .on_press(Message::TogglePlayPause),
            button(text("Next").size(13))
                .padding([8, 12])
                .on_press(Message::NextTrack),
            button(text(if self.repeat { "Rep*" } else { "Rep" }).size(12))
                .padding([6, 10])
                .on_press(Message::ToggleRepeat),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let pos_secs = self.snapshot.position.as_secs_f32();
        let max_secs = (duration_secs as f32).max(1.0);
        let seek_row = row![
            text(format_duration(pos_secs as u64)).size(11).color(TEXT_MUTED),
            slider(0.0..=max_secs, pos_secs.min(max_secs), Message::SeekChanged)
                .width(Length::Fill),
            text(format_duration(duration_secs)).size(11).color(TEXT_MUTED),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let center_col = column![controls_row, seek_row]
            .spacing(6)
            .align_x(Alignment::Center)
            .width(Length::FillPortion(3));

        let right_col = row![
            button(text(format!("{:.2}x", self.speed)).size(12))
                .padding([6, 10])
                .on_press(Message::CycleSpeed),
            text("Vol").size(12).color(TEXT_MUTED),
            slider(0.0..=1.0, self.volume, Message::VolumeChanged)
                .step(0.01_f32)
                .width(90),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::FillPortion(2));

        container(
            row![track_info, center_col, right_col]
                .spacing(16)
                .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([12, 20])
        .style(player_bar_style)
        .into()
    }
}
