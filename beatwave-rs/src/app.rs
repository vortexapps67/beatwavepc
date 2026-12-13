use crate::audio::{
    list_output_devices, AudioCommand, AudioEngine, PlaybackSnapshot, EQ_LABELS,
};
use crate::discord::DiscordRpc;
use crate::library::{
    extract_cover_art, format_duration, load_library, save_library, scan_folders, LibraryData,
    Playlist, Track, TrackSource,
};
use crate::lyrics::{
    active_lyric_index, fetch_online_lyrics, load_embedded_lyrics, TrackLyrics,
};
use crate::online::{ensure_cached_audio, fetch_image_bytes, search_online};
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
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewTab {
    Home,
    Search,
    Library,
    NowPlaying,
    Equalizer,
    Queue,
    Settings,
}

#[derive(Debug, Clone)]
pub enum Message {
    SwitchTab(ViewTab),
    HomeLoaded(Result<Vec<Track>, String>),
    SearchChanged(String),
    SubmitOnlineSearch,
    OnlineSearchFinished(Result<Vec<Track>, String>),
    AddFolderPressed,
    FolderPicked(Option<PathBuf>),
    RescanLibrary,
    ScanFinished(Vec<Track>),
    PlayQueue(Vec<Track>, usize),
    StreamReady(u64, Result<PathBuf, String>),
    CoverLoaded(String, Option<Vec<u8>>),
    LyricsLoaded(u64, TrackLyrics),
    ToggleLike(Track),
    TogglePlayPause,
    NextTrack,
    PrevTrack,
    SeekChanged(f32),
    VolumeChanged(f32),
    CycleSpeed,
    ToggleShuffle,
    ToggleRepeat,
    EqBandChanged(usize, f32),
    ApplyEqPreset([f32; 10]),
    CreatePlaylistNameChanged(String),
    CreatePlaylist,
    ToggleDiscordRpc(bool),
    Tick,
    KeyPressed(keyboard::Key),
}

pub struct BeatWaveApp {
    audio: AudioEngine,
    discord: DiscordRpc,
    library: LibraryData,
    active_tab: ViewTab,
    search_query: String,
    home_tracks: Vec<Track>,
    online_results: Vec<Track>,
    is_searching_online: bool,
    search_error: Option<String>,
    queue: Vec<Track>,
    queue_index: Option<usize>,
    play_seq: u64,
    is_buffering: bool,
    current_cover: Option<image::Handle>,
    cover_cache: HashMap<String, image::Handle>,
    current_lyrics: TrackLyrics,
    snapshot: PlaybackSnapshot,
    volume: f32,
    speed: f32,
    shuffle: bool,
    repeat: bool,
    is_scanning: bool,
    new_playlist_name: String,
    output_devices: Vec<String>,
}

impl BeatWaveApp {
    pub fn new() -> (Self, Task<Message>) {
        let library = load_library();
        let audio = AudioEngine::new();
        for (i, &gain) in library.eq_gains.iter().enumerate() {
            audio.set_eq_band(i, gain);
        }
        let discord = DiscordRpc::new(library.discord_enabled);
        let output_devices = list_output_devices();

        let app = Self {
            audio,
            discord,
            library,
            active_tab: ViewTab::Home,
            search_query: String::new(),
            home_tracks: Vec::new(),
            online_results: Vec::new(),
            is_searching_online: false,
            search_error: None,
            queue: Vec::new(),
            queue_index: None,
            play_seq: 0,
            is_buffering: false,
            current_cover: None,
            cover_cache: HashMap::new(),
            current_lyrics: TrackLyrics::default(),
            snapshot: PlaybackSnapshot::default(),
            volume: 0.85,
            speed: 1.0,
            shuffle: false,
            repeat: false,
            is_scanning: false,
            new_playlist_name: String::new(),
            output_devices,
        };

        let home_task = Task::perform(
            async {
                search_online("top hits")
                    .await
                    .map(|list| list.into_iter().map(Track::from_online).collect())
            },
            Message::HomeLoaded,
        );

        (app, home_task)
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
        self.queue_index.and_then(|i| self.queue.get(i))
    }

    fn is_liked(&self, track: &Track) -> bool {
        let k = track.key();
        self.library.liked_tracks.iter().any(|t| t.key() == k)
    }

    fn play_queue_index(&mut self, idx: usize) -> Task<Message> {
        let Some(track) = self.queue.get(idx).cloned() else {
            return Task::none();
        };
        self.queue_index = Some(idx);
        self.play_seq += 1;
        let seq = self.play_seq;

        // Record history (most recent first, max 30)
        let key = track.key();
        self.library.history.retain(|t| t.key() != key);
        self.library.history.insert(0, track.clone());
        self.library.history.truncate(30);
        save_library(&self.library);

        self.discord
            .update_now_playing(&track.title, &track.artist, track.duration_secs);
        self.current_lyrics = TrackLyrics::default();

        let mut tasks: Vec<Task<Message>> = Vec::new();

        match &track.source {
            TrackSource::Local(path) => {
                self.is_buffering = false;
                self.current_cover = extract_cover_art(path).map(image::Handle::from_bytes);
                let embedded = load_embedded_lyrics(path);
                if !embedded.lines.is_empty() {
                    self.current_lyrics = embedded;
                } else {
                    let (t, a, al, d) = (
                        track.title.clone(),
                        track.artist.clone(),
                        track.album.clone(),
                        track.duration_secs,
                    );
                    tasks.push(Task::perform(
                        async move { fetch_online_lyrics(&t, &a, &al, d).await },
                        move |lyr| Message::LyricsLoaded(seq, lyr),
                    ));
                }
                self.audio.send(AudioCommand::Play(path.clone()));
            }
            TrackSource::Online {
                id,
                stream_url,
                image_url,
            } => {
                self.is_buffering = true;
                if let Some(cached_handle) = self.cover_cache.get(image_url) {
                    self.current_cover = Some(cached_handle.clone());
                } else {
                    self.current_cover = None;
                    let url_clone = image_url.clone();
                    tasks.push(Task::perform(
                        async move { fetch_image_bytes(&url_clone).await },
                        {
                            let url_key = image_url.clone();
                            move |bytes| Message::CoverLoaded(url_key.clone(), bytes)
                        },
                    ));
                }

                let id_c = id.clone();
                let url_c = stream_url.clone();
                tasks.push(Task::perform(
                    async move { ensure_cached_audio(&id_c, &url_c).await },
                    move |res| Message::StreamReady(seq, res),
                ));

                let (t, a, al, d) = (
                    track.title.clone(),
                    track.artist.clone(),
                    track.album.clone(),
                    track.duration_secs,
                );
                tasks.push(Task::perform(
                    async move { fetch_online_lyrics(&t, &a, &al, d).await },
                    move |lyr| Message::LyricsLoaded(seq, lyr),
                ));
            }
        }

        Task::batch(tasks)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SwitchTab(tab) => {
                self.active_tab = tab;
            }
            Message::HomeLoaded(Ok(tracks)) => {
                self.home_tracks = tracks;
            }
            Message::HomeLoaded(Err(_)) => {}
            Message::SearchChanged(q) => {
                self.search_query = q;
            }
            Message::SubmitOnlineSearch => {
                let q = self.search_query.trim().to_string();
                if !q.is_empty() && !self.is_searching_online {
                    self.is_searching_online = true;
                    self.search_error = None;
                    return Task::perform(
                        async move {
                            search_online(&q)
                                .await
                                .map(|list| list.into_iter().map(Track::from_online).collect())
                        },
                        Message::OnlineSearchFinished,
                    );
                }
            }
            Message::OnlineSearchFinished(res) => {
                self.is_searching_online = false;
                match res {
                    Ok(tracks) => {
                        self.online_results = tracks;
                    }
                    Err(e) => {
                        self.search_error = Some(e);
                    }
                }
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
                self.library.local_tracks = tracks;
                save_library(&self.library);
            }
            Message::PlayQueue(tracks, idx) => {
                self.queue = tracks;
                return self.play_queue_index(idx);
            }
            Message::StreamReady(seq, res) => {
                if seq == self.play_seq {
                    self.is_buffering = false;
                    if let Ok(path) = res {
                        self.audio.send(AudioCommand::Play(path));
                    }
                }
            }
            Message::CoverLoaded(url, Some(bytes)) => {
                let handle = image::Handle::from_bytes(bytes);
                self.cover_cache.insert(url.clone(), handle.clone());
                if let Some(Track {
                    source: TrackSource::Online { image_url, .. },
                    ..
                }) = self.current_track()
                {
                    if image_url == &url {
                        self.current_cover = Some(handle);
                    }
                }
            }
            Message::CoverLoaded(_, None) => {}
            Message::LyricsLoaded(seq, lyrics) => {
                if seq == self.play_seq {
                    self.current_lyrics = lyrics;
                }
            }
            Message::ToggleLike(track) => {
                let key = track.key();
                if let Some(pos) = self.library.liked_tracks.iter().position(|t| t.key() == key) {
                    self.library.liked_tracks.remove(pos);
                } else {
                    self.library.liked_tracks.insert(0, track);
                }
                save_library(&self.library);
            }
            Message::TogglePlayPause => {
                if self.snapshot.is_playing {
                    self.audio.send(AudioCommand::Pause);
                } else if self.snapshot.is_paused {
                    self.audio.send(AudioCommand::Resume);
                } else if !self.queue.is_empty() {
                    let idx = self.queue_index.unwrap_or(0);
                    return self.play_queue_index(idx);
                }
            }
            Message::NextTrack => {
                let len = self.queue.len();
                if len > 0 {
                    let next = match self.queue_index {
                        Some(i) if self.shuffle => (i + 7) % len,
                        Some(i) => (i + 1) % len,
                        None => 0,
                    };
                    return self.play_queue_index(next);
                }
            }
            Message::PrevTrack => {
                let len = self.queue.len();
                if len > 0 {
                    let prev = match self.queue_index {
                        Some(0) | None => len - 1,
                        Some(i) => i - 1,
                    };
                    return self.play_queue_index(prev);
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
            Message::EqBandChanged(idx, db) => {
                if idx < 10 {
                    self.library.eq_gains[idx] = db;
                    self.audio.set_eq_band(idx, db);
                    save_library(&self.library);
                }
            }
            Message::ApplyEqPreset(gains) => {
                self.library.eq_gains = gains;
                for (i, &g) in gains.iter().enumerate() {
                    self.audio.set_eq_band(i, g);
                }
                save_library(&self.library);
            }
            Message::CreatePlaylistNameChanged(name) => {
                self.new_playlist_name = name;
            }
            Message::CreatePlaylist => {
                let trimmed = self.new_playlist_name.trim().to_string();
                if !trimmed.is_empty() {
                    self.library.playlists.push(Playlist {
                        name: trimmed,
                        tracks: Vec::new(),
                    });
                    self.new_playlist_name.clear();
                    save_library(&self.library);
                }
            }
            Message::ToggleDiscordRpc(enabled) => {
                self.library.discord_enabled = enabled;
                self.discord.set_enabled(enabled);
                save_library(&self.library);
            }
            Message::Tick => {
                self.snapshot = self.audio.snapshot();
                if self.snapshot.finished && !self.is_buffering {
                    if self.repeat {
                        if let Some(idx) = self.queue_index {
                            return self.play_queue_index(idx);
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
            ViewTab::Home => self.view_home(),
            ViewTab::Search => self.view_search(),
            ViewTab::Library => self.view_library(),
            ViewTab::NowPlaying => self.view_now_playing(),
            ViewTab::Equalizer => self.view_equalizer(),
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
                nav_btn("Home", ViewTab::Home),
                nav_btn("Search", ViewTab::Search),
                nav_btn("Library", ViewTab::Library),
                nav_btn("Now Playing", ViewTab::NowPlaying),
                nav_btn("Equalizer", ViewTab::Equalizer),
                nav_btn("Queue", ViewTab::Queue),
                nav_btn("Settings", ViewTab::Settings),
                vertical_space(),
                text(format!(
                    "{} local • {} liked",
                    self.library.local_tracks.len(),
                    self.library.liked_tracks.len()
                ))
                .size(12)
                .color(TEXT_MUTED),
            ]
            .spacing(6),
        )
        .width(215)
        .height(Length::Fill)
        .padding(16)
        .style(sidebar_style)
        .into()
    }

    fn track_row_widget<'a>(
        &'a self,
        list: &[Track],
        idx: usize,
        track: &'a Track,
    ) -> Element<'a, Message> {
        let is_active = self
            .current_track()
            .is_some_and(|cur| cur.key() == track.key());
        let liked = self.is_liked(track);

        row![
            button(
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
            .on_press(Message::PlayQueue(list.to_vec(), idx)),
            button(text(if liked { "♥" } else { "♡" }).size(15).color(if liked {
                ACCENT
            } else {
                TEXT_MUTED
            }))
            .padding([10, 12])
            .on_press(Message::ToggleLike(track.clone())),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    }

    fn view_home(&self) -> Element<'_, Message> {
        let mut content = column![text("Home").size(24).color(TEXT_PRIMARY)].spacing(14);

        if !self.library.history.is_empty() {
            content = content.push(text("Recently Played").size(16).color(ACCENT));
            for (idx, track) in self.library.history.iter().take(6).enumerate() {
                content = content.push(self.track_row_widget(&self.library.history, idx, track));
            }
        }

        content = content.push(text("Trending & Quick Picks").size(16).color(ACCENT));
        if self.home_tracks.is_empty() {
            content = content.push(
                container(text("Loading trending tracks...").size(14).color(TEXT_MUTED))
                    .padding(18)
                    .style(card_style),
            );
        } else {
            for (idx, track) in self.home_tracks.iter().enumerate() {
                content = content.push(self.track_row_widget(&self.home_tracks, idx, track));
            }
        }

        scrollable(content).height(Length::Fill).into()
    }

    fn view_search(&self) -> Element<'_, Message> {
        let header = row![
            text_input("Search songs, artists, albums (press Enter for online)...", &self.search_query)
                .on_input(Message::SearchChanged)
                .on_submit(Message::SubmitOnlineSearch)
                .padding(10)
                .width(Length::Fill),
            button(
                text(if self.is_searching_online {
                    "Searching..."
                } else {
                    "Search Online"
                })
                .size(14),
            )
            .padding([10, 16])
            .style(accent_button_style)
            .on_press(Message::SubmitOnlineSearch),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let mut results = column![].spacing(6);
        if let Some(ref err) = self.search_error {
            results = results.push(text(format!("Search error: {err}")).size(13).color(TEXT_MUTED));
        }

        if !self.online_results.is_empty() {
            results = results.push(text("Online Results").size(15).color(ACCENT));
            for (idx, track) in self.online_results.iter().enumerate() {
                results = results.push(self.track_row_widget(&self.online_results, idx, track));
            }
        }

        let q = self.search_query.to_lowercase();
        let mut any_local = false;
        for (idx, track) in self.library.local_tracks.iter().enumerate() {
            if q.is_empty()
                || track.title.to_lowercase().contains(&q)
                || track.artist.to_lowercase().contains(&q)
                || track.album.to_lowercase().contains(&q)
            {
                if !any_local {
                    results = results.push(text("Local Matches").size(15).color(ACCENT));
                    any_local = true;
                }
                results = results.push(self.track_row_widget(&self.library.local_tracks, idx, track));
            }
        }

        column![header, scrollable(results).height(Length::Fill)]
            .spacing(16)
            .into()
    }

    fn view_library(&self) -> Element<'_, Message> {
        let header = row![
            text("Library").size(22).color(TEXT_PRIMARY),
            horizontal_space(),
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

        let create_pl = row![
            text_input("New playlist name...", &self.new_playlist_name)
                .on_input(Message::CreatePlaylistNameChanged)
                .on_submit(Message::CreatePlaylist)
                .padding(10)
                .width(Length::Fill),
            button(text("Create Playlist").size(14))
                .padding([10, 16])
                .on_press(Message::CreatePlaylist),
        ]
        .spacing(10);

        let mut list = column![].spacing(6);

        if !self.library.liked_tracks.is_empty() {
            list = list.push(text("Liked Songs").size(16).color(ACCENT));
            for (idx, track) in self.library.liked_tracks.iter().enumerate() {
                list = list.push(self.track_row_widget(&self.library.liked_tracks, idx, track));
            }
        }

        if !self.library.playlists.is_empty() {
            list = list.push(text("Playlists").size(16).color(ACCENT));
            for pl in &self.library.playlists {
                list = list.push(
                    container(
                        row![
                            text(&pl.name).size(15).color(TEXT_PRIMARY),
                            horizontal_space(),
                            text(format!("{} tracks", pl.tracks.len()))
                                .size(13)
                                .color(TEXT_MUTED),
                        ]
                        .align_y(Alignment::Center),
                    )
                    .padding(12)
                    .width(Length::Fill)
                    .style(card_style),
                );
            }
        }

        list = list.push(text("Local Music").size(16).color(ACCENT));
        if self.library.local_tracks.is_empty() {
            list = list.push(
                container(
                    text("Click 'Add Folder' to scan your local music collection.")
                        .size(14)
                        .color(TEXT_MUTED),
                )
                .padding(18)
                .style(card_style),
            );
        } else {
            for (idx, track) in self.library.local_tracks.iter().enumerate() {
                list = list.push(self.track_row_widget(&self.library.local_tracks, idx, track));
            }
        }

        column![header, create_pl, scrollable(list).height(Length::Fill)]
            .spacing(14)
            .into()
    }

    fn view_now_playing(&self) -> Element<'_, Message> {
        let (title, artist, album) = match self.current_track() {
            Some(t) => (t.title.as_str(), t.artist.as_str(), t.album.as_str()),
            None => ("Nothing playing", "Select a track from Home, Search, or Library", ""),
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
            if self.is_buffering {
                text("Buffering stream...").size(12).color(ACCENT)
            } else {
                text("").size(12)
            },
        ]
        .spacing(4)
        .width(280);

        let active_idx = active_lyric_index(&self.current_lyrics, self.snapshot.position);
        let mut lyrics_col = column![].spacing(10);
        if self.current_lyrics.lines.is_empty() {
            lyrics_col = lyrics_col.push(
                text("No lyrics available for this track.")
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

    fn view_equalizer(&self) -> Element<'_, Message> {
        let presets = row![
            button(text("Flat").size(13))
                .padding([8, 14])
                .on_press(Message::ApplyEqPreset([0.0; 10])),
            button(text("Bass Boost").size(13))
                .padding([8, 14])
                .on_press(Message::ApplyEqPreset([
                    6.0, 5.0, 3.5, 1.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0
                ])),
            button(text("Vocal").size(13))
                .padding([8, 14])
                .on_press(Message::ApplyEqPreset([
                    -2.0, -1.0, 0.0, 2.5, 4.0, 4.0, 3.0, 1.0, 0.0, -1.0
                ])),
            button(text("Electronic").size(13))
                .padding([8, 14])
                .on_press(Message::ApplyEqPreset([
                    4.5, 3.5, 1.0, 0.0, -1.5, 1.0, 2.5, 3.5, 4.0, 4.5
                ])),
            button(text("Rock").size(13))
                .padding([8, 14])
                .on_press(Message::ApplyEqPreset([
                    4.0, 3.0, 1.5, -1.0, -1.5, 0.5, 2.5, 3.5, 4.0, 4.0
                ])),
        ]
        .spacing(8);

        let mut bands = column![].spacing(10);
        for i in 0..10 {
            let db = self.library.eq_gains[i];
            bands = bands.push(
                row![
                    text(format!("{} Hz", EQ_LABELS[i]))
                        .size(13)
                        .color(TEXT_MUTED)
                        .width(70),
                    slider(-12.0..=12.0, db, move |v| Message::EqBandChanged(i, v))
                        .step(0.5_f32)
                        .width(Length::Fill),
                    text(format!("{:+.1} dB", db))
                        .size(13)
                        .color(TEXT_PRIMARY)
                        .width(68),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            );
        }

        column![
            text("10-Band Equalizer (Real-Time Biquad DSP)")
                .size(22)
                .color(TEXT_PRIMARY),
            presets,
            container(bands).padding(20).width(Length::Fill).style(card_style),
        ]
        .spacing(16)
        .into()
    }

    fn view_queue(&self) -> Element<'_, Message> {
        let mut list = column![].spacing(4);
        for (idx, track) in self.queue.iter().enumerate() {
            let is_active = self.queue_index == Some(idx);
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
                .on_press(Message::PlayQueue(self.queue.clone(), idx)),
            );
        }

        column![
            text("Playback Queue").size(22).color(TEXT_PRIMARY),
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

        let mut devices_col = column![].spacing(4);
        for dev in &self.output_devices {
            devices_col = devices_col.push(text(dev).size(13).color(TEXT_MUTED));
        }

        scrollable(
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
                        text("Audio Output Devices").size(16).color(TEXT_PRIMARY),
                        devices_col,
                    ]
                    .spacing(8),
                )
                .padding(18)
                .width(Length::Fill)
                .style(card_style),
                container(
                    column![
                        text("Discord Rich Presence").size(16).color(TEXT_PRIMARY),
                        row![
                            text(if self.library.discord_enabled {
                                "Discord RPC: Enabled"
                            } else {
                                "Discord RPC: Disabled"
                            })
                            .size(13)
                            .color(TEXT_MUTED),
                            horizontal_space(),
                            button(
                                text(if self.library.discord_enabled {
                                    "Disable"
                                } else {
                                    "Enable"
                                })
                                .size(13),
                            )
                            .padding([8, 14])
                            .on_press(Message::ToggleDiscordRpc(!self.library.discord_enabled)),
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
            .spacing(16),
        )
        .height(Length::Fill)
        .into()
    }

    fn view_player_bar(&self) -> Element<'_, Message> {
        let (title, artist, duration_secs) = match self.current_track() {
            Some(t) => (t.title.as_str(), t.artist.as_str(), t.duration_secs),
            None => ("Nothing playing", "Select a track", 0),
        };

        let art_widget: Element<'_, Message> = if let Some(ref handle) = self.current_cover {
            image(handle.clone()).width(52).height(52).into()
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
                text(if self.is_buffering {
                    "Buffering..."
                } else {
                    artist
                })
                .size(12)
                .color(TEXT_MUTED),
            ]
            .spacing(2),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::FillPortion(2));

        let play_label = if self.snapshot.is_playing {
            "Pause"
        } else {
            "Play"
        };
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
            text(format_duration(pos_secs as u64))
                .size(11)
                .color(TEXT_MUTED),
            slider(0.0..=max_secs, pos_secs.min(max_secs), Message::SeekChanged)
                .width(Length::Fill),
            text(format_duration(duration_secs))
                .size(11)
                .color(TEXT_MUTED),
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
