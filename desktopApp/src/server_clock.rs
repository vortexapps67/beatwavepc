use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Instant;

const WINDOW: usize = 12;
const SAMPLE_TTL_MS: i64 = 120_000;

#[derive(Debug, Clone, Copy)]
struct Sample {
    offset_ms: i64,
    round_trip_ms: i64,
    taken_at_ms: i64,
}

#[derive(Debug, Default)]
struct ClockState {
    samples: VecDeque<Sample>,
    offset_ms: Option<i64>,
    round_trip_ms: i64,
}

pub struct ServerClock {
    local_now_ms: Arc<dyn Fn() -> i64 + Send + Sync>,
    state: Mutex<ClockState>,
}

impl Default for ServerClock {
    fn default() -> Self {
        let start = Instant::now();
        Self::with_clock(Arc::new(move || start.elapsed().as_millis() as i64))
    }
}

impl ServerClock {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_clock(local_now_ms: Arc<dyn Fn() -> i64 + Send + Sync>) -> Self {
        Self {
            local_now_ms,
            state: Mutex::new(ClockState::default()),
        }
    }

    pub fn offset_ms(&self) -> Option<i64> {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .offset_ms
    }

    pub fn round_trip_ms(&self) -> i64 {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .round_trip_ms
    }

    pub fn synced(&self) -> bool {
        self.offset_ms().is_some()
    }

    pub fn record(&self, sent_at_local_ms: i64, server_ms: i64, received_at_local_ms: i64) {
        let round_trip = (received_at_local_ms - sent_at_local_ms).max(0);
        let midpoint = sent_at_local_ms + round_trip / 2;

        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.samples.push_back(Sample {
            offset_ms: server_ms - midpoint,
            round_trip_ms: round_trip,
            taken_at_ms: received_at_local_ms,
        });
        while st.samples.len() > WINDOW {
            st.samples.pop_front();
        }

        let cutoff = received_at_local_ms - SAMPLE_TTL_MS;
        let best = st
            .samples
            .iter()
            .filter(|s| s.taken_at_ms >= cutoff)
            .min_by_key(|s| s.round_trip_ms)
            .or_else(|| st.samples.iter().min_by_key(|s| s.round_trip_ms))
            .copied();

        if let Some(best) = best {
            st.offset_ms = Some(best.offset_ms);
            st.round_trip_ms = best.round_trip_ms;
        }
    }

    pub fn server_now_ms(&self) -> Option<i64> {
        self.offset_ms().map(|offset| (self.local_now_ms)() + offset)
    }

    pub fn reset(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.samples.clear();
        st.offset_ms = None;
        st.round_trip_ms = 0;
    }

    pub fn now_ms(&self) -> i64 {
        (self.local_now_ms)()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI64, Ordering};

    fn test_clock(now: Arc<AtomicI64>) -> ServerClock {
        ServerClock::with_clock(Arc::new(move || now.load(Ordering::Relaxed)))
    }

    #[test]
    fn it_knows_nothing_until_a_round_trip_completes() {
        let now = Arc::new(AtomicI64::new(1_000));
        let clock = test_clock(now);
        assert!(!clock.synced());
        assert_eq!(None, clock.server_now_ms());
    }

    #[test]
    fn one_exchange_gives_the_offset_at_the_midpoint_of_the_round_trip() {
        let now = Arc::new(AtomicI64::new(1_000));
        let clock = test_clock(now);
        clock.record(100, 5_150, 200);
        assert!(clock.synced());
        assert_eq!(Some(5_000), clock.offset_ms());
        assert_eq!(100, clock.round_trip_ms());
    }

    #[test]
    fn the_shortest_round_trip_wins_not_the_most_recent() {
        let now = Arc::new(AtomicI64::new(1_000));
        let clock = test_clock(now);
        clock.record(0, 5_010, 20);
        clock.record(100, 5_400, 700);
        assert_eq!(Some(5_000), clock.offset_ms());
        assert_eq!(20, clock.round_trip_ms());
    }

    #[test]
    fn a_stale_best_sample_is_dropped_rather_than_pinning_the_session() {
        let now = Arc::new(AtomicI64::new(1_000));
        let clock = test_clock(now);
        clock.record(0, 5_010, 20);
        clock.record(300_000, 306_200, 300_400);
        assert_eq!(Some(6_000), clock.offset_ms());
        assert_eq!(400, clock.round_trip_ms());
    }

    #[test]
    fn the_server_reading_is_this_devices_clock_plus_the_offset() {
        let now = Arc::new(AtomicI64::new(1_000));
        let clock = test_clock(Arc::clone(&now));
        clock.record(100, 5_150, 200);
        now.store(900, Ordering::Relaxed);
        assert_eq!(Some(5_900), clock.server_now_ms());
    }

    #[test]
    fn a_reset_forgets_everything() {
        let now = Arc::new(AtomicI64::new(1_000));
        let clock = test_clock(now);
        clock.record(100, 5_150, 200);
        clock.reset();
        assert!(!clock.synced());
        assert_eq!(0, clock.round_trip_ms());
    }
}
