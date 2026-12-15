//! High-quality resampling using rubato

use rubato::{Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction};
use std::sync::Arc;

/// High-quality resampler for sample rate conversion
pub struct AudioResampler {
    resampler: SincFixedIn<f32>,
    input_buffer: Vec<Vec<f32>>,
    output_buffer: Vec<Vec<f32>>,
    channels: usize,
    ratio: f64,
}

impl AudioResampler {
    /// Create a new resampler
    pub fn new(
        from_rate: u32,
        to_rate: u32,
        channels: usize,
        frame_size: usize,
    ) -> Result<Self, rubato::ResamplerConstructionError> {
        let ratio = to_rate as f64 / from_rate as f64;

        let params = SincInterpolationParameters {
            sinc_len: 256,
            f_cutoff: 0.95,
            interpolation: SincInterpolationType::Linear,
            oversampling_factor: 128,
            window: WindowFunction::BlackmanHarris2,
        };

        let resampler = SincFixedIn::<f32>::new(
            ratio,
            2.0,  // max ratio
            params,
            frame_size,
            channels,
        )?;

        let input_buffer = vec![vec![0.0; frame_size]; channels];
        let output_buffer = vec![vec![0.0; (frame_size as f64 * ratio).ceil() as usize]; channels];

        Ok(Self {
            resampler,
            input_buffer,
            output_buffer,
            channels,
            ratio,
        })
    }

    /// Process audio frames
    pub fn process(&mut self, input: &[Vec<f32>]) -> Result<&[Vec<f32>], rubato::ResampleError> {
        // Copy input to buffer
        for ch in 0..self.channels {
            self.input_buffer[ch].copy_from_slice(&input[ch]);
        }

        let (_n_in, n_out) = self.resampler.process_into_buffer(&self.input_buffer, &mut self.output_buffer, None)?;

        // Trim output to actual size
        for ch in 0..self.channels {
            self.output_buffer[ch].truncate(n_out);
        }

        Ok(&self.output_buffer[..self.channels])
    }

    /// Get latency in frames
    pub fn latency(&self) -> usize {
        self.resampler.output_delay()
    }

    /// Reset internal state
    pub fn reset(&mut self) {
        self.resampler.reset();
    }

    /// Get the resampling ratio
    pub fn ratio(&self) -> f64 {
        self.ratio
    }
}

/// Resampler for variable ratio (tempo stretching)
pub struct VariableResampler {
    resampler: rubato::FftFixedIn<f32>,
    input_buffer: Vec<Vec<f32>>,
    output_buffer: Vec<Vec<f32>>,
    channels: usize,
}

impl VariableResampler {
    pub fn new(
        from_rate: u32,
        to_rate: u32,
        channels: usize,
        frame_size: usize,
    ) -> Result<Self, rubato::ResamplerConstructionError> {
        let ratio = to_rate as f64 / from_rate as f64;

        let resampler = rubato::FftFixedIn::<f32>::new(
            from_rate as usize,
            to_rate as usize,
            frame_size,
            1,
            channels,
        )?;

        let input_buffer = vec![vec![0.0; frame_size]; channels];
        let output_buffer = vec![vec![0.0; (frame_size as f64 * ratio).ceil() as usize]; channels];

        Ok(Self {
            resampler,
            input_buffer,
            output_buffer,
            channels,
        })
    }

    pub fn process(&mut self, input: &[Vec<f32>]) -> Result<&[Vec<f32>], rubato::ResampleError> {
        for ch in 0..self.channels {
            self.input_buffer[ch].copy_from_slice(&input[ch]);
        }

        let (_n_in, n_out) = self.resampler.process_into_buffer(&self.input_buffer, &mut self.output_buffer, None)?;

        for ch in 0..self.channels {
            self.output_buffer[ch].truncate(n_out);
        }

        Ok(&self.output_buffer[..self.channels])
    }

    pub fn reset(&mut self) {
        self.resampler.reset();
    }

    pub fn set_ratio(&mut self, _ratio: f64) {
    }
}

/// Simple linear interpolation resampler (fast, lower quality)
pub struct LinearResampler {
    ratio: f64,
    channels: usize,
    prev_input: Vec<f32>,
}

impl LinearResampler {
    pub fn new(ratio: f64, channels: usize) -> Self {
        Self {
            ratio,
            channels,
            prev_input: vec![0.0; channels],
        }
    }

    pub fn process(&mut self, input: &[f32], output: &mut [f32]) {
        let in_len = input.len() / self.channels;
        let out_len = output.len() / self.channels;

        for ch in 0..self.channels {
            let mut in_pos = 0.0;
            let prev = self.prev_input[ch];

            for out_idx in 0..out_len {
                let in_idx = in_pos as usize;
                let frac = in_pos - in_idx as f64;

                let sample = if in_idx + 1 < in_len {
                    let s0 = if in_idx == 0 { prev } else { input[in_idx * self.channels + ch] };
                    let s1 = input[(in_idx + 1) * self.channels + ch];
                    s0 + (s1 - s0) * frac as f32
                } else if in_idx < in_len {
                    input[in_idx * self.channels + ch]
                } else {
                    prev
                };

                output[out_idx * self.channels + ch] = sample;
                in_pos += self.ratio;
            }

            self.prev_input[ch] = input[(in_len - 1) * self.channels + ch];
        }
    }

    pub fn reset(&mut self) {
        self.prev_input.fill(0.0);
    }
}