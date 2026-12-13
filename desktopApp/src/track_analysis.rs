use serde::{Deserialize, Serialize};

pub const STATUS_READY: &str = "ready";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnergySample {
    pub time: f64,
    pub energy: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MixCandidate {
    pub time: f64,
    pub score: f64,
    #[serde(rename = "type")]
    pub candidate_type: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RankedMixCandidate {
    pub time: f64,
    pub score: f64,
    #[serde(rename = "type")]
    pub candidate_type: String,
    pub rank_score: f64,
    pub discarded_music_seconds: f64,
    pub measured: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MixOutAnchor {
    pub time: f64,
    #[serde(rename = "type")]
    pub anchor_type: String,
    pub discarded_music_seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransitionTier {
    Beatmatched,
    DjAssisted,
    PlainCrossfade,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransitionPolicyVerdict {
    pub tier: TransitionTier,
    pub reasons: Vec<String>,
    pub beat_confidence: f64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TrackAnalysis {
    pub status: String,
    pub track_id: String,
    pub duration: f64,
    pub bpm: f64,
    pub beat_interval: f64,
    pub beat_confidence: f64,
    pub downbeats: Vec<f64>,
    pub phrase_boundaries: Vec<f64>,
    pub first_beat: f64,
    pub key: String,
    pub key_confidence: f64,
    pub audible_start_time: Option<f64>,
    pub pickup_time: Option<f64>,
    pub intro_end_time: f64,
    pub content_end_time: f64,
    pub outro_start_time: f64,
    pub mix_in_time: f64,
    pub mix_out_time: f64,
    pub mix_in_candidates: Vec<MixCandidate>,
    pub mix_out_candidates: Vec<MixCandidate>,
    pub energy_curve: Vec<EnergySample>,
    pub low_energy_curve: Vec<EnergySample>,
    pub vocal_activity_mask: Vec<f64>,
    pub vocal_probability: f64,
}

impl TrackAnalysis {
    pub fn is_usable(&self) -> bool {
        self.status == STATUS_READY && self.bpm > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usability_requires_ready_and_positive_bpm() {
        let mut a = TrackAnalysis::default();
        assert!(!a.is_usable());

        a.status = STATUS_READY.to_string();
        assert!(!a.is_usable());

        a.bpm = 128.0;
        assert!(a.is_usable());
    }
}
