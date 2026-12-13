//! Error types for BeatWave PC

use thiserror::Error;

/// Main error type for the application
#[derive(Error, Debug)]
pub enum BeatWaveError {
    #[error("Audio error: {0}")]
    Audio(#[from] AudioError),

    #[error("Stream error: {0}")]
    Stream(#[from] StreamError),

    #[error("Lyrics error: {0}")]
    Lyrics(#[from] LyricsError),

    #[error("Library error: {0}")]
    Library(#[from] LibraryError),

    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Configuration error: {0}")]
    Config(#[from] figment::Error),

    #[error("Metadata error: {0}")]
    Metadata(String),

    #[error("ONNX runtime error: {0}")]
    Onnx(#[from] ort::Error),

    #[error("Windows API error: {0}")]
    Windows(#[from] windows::core::Error),

    #[error("Discord RPC error: {0}")]
    Discord(String),

    #[error("Parse error: {0}")]
    Parse(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Operation cancelled")]
    Cancelled,

    #[error("Unsupported operation: {0}")]
    Unsupported(String),

    #[error("Internal error: {0}")]
    Internal(String),
}

/// Audio-specific errors
#[derive(Error, Debug)]
pub enum AudioError {
    #[error("No output device available")]
    NoOutputDevice,

    #[error("Failed to create audio stream: {0}")]
    StreamCreation(String),

    #[error("Decoder error: {0}")]
    Decoder(String),

    #[error("Resampler error: {0}")]
    Resampler(String),

    #[error("DSP error: {0}")]
    Dsp(String),

    #[error("Crossfade error: {0}")]
    Crossfade(String),

    #[error("Tempo stretch error: {0}")]
    TempoStretch(String),
}

/// Stream resolution errors
#[derive(Error, Debug)]
pub enum StreamError {
    #[error("Video unavailable: {0}")]
    Unavailable(String),

    #[error("Age restricted: {0}")]
    AgeRestricted(String),

    #[error("Geo blocked: {0}")]
    GeoBlocked(String),

    #[error("Private content: {0}")]
    Private(String),

    #[error("Paid content: {0}")]
    PaidContent(String),

    #[error("Cipher solve failed: {0}")]
    CipherFailed(String),

    #[error("PoToken required: {0}")]
    PoTokenRequired(String),

    #[error("PoToken generation failed: {0}")]
    PoTokenFailed(String),

    #[error("No playable streams found")]
    NoStreams,

    #[error("Stream probe failed: {0}")]
    ProbeFailed(String),

    #[error("Cache error: {0}")]
    Cache(String),

    #[error("Extractor error: {0}")]
    Extractor(String),
}

/// Lyrics provider errors
#[derive(Error, Debug)]
pub enum LyricsError {
    #[error("No lyrics found for track")]
    NotFound,

    #[error("Provider error: {0}")]
    Provider(String),

    #[error("Parse error: {0}")]
    Parse(String),

    #[error("Network error: {0}")]
    Network(String),
}

/// Library management errors
#[derive(Error, Debug)]
pub enum LibraryError {
    #[error("Track not found: {0}")]
    TrackNotFound(String),

    #[error("Playlist not found: {0}")]
    PlaylistNotFound(String),

    #[error("Folder not found: {0}")]
    FolderNotFound(String),

    #[error("Duplicate track: {0}")]
    DuplicateTrack(String),

    #[error("Invalid metadata: {0}")]
    InvalidMetadata(String),

    #[error("Scan error: {0}")]
    Scan(String),
}

/// Convenience result type
pub type Result<T> = std::result::Result<T, BeatWaveError>;