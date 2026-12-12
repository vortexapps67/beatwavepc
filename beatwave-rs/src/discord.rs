use serde_json::json;
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

const DISCORD_APP_ID: &str = "1300000000000000000";

pub struct DiscordRpc {
    enabled: bool,
}

impl DiscordRpc {
    pub fn new(enabled: bool) -> Self {
        Self { enabled }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.clear();
        }
    }

    pub fn update_now_playing(&self, title: &str, artist: &str, duration_secs: u64) {
        if !self.enabled {
            return;
        }
        let title = title.to_string();
        let artist = artist.to_string();
        std::thread::spawn(move || {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let payload = json!({
                "cmd": "SET_ACTIVITY",
                "args": {
                    "pid": std::process::id(),
                    "activity": {
                        "details": title,
                        "state": format!("by {artist}"),
                        "timestamps": {
                            "start": now,
                            "end": now + duration_secs
                        },
                        "assets": {
                            "large_text": "BeatWave PC (Rust)"
                        }
                    }
                },
                "nonce": format!("bw-{now}")
            });
            let _ = send_ipc_activity(&payload);
        });
    }

    pub fn clear(&self) {
        std::thread::spawn(|| {
            let payload = json!({
                "cmd": "SET_ACTIVITY",
                "args": { "pid": std::process::id() },
                "nonce": "bw-clear"
            });
            let _ = send_ipc_activity(&payload);
        });
    }
}

#[cfg(windows)]
fn send_ipc_activity(payload: &serde_json::Value) -> std::io::Result<()> {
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
fn send_ipc_activity(payload: &serde_json::Value) -> std::io::Result<()> {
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

fn write_frame<W: Write>(writer: &mut W, opcode: u32, payload: &serde_json::Value) -> std::io::Result<()> {
    let body = serde_json::to_vec(payload)?;
    writer.write_all(&opcode.to_le_bytes())?;
    writer.write_all(&(body.len() as u32).to_le_bytes())?;
    writer.write_all(&body)?;
    writer.flush()
}
