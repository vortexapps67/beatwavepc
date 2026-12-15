//! BeatWave PC — Main Application Entry Point

use iced::Size;
use tracing_subscriber::{fmt, EnvFilter};

mod app;

use app::BeatWaveApp;

fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_target(false)
        .with_thread_ids(true)
        .with_thread_names(true)
        .init();

    iced::application(BeatWaveApp::title, BeatWaveApp::update, BeatWaveApp::view)
        .theme(BeatWaveApp::theme)
        .subscription(BeatWaveApp::subscription)
        .window_size(Size::new(1240.0, 800.0))
        .run_with(BeatWaveApp::new)
}
