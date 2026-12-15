//! BeatWave PC — Listen Together / Party Sync

use anyhow::Result;
use beatwave_core::model::Track;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tracing::info;

/// Party sync client
pub struct PartyClient {
    // WebSocket connection would go here
}

impl PartyClient {
    pub fn new() -> Self {
        Self {}
    }

    pub async fn connect(&mut self, _server: &str, _invite_code: &str) -> Result<()> {
        Ok(())
    }

    pub async fn create_party(&mut self) -> Result<String> {
        Ok("invite-code".to_string())
    }

    pub async fn sync_queue(&self, _queue: Vec<Track>) -> Result<()> {
        Ok(())
    }

    pub async fn sync_position(&self, _position: f64) -> Result<()> {
        Ok(())
    }
}

/// Party state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartyState {
    pub host_id: String,
    pub members: Vec<PartyMember>,
    pub queue: Vec<Track>,
    pub current_index: usize,
    pub position: f64,
    pub is_playing: bool,
    pub speed: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartyMember {
    pub id: String,
    pub name: String,
    pub is_host: bool,
}