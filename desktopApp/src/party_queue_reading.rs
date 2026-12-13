use crate::party_models::{PartyPlayback, PartyQueue, PartyTrack};

pub fn party_queue_index_of(
    queue: &PartyQueue,
    playback: &PartyPlayback,
    video_id: Option<&str>,
) -> Option<usize> {
    let vid = video_id?;
    let items = &queue.items;
    let hint = if playback.queue_seq == queue.seq {
        playback.queue_index
    } else {
        queue.index
    };

    if hint >= 0 {
        let h = hint as usize;
        if let Some(item) = items.get(h) {
            if item.video_id == vid {
                return Some(h);
            }
        }
    }

    let mut best: Option<usize> = None;
    let mut best_distance = i64::MAX;

    for (i, item) in items.iter().enumerate() {
        if item.video_id != vid {
            continue;
        }
        let idx = i as i64;
        let h = hint as i64;
        let distance = if idx >= h {
            idx - h
        } else {
            (h - idx) * 2 + 1
        };
        if distance < best_distance {
            best = Some(i);
            best_distance = distance;
        }
    }

    best
}

pub fn party_upcoming_after(
    queue: &PartyQueue,
    playback: &PartyPlayback,
    video_id: Option<&str>,
) -> Vec<PartyTrack> {
    match party_queue_index_of(queue, playback, video_id) {
        Some(at) if at + 1 < queue.items.len() => queue.items[at + 1..].to_vec(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue(ids: &[&str], seq: i64, index: i32) -> PartyQueue {
        PartyQueue {
            seq,
            index,
            items: ids
                .iter()
                .map(|id| PartyTrack {
                    video_id: (*id).to_string(),
                    ..Default::default()
                })
                .collect(),
        }
    }

    #[test]
    fn the_state_frames_index_wins_when_it_names_the_track() {
        let q = queue(&["x", "a", "x", "b"], 4, 0);
        let playback = PartyPlayback {
            queue_seq: 4,
            queue_index: 2,
            ..Default::default()
        };

        assert_eq!(Some(2), party_queue_index_of(&q, &playback, Some("x")));
        let upcoming: Vec<String> = party_upcoming_after(&q, &playback, Some("x"))
            .into_iter()
            .map(|t| t.video_id)
            .collect();
        assert_eq!(vec!["b".to_string()], upcoming);
    }

    #[test]
    fn a_stale_queue_index_is_not_taken_from_an_older_queue() {
        let q = queue(&["x", "a", "x", "b"], 3, 2);
        let playback = PartyPlayback {
            queue_seq: 4,
            queue_index: 0,
            ..Default::default()
        };

        assert_eq!(Some(2), party_queue_index_of(&q, &playback, Some("x")));
    }

    #[test]
    fn the_copy_ahead_of_the_needle_beats_the_one_behind_it() {
        let q = queue(&["b", "a", "x", "b"], 4, 2);
        let playback = PartyPlayback {
            queue_seq: 3,
            queue_index: 2,
            ..Default::default()
        };

        assert_eq!(Some(3), party_queue_index_of(&q, &playback, Some("b")));
    }

    #[test]
    fn a_track_the_queue_does_not_hold_has_nothing_after_it() {
        let q = queue(&["a", "b"], 4, -1);

        assert_eq!(
            None,
            party_queue_index_of(&q, &PartyPlayback::default(), Some("z"))
        );
        assert!(party_upcoming_after(&q, &PartyPlayback::default(), Some("z")).is_empty());
        assert_eq!(
            None,
            party_queue_index_of(&q, &PartyPlayback::default(), None)
        );
    }
}
