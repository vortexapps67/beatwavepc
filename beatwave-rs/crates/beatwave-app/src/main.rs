//! BeatWave PC — Main Application Entry Point

use beatwave_core::config::AppConfig;
use beatwave_core::error::Result;
use iced::{Application, Settings, Size};
use tracing_subscriber::{fmt, EnvFilter};

mod app;

use app::BeatWaveApp;

fn main() -> Result<()> {
    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_target(false)
        .with_thread_ids(true)
        .with_thread_names(true)
        .init();

    // Load configuration
    let config = AppConfig::load().unwrap_or_default();

    // Run the application
    let settings = Settings {
        window: iced::window::Settings {
            size: Size::new(1240.0, 800.0),
            min_size: Some(Size::new(900.0, 600.0)),
            ..Default::default()
        },
        ..Default::default()
    };

    BeatWaveApp::run(settings)?;

    Ok(())
}