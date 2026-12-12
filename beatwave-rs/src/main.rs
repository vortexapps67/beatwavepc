mod app;
mod audio;
mod discord;
mod library;
mod lyrics;
mod theme;

use app::BeatWaveApp;
use iced::Size;

fn main() -> iced::Result {
    iced::application(BeatWaveApp::title, BeatWaveApp::update, BeatWaveApp::view)
        .theme(BeatWaveApp::theme)
        .subscription(BeatWaveApp::subscription)
        .window_size(Size::new(1180.0, 760.0))
        .run_with(BeatWaveApp::new)
}
