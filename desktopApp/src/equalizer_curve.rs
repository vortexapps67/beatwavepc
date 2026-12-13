#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterKind {
    Bell,
    LowShelf,
    HighShelf,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilterSlot {
    pub kind: FilterKind,
    pub frequency_hz: f32,
}

pub const MANUAL_BANDS_HZ: [f32; 7] = [60.0, 150.0, 400.0, 1_000.0, 2_500.0, 6_000.0, 14_000.0];
pub const MANUAL_Q: f32 = 1.0;
pub const MANUAL_FIRST: usize = 0;
pub const MANUAL_COUNT: usize = 7;

pub const TONE_LOW: usize = 7;
pub const TONE_MID: usize = 8;
pub const TONE_HIGH: usize = 9;

pub const SLOTS: usize = 10;
pub const MANUAL_RANGE_DB: f32 = 12.0;
pub const TONE_STEPS: i32 = 5;
pub const TONE_DB_PER_STEP: f32 = 1.2;
pub const TONE_TILT_HZ: [f32; 2] = [250.0, 4_000.0];

const RESPONSE_POINTS: usize = 96;

pub const EQ_SLOTS: [FilterSlot; SLOTS] = [
    FilterSlot { kind: FilterKind::LowShelf, frequency_hz: 60.0 },
    FilterSlot { kind: FilterKind::Bell, frequency_hz: 150.0 },
    FilterSlot { kind: FilterKind::Bell, frequency_hz: 400.0 },
    FilterSlot { kind: FilterKind::Bell, frequency_hz: 1_000.0 },
    FilterSlot { kind: FilterKind::Bell, frequency_hz: 2_500.0 },
    FilterSlot { kind: FilterKind::Bell, frequency_hz: 6_000.0 },
    FilterSlot { kind: FilterKind::HighShelf, frequency_hz: 14_000.0 },
    FilterSlot { kind: FilterKind::LowShelf, frequency_hz: 250.0 },
    FilterSlot { kind: FilterKind::Bell, frequency_hz: 1_000.0 },
    FilterSlot { kind: FilterKind::HighShelf, frequency_hz: 4_000.0 },
];

#[derive(Debug, Clone, PartialEq)]
pub struct EqCurve {
    pub gains_db: [f32; SLOTS],
    pub qs: [f32; SLOTS],
    pub preamp_db: f32,
}

impl EqCurve {
    pub fn flat() -> Self {
        Self::of([0.0; SLOTS], [0.707; SLOTS])
    }

    pub fn of(gains_db: [f32; SLOTS], qs: [f32; SLOTS]) -> Self {
        let preamp_db = preamp_for(&gains_db, &qs);
        Self {
            gains_db,
            qs,
            preamp_db,
        }
    }
}

pub fn manual_curve(bands_db: &[f32]) -> EqCurve {
    let mut gains = [0.0; SLOTS];
    let mut qs = [0.707; SLOTS];
    for band in 0..MANUAL_COUNT {
        gains[MANUAL_FIRST + band] = bands_db
            .get(band)
            .copied()
            .unwrap_or(0.0)
            .clamp(-MANUAL_RANGE_DB, MANUAL_RANGE_DB);
        qs[MANUAL_FIRST + band] = MANUAL_Q;
    }
    EqCurve::of(gains, qs)
}

pub fn tone_curve(x: i32, y: i32, focused: bool) -> EqCurve {
    let mut gains = [0.0; SLOTS];
    let mut qs = [0.707; SLOTS];
    let tilt = x.clamp(-TONE_STEPS, TONE_STEPS) as f32 * TONE_DB_PER_STEP;
    let contour = y.clamp(-TONE_STEPS, TONE_STEPS) as f32 * TONE_DB_PER_STEP;

    gains[TONE_LOW] = -tilt;
    gains[TONE_HIGH] = tilt;
    gains[TONE_MID] = contour;

    let shelf_q = if focused { 0.9 } else { 0.5 };
    let bell_q = if focused { 2.2 } else { 0.7 };
    qs[TONE_LOW] = shelf_q;
    qs[TONE_HIGH] = shelf_q;
    qs[TONE_MID] = bell_q;
    EqCurve::of(gains, qs)
}

fn preamp_for(gains_db: &[f32; SLOTS], qs: &[f32; SLOTS]) -> f32 {
    let mut peak = 0.0_f32;
    for point in 0..RESPONSE_POINTS {
        let hz = response_frequency(point);
        let mut sum = 0.0_f32;
        for slot in 0..SLOTS {
            sum += section_gain_db(EQ_SLOTS[slot], gains_db[slot], qs[slot], hz);
        }
        if sum > peak {
            peak = sum;
        }
    }
    -peak
}

fn response_frequency(point: usize) -> f32 {
    let fraction = point as f64 / (RESPONSE_POINTS - 1) as f64;
    (20.0 * 1_000.0_f64.powf(fraction)) as f32
}

pub fn section_gain_db(slot: FilterSlot, gain_db: f32, q: f32, hz: f32) -> f32 {
    if gain_db.abs() < 0.01 {
        return 0.0;
    }
    let a = 10.0_f64.powf(gain_db as f64 / 40.0);
    let a2 = a * a;
    let x = hz as f64 / slot.frequency_hz as f64;
    let x2 = x * x;
    let qq = (q * q) as f64;
    let magnitude = match slot.kind {
        FilterKind::Bell => {
            let flat = (1.0 - x2) * (1.0 - x2);
            ((flat + x2 * a2 / qq) / (flat + x2 / (a2 * qq))).sqrt()
        }
        FilterKind::LowShelf => {
            let common = x2 * a / qq;
            a * (((a - x2) * (a - x2) + common) / ((1.0 - a * x2) * (1.0 - a * x2) + common))
                .sqrt()
        }
        FilterKind::HighShelf => {
            let common = x2 * a / qq;
            a * (((1.0 - a * x2) * (1.0 - a * x2) + common) / ((a - x2) * (a - x2) + common))
                .sqrt()
        }
    };
    (20.0 * magnitude.log10()) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_curve_has_zero_preamp() {
        let flat = EqCurve::flat();
        assert_eq!(0.0, flat.preamp_db);
    }

    #[test]
    fn boosted_curve_attenuates_preamp() {
        let curve = manual_curve(&[6.0, 4.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert!(curve.preamp_db < -5.0);
    }
}
