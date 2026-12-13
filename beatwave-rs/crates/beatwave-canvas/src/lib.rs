//! BeatWave PC — Canvas/Video Backgrounds

pub struct CanvasManager;

impl CanvasManager {
    pub fn new() -> Self {
        Self
    }

    pub async fn fetch_canvas(&self, _track_id: &str) -> anyhow::Result<Option<Canvas>> {
        Ok(None)
    }
}

pub struct Canvas {
    pub video_url: String,
    pub loop_start: f32,
    pub loop_end: f32,
}