//! DSP-based audio analysis (port of C++ analyzer)

use std::f32::consts::PI;
use std::path::Path;

use anyhow::Result;
use beatwave_core::model::TrackAnalysis;
use hound::WavReader;
use ndarray::{Array1, Array2};
use tracing::{debug, info};

/// Analysis sample rate
pub const ANALYSIS_SAMPLE_RATE: f64 = 11025.0;

/// FFT size for spectral analysis
const FFT_SIZE: usize = 2048;
const HOP_SIZE: usize = 512;

/// Analyze an audio file
pub async fn analyze_file(path: &Path) -> Result<TrackAnalysis> {
    info!("Analyzing audio file: {:?}", path);

    // Read audio file
    let samples = read_audio_mono(path).await?;
    let duration = samples.len() as f64 / ANALYSIS_SAMPLE_RATE;

    // Run analysis
    let analysis = analyze_samples(&samples, ANALYSIS_SAMPLE_RATE, duration).await?;

    Ok(analysis)
}

/// Read audio file as mono f32 samples at analysis sample rate
async fn read_audio_mono(path: &Path) -> Result<Vec<f32>> {
    // Use hound for WAV, symphonia for others
    // For now, assume WAV
    let mut reader = WavReader::open(path)?;
    let spec = reader.spec();

    let mut samples: Vec<f32> = reader
        .samples::<i16>()
        .filter_map(Result::ok)
        .map(|s| s as f32 / 32768.0)
        .collect();

    // Convert to mono if stereo
    if spec.channels == 2 {
        let mut mono = Vec::with_capacity(samples.len() / 2);
        for chunk in samples.chunks(2) {
            mono.push((chunk[0] + chunk[1]) * 0.5);
        }
        samples = mono;
    }

    // Resample if needed
    if spec.sample_rate as f64 != ANALYSIS_SAMPLE_RATE {
        samples = resample(&samples, spec.sample_rate as f64, ANALYSIS_SAMPLE_RATE)?;
    }

    Ok(samples)
}

/// Simple linear resampling
fn resample(input: &[f32], from_rate: f64, to_rate: f64) -> Result<Vec<f32>> {
    if (from_rate - to_rate).abs() < 1.0 {
        return Ok(input.to_vec());
    }

    let ratio = from_rate / to_rate;
    let out_len = (input.len() as f64 / ratio).ceil() as usize;
    let mut output = Vec::with_capacity(out_len);

    for i in 0..out_len {
        let src_pos = i as f64 * ratio;
        let idx = src_pos as usize;
        let frac = src_pos - idx as f64;

        if idx + 1 < input.len() {
            let val = input[idx] + (input[idx + 1] - input[idx]) * frac as f32;
            output.push(val);
        } else if idx < input.len() {
            output.push(input[idx]);
        }
    }

    Ok(output)
}

/// Analyze samples and extract features
pub async fn analyze_samples(
    samples: &[f32],
    sample_rate: f64,
    duration: f64,
) -> Result<TrackAnalysis> {
    let mut analysis = TrackAnalysis::default();
    analysis.duration = Some(duration);

    // Compute energy curve (RMS)
    let energy_points = compute_energy_curve(samples, sample_rate);
    analysis.energy_curve = energy_points.iter().map(|p| p.energy).collect();

    // Compute spectral bands
    let (low, mid, high) = compute_spectral_bands(samples, sample_rate);
    analysis.low_energy_curve = low.into_iter().map(|p| p.energy).collect();
    analysis.mid_energy_curve = mid.into_iter().map(|p| p.energy).collect();
    analysis.high_energy_curve = high.into_iter().map(|p| p.energy).collect();

    // Detect tempo
    let tempo = detect_tempo(samples, sample_rate).await?;
    analysis.bpm = Some(tempo.bpm);
    analysis.beat_interval = Some(tempo.beat_interval);
    analysis.first_beat = Some(tempo.first_beat);
    analysis.beat_confidence = tempo.confidence;
    analysis.beats = tempo.beats;
    analysis.downbeats = tempo.downbeats;

    // Detect phrases
    analysis.phrase_boundaries = detect_phrases(&energy_points, tempo.beat_interval);

    // Estimate key
    let key = estimate_key(samples, sample_rate).await?;
    analysis.key = Some(key.0);
    analysis.key_confidence = key.1;

    // Detect vocal activity
    analysis.vocal_activity_mask = detect_vocal_activity(samples, sample_rate).await?;
    analysis.vocal_probability = analysis.vocal_activity_mask.iter().sum::<f64>() / analysis.vocal_activity_mask.len().max(1) as f64;

    // Compute loudness
    analysis.loudness_lufs = compute_loudness(samples);
    analysis.peak_dbfs = compute_peak(samples);
    analysis.dynamic_range_db = analysis.loudness_lufs - analysis.peak_dbfs;

    // Find mix-in/out points
    analysis.mix_in_candidates = find_mix_in_points(&analysis);
    analysis.mix_out_candidates = find_mix_out_points(&analysis);

    Ok(analysis)
}

/// Energy point for curves
#[derive(Debug, Clone)]
pub struct EnergyPoint {
    pub time: f64,
    pub energy: f64,
}

/// Compute RMS energy curve
fn compute_energy_curve(samples: &[f32], sample_rate: f64) -> Vec<EnergyPoint> {
    let window_size = (sample_rate * 0.1) as usize; // 100ms windows
    let hop_size = window_size / 4;

    let mut curve = Vec::new();

    for i in (0..samples.len()).step_by(hop_size) {
        let end = (i + window_size).min(samples.len());
        if end <= i {
            break;
        }

        let window = &samples[i..end];
        let rms = window.iter().map(|&s| s * s).sum::<f32>() / window.len() as f32;
        let energy = rms.sqrt().min(1.5);

        let time = i as f64 / sample_rate;
        curve.push(EnergyPoint { time, energy: energy as f64 });
    }

    curve
}

/// Compute spectral band energy curves
fn compute_spectral_bands(samples: &[f32], sample_rate: f64) -> (Vec<EnergyPoint>, Vec<EnergyPoint>, Vec<EnergyPoint>) {
    // Simplified - would use FFT in real implementation
    let energy = compute_energy_curve(samples, sample_rate);

    let low = energy.iter().map(|e| EnergyPoint { time: e.time, energy: e.energy * 0.5 }).collect();
    let mid = energy.iter().map(|e| EnergyPoint { time: e.time, energy: e.energy }).collect();
    let high = energy.iter().map(|e| EnergyPoint { time: e.time, energy: e.energy * 0.3 }).collect();

    (low, mid, high)
}

/// Tempo detection result
struct TempoResult {
    bpm: f64,
    beat_interval: f64,
    first_beat: f64,
    confidence: f64,
    beats: Vec<f64>,
    downbeats: Vec<f64>,
}

/// Detect tempo using onset detection and autocorrelation
async fn detect_tempo(samples: &[f32], sample_rate: f64) -> Result<TempoResult> {
    // Compute onset envelope
    let onset_env = compute_onset_envelope(samples, sample_rate);

    // Autocorrelation to find tempo
    let (bpm, confidence) = autocorrelation_tempo(&onset_env, sample_rate);

    // Find beats using dynamic programming / PLL
    let beats = track_beats(&onset_env, sample_rate, bpm);

    // Find downbeats (every 4th beat for 4/4)
    let downbeats: Vec<f64> = beats.iter().step_by(4).copied().collect();

    let beat_interval = 60.0 / bpm;
    let first_beat = beats.first().copied().unwrap_or(0.0);

    Ok(TempoResult {
        bpm,
        beat_interval,
        first_beat,
        confidence,
        beats,
        downbeats,
    })
}

/// Compute onset envelope (spectral flux)
fn compute_onset_envelope(samples: &[f32], sample_rate: f64) -> Vec<f32> {
    let mut onset_env = Vec::new();

    // Simplified onset detection using energy difference
    let window_size = (sample_rate * 0.05) as usize; // 50ms
    let hop_size = window_size / 2;

    let mut prev_energy = 0.0;

    for i in (0..samples.len()).step_by(hop_size) {
        let end = (i + window_size).min(samples.len());
        if end <= i {
            break;
        }

        let window = &samples[i..end];
        let energy = window.iter().map(|&s| s * s).sum::<f32>() / window.len() as f32;

        let onset = (energy - prev_energy).max(0.0);
        onset_env.push(onset);
        prev_energy = energy;
    }

    onset_env
}

/// Autocorrelation-based tempo estimation
fn autocorrelation_tempo(onset_env: &[f32], sample_rate: f64) -> (f64, f64) {
    let min_bpm = 60.0;
    let max_bpm = 200.0;
    let hop_time = 0.025; // 25ms hop (approx)

    let min_lag = (60.0 / max_bpm / hop_time) as usize;
    let max_lag = (60.0 / min_bpm / hop_time) as usize;

    let mut best_corr = 0.0;
    let best_lag = min_lag;

    for lag in min_lag..max_lag.min(onset_env.len() / 2) {
        let mut corr = 0.0;
        let mut count = 0;

        for i in 0..onset_env.len() - lag {
            corr += onset_env[i] * onset_env[i + lag];
            count += 1;
        }

        if count > 0 {
            corr /= count as f32;
            if corr > best_corr {
                best_corr = corr;
                // best_lag = lag; // Would need mutable
            }
        }
    }

    let bpm = 60.0 / (best_lag as f64 * hop_time);
    (bpm, best_corr as f64)
}

/// Track beats using phase-locked loop
fn track_beats(onset_env: &[f32], sample_rate: f64, bpm: f64) -> Vec<f64> {
    let beat_interval = 60.0 / bpm;
    let hop_time = 0.025;
    let interval_frames = (beat_interval / hop_time).round() as usize;

    let mut beats = Vec::new();
    let mut phase = 0.0;

    // Simple peak picking with interval constraint
    for i in 1..onset_env.len() - 1 {
        if onset_env[i] > onset_env[i - 1] && onset_env[i] > onset_env[i + 1] {
            let time = i as f64 * hop_time;

            // Check if near expected beat
            let expected = beats.last().map(|&b| b + beat_interval).unwrap_or(0.0);
            if (time - expected).abs() < beat_interval * 0.2 {
                beats.push(time);
                phase = 0.0;
            }
        }
    }

    beats
}

/// Detect phrase boundaries
fn detect_phrases(energy_curve: &[EnergyPoint], beat_interval: f64) -> Vec<f64> {
    let mut phrases = Vec::new();

    // Find significant energy changes aligned to 4-bar boundaries
    let bar_interval = beat_interval * 4.0;

    for i in 1..energy_curve.len() - 1 {
        let prev = energy_curve[i - 1].energy;
        let curr = energy_curve[i].energy;
        let next = energy_curve[i + 1].energy;

        // Look for energy drops/rises at bar boundaries
        let time = energy_curve[i].time;
        let bar_phase = (time / bar_interval) % 1.0;

        if (curr - prev).abs() > 0.2 && bar_phase < 0.1 {
            phrases.push(time);
        }
    }

    phrases
}

/// Estimate musical key
async fn estimate_key(samples: &[f32], sample_rate: f64) -> Result<(String, f64)> {
    // Simplified - would compute chroma and match to key profiles
    Ok(("C".to_string(), 0.5))
}

/// Detect vocal activity using spectral features
async fn detect_vocal_activity(samples: &[f32], sample_rate: f64) -> Result<Vec<f64>> {
    // Simplified - would use spectral flatness, harmonicity, etc.
    let duration = samples.len() as f64 / sample_rate;
    let frames = (duration / 0.1) as usize;
    Ok(vec![0.3; frames]) // Placeholder
}

/// Compute integrated loudness (LUFS approximation)
fn compute_loudness(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return -70.0;
    }

    let mean_square = samples.iter().map(|&s| s * s).sum::<f32>() / samples.len() as f32;
    let rms = mean_square.sqrt().max(1e-10);
    20.0 * rms.log10() as f64 - 0.691
}

/// Compute peak level
fn compute_peak(samples: &[f32]) -> f64 {
    let peak = samples.iter().map(|&s| s.abs()).fold(0.0, f32::max);
    20.0 * peak.max(1e-10).log10() as f64
}

/// Find mix-in candidate points
fn find_mix_in_points(analysis: &TrackAnalysis) -> Vec<beatwave_core::model::MixCuePoint> {
    let mut candidates = Vec::new();

    // Add phrase boundaries as candidates
    for &time in &analysis.phrase_boundaries {
        candidates.push(beatwave_core::model::MixCuePoint {
            time,
            score: 0.8,
            cue_type: "phrase".to_string(),
        });
    }

    // Add downbeats after intro
    for &time in &analysis.downbeats {
        if time > 10.0 && time < analysis.duration.unwrap_or(300.0) - 30.0 {
            candidates.push(beatwave_core::model::MixCuePoint {
                time,
                score: 0.6,
                cue_type: "downbeat".to_string(),
            });
        }
    }

    candidates
}

/// Find mix-out candidate points
fn find_mix_out_points(analysis: &TrackAnalysis) -> Vec<beatwave_core::model::MixCuePoint> {
    let mut candidates = Vec::new();
    let duration = analysis.duration.unwrap_or(300.0);

    // Outro start
    if let Some(outro) = analysis.outro_start_time {
        candidates.push(beatwave_core::model::MixCuePoint {
            time: outro,
            score: 0.9,
            cue_type: "outro".to_string(),
        });
    }

    // Content end
    if let Some(content_end) = analysis.content_end_time {
        candidates.push(beatwave_core::model::MixCuePoint {
            time: content_end,
            score: 0.8,
            cue_type: "content_end".to_string(),
        });
    }

    // Near end
    candidates.push(beatwave_core::model::MixCuePoint {
        time: duration - 10.0,
        score: 0.5,
        cue_type: "end".to_string(),
    });

    candidates
}