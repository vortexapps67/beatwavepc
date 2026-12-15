//! Local music library scanner

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Result;
use beatwave_core::model::{Track, TrackKey, TrackSource};
use beatwave_core::error::BeatWaveError;
use lofty::{file::{AudioFile, TaggedFileExt}, probe::Probe, tag::Accessor};
use walkdir::WalkDir;
use tracing::{debug, warn};

pub const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "wav", "ogg", "m4a", "aac", "opus", "wma", "alac", "aiff", "aif", "ape", "wv", "tta", "tak"
];

/// Scan folders for music files
pub async fn scan_folders(folders: &[PathBuf]) -> Result<Vec<Track>> {
    let mut tracks = Vec::new();

    for folder in folders {
        if !folder.exists() {
            warn!("Folder does not exist: {:?}", folder);
            continue;
        }

        for entry in WalkDir::new(folder).follow_links(true).into_iter().filter_map(|e| e.ok()) {
            let path = entry.path();

            if !path.is_file() {
                continue;
            }

            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if !AUDIO_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()) {
                    continue;
                }
            } else {
                continue;
            }

            let track = read_track_metadata(path);
            tracks.push(track);
        }
    }

    // Sort by title
    tracks.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));

    Ok(tracks)
}

/// Read metadata from a single audio file
pub fn read_track_metadata(path: &Path) -> Track {
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Track")
        .to_string();

    if let Ok(tagged_file) = Probe::open(path).and_then(|p| p.read()) {
        let duration = tagged_file.properties().duration();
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

        let track_number = tag.and_then(|t| t.track());
        let disc_number = tag.and_then(|t| t.disk());
        let year = tag.and_then(|t| t.year());
        let genre = tag.and_then(|t| t.genre().map(|s| s.to_string()));

        // Extract cover art
        let cover_art = tag
            .and_then(|t| t.pictures().first())
            .map(|p| p.data().to_vec());

        Track {
            id: TrackKey::Local(path.to_string_lossy().to_string()),
            title,
            artist,
            album,
            album_id: None,
            duration,
            source: TrackSource::Local { path: path.to_path_buf() },
            track_number,
            disc_number,
            year,
            genre,
            cover_art,
        }
    } else {
        Track {
            id: TrackKey::Local(path.to_string_lossy().to_string()),
            title: fallback_title,
            artist: "Unknown Artist".to_string(),
            album: "Unknown Album".to_string(),
            album_id: None,
            duration: Duration::ZERO,
            source: TrackSource::Local { path: path.to_path_buf() },
            track_number: None,
            disc_number: None,
            year: None,
            genre: None,
            cover_art: None,
        }
    }
}

/// Extract cover art from audio file
pub fn extract_cover_art(path: &Path) -> Option<Vec<u8>> {
    let tagged_file = Probe::open(path).ok()?.read().ok()?;
    let tag = tagged_file.primary_tag().or_else(|| tagged_file.first_tag())?;
    tag.pictures().first().map(|p| p.data().to_vec())
}

/// Get supported audio extensions
pub fn supported_extensions() -> &'static [&'static str] {
    AUDIO_EXTENSIONS
}