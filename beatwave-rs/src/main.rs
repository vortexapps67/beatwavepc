mod app;
mod audio;
mod discord;
mod library;
mod lyrics;
mod online;
mod theme;

use app::BeatWaveApp;
use iced::Size;

fn main() -> iced::Result {
    iced::application(BeatWaveApp::title, BeatWaveApp::update, BeatWaveApp::view)
        .theme(BeatWaveApp::theme)
        .subscription(BeatWaveApp::subscription)
        .window_size(Size::new(1240.0, 800.0))
        .run_with(BeatWaveApp::new)
}
