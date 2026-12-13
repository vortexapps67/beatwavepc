//! BeatWave PC — Core types, errors, and traits

pub mod config;
pub mod error;
pub mod model;
pub mod traits;

pub use config::{AppConfig, AudioConfig, LibraryConfig, NetworkConfig, UIConfig};
pub use error::{BeatWaveError, Result};
pub use model::*;
pub use traits::*;

/// Current version of the application
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Default audio sample rate for analysis
pub const ANALYSIS_SAMPLE_RATE: f64 = 11025.0;

/// EQ band frequencies (Hz)
pub const EQ_BAND_FREQUENCIES: [f32; 10] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// EQ band labels for UI
pub const EQ_BAND_LABELS: [&str; 10] = [
    "31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];