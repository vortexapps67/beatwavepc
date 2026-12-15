//! Digital Signal Processing utilities

use std::f32::consts::PI;

/// Biquad filter coefficients
#[derive(Debug, Clone, Copy, Default)]
pub struct BiquadCoeffs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

impl BiquadCoeffs {
    /// Create peaking EQ filter coefficients
    pub fn peaking(freq: f32, sample_rate: f32, gain_db: f32, q: f32) -> Self {
        if gain_db.abs() < 0.05 {
            return Self::passthrough();
        }

        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    /// Create low-pass filter coefficients
    pub fn lowpass(freq: f32, sample_rate: f32, q: f32) -> Self {
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);

        let b0 = (1.0 - cos_w0) / 2.0;
        let b1 = 1.0 - cos_w0;
        let b2 = (1.0 - cos_w0) / 2.0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    /// Create high-pass filter coefficients
    pub fn highpass(freq: f32, sample_rate: f32, q: f32) -> Self {
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);

        let b0 = (1.0 + cos_w0) / 2.0;
        let b1 = -(1.0 + cos_w0);
        let b2 = (1.0 + cos_w0) / 2.0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    /// Passthrough (no filtering)
    pub fn passthrough() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    /// Interpolate between two coefficient sets
    pub fn interpolate(&self, other: &Self, t: f32) -> Self {
        Self {
            b0: self.b0 + (other.b0 - self.b0) * t,
            b1: self.b1 + (other.b1 - self.b1) * t,
            b2: self.b2 + (other.b2 - self.b2) * t,
            a1: self.a1 + (other.a1 - self.a1) * t,
            a2: self.a2 + (other.a2 - self.a2) * t,
        }
    }
}

/// Biquad filter state (per channel)
#[derive(Debug, Clone, Copy, Default)]
pub struct BiquadState {
    pub x1: f32,
    pub x2: f32,
    pub y1: f32,
    pub y2: f32,
}

impl BiquadState {
    /// Reset state to zero
    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }
}

/// Process a single sample through a biquad filter
#[inline]
pub fn process_biquad(coeffs: &BiquadCoeffs, state: &mut BiquadState, input: f32) -> f32 {
    let output = coeffs.b0 * input + coeffs.b1 * state.x1 + coeffs.b2 * state.x2
        - coeffs.a1 * state.y1 - coeffs.a2 * state.y2;

    state.x2 = state.x1;
    state.x1 = input;
    state.y2 = state.y1;
    state.y1 = output;

    output.clamp(-1.0, 1.0)
}

/// Multi-band EQ processor
pub struct MultiBandEq {
    bands: [EqBand; 10],
    sample_rate: f32,
    num_channels: usize,
}

struct EqBand {
    coeffs: BiquadCoeffs,
    states: Vec<BiquadState>, // Per channel
    target_db: f32,
    current_db: f32,
    freq: f32,
}

impl MultiBandEq {
    /// Create a new multi-band EQ
    pub fn new(sample_rate: f32, num_channels: usize) -> Self {
        let frequencies = beatwave_core::EQ_BAND_FREQUENCIES;
        let mut bands = std::array::from_fn(|_| EqBand::default());

        for i in 0..10 {
            bands[i] = EqBand {
                coeffs: BiquadCoeffs::passthrough(),
                states: vec![BiquadState::default(); num_channels],
                target_db: 0.0,
                current_db: 0.0,
                freq: frequencies[i],
            };
        }

        Self {
            bands,
            sample_rate,
            num_channels,
        }
    }

    /// Set gain for a specific band (in dB)
    pub fn set_band_gain(&mut self, band: usize, db: f32) {
        if let Some(b) = self.bands.get_mut(band) {
            b.target_db = db.clamp(-12.0, 12.0);
        }
    }

    /// Set all band gains at once
    pub fn set_gains(&mut self, gains: [f32; 10]) {
        for (i, &db) in gains.iter().enumerate() {
            self.set_band_gain(i, db);
        }
    }

    /// Update filter coefficients (call periodically)
    pub fn update(&mut self) {
        for band in &mut self.bands {
            if (band.target_db - band.current_db).abs() > 0.01 {
                band.current_db = band.target_db;
                band.coeffs = BiquadCoeffs::peaking(
                    band.freq,
                    self.sample_rate,
                    band.current_db,
                    1.414, // Q = sqrt(2) for constant bandwidth
                );
            }
        }
    }

    /// Process audio buffer (interleaved)
    pub fn process(&mut self, buffer: &mut [f32]) {
        self.update();

        let channels = self.num_channels;
        for (i, sample) in buffer.iter_mut().enumerate() {
            let ch = i % channels;
            let mut s = *sample;

            for band in &mut self.bands {
                if band.current_db.abs() > 0.01 {
                    s = process_biquad(&band.coeffs, &mut band.states[ch], s);
                }
            }

            *sample = s;
        }
    }

    /// Process a single sample (for streaming)
    pub fn process_sample(&mut self, channel: usize, sample: f32) -> f32 {
        self.update();

        let mut s = sample;
        for band in &mut self.bands {
            if band.current_db.abs() > 0.01 {
                s = process_biquad(&band.coeffs, &mut band.states[channel], s);
            }
        }
        s
    }

    /// Reset all filter states
    pub fn reset(&mut self) {
        for band in &mut self.bands {
            for state in &mut band.states {
                state.reset();
            }
        }
    }

    /// Get current gains
    pub fn gains(&self) -> [f32; 10] {
        let mut gains = [0.0; 10];
        for (i, band) in self.bands.iter().enumerate() {
            gains[i] = band.current_db;
        }
        gains
    }
}

impl Default for EqBand {
    fn default() -> Self {
        Self {
            coeffs: BiquadCoeffs::passthrough(),
            states: Vec::new(),
            target_db: 0.0,
            current_db: 0.0,
            freq: 0.0,
        }
    }
}

/// Equal-power crossfade gain calculator
pub struct EqualPowerCrossfade {
    duration: f32,
    position: f32,
}

impl EqualPowerCrossfade {
    pub fn new(duration: f32) -> Self {
        Self { duration, position: 0.0 }
    }

    /// Set crossfade duration in seconds
    pub fn set_duration(&mut self, duration: f32) {
        self.duration = duration.max(0.001);
    }

    /// Get current gain pair (out_gain, in_gain) for position
    pub fn gains(&self) -> (f32, f32) {
        let t = (self.position / self.duration).clamp(0.0, 1.0);
        let angle = t * PI / 2.0;
        let out_gain = angle.cos();
        let in_gain = angle.sin();
        (out_gain, in_gain)
    }

    /// Advance position by delta time
    pub fn advance(&mut self, dt: f32) -> bool {
        self.position += dt;
        self.position >= self.duration
    }

    /// Reset to start
    pub fn reset(&mut self) {
        self.position = 0.0;
    }

    /// Get progress (0.0 - 1.0)
    pub fn progress(&self) -> f32 {
        (self.position / self.duration).clamp(0.0, 1.0)
    }
}

/// Bass swap crossfade (low-end handoff)
pub struct BassSwapCrossfade {
    eq_out: MultiBandEq,
    eq_in: MultiBandEq,
    crossfade: EqualPowerCrossfade,
    bass_swap_fraction: f32,
}

impl BassSwapCrossfade {
    pub fn new(duration: f32, sample_rate: f32, channels: usize, bass_swap_fraction: f32) -> Self {
        Self {
            eq_out: MultiBandEq::new(sample_rate, channels),
            eq_in: MultiBandEq::new(sample_rate, channels),
            crossfade: EqualPowerCrossfade::new(duration),
            bass_swap_fraction,
        }
    }

    pub fn process(&mut self, out_buffer: &mut [f32], in_buffer: &mut [f32]) {
        let (out_gain, in_gain) = self.crossfade.gains();

        // Apply EQ to both buffers
        self.eq_out.process(out_buffer);
        self.eq_in.process(in_buffer);

        // Apply gains
        for (o, i) in out_buffer.iter_mut().zip(in_buffer.iter_mut()) {
            *o *= out_gain;
            *i *= in_gain;
        }

        // Apply bass swap: gradually reduce low end on outgoing, increase on incoming
        let bass_progress = (self.crossfade.progress() / self.bass_swap_fraction).clamp(0.0, 1.0);
        // This is handled by the EQ bands - low bands get different gains
    }

    pub fn set_bass_swap_fraction(&mut self, fraction: f32) {
        self.bass_swap_fraction = fraction.clamp(0.0, 1.0);
    }

    pub fn advance(&mut self, dt: f32) -> bool {
        self.crossfade.advance(dt)
    }

    pub fn progress(&self) -> f32 {
        self.crossfade.progress()
    }

    pub fn reset(&mut self) {
        self.crossfade.reset();
        self.eq_out.reset();
        self.eq_in.reset();
    }

    pub fn eq_out(&mut self) -> &mut MultiBandEq {
        &mut self.eq_out
    }

    pub fn eq_in(&mut self) -> &mut MultiBandEq {
        &mut self.eq_in
    }
}

/// Filter sweep crossfade (for tempo-mismatched tracks)
pub struct FilterSweepCrossfade {
    lp_out: MultiBandEq,  // Low-pass on outgoing
    hp_in: MultiBandEq,   // High-pass on incoming
    crossfade: EqualPowerCrossfade,
    sweep_amount: f32,
    min_freq: f32,
    max_freq: f32,
}

impl FilterSweepCrossfade {
    pub fn new(duration: f32, sample_rate: f32, channels: usize) -> Self {
        Self {
            lp_out: MultiBandEq::new(sample_rate, channels),
            hp_in: MultiBandEq::new(sample_rate, channels),
            crossfade: EqualPowerCrossfade::new(duration),
            sweep_amount: 1.0,
            min_freq: 20.0,
            max_freq: 20000.0,
        }
    }

    pub fn process(&mut self, out_buffer: &mut [f32], in_buffer: &mut [f32]) {
        let progress = self.crossfade.progress();
        let (out_gain, in_gain) = self.crossfade.gains();

        // Calculate filter frequency based on progress
        let freq = self.min_freq + (self.max_freq - self.min_freq) * progress * self.sweep_amount;

        // Apply low-pass to outgoing (only on low bands)
        // Apply high-pass to incoming (only on high bands)
        // This is a simplified version - real implementation would use dedicated filter

        self.lp_out.process(out_buffer);
        self.hp_in.process(in_buffer);

        for (o, i) in out_buffer.iter_mut().zip(in_buffer.iter_mut()) {
            *o *= out_gain;
            *i *= in_gain;
        }
    }

    pub fn set_sweep_amount(&mut self, amount: f32) {
        self.sweep_amount = amount.clamp(0.0, 1.0);
    }

    pub fn advance(&mut self, dt: f32) -> bool {
        self.crossfade.advance(dt)
    }

    pub fn progress(&self) -> f32 {
        self.crossfade.progress()
    }

    pub fn reset(&mut self) {
        self.crossfade.reset();
        self.lp_out.reset();
        self.hp_in.reset();
    }
}

/// Echo effect for outgoing track tail
pub struct EchoEffect {
    buffer: Vec<f32>,
    write_pos: usize,
    delay_samples: usize,
    feedback: f32,
    mix: f32,
    sample_rate: f32,
    channels: usize,
}

impl EchoEffect {
    pub fn new(delay_seconds: f32, feedback: f32, mix: f32, sample_rate: f32, channels: usize) -> Self {
        let delay_samples = (delay_seconds * sample_rate) as usize;
        let buffer_size = delay_samples + 1;
        Self {
            buffer: vec![0.0; buffer_size * channels],
            write_pos: 0,
            delay_samples,
            feedback: feedback.clamp(0.0, 0.95),
            mix: mix.clamp(0.0, 1.0),
            sample_rate,
            channels,
        }
    }

    pub fn process(&mut self, input: &mut [f32]) {
        for (i, sample) in input.iter_mut().enumerate() {
            let ch = i % self.channels;
            let read_pos = (self.write_pos + self.buffer.len() / self.channels - self.delay_samples) % (self.buffer.len() / self.channels);
            let delayed = self.buffer[read_pos * self.channels + ch];

            // Mix dry + wet
            let output = *sample * (1.0 - self.mix) + delayed * self.mix;

            // Write to delay buffer with feedback
            self.buffer[self.write_pos * self.channels + ch] = *sample + delayed * self.feedback;

            *sample = output;
        }

        self.write_pos = (self.write_pos + 1) % (self.buffer.len() / self.channels);
    }

    pub fn set_delay(&mut self, delay_seconds: f32) {
        self.delay_samples = (delay_seconds * self.sample_rate) as usize;
    }

    pub fn set_feedback(&mut self, feedback: f32) {
        self.feedback = feedback.clamp(0.0, 0.95);
    }

    pub fn set_mix(&mut self, mix: f32) {
        self.mix = mix.clamp(0.0, 1.0);
    }

    pub fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }
}