//! Transition planner (port of Kotlin TransitionPlanner)

use beatwave_core::model::{TrackAnalysis, TransitionPlan, TransitionStyle};

/// Plan a transition between two tracks
pub fn plan_transition(
    outgoing: &TrackAnalysis,
    incoming: &TrackAnalysis,
    outgoing_duration: f64,
    incoming_duration: f64,
    advanced: bool,
) -> TransitionPlan {
    // Assess transition tier
    let tier = assess_transition_tier(outgoing, incoming, advanced);

    match tier {
        TransitionTier::Gapless => plan_gapless(outgoing, incoming),
        TransitionTier::Beatmatched => plan_beatmatched(outgoing, incoming, outgoing_duration, incoming_duration, advanced),
        TransitionTier::Filter => plan_filter(outgoing, incoming, outgoing_duration, incoming_duration, advanced),
        TransitionTier::Standard => plan_standard(outgoing, outgoing_duration),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TransitionTier {
    Gapless,
    Beatmatched,
    Filter,
    Standard,
}

fn assess_transition_tier(
    outgoing: &TrackAnalysis,
    incoming: &TrackAnalysis,
    advanced: bool,
) -> TransitionTier {
    // Check for gapless (same album)
    if false { // Would check album ID
        return TransitionTier::Gapless;
    }

    // Check for beatmatching
    if can_beatmatch(outgoing, incoming) {
        return TransitionTier::Beatmatched;
    }

    // Check for filter transition
    if can_filter_transition(outgoing, incoming) {
        return TransitionTier::Filter;
    }

    TransitionTier::Standard
}

fn can_beatmatch(outgoing: &TrackAnalysis, incoming: &TrackAnalysis) -> bool {
    let Some(out_bpm) = outgoing.bpm else { return false };
    let Some(in_bpm) = incoming.bpm else { return false };
    let Some(out_conf) = outgoing.beat_confidence else { return false };
    let Some(in_conf) = incoming.beat_confidence else { return false };

    if out_conf < 0.5 || in_conf < 0.5 {
        return false;
    }

    // Check tempo compatibility
    let ratio = in_bpm / out_bpm;
    let normalized_ratio = if ratio > 1.5 { ratio / 2.0 } else if ratio < 0.67 { ratio * 2.0 } else { ratio };

    (normalized_ratio - 1.0).abs() < 0.1
}

fn can_filter_transition(_outgoing: &TrackAnalysis, _incoming: &TrackAnalysis) -> bool {
    true // Always possible as fallback
}

fn plan_gapless(_outgoing: &TrackAnalysis, _incoming: &TrackAnalysis) -> TransitionPlan {
    TransitionPlan {
        should_start: false,
        marker_visible: false,
        blocked: false,
        reason: "gapless".to_string(),
        transition_start: 0.0,
        transition_end: 0.0,
        fade_seconds: 0.0,
        transition_style: TransitionStyle::Gapless,
        incoming_cue_time: 0.0,
        incoming_handoff_time: 0.0,
        incoming_playback_rate: 1.0,
        outgoing_playback_rate: 1.0,
        ..Default::default()
    }
}

fn plan_beatmatched(
    outgoing: &TrackAnalysis,
    incoming: &TrackAnalysis,
    outgoing_duration: f64,
    incoming_duration: f64,
    _advanced: bool,
) -> TransitionPlan {
    let out_bpm = outgoing.bpm.unwrap_or(120.0);
    let in_bpm = incoming.bpm.unwrap_or(120.0);

    let stretch_ratio = out_bpm / in_bpm;
    let beat_seconds = 60.0 / out_bpm;

    // Find mix-in point for incoming
    let incoming_cue = find_mix_in_point(incoming, incoming_duration * 0.25);
    let incoming_handoff = incoming_cue + 8.0 * (60.0 / in_bpm);

    // Find mix-out point for outgoing
    let mix_out = find_mix_out_point(outgoing, outgoing_duration);
    let transition_end = mix_out.min(outgoing_duration);
    let transition_start = transition_end - 8.0 * beat_seconds;

    TransitionPlan {
        should_start: false,
        marker_visible: true,
        blocked: false,
        reason: "beatmatched".to_string(),
        transition_start,
        transition_end,
        fade_seconds: transition_end - transition_start,
        transition_style: TransitionStyle::DjBlend,
        incoming_cue_time: incoming_cue,
        incoming_handoff_time: incoming_handoff,
        incoming_playback_rate: stretch_ratio.clamp(0.9, 1.1),
        outgoing_playback_rate: 1.0,
        handoff_start_seconds: 0.0,
        handoff_duration: transition_end - transition_start,
        pickup_seconds: incoming.audible_start_time.unwrap_or(0.0),
        transition_beats: 8,
        bass_swap: true,
        handoff_fraction: 0.5,
        bed_position: 0.5,
        bass_swap_fraction: 0.7,
        filter_sweep: 0.0,
        vocal_overlap: 0.0,
        outgoing_bpm: out_bpm,
        incoming_bpm: in_bpm,
        beat_seconds,
        phase_lock: true,
        echo_seconds: 0.0,
        ..Default::default()
    }
}

fn plan_filter(
    outgoing: &TrackAnalysis,
    incoming: &TrackAnalysis,
    outgoing_duration: f64,
    incoming_duration: f64,
    _advanced: bool,
) -> TransitionPlan {
    let out_bpm = outgoing.bpm.unwrap_or(120.0);
    let beat_seconds = 60.0 / out_bpm;

    let transition_end = outgoing_duration;
    let transition_start = transition_end - 8.0 * beat_seconds;
    let incoming_cue = find_mix_in_point(incoming, incoming_duration * 0.25);

    TransitionPlan {
        should_start: false,
        marker_visible: true,
        blocked: false,
        reason: "filter".to_string(),
        transition_start,
        transition_end,
        fade_seconds: transition_end - transition_start,
        transition_style: TransitionStyle::DjFilter,
        incoming_cue_time: incoming_cue,
        incoming_handoff_time: incoming_cue + 8.0 * (60.0 / incoming.bpm.unwrap_or(120.0)),
        incoming_playback_rate: 1.0,
        outgoing_playback_rate: 1.0,
        handoff_start_seconds: 0.0,
        handoff_duration: transition_end - transition_start,
        pickup_seconds: incoming.audible_start_time.unwrap_or(0.0),
        transition_beats: 8,
        bass_swap: false,
        handoff_fraction: 0.5,
        bed_position: 0.5,
        bass_swap_fraction: 0.7,
        filter_sweep: 1.0,
        vocal_overlap: 0.0,
        outgoing_bpm: out_bpm,
        incoming_bpm: incoming.bpm.unwrap_or(120.0),
        beat_seconds,
        phase_lock: false,
        echo_seconds: 0.0,
        ..Default::default()
    }
}

fn plan_standard(outgoing: &TrackAnalysis, outgoing_duration: f64) -> TransitionPlan {
    let fade_seconds = 8.0_f64.min(outgoing_duration * 0.5);
    let transition_start = outgoing_duration - fade_seconds;

    TransitionPlan {
        should_start: false,
        marker_visible: true,
        blocked: false,
        reason: "standard".to_string(),
        transition_start,
        transition_end: outgoing_duration,
        fade_seconds,
        transition_style: TransitionStyle::EqualPower,
        incoming_cue_time: 0.0,
        incoming_handoff_time: 0.0,
        incoming_playback_rate: 1.0,
        outgoing_playback_rate: 1.0,
        handoff_start_seconds: 0.0,
        handoff_duration: fade_seconds,
        pickup_seconds: 0.0,
        transition_beats: 0,
        bass_swap: false,
        handoff_fraction: 0.5,
        bed_position: 0.5,
        bass_swap_fraction: 0.7,
        filter_sweep: 0.0,
        vocal_overlap: 0.0,
        outgoing_bpm: outgoing.bpm.unwrap_or(0.0),
        incoming_bpm: 0.0,
        beat_seconds: 0.0,
        phase_lock: false,
        echo_seconds: 0.0,
        ..Default::default()
    }
}

fn find_mix_in_point(analysis: &TrackAnalysis, latest: f64) -> f64 {
    // Prefer analyzed mix-in time
    if let Some(mix_in) = analysis.mix_in_time {
        if mix_in > 0.0 && mix_in <= latest {
            return mix_in;
        }
    }

    // Prefer intro end
    if let Some(intro_end) = analysis.intro_end_time {
        if intro_end > 0.0 && intro_end <= latest {
            return intro_end;
        }
    }

    // Fall back to first downbeat after 4 bars
    for &downbeat in &analysis.downbeats {
        if downbeat > 4.0 && downbeat <= latest {
            return downbeat;
        }
    }

    // Last resort
    latest
}

fn find_mix_out_point(analysis: &TrackAnalysis, duration: f64) -> f64 {
    // Prefer content end
    if let Some(content_end) = analysis.content_end_time {
        if content_end > 0.0 && content_end < duration {
            return content_end;
        }
    }

    // Prefer outro start
    if let Some(outro_start) = analysis.outro_start_time {
        if outro_start > 0.0 && outro_start < duration {
            return outro_start;
        }
    }

    // Fall back to duration
    duration
}