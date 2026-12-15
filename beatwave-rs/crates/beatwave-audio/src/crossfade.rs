//! Crossfade controller for dual-deck transitions

use std::sync::Arc;
use std::time::Duration;

use beatwave_core::model::{Track, TrackAnalysis, TransitionPlan, TransitionStyle};
use crate::dsp::{
    BassSwapCrossfade, EqualPowerCrossfade, EchoEffect, FilterSweepCrossfade,
    MultiBandEq, BiquadCoeffs, BiquadState,
};

/// Crossfade controller managing transitions between two tracks
pub struct CrossfadeController {
    /// Current transition plan
    plan: Option<TransitionPlan>,

    /// Crossfade state
    state: CrossfadeState,

    /// Outgoing track analysis
    outgoing_analysis: Option<Arc<TrackAnalysis>>,

    /// Incoming track analysis
    incoming_analysis: Option<Arc<TrackAnalysis>>,

    /// Sample rate
    sample_rate: f32,

    /// Number of channels
    channels: usize,

    /// Current position in outgoing track
    outgoing_position: f64,

    /// Current position in incoming track
    incoming_position: f64,

    /// Whether transition has started
    started: bool,

    /// Whether transition is complete
    completed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CrossfadeState {
    Idle,
    Preparing,
    Active,
    Completing,
    Complete,
}

impl CrossfadeController {
    /// Create a new crossfade controller
    pub fn new(sample_rate: f32, channels: usize) -> Self {
        Self {
            plan: None,
            state: CrossfadeState::Idle,
            outgoing_analysis: None,
            incoming_analysis: None,
            sample_rate,
            channels,
            outgoing_position: 0.0,
            incoming_position: 0.0,
            started: false,
            completed: false,
        }
    }

    /// Prepare a new transition
    pub fn prepare(&mut self, plan: TransitionPlan, outgoing: Arc<TrackAnalysis>, incoming: Arc<TrackAnalysis>) {
        self.plan = Some(plan.clone());
        self.outgoing_analysis = Some(outgoing);
        self.incoming_analysis = Some(incoming);
        self.state = CrossfadeState::Preparing;
        self.started = false;
        self.completed = false;
        self.outgoing_position = plan.transition_start;
        self.incoming_position = plan.incoming_cue_time;
    }

    /// Start the transition (call when playhead reaches transition_start)
    pub fn start(&mut self) {
        if self.state == CrossfadeState::Preparing {
            self.state = CrossfadeState::Active;
            self.started = true;
        }
    }

    /// Check if transition should start at current position
    pub fn should_start(&self, position: f64) -> bool {
        if let Some(plan) = &self.plan {
            !self.started && position >= plan.transition_start - 0.05
        } else {
            false
        }
    }

    /// Process one frame of crossfade
    /// Returns (out_gain, in_gain, is_complete)
    pub fn process_frame(&mut self, out_sample: f32, in_sample: f32, dt: f32) -> (f32, f32, bool) {
        if self.state != CrossfadeState::Active {
            return (1.0, 0.0, false);
        }

        let plan = match &self.plan {
            Some(p) => p,
            None => return (1.0, 0.0, true),
        };

        let fade_seconds = plan.fade_seconds as f32;
        if fade_seconds <= 0.0 {
            return (0.0, 1.0, true);
        }

        // Calculate progress
        let progress = (self.outgoing_position - plan.transition_start) as f32 / fade_seconds;
        let progress = progress.clamp(0.0, 1.0);

        // Calculate gains based on transition style
        let (out_gain, in_gain) = match plan.transition_style {
            TransitionStyle::EqualPower | TransitionStyle::Gapless => {
                self.equal_power_gains(progress)
            }
            TransitionStyle::DjBlend => {
                self.dj_blend_gains(progress, plan)
            }
            TransitionStyle::DjFilter => {
                self.dj_filter_gains(progress, plan)
            }
        };

        // Check if complete
        let complete = progress >= 1.0;
        if complete {
            self.state = CrossfadeState::Complete;
            self.completed = true;
        }

        (out_gain, in_gain, complete)
    }

    /// Equal power crossfade gains
    fn equal_power_gains(&self, progress: f32) -> (f32, f32) {
        use std::f32::consts::PI;
        let angle = progress * PI / 2.0;
        (angle.cos(), angle.sin())
    }

    /// DJ Blend gains with bass swap
    fn dj_blend_gains(&self, progress: f32, plan: &TransitionPlan) -> (f32, f32) {
        let (mut out_gain, mut in_gain) = self.equal_power_gains(progress);

        // Apply bass swap at the specified fraction
        if plan.bass_swap && (progress as f64) >= plan.bass_swap_fraction {
            // Low end handoff - reduce low frequencies on outgoing, boost on incoming
            // This is handled by the EQ in the audio engine
        }

        (out_gain, in_gain)
    }

    /// DJ Filter gains with filter sweep
    fn dj_filter_gains(&self, progress: f32, plan: &TransitionPlan) -> (f32, f32) {
        let (out_gain, in_gain) = self.equal_power_gains(progress);

        // Filter sweep is applied via EQ in the audio engine
        // The filter_sweep parameter controls how far the filter travels
        (out_gain, in_gain)
    }

    /// Update positions
    pub fn update_positions(&mut self, outgoing_pos: f64, incoming_pos: f64) {
        self.outgoing_position = outgoing_pos;
        self.incoming_position = incoming_pos;

        // Auto-start if we've reached the transition point
        if self.should_start(outgoing_pos) {
            self.start();
        }
    }

    /// Get current progress (0.0 - 1.0)
    pub fn progress(&self) -> f32 {
        if let Some(plan) = &self.plan {
            if plan.fade_seconds > 0.0 {
                ((self.outgoing_position - plan.transition_start) / plan.fade_seconds).clamp(0.0, 1.0) as f32
            } else {
                0.0
            }
        } else {
            0.0
        }
    }

    /// Check if transition is active
    pub fn is_active(&self) -> bool {
        self.state == CrossfadeState::Active
    }

    /// Check if transition is complete
    pub fn is_complete(&self) -> bool {
        self.completed
    }

    /// Get current plan
    pub fn plan(&self) -> Option<&TransitionPlan> {
        self.plan.as_ref()
    }

    /// Reset controller
    pub fn reset(&mut self) {
        self.plan = None;
        self.state = CrossfadeState::Idle;
        self.outgoing_analysis = None;
        self.incoming_analysis = None;
        self.started = false;
        self.completed = false;
        self.outgoing_position = 0.0;
        self.incoming_position = 0.0;
    }
}

/// Crossfade processor that handles the actual DSP
pub struct CrossfadeProcessor {
    /// Equal power crossfade
    equal_power: EqualPowerCrossfade,

    /// Bass swap crossfade
    bass_swap: Option<BassSwapCrossfade>,

    /// Filter sweep crossfade
    filter_sweep: Option<FilterSweepCrossfade>,

    /// Echo effect for outgoing
    echo: Option<EchoEffect>,

    /// Current transition style
    style: TransitionStyle,

    /// Sample rate
    sample_rate: f32,

    /// Channels
    channels: usize,
}

impl CrossfadeProcessor {
    pub fn new(sample_rate: f32, channels: usize) -> Self {
        Self {
            equal_power: EqualPowerCrossfade::new(1.0),
            bass_swap: None,
            filter_sweep: None,
            echo: None,
            style: TransitionStyle::EqualPower,
            sample_rate,
            channels,
        }
    }

    /// Configure for a new transition
    pub fn configure(&mut self, plan: &TransitionPlan) {
        self.style = plan.transition_style;
        let duration = plan.fade_seconds as f32;

        match plan.transition_style {
            TransitionStyle::EqualPower | TransitionStyle::Gapless => {
                self.equal_power.set_duration(duration);
                self.equal_power.reset();
                self.bass_swap = None;
                self.filter_sweep = None;
            }
            TransitionStyle::DjBlend => {
                self.bass_swap = Some(BassSwapCrossfade::new(
                    duration,
                    self.sample_rate,
                    self.channels,
                    plan.bass_swap_fraction as f32,
                ));
                if let Some(bs) = &mut self.bass_swap {
                    bs.reset();
                }
                self.equal_power.set_duration(duration);
                self.equal_power.reset();
            }
            TransitionStyle::DjFilter => {
                self.filter_sweep = Some(FilterSweepCrossfade::new(
                    duration,
                    self.sample_rate,
                    self.channels,
                ));
                if let Some(fs) = &mut self.filter_sweep {
                    fs.set_sweep_amount(plan.filter_sweep as f32);
                    fs.reset();
                }
                self.equal_power.set_duration(duration);
                self.equal_power.reset();
            }
        }

        // Configure echo if needed
        if plan.echo_seconds > 0.0 {
            self.echo = Some(EchoEffect::new(
                plan.echo_seconds as f32,
                0.5, // feedback
                0.3, // mix
                self.sample_rate,
                self.channels,
            ));
        } else {
            self.echo = None;
        }
    }

    /// Process one buffer of audio
    pub fn process(&mut self, out_buffer: &mut [f32], in_buffer: &mut [f32]) -> bool {
        let complete = match self.style {
            TransitionStyle::EqualPower | TransitionStyle::Gapless => {
                let (out_gain, in_gain) = self.equal_power.gains();
                for (o, i) in out_buffer.iter_mut().zip(in_buffer.iter()) {
                    *o = *o * out_gain + *i * in_gain;
                }
                self.equal_power
                    .advance(out_buffer.len() as f32 / self.sample_rate / self.channels as f32)
            }
            TransitionStyle::DjBlend => {
                if let Some(bs) = &mut self.bass_swap {
                    bs.process(out_buffer, in_buffer);
                    bs.advance(out_buffer.len() as f32 / self.sample_rate / self.channels as f32)
                } else {
                    false
                }
            }
            TransitionStyle::DjFilter => {
                if let Some(fs) = &mut self.filter_sweep {
                    fs.process(out_buffer, in_buffer);
                    fs.advance(out_buffer.len() as f32 / self.sample_rate / self.channels as f32)
                } else {
                    false
                }
            }
        };

        // Apply echo to outgoing if configured
        if let Some(echo) = &mut self.echo {
            echo.process(out_buffer);
        }

        complete
    }

    /// Get current progress
    pub fn progress(&self) -> f32 {
        match self.style {
            TransitionStyle::EqualPower | TransitionStyle::Gapless => self.equal_power.progress(),
            TransitionStyle::DjBlend => self.bass_swap.as_ref().map(|b| b.progress()).unwrap_or(0.0),
            TransitionStyle::DjFilter => self.filter_sweep.as_ref().map(|f| f.progress()).unwrap_or(0.0),
        }
    }

    /// Reset all processors
    pub fn reset(&mut self) {
        self.equal_power.reset();
        if let Some(bs) = &mut self.bass_swap {
            bs.reset();
        }
        if let Some(fs) = &mut self.filter_sweep {
            fs.reset();
        }
        if let Some(echo) = &mut self.echo {
            echo.clear();
        }
    }
}