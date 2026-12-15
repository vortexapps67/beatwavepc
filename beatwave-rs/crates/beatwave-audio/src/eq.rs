//! Equalizer implementation

use beatwave_core::EQ_BAND_FREQUENCIES;
use crate::dsp::{BiquadCoeffs, BiquadState, MultiBandEq, process_biquad};

/// Real-time 10-band parametric EQ
pub struct Equalizer {
    bands: [EqBand; 10],
    sample_rate: f32,
    num_channels: usize,
    enabled: bool,
}

struct EqBand {
    freq: f32,
    coeffs: BiquadCoeffs,
    states: Vec<BiquadState>,
    gain_db: f32,
    target_db: f32,
}

impl Equalizer {
    /// Create a new equalizer
    pub fn new(sample_rate: f32, num_channels: usize) -> Self {
        let mut bands = std::array::from_fn(|_| EqBand::default());
        for i in 0..10 {
            bands[i] = EqBand {
                freq: EQ_BAND_FREQUENCIES[i],
                coeffs: BiquadCoeffs::passthrough(),
                states: vec![BiquadState::default(); num_channels],
                gain_db: 0.0,
                target_db: 0.0,
            };
        }

        Self {
            bands,
            sample_rate,
            num_channels,
            enabled: true,
        }
    }

    /// Set gain for a specific band (in dB)
    pub fn set_band(&mut self, band: usize, db: f32) {
        if let Some(b) = self.bands.get_mut(band) {
            b.target_db = db.clamp(-12.0, 12.0);
        }
    }

    /// Set all bands at once
    pub fn set_gains(&mut self, gains: [f32; 10]) {
        for (i, &db) in gains.iter().enumerate() {
            self.set_band(i, db);
        }
    }

    /// Get current gains
    pub fn gains(&self) -> [f32; 10] {
        let mut gains = [0.0; 10];
        for (i, band) in self.bands.iter().enumerate() {
            gains[i] = band.gain_db;
        }
        gains
    }

    /// Enable/disable EQ
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Check if EQ is enabled
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Update filter coefficients (call before processing)
    pub fn update(&mut self) {
        if !self.enabled {
            return;
        }

        for band in &mut self.bands {
            if (band.target_db - band.gain_db).abs() > 0.01 {
                band.gain_db = band.target_db;
                if band.gain_db.abs() > 0.05 {
                    band.coeffs = BiquadCoeffs::peaking(band.freq, self.sample_rate, band.gain_db, 1.414);
                } else {
                    band.coeffs = BiquadCoeffs::passthrough();
                }
            }
        }
    }

    /// Process interleaved audio buffer
    pub fn process(&mut self, buffer: &mut [f32]) {
        if !self.enabled {
            return;
        }

        self.update();

        for (i, sample) in buffer.iter_mut().enumerate() {
            let ch = i % self.num_channels;
            let mut s = *sample;

            for band in &mut self.bands {
                if band.gain_db.abs() > 0.01 {
                    s = process_biquad(&band.coeffs, &mut band.states[ch], s);
                }
            }

            *sample = s;
        }
    }

    /// Process single sample for streaming
    pub fn process_sample(&mut self, channel: usize, sample: f32) -> f32 {
        if !self.enabled {
            return sample;
        }

        self.update();

        let mut s = sample;
        for band in &mut self.bands {
            if band.gain_db.abs() > 0.01 {
                s = process_biquad(&band.coeffs, &mut band.states[channel], s);
            }
        }
        s
    }

    /// Reset all filter states (call on seek)
    pub fn reset(&mut self) {
        for band in &mut self.bands {
            for state in &mut band.states {
                state.x1 = 0.0;
                state.x2 = 0.0;
                state.y1 = 0.0;
                state.y2 = 0.0;
            }
        }
    }

    /// Apply a preset
    pub fn apply_preset(&mut self, preset: &beatwave_core::model::EqPreset) {
        self.set_gains(preset.gains);
    }
}

impl Default for EqBand {
    fn default() -> Self {
        Self {
            freq: 0.0,
            coeffs: BiquadCoeffs::passthrough(),
            states: Vec::new(),
            gain_db: 0.0,
            target_db: 0.0,
        }
    }
}

/// EQ preset management
pub mod presets {
    use beatwave_core::model::EqPreset;

    /// Get all built-in presets
    pub fn all() -> &'static [EqPreset] {
        &beatwave_core::model::EQ_PRESETS
    }

    /// Get preset by name
    pub fn by_name(name: &str) -> Option<&'static EqPreset> {
        all().iter().find(|p| p.name.eq_ignore_ascii_case(name))
    }
}