//! BeatWave PC — Discord Rich Presence

use std::io::Write;
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;
use beatwave_core::model::Track;
use serde_json::json;
use tokio::sync::mpsc;
use tracing::{debug, warn};

const DISCORD_APP_ID: &str = "1300000000000000000";

/// Discord RPC client
pub struct DiscordRpc {
    enabled: bool,
    tx: mpsc::Sender<DiscordCommand>,
}

#[derive(Debug)]
enum DiscordCommand {
    UpdateActivity {
        title: String,
        artist: String,
        duration_secs: u64,
    },
    Clear,
    SetEnabled(bool),
}

impl DiscordRpc {
    pub fn new(enabled: bool) -> Self {
        let (tx, mut rx) = mpsc::channel(32);

        // Spawn background task for IPC
        tokio::spawn(async move {
            while let Some(cmd) = rx.recv().await {
                match cmd {
                    DiscordCommand::UpdateActivity { title, artist, duration_secs } => {
                        let _ = send_activity(&title, &artist, duration_secs).await;
                    }
                    DiscordCommand::Clear => {
                        let _ = clear_activity().await;
                    }
                    DiscordCommand::SetEnabled(enabled) => {
                        if !enabled {
                            let _ = clear_activity().await;
                        }
                    }
                }
            }
        });

        Self { enabled, tx }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        let _ = self.tx.try_send(DiscordCommand::SetEnabled(enabled));
    }

    pub fn update_now_playing(&self, track: &Track) {
        if !self.enabled {
            return;
        }

        let _ = self.tx.try_send(DiscordCommand::UpdateActivity {
            title: track.title.clone(),
            artist: track.artist.clone(),
            duration_secs: track.duration.as_secs(),
        });
    }

    pub fn clear(&self) {
        let _ = self.tx.try_send(DiscordCommand::Clear);
    }
}

async fn send_activity(title: &str, artist: &str, duration_secs: u64) -> Result<()> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let payload = json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": process::id(),
            "activity": {
                "details": title,
                "state": format!("by {artist}"),
                "timestamps": {
                    "start": now,
                    "end": now + duration_secs
                },
                "assets": {
                    "large_image": "beatwave",
                    "large_text": "BeatWave PC (Rust)"
                }
            }
        },
        "nonce": format!("bw-{now}")
    });

    send_ipc(&payload).await
}

async fn clear_activity() -> Result<()> {
    let payload = json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": process::id() },
        "nonce": "bw-clear"
    });

    send_ipc(&payload).await
}

#[cfg(windows)]
async fn send_ipc(payload: &serde_json::Value) -> Result<()> {
    use std::fs::OpenOptions;

    for i in 0..10 {
        let pipe = format!(r"\\.\pipe\discord-ipc-{i}");
        if let Ok(mut file) = OpenOptions::new().read(true).write(true).open(&pipe) {
            write_frame(&mut file, 0, &json!({ "v": 1, "client_id": DISCORD_APP_ID }))?;
            write_frame(&mut file, 1, payload)?;
            return Ok(());
        }
    }
    Ok(())
}

#[cfg(unix)]
async fn send_ipc(payload: &serde_json::Value) -> Result<()> {
    use std::os::unix::net::UnixStream;

    let runtime_dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    for i in 0..10 {
        let sock_path = format!("{runtime_dir}/discord-ipc-{i}");
        if let Ok(mut stream) = UnixStream::connect(&sock_path) {
            write_frame(&mut stream, 0, &json!({ "v": 1, "client_id": DISCORD_APP_ID }))?;
            write_frame(&mut stream, 1, payload)?;
            return Ok(());
        }
    }
    Ok(())
}

fn write_frame<W: Write>(writer: &mut W, opcode: u32, payload: &serde_json::Value) -> Result<()> {
    let body = serde_json::to_vec(payload)?;
    writer.write_all(&opcode.to_le_bytes())?;
    writer.write_all(&(body.len() as u32).to_le_bytes())?;
    writer.write_all(&body)?;
    writer.flush()?;
    Ok(())
}