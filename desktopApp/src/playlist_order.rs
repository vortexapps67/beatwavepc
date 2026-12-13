use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistMove {
    pub set_video_id: String,
    pub before: Option<String>,
}

pub fn playlist_moves(current: &[String], target: &[String]) -> Vec<PlaylistMove> {
    if current == target {
        return Vec::new();
    }
    let current_set: HashSet<&str> = current.iter().map(String::as_str).collect();
    let target_set: HashSet<&str> = target.iter().map(String::as_str).collect();
    if current.len() != target.len()
        || current_set != target_set
        || current_set.len() != current.len()
    {
        return Vec::new();
    }

    let position: HashMap<&str, usize> = current
        .iter()
        .enumerate()
        .map(|(index, id)| (id.as_str(), index))
        .collect();

    let mapped: Vec<usize> = target
        .iter()
        .filter_map(|id| position.get(id.as_str()).copied())
        .collect();
    if mapped.len() != target.len() {
        return Vec::new();
    }

    let stay: HashSet<&str> = longest_increasing_run(&mapped)
        .into_iter()
        .map(|idx| target[idx].as_str())
        .collect();

    let mut moves = Vec::new();
    for index in (0..target.len()).rev() {
        let id = &target[index];
        if stay.contains(id.as_str()) {
            continue;
        }
        moves.push(PlaylistMove {
            set_video_id: id.clone(),
            before: target.get(index + 1).cloned(),
        });
    }
    moves
}

fn longest_increasing_run(values: &[usize]) -> Vec<usize> {
    if values.is_empty() {
        return Vec::new();
    }
    let mut tails = vec![0usize; values.len()];
    let mut previous = vec![None; values.len()];
    let mut length = 0usize;

    for i in 0..values.len() {
        let mut low = 0usize;
        let mut high = length;
        while low < high {
            let mid = (low + high) >> 1;
            if values[tails[mid]] < values[i] {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        if low > 0 {
            previous[i] = Some(tails[low - 1]);
        }
        tails[low] = i;
        if low == length {
            length += 1;
        }
    }

    let mut run = Vec::with_capacity(length);
    let mut at = Some(tails[length - 1]);
    while let Some(idx) = at {
        run.push(idx);
        at = previous[idx];
    }
    run.reverse();
    run
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(start: &[String], moves: &[PlaylistMove]) -> Vec<String> {
        let mut list = start.to_vec();
        for m in moves {
            if let Some(pos) = list.iter().position(|x| x == &m.set_video_id) {
                list.remove(pos);
            }
            let at = m
                .before
                .as_ref()
                .and_then(|b| list.iter().position(|x| x == b))
                .unwrap_or(list.len());
            list.insert(at, m.set_video_id.clone());
        }
        list
    }

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|x| (*x).to_string()).collect()
    }

    #[test]
    fn unchanged_order_sends_nothing() {
        let items = s(&["a", "b", "c"]);
        assert!(playlist_moves(&items, &items).is_empty());
    }

    #[test]
    fn one_track_dragged_up_is_one_move() {
        let current = s(&["a", "b", "c", "d"]);
        let target = s(&["d", "a", "b", "c"]);
        let moves = playlist_moves(&current, &target);
        assert_eq!(
            vec![PlaylistMove {
                set_video_id: "d".to_string(),
                before: Some("a".to_string())
            }],
            moves
        );
        assert_eq!(target, apply(&current, &moves));
    }

    #[test]
    fn one_track_dragged_to_the_end_moves_to_the_end() {
        let current = s(&["a", "b", "c", "d"]);
        let target = s(&["b", "c", "d", "a"]);
        let moves = playlist_moves(&current, &target);
        assert_eq!(
            vec![PlaylistMove {
                set_video_id: "a".to_string(),
                before: None
            }],
            moves
        );
        assert_eq!(target, apply(&current, &moves));
    }

    #[test]
    fn any_rearrangement_replays_to_the_target() {
        let current: Vec<String> = (1..=30).map(|i| format!("e{i}")).collect();
        let mut state: u64 = 7;
        for _ in 0..50 {
            let mut target = current.clone();
            for i in (1..target.len()).rev() {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let j = (state as usize) % (i + 1);
                target.swap(i, j);
            }
            let moves = playlist_moves(&current, &target);
            assert_eq!(target, apply(&current, &moves));
        }
    }

    #[test]
    fn reversing_moves_all_but_one() {
        let current = s(&["a", "b", "c", "d", "e"]);
        let mut target = current.clone();
        target.reverse();
        let moves = playlist_moves(&current, &target);
        assert_eq!(current.len() - 1, moves.len());
        assert_eq!(target, apply(&current, &moves));
    }

    #[test]
    fn lists_that_no_longer_match_are_left_alone() {
        assert!(playlist_moves(&s(&["a", "b"]), &s(&["b", "a", "c"])).is_empty());
        assert!(playlist_moves(&s(&["a", "b"]), &s(&["b", "c"])).is_empty());
    }
}
