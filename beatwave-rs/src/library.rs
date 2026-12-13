use crate::online::OnlineTrack;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const AUDIO_EXTENSIONS: &[&str] = &["mp3", "flac", "wav", "ogg", "m4a", "aac", "opus"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TrackSource {
    Local(PathBuf),
    Online {
        id: String,
        stream_url: String,
        image_url: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_secs: u64,
    pub source: TrackSource,
}

impl Track {
    pub fn key(&self) -> String {
        match &self.source {
            TrackSource::Local(p) => p.to_string_lossy().to_string(),
            TrackSource::Online { id, .. } => format!("online:{id}"),
        }
    }

    pub fn from_online(o: OnlineTrack) -> Self {
        Self {
            title: o.title,
            artist: o.artist,
            album: o.album,
            duration_secs: o.duration_secs,
            source: TrackSource::Online {
                id: o.id,
                stream_url: o.stream_url,
                image_url: o.image_url,
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Playlist {
    pub name: String,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryData {
    pub folders: Vec<PathBuf>,
    pub local_tracks: Vec<Track>,
    pub liked_tracks: Vec<Track>,
    pub history: Vec<Track>,
    pub playlists: Vec<Playlist>,
    pub eq_gains: [f32; 10],
    pub discord_enabled: bool,
}

impl Default for LibraryData {
    fn default() -> Self {
        Self {
            folders: Vec::new(),
            local_tracks: Vec::new(),
            liked_tracks: Vec::new(),
            history: Vec::new(),
            playlists: Vec::new(),
            eq_gains: [0.0; 10],
            discord_enabled: true,
        }
    }
}

pub fn data_file_path() -> PathBuf {
    let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("beatwave-rs").join("library.json")
}

pub fn load_library() -> LibraryData {
    let path = data_file_path();
    if let Ok(bytes) = std::fs::read(&path) {
        if let Ok(data) = serde_json::from_slice::<LibraryData>(&bytes) {
            return data;
        }
    }
    LibraryData::default()
}

pub fn save_library(data: &LibraryData) {
    let path = data_file_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_vec_pretty(data) {
        let _ = std::fs::write(path, json);
    }
}

pub fn scan_folders(folders: &[PathBuf]) -> Vec<Track> {
    let mut tracks = Vec::new();
    for folder in folders {
        for entry in WalkDir::new(folder).follow_links(true).into_iter().flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if !AUDIO_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()) {
                continue;
            }
            tracks.push(read_track_metadata(path));
        }
    }
    tracks.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    tracks
}

pub fn read_track_metadata(path: &Path) -> Track {
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Track")
        .to_string();

    if let Ok(tagged_file) = Probe::open(path).and_then(|p| p.read()) {
        let duration_secs = tagged_file.properties().duration().as_secs();
        let tag = tagged_file.primary_tag().or_else(|| tagged_file.first_tag());

        let title = tag
            .and_then(|t| t.title().map(|s| s.to_string()))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(fallback_title);
        let artist = tag
            .and_then(|t| t.artist().map(|s| s.to_string()))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Unknown Artist".to_string());
        let album = tag
            .and_then(|t| t.album().map(|s| s.to_string()))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Unknown Album".to_string());

        Track {
            title,
            artist,
            album,
            duration_secs,
            source: TrackSource::Local(path.to_path_buf()),
        }
    } else {
        Track {
            title: fallback_title,
            artist: "Unknown Artist".to_string(),
            album: "Unknown Album".to_string(),
            duration_secs: 0,
            source: TrackSource::Local(path.to_path_buf()),
        }
    }
}

pub fn extract_cover_art(path: &Path) -> Option<Vec<u8>> {
    let tagged_file = Probe::open(path).ok()?.read().ok()?;
    let tag = tagged_file.primary_tag().or_else(|| tagged_file.first_tag())?;
    tag.pictures().first().map(|p| p.data().to_vec())
}

pub fn format_duration(secs: u64) -> String {
    let m = secs / 60;
    let s = secs % 60;
    format!("{m}:{s:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_durations_correctly() {
        assert_eq!(format_duration(0), "0:00");
        assert_eq!(format_duration(65), "1:05");
        assert_eq!(format_duration(600), "10:00");
    }
}
