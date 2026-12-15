//! System Media Transport Controls (SMTC) integration

use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use beatwave_core::model::{PlaybackState, Track};
use tokio::sync::Mutex;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::{DataWriter, RandomAccessStreamReference};
use windows::Foundation::TimeSpan;

/// SMTC session manager
pub struct SmtcManager {
    session_manager: Option<GlobalSystemMediaTransportControlsSessionManager>,
    session: Arc<Mutex<Option<SmtcSession>>>,
}

struct SmtcSession {
    // Session handle would go here
    timeline_updated: bool,
}

impl SmtcManager {
    pub async fn new() -> Result<Self> {
        // Request SMTC session manager
        // This requires Windows 10 1809+
        let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?;

        Ok(Self {
            session_manager: Some(manager),
            session: Arc::new(Mutex::new(None)),
        })
    }

    /// Update now playing metadata
    pub async fn update_metadata(
        &self,
        track: &Track,
        artwork: Option<&[u8]>,
    ) -> Result<()> {
        let mut session_guard = self.session.lock().await;

        if session_guard.is_none() {
            // Try to get current session
            if let Some(manager) = &self.session_manager {
                if let Ok(current) = manager.GetCurrentSession() {
                    *session_guard = Some(SmtcSession { timeline_updated: false });
                }
            }
        }

        if let Some(session) = session_guard.as_mut() {
            // Update media properties
            // In real implementation, use MediaProperties to set title, artist, album, artwork
        }

        Ok(())
    }

    /// Update playback state
    pub async fn update_playback_state(
        &self,
        state: PlaybackState,
        position: Duration,
        speed: f32,
    ) -> Result<()> {
        let session_guard = self.session.lock().await;

        if let Some(_session) = session_guard.as_ref() {
            // Update playback info
            let smtc_status = match state {
                PlaybackState::Playing => GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing,
                PlaybackState::Paused => GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused,
                _ => GlobalSystemMediaTransportControlsSessionPlaybackStatus::Stopped,
            };

            // Set playback status and position
        }

        Ok(())
    }

    /// Enable/disable controls
    pub async fn set_controls_enabled(
        &self,
        play: bool,
        pause: bool,
        next: bool,
        prev: bool,
        seek: bool,
    ) -> Result<()> {
        // Update control capabilities
        Ok(())
    }

    /// Close session
    pub async fn close(&self) -> Result<()> {
        *self.session.lock().await = None;
        Ok(())
    }
}

/// Create a random access stream reference from bytes
fn create_stream_reference(data: &[u8]) -> Result<RandomAccessStreamReference> {
    let stream = windows::Storage::Streams::InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&stream)?;
    writer.WriteBytes(data)?;
    writer.StoreAsync()?.get()?;
    writer.FlushAsync()?.get()?;
    Ok(RandomAccessStreamReference::CreateFromStream(&stream)?)
}