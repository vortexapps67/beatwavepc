use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PartyTrack {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub thumbnail_url: Option<String>,
    pub duration_ms: Option<i64>,
    pub from_autoplay: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PartyMember {
    pub member_id: String,
    pub user_id: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub is_host: bool,
    pub connected: bool,
    pub joined_at_ms: i64,
    pub last_seen_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PartyPlayback {
    pub seq: i64,
    pub track: Option<PartyTrack>,
    pub queue_seq: i64,
    pub queue_length: i32,
    pub queue_index: i32,
    pub is_playing: bool,
    pub position_ms: i64,
    pub anchor_ms: i64,
    pub effective_position_ms: i64,
    pub updated_by: Option<String>,
    pub started_by: Option<String>,
    pub started_by_name: Option<String>,
    pub autoplay_enabled: bool,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PartyQueue {
    pub seq: i64,
    pub index: i32,
    pub items: Vec<PartyTrack>,
}

impl Default for PartyQueue {
    fn default() -> Self {
        Self {
            seq: 0,
            index: -1,
            items: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PartySnapshot {
    pub code: String,
    pub created_at_ms: i64,
    pub max_members: i32,
    pub host_only_control: bool,
    pub members: Vec<PartyMember>,
    pub playback: PartyPlayback,
    pub queue: PartyQueue,
    pub server_ms: i64,
}

impl Default for PartySnapshot {
    fn default() -> Self {
        Self {
            code: String::new(),
            created_at_ms: 0,
            max_members: 5,
            host_only_control: false,
            members: Vec::new(),
            playback: PartyPlayback::default(),
            queue: PartyQueue::default(),
            server_ms: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PartyPreviewMember {
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub is_host: bool,
}

impl Default for PartyPreviewMember {
    fn default() -> Self {
        Self {
            display_name: String::new(),
            avatar_url: None,
            is_host: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PartyPreview {
    pub code: String,
    pub host_name: String,
    pub member_count: i32,
    pub max_members: i32,
    pub is_full: bool,
    pub members: Vec<PartyPreviewMember>,
}

impl Default for PartyPreview {
    fn default() -> Self {
        Self {
            code: String::new(),
            host_name: String::new(),
            member_count: 0,
            max_members: 5,
            is_full: false,
            members: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartyMembership {
    pub code: String,
    pub token: String,
    pub you: PartyMember,
    pub party: PartySnapshot,
    #[serde(default)]
    pub server_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartyActivity {
    pub action: String,
    pub by: String,
    pub at_ms: i64,
    #[serde(default)]
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinRequest {
    pub user_id: String,
    pub device_id: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub max_members: Option<i32>,
    pub autoplay_enabled: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ApiError {
    #[serde(rename = "error")]
    pub code: String,
    pub message: String,
}
