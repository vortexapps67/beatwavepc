use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const ROW_ART_PX: u32 = 160;
pub const CARD_ART_PX: u32 = 480;
pub const HEADER_ART_PX: u32 = 720;
pub const NOTIFICATION_ART_PX: u32 = 544;
pub const PLAYER_ART_PX: u32 = 1200;

const REPEAT_SHELF_SHARE: f64 = 0.6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum QueueTier {
    UserQueue,
    #[default]
    Context,
    Autoplay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BrowseType {
    Album,
    Artist,
    Playlist,
    #[default]
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaybackSourceType {
    Home,
    Search,
    History,
    Replay,
    Explore,
    Browse,
    SharedLink,
    Queue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtistRef {
    pub name: String,
    pub browse_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Song {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub thumbnail_url: Option<String>,
    pub duration_text: Option<String>,
    pub artist_id: Option<String>,
    pub artists: Vec<ArtistRef>,
    pub album_id: Option<String>,
    pub album_name: Option<String>,
    pub is_video: bool,
    pub is_video_origin: bool,
    pub set_video_id: Option<String>,
    pub queue_tier: QueueTier,
    pub queue_entry_id: Option<String>,
    pub radio_name: Option<String>,
    pub local_uri: Option<String>,
    pub download_format: Option<String>,
    pub local_path: Option<String>,
    pub local_date_added_seconds: Option<i64>,
    pub local_date_modified_seconds: Option<i64>,
    pub source_quality: Option<String>,
    pub is_explicit: Option<bool>,
    pub playback_source: Option<String>,
    pub playback_source_type: Option<PlaybackSourceType>,
    pub playback_source_id: Option<String>,
}

impl Song {
    pub fn from_autoplay(&self) -> bool {
        self.queue_tier == QueueTier::Autoplay
    }

    pub fn artwork_at(&self, px: u32) -> Option<String> {
        artwork_at(self.thumbnail_url.as_deref(), px)
    }

    pub fn is_same_track_as(&self, other: Option<&Song>) -> bool {
        match other {
            Some(o) => self.title == o.title && self.artist == o.artist,
            None => false,
        }
    }

    pub fn duration_millis(&self) -> i64 {
        duration_millis(self.duration_text.as_deref())
    }
}

pub fn duration_millis(raw: Option<&str>) -> i64 {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return 0;
    };
    let mut numbers = Vec::with_capacity(3);
    for part in trimmed.split(':') {
        let Ok(n) = part.trim().parse::<i64>() else {
            return 0;
        };
        numbers.push(n);
    }
    let seconds = match numbers.as_slice() {
        [m, s] => m.saturating_mul(60).saturating_add(*s),
        [h, m, s] => h
            .saturating_mul(3_600)
            .saturating_add(m.saturating_mul(60))
            .saturating_add(*s),
        _ => return 0,
    };
    seconds.saturating_mul(1_000).max(0)
}

pub fn artwork_at(url: Option<&str>, px: u32) -> Option<String> {
    let s = url?;
    let bytes = s.as_bytes();
    let replacement = format!("w{px}-h{px}");
    let mut out = String::with_capacity(s.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'w' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 && j + 1 < bytes.len() && bytes[j] == b'-' && bytes[j + 1] == b'h' {
                let mut k = j + 2;
                while k < bytes.len() && bytes[k].is_ascii_digit() {
                    k += 1;
                }
                if k > j + 2 {
                    out.push_str(&replacement);
                    i = k;
                    continue;
                }
            }
        }
        if let Some(ch) = s[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    Some(out)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowseItem {
    pub browse_id: String,
    pub title: String,
    pub subtitle: String,
    pub thumbnail_url: Option<String>,
    pub browse_type: BrowseType,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchResult {
    TopTrack(Song),
    Track(Song),
    Browse(BrowseItem),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchFilter {
    All,
    Songs,
    Videos,
    Albums,
    Artists,
    Playlists,
}

impl SearchFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Songs => "Songs",
            Self::Videos => "Videos",
            Self::Albums => "Albums",
            Self::Artists => "Artists",
            Self::Playlists => "Playlists",
        }
    }

    pub fn params(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Songs => Some("EgWKAQIIAWoKEAkQChAFEAMQBA=="),
            Self::Videos => Some("EgWKAQIQAWoKEAkQChAFEAMQBA=="),
            Self::Albums => Some("EgWKAQIYAWoKEAkQChAFEAMQBA=="),
            Self::Artists => Some("EgWKAQIgAWoKEAkQChAFEAMQBA=="),
            Self::Playlists => Some("EgWKAQIoAWoKEAkQChAFEAMQBA=="),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShelfItem {
    pub title: String,
    pub subtitle: String,
    pub thumbnail_url: Option<String>,
    pub video_id: Option<String>,
    pub browse_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub name: String,
    pub email: String,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountChannel {
    pub name: String,
    pub subtitle: String,
    pub thumbnail_url: Option<String>,
    pub page_id: Option<String>,
    pub data_sync_id: Option<String>,
    pub active_on_web: bool,
}

impl AccountChannel {
    pub fn key(&self) -> &str {
        self.page_id
            .as_deref()
            .or(self.data_sync_id.as_deref())
            .unwrap_or(&self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct HomeShelf {
    pub title: String,
    pub items: Vec<ShelfItem>,
    pub subtitle: String,
    pub more_browse_id: Option<String>,
    pub more_params: Option<String>,
}

impl HomeShelf {
    fn browse_keys(&self) -> HashSet<&str> {
        self.items
            .iter()
            .filter_map(|item| item.browse_id.as_deref())
            .collect()
    }
}

pub fn without_repeats_of(shelves: Vec<HomeShelf>, existing: &[HomeShelf]) -> Vec<HomeShelf> {
    let mut shown: Vec<HomeShelf> = existing.to_vec();
    let mut kept = Vec::with_capacity(shelves.len());

    for shelf in shelves {
        let keys = shelf.browse_keys();
        let repeat = !keys.is_empty()
            && shown.iter().any(|other| {
                let other_keys = other.browse_keys();
                let shared = other_keys.iter().filter(|k| keys.contains(*k)).count();
                let min_len = shelf.items.len().min(other.items.len()) as f64;
                shared > 0 && (shared as f64) >= REPEAT_SHELF_SHARE * min_len
            });
        if !repeat {
            shown.push(shelf.clone());
            kept.push(shelf);
        }
    }

    kept
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HomeFeed {
    pub shelves: Vec<HomeShelf>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoodGenreSection {
    pub title: String,
    pub items: Vec<MoodGenre>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoodGenre {
    pub title: String,
    pub browse_id: String,
    pub params: Option<String>,
    pub thumbnail_url: Option<String>,
    pub stripe_color: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LibraryPage {
    pub liked_songs: Vec<Song>,
    pub library_songs: Vec<Song>,
    pub shelves: Vec<HomeShelf>,
    pub liked_continuation: Option<String>,
}

impl LibraryPage {
    pub fn is_empty(&self) -> bool {
        self.liked_songs.is_empty() && self.library_songs.is_empty() && self.shelves.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryState {
    pub playlist_id: String,
    pub saved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubscriptionState {
    pub channel_id: String,
    pub subscribed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiState<T> {
    Loading,
    Success(T),
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetailPage {
    pub browse_id: String,
    pub title: String,
    pub subtitle: String,
    pub thumbnail_url: Option<String>,
    pub songs: UiState<Vec<Song>>,
    pub browse_type: BrowseType,
    pub sections: Vec<HomeShelf>,
    pub suggested_songs: Vec<Song>,
    pub library: Option<LibraryState>,
    pub description: Option<String>,
    pub subscriber_count_text: Option<String>,
    pub monthly_listener_count: Option<String>,
    pub subscription: Option<SubscriptionState>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtistPage {
    pub songs: Vec<Song>,
    pub more_songs_browse_id: Option<String>,
    pub sections: Vec<HomeShelf>,
    pub thumbnail_url: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub subscriber_count_text: Option<String>,
    pub monthly_listener_count: Option<String>,
    pub subscription: Option<SubscriptionState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LikeStatus {
    Like,
    Dislike,
    Indifferent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaylistPrivacy {
    Private,
    Unlisted,
    Public,
}

impl PlaylistPrivacy {
    pub fn label(self) -> &'static str {
        match self {
            Self::Private => "Private",
            Self::Unlisted => "Unlisted",
            Self::Public => "Public",
        }
    }

    pub fn api_value(self) -> &'static str {
        match self {
            Self::Private => "PRIVATE",
            Self::Unlisted => "UNLISTED",
            Self::Public => "PUBLIC",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserPlaylist {
    pub playlist_id: String,
    pub title: String,
    pub subtitle: String,
    pub thumbnail_url: Option<String>,
}

impl UserPlaylist {
    pub fn browse_id(&self) -> String {
        format!("VL{}", self.playlist_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SongMenu {
    pub like_status: Option<LikeStatus>,
    pub in_library: bool,
    pub add_to_library_token: Option<String>,
    pub remove_from_library_token: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn album(id: &str) -> ShelfItem {
        ShelfItem {
            title: id.to_string(),
            subtitle: String::new(),
            thumbnail_url: None,
            video_id: None,
            browse_id: Some(id.to_string()),
        }
    }

    fn song(id: &str) -> ShelfItem {
        ShelfItem {
            title: id.to_string(),
            subtitle: String::new(),
            thumbnail_url: None,
            video_id: Some(id.to_string()),
            browse_id: None,
        }
    }

    #[test]
    fn duration_is_shared_across_targets() {
        assert_eq!(225_000, duration_millis(Some("3:45")));
        assert_eq!(3_723_000, duration_millis(Some("1:02:03")));
        assert_eq!(0, duration_millis(Some("not-a-duration")));
        assert_eq!(0, duration_millis(None));
    }

    #[test]
    fn artwork_size_hint_is_shared_across_targets() {
        assert_eq!(
            Some("https://example.test/w720-h720.jpg".to_string()),
            artwork_at(Some("https://example.test/w120-h120.jpg"), 720)
        );
        assert_eq!(
            Some("https://example.test/cover.jpg".to_string()),
            artwork_at(Some("https://example.test/cover.jpg"), 720)
        );
    }

    #[test]
    fn a_reordered_release_shelf_under_another_title_is_a_repeat() {
        let albums = HomeShelf {
            title: "Albums & singles".to_string(),
            items: (1..=10).map(|i| album(&format!("a{i}"))).collect(),
            ..Default::default()
        };
        let mut reordered_items: Vec<ShelfItem> =
            (2..=10).rev().map(|i| album(&format!("a{i}"))).collect();
        reordered_items.push(album("b"));
        let reordered = HomeShelf {
            title: "New albums & singles".to_string(),
            items: reordered_items,
            ..Default::default()
        };

        let mut other_items: Vec<ShelfItem> =
            (1..=10).map(|i| album(&format!("c{i}"))).collect();
        other_items.push(album("a1"));
        let other = HomeShelf {
            title: "Charts".to_string(),
            items: other_items,
            ..Default::default()
        };

        assert_eq!(
            vec![other.clone()],
            without_repeats_of(vec![reordered.clone(), other], &[albums.clone()])
        );
        assert_eq!(
            vec![albums.clone()],
            without_repeats_of(vec![albums, reordered], &[])
        );
    }

    #[test]
    fn song_shelves_and_a_few_shared_albums_are_kept() {
        let recents = HomeShelf {
            title: "Recents".to_string(),
            items: (1..=10).map(|i| song(&format!("s{i}"))).collect(),
            ..Default::default()
        };
        let mut listen_again_items: Vec<ShelfItem> =
            (1..=10).map(|i| song(&format!("s{i}"))).collect();
        listen_again_items.push(album("a1"));
        listen_again_items.push(album("a2"));
        let listen_again = HomeShelf {
            title: "Listen again".to_string(),
            items: listen_again_items,
            ..Default::default()
        };
        let albums = HomeShelf {
            title: "Albums & singles".to_string(),
            items: (1..=10).map(|i| album(&format!("a{i}"))).collect(),
            ..Default::default()
        };

        assert_eq!(
            vec![listen_again.clone()],
            without_repeats_of(vec![listen_again], &[recents, albums])
        );
    }
}
