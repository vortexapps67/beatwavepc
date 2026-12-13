use lofty::file::TaggedFileExt;
use lofty::probe::Probe;
use lofty::tag::ItemKey;
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Deserialize)]
struct LrcLibResponse {
    #[serde(rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
    #[serde(rename = "plainLyrics")]
    plain_lyrics: Option<String>,
}

pub async fn fetch_online_lyrics(
    title: &str,
    artist: &str,
    album: &str,
    duration_secs: u64,
) -> TrackLyrics {
    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
    else {
        return TrackLyrics::default();
    };

    let resp = client
        .get("https://lrclib.net/api/get")
        .query(&[
            ("track_name", title),
            ("artist_name", artist),
            ("album_name", album),
            ("duration", &duration_secs.to_string()),
        ])
        .send()
        .await;

    let Ok(r) = resp else {
        return TrackLyrics::default();
    };
    if !r.status().is_success() {
        return TrackLyrics::default();
    }
    let Ok(data) = r.json::<LrcLibResponse>().await else {
        return TrackLyrics::default();
    };

    if let Some(synced) = data.synced_lyrics.filter(|s| !s.trim().is_empty()) {
        return parse_lyrics(&synced);
    }
    if let Some(plain) = data.plain_lyrics.filter(|s| !s.trim().is_empty()) {
        return parse_lyrics(&plain);
    }
    TrackLyrics::default()
}

#[derive(Debug, Clone)]
pub struct LyricLine {
    pub timestamp: Option<Duration>,
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct TrackLyrics {
    pub synced: bool,
    pub lines: Vec<LyricLine>,
}

pub fn load_embedded_lyrics(path: &Path) -> TrackLyrics {
    let Ok(probe) = Probe::open(path) else {
        return TrackLyrics::default();
    };
    let Ok(tagged) = probe.read() else {
        return TrackLyrics::default();
    };
    let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) else {
        return TrackLyrics::default();
    };

    let raw = tag
        .get_string(&ItemKey::Lyrics)
        .map(str::to_string)
        .unwrap_or_default();

    if raw.trim().is_empty() {
        return TrackLyrics::default();
    }

    parse_lyrics(&raw)
}

pub fn parse_lyrics(raw: &str) -> TrackLyrics {
    let mut lines = Vec::new();
    let mut any_synced = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((ts, text)) = parse_lrc_line(trimmed) {
            any_synced = true;
            lines.push(LyricLine {
                timestamp: Some(ts),
                text: text.to_string(),
            });
        } else {
            lines.push(LyricLine {
                timestamp: None,
                text: trimmed.to_string(),
            });
        }
    }

    if any_synced {
        lines.sort_by_key(|l| l.timestamp.unwrap_or(Duration::MAX));
    }

    TrackLyrics {
        synced: any_synced,
        lines,
    }
}

fn parse_lrc_line(line: &str) -> Option<(Duration, &str)> {
    let rest = line.strip_prefix('[')?;
    let (tag, text) = rest.split_once(']')?;
    let (mins_str, secs_str) = tag.split_once(':')?;
    let mins: u64 = mins_str.trim().parse().ok()?;
    let secs: f64 = secs_str.trim().parse().ok()?;
    let total_ms = (mins * 60_000) + (secs * 1000.0) as u64;
    Some((Duration::from_millis(total_ms), text.trim()))
}

pub fn active_lyric_index(lyrics: &TrackLyrics, position: Duration) -> Option<usize> {
    if !lyrics.synced || lyrics.lines.is_empty() {
        return None;
    }
    let mut active = None;
    for (i, line) in lyrics.lines.iter().enumerate() {
        if let Some(ts) = line.timestamp {
            if ts <= position {
                active = Some(i);
            } else {
                break;
            }
        }
    }
    active
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synced_lrc_and_tracks_active_line() {
        let raw = "[00:05.00] First line\n[00:12.50] Second line\n";
        let lyrics = parse_lyrics(raw);
        assert!(lyrics.synced);
        assert_eq!(lyrics.lines.len(), 2);
        assert_eq!(active_lyric_index(&lyrics, Duration::from_secs(3)), None);
        assert_eq!(active_lyric_index(&lyrics, Duration::from_secs(6)), Some(0));
        assert_eq!(active_lyric_index(&lyrics, Duration::from_secs(15)), Some(1));
    }
}
