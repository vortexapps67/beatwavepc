//! ONNX model inference for vocal separation and beat tracking

use std::f64::consts::PI;
use std::path::Path;

use anyhow::Result;
use beatwave_core::model::TrackAnalysis;
use ndarray::{Array1, Array2, Array3, Axis, s};
use ort::session::{builder::GraphOptimizationLevel, Session};
use ort::value::Tensor;
use tracing::{info, warn};

/// ONNX model manager
pub struct OnnxModels {
    vocal_separation: Option<Session>,
    beat_tracking: Option<Session>,
    models_dir: std::path::PathBuf,
}

impl OnnxModels {
    pub fn new(models_dir: std::path::PathBuf) -> Result<Self> {
        Ok(Self {
            vocal_separation: None,
            beat_tracking: None,
            models_dir,
        })
    }

    /// Load vocal separation model (Open-Unmix)
    pub fn load_vocal_model(&mut self) -> Result<()> {
        let model_path = self.models_dir.join("vocals_umxhq_int8.onnx");
        if !model_path.exists() {
            warn!("Vocal model not found at {:?}", model_path);
            return Ok(());
        }

        let env = ort::init().build().map_err(|e| anyhow::anyhow!("{e}"))?;
        let session = Session::builder(&env)
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .with_intra_threads(4)
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .commit_from_file(&model_path)
            .map_err(|e| anyhow::anyhow!("{e}"))?;

        info!("Loaded vocal separation model");
        self.vocal_separation = Some(session);
        Ok(())
    }

    /// Load beat tracking model (Beat This)
    pub fn load_beat_model(&mut self) -> Result<()> {
        let model_path = self.models_dir.join("beat_this_int8.onnx");
        if !model_path.exists() {
            warn!("Beat model not found at {:?}", model_path);
            return Ok(());
        }

        let env = ort::init().build().map_err(|e| anyhow::anyhow!("{e}"))?;
        let session = Session::builder(&env)
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .with_intra_threads(4)
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .commit_from_file(&model_path)
            .map_err(|e| anyhow::anyhow!("{e}"))?;

        info!("Loaded beat tracking model");
        self.beat_tracking = Some(session);
        Ok(())
    }

    /// Run vocal separation
    pub async fn separate_vocals(&mut self, audio: &[f32], sample_rate: f64) -> Result<(Vec<f32>, Vec<f32>)> {
        let session = self.vocal_separation.as_mut()
            .ok_or_else(|| anyhow::anyhow!("Vocal model not loaded"))?;

        // Preprocess audio to model input format
        // Open-Unmix expects: (1, channels, samples) at 44100 Hz
        let input = preprocess_for_vocal_model(audio, sample_rate)?;

        // Run inference
        let shape: Vec<usize> = input.shape().to_vec();
        let data = input.into_raw_vec();
        let input_tensor = Tensor::from_array((shape, data))
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let outputs = session
            .run(ort::inputs!["input" => input_tensor])
            .map_err(|e| anyhow::anyhow!("{e}"))?;

        // Extract vocal and accompaniment
        let vocal = outputs["vocal"]
            .try_extract_tensor::<f32>()
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let accompaniment = outputs["accompaniment"]
            .try_extract_tensor::<f32>()
            .map_err(|e| anyhow::anyhow!("{e}"))?;

        // Postprocess
        let vocal_audio = vocal.1.to_vec();
        let accomp_audio = accompaniment.1.to_vec();

        Ok((vocal_audio, accomp_audio))
    }

    /// Run beat tracking
    pub async fn track_beats(&mut self, audio: &[f32], sample_rate: f64) -> Result<Vec<f64>> {
        let session = self.beat_tracking.as_mut()
            .ok_or_else(|| anyhow::anyhow!("Beat model not loaded"))?;

        // Preprocess for beat model
        let input = preprocess_for_beat_model(audio, sample_rate)?;

        // Run inference
        let shape: Vec<usize> = input.shape().to_vec();
        let data = input.into_raw_vec();
        let input_tensor = Tensor::from_array((shape, data))
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let outputs = session
            .run(ort::inputs!["input" => input_tensor])
            .map_err(|e| anyhow::anyhow!("{e}"))?;

        // Extract beat timestamps
        let beats = outputs["beats"]
            .try_extract_tensor::<f32>()
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let downbeats = outputs["downbeats"]
            .try_extract_tensor::<f32>()
            .map_err(|e| anyhow::anyhow!("{e}"))?;

        let beat_times: Vec<f64> = beats.1.iter().map(|&x| x as f64).collect();
        let _downbeat_times: Vec<f64> = downbeats.1.iter().map(|&x| x as f64).collect();

        Ok(beat_times)
    }
}

/// Preprocess audio for vocal separation model
fn preprocess_for_vocal_model(audio: &[f32], sample_rate: f64) -> Result<Array3<f32>> {
    // Resample to 44100 if needed
    let target_sr = 44100.0;
    let resampled = if (sample_rate - target_sr).abs() > 1.0 {
        resample_linear(audio, sample_rate, target_sr)?
    } else {
        audio.to_vec()
    };

    // Convert to stereo if mono
    let stereo = if resampled.len() % 2 == 0 {
        // Assume already stereo interleaved
        resampled
    } else {
        // Duplicate mono to stereo
        let mut stereo = Vec::with_capacity(resampled.len() * 2);
        for &s in &resampled {
            stereo.push(s);
            stereo.push(s);
        }
        stereo
    };

    // Reshape to (1, 2, samples)
    let samples_per_channel = stereo.len() / 2;
    let mut input = Array3::zeros((1, 2, samples_per_channel));

    for i in 0..samples_per_channel {
        input[[0, 0, i]] = stereo[i * 2];
        input[[0, 1, i]] = stereo[i * 2 + 1];
    }

    Ok(input)
}

/// Preprocess audio for beat tracking model
fn preprocess_for_beat_model(audio: &[f32], sample_rate: f64) -> Result<Array3<f32>> {
    // Beat This expects mel spectrogram input
    // Compute mel spectrogram
    let mel_spec = compute_mel_spectrogram(audio, sample_rate)?;

    // Add batch dimension: (1, n_mels, n_frames)
    let (n_mels, n_frames) = mel_spec.dim();
    let mut input = Array3::zeros((1, n_mels, n_frames));
    input.slice_mut(s![0, .., ..]).assign(&mel_spec);

    Ok(input)
}

/// Compute mel spectrogram
fn compute_mel_spectrogram(audio: &[f32], sample_rate: f64) -> Result<Array2<f32>> {
    const N_FFT: usize = 2048;
    const HOP_LENGTH: usize = 512;
    const N_MELS: usize = 128;

    let n_frames = (audio.len() - N_FFT) / HOP_LENGTH + 1;
    let mut mel_spec = Array2::zeros((N_MELS, n_frames));

    // Create mel filterbank
    let mel_filters = create_mel_filterbank(N_FFT, sample_rate as u32, N_MELS);

    // STFT -> Mel
    for frame_idx in 0..n_frames {
        let start = frame_idx * HOP_LENGTH;
        let end = (start + N_FFT).min(audio.len());

        let mut frame = vec![0.0; N_FFT];
        for i in 0..(end - start) {
            frame[i] = audio[start + i] * (0.5 * (1.0 - (2.0 * PI * i as f64 / (N_FFT - 1) as f64).cos())) as f32;
        }

        // FFT
        let spectrum = rfft(&frame)?;

        // Apply mel filters
        for mel_idx in 0..N_MELS {
            let mut energy = 0.0;
            for (bin_idx, &filter_val) in mel_filters[mel_idx].iter().enumerate() {
                if bin_idx < spectrum.len() {
                    energy += spectrum[bin_idx] * filter_val;
                }
            }
            mel_spec[[mel_idx, frame_idx]] = (energy + 1e-10).log10() as f32;
        }
    }

    Ok(mel_spec)
}

/// Create mel filterbank
fn create_mel_filterbank(n_fft: usize, sample_rate: u32, n_mels: usize) -> Vec<Vec<f32>> {
    let mut filters = vec![vec![0.0; n_fft / 2 + 1]; n_mels];

    let min_freq = 0.0;
    let max_freq = sample_rate as f32 / 2.0;

    let min_mel = hz_to_mel(min_freq);
    let max_mel = hz_to_mel(max_freq);

    let mel_points: Vec<f32> = (0..=n_mels + 1)
        .map(|i| min_mel + (max_mel - min_mel) * i as f32 / (n_mels + 1) as f32)
        .collect();

    let hz_points: Vec<f32> = mel_points.iter().map(|&m| mel_to_hz(m)).collect();

    let fft_freqs: Vec<f32> = (0..=n_fft / 2)
        .map(|i| i as f32 * sample_rate as f32 / n_fft as f32)
        .collect();

    for i in 0..n_mels {
        let f_left = hz_points[i];
        let f_center = hz_points[i + 1];
        let f_right = hz_points[i + 2];

        for (j, &freq) in fft_freqs.iter().enumerate() {
            if freq >= f_left && freq <= f_center {
                filters[i][j] = (freq - f_left) / (f_center - f_left);
            } else if freq > f_center && freq <= f_right {
                filters[i][j] = (f_right - freq) / (f_right - f_center);
            }
        }
    }

    filters
}

fn hz_to_mel(hz: f32) -> f32 {
    2595.0 * (1.0 + hz / 700.0).log10()
}

fn mel_to_hz(mel: f32) -> f32 {
    700.0 * (10.0_f32.powf(mel / 2595.0) - 1.0)
}

/// Real FFT (simplified)
fn rfft(input: &[f32]) -> Result<Vec<f32>> {
    // Would use rustfft in real implementation
    // Placeholder: return magnitude spectrum
    let n = input.len();
    let mut spectrum = vec![0.0; n / 2 + 1];

    // Very simplified - just return energy per bin
    for i in 0..=n / 2 {
        let mut real = 0.0;
        let mut imag = 0.0;
        for (j, &val) in input.iter().enumerate() {
            let angle = 2.0 * PI * i as f64 * j as f64 / n as f64;
            real += val as f64 * angle.cos();
            imag -= val as f64 * angle.sin();
        }
        spectrum[i] = ((real * real + imag * imag) as f32).sqrt();
    }

    Ok(spectrum)
}

/// Linear resampling
fn resample_linear(input: &[f32], from_rate: f64, to_rate: f64) -> Result<Vec<f32>> {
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

/// Postprocess vocal model output
fn postprocess_vocal_output(output: &ndarray::ArrayView<f32, ndarray::Ix3>) -> Result<Vec<f32>> {
    // Output shape: (1, 2, samples)
    let samples = output.shape()[2];
    let mut result = Vec::with_capacity(samples);

    for i in 0..samples {
        // Mix stereo to mono
        let left = output[[0, 0, i]];
        let right = output[[0, 1, i]];
        result.push((left + right) * 0.5);
    }

    Ok(result)
}