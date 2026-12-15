//! Lyrics parsing utilities

use std::time::Duration;

use beatwave_core::model::{LyricLine, TrackLyrics};

/// Parse LRC format lyrics
pub fn parse_lrc(content: &str) -> TrackLyrics {
    let mut lines = Vec::new();
    let mut any_synced = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if let Some((timestamp, text)) = parse_lrc_line(trimmed) {
            any_synced = true;
            lines.push(LyricLine {
                timestamp: Some(timestamp),
                text: text.to_string(),
                translation: None,
                romanization: None,
            });
        } else {
            lines.push(LyricLine {
                timestamp: None,
                text: trimmed.to_string(),
                translation: None,
                romanization: None,
            });
        }
    }

    if any_synced {
        lines.sort_by_key(|l| l.timestamp.unwrap_or(Duration::MAX));
    }

    TrackLyrics {
        synced: any_synced,
        lines,
        source: "lrc".to_string(),
        language: None,
    }
}

/// Parse a single LRC line
fn parse_lrc_line(line: &str) -> Option<(Duration, &str)> {
    // Format: [mm:ss.xx]text or [mm:ss]text
    let rest = line.strip_prefix('[')?;
    let (tag, text) = rest.split_once(']')?;
    let (mins_str, secs_str) = tag.split_once(':')?;

    let mins: u64 = mins_str.trim().parse().ok()?;
    let secs: f64 = secs_str.trim().parse().ok()?;
    let total_ms = (mins * 60_000) + (secs * 1000.0) as u64;

    Some((Duration::from_millis(total_ms), text.trim()))
}

/// Parse plain text lyrics (no timestamps)
pub fn parse_plain(content: &str) -> TrackLyrics {
    let lines: Vec<LyricLine> = content
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| LyricLine {
            timestamp: None,
            text: l.trim().to_string(),
            translation: None,
            romanization: None,
        })
        .collect();

    TrackLyrics {
        synced: false,
        lines,
        source: "plain".to_string(),
        language: None,
    }
}

/// Parse TTML lyrics (used by YouTube)
pub fn parse_ttml(content: &str) -> TrackLyrics {
    // TTML parsing would go here
    // For now, return empty
    TrackLyrics::default()
}

/// Extract embedded lyrics from audio file
pub fn extract_embedded_lyrics(path: &std::path::Path) -> TrackLyrics {
    // Try ID3 SYLT first (synced)
    if let Ok(lyrics) = extract_id3_sylt(path) {
        return lyrics;
    }

    // Try ID3 USLT (unsynced)
    if let Ok(lyrics) = extract_id3_uslt(path) {
        return lyrics;
    }

    // Try Vorbis comments (FLAC/OGG)
    if let Ok(lyrics) = extract_vorbis_lyrics(path) {
        return lyrics;
    }

    TrackLyrics::default()
}

fn extract_id3_sylt(path: &std::path::Path) -> Result<TrackLyrics, Box<dyn std::error::Error>> {
    let tag = id3::Tag::read_from_path(path)?;
    if let Some(sylt) = tag.synchronised_lyrics().next() {
        let content: String = sylt
            .content
            .iter()
            .map(|(ts, line)| format!("[{:02}:{:02}.{:02}] {}", ts / 60000, (ts / 1000) % 60, (ts % 1000) / 10, line))
            .collect::<Vec<_>>()
            .join("\n");
        return Ok(parse_lrc(&content));
    }
    Err("No SYLT frame".into())
}

fn extract_id3_uslt(path: &std::path::Path) -> Result<TrackLyrics, Box<dyn std::error::Error>> {
    let tag = id3::Tag::read_from_path(path)?;
    if let Some(uslt) = tag.lyrics().next() {
        return Ok(parse_plain(&uslt.text));
    }
    Err("No USLT frame".into())
}

fn extract_vorbis_lyrics(path: &std::path::Path) -> Result<TrackLyrics, Box<dyn std::error::Error>> {
    use lofty::{file::TaggedFileExt, probe::Probe};
    let tagged = Probe::open(path)?.read()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag());

    if let Some(tag) = tag {
        if let Some(lyrics) = tag.get_string(&lofty::tag::ItemKey::Lyrics) {
            return Ok(parse_plain(lyrics));
        }
    }

    Err("No lyrics in Vorbis comments".into())
}