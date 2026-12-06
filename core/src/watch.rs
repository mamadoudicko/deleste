//! The background watch: when to say that free space is low.
//! It only ever produces a message. Nothing is removed automatically.

use crate::rules::DAY;
use serde::{Deserialize, Serialize};

const GB: u64 = 1_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WatchState {
    pub low: bool,
    /// Unix seconds of the last message shown.
    pub last_alert: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Alert {
    pub available: u64,
    pub recoverable: u64,
}

/// The free space to keep: a tenth of the disk, rounded to the nearest 5 GB,
/// between 10 and 50 GB. A 500 GB Mac gets 50 GB.
pub fn default_floor(disk_total: u64) -> u64 {
    let step = 5 * GB;
    let rounded = (disk_total / 10 + step / 2) / step * step;
    rounded.clamp(10 * GB, 50 * GB)
}

/// One step of the watch.
///
/// Free space is "low" below the floor and stays low until it climbs a margin
/// above it, so a value hovering at the line doesn't flip back and forth.
/// A message is sent when space is low and something can be recovered: once on
/// the way in (at most one a day), then again only after a week still low.
pub fn next(
    state: WatchState,
    available: u64,
    floor: u64,
    recoverable: u64,
    now: i64,
) -> (WatchState, Option<Alert>) {
    let margin = (floor / 10).max(GB);
    let low = if state.low {
        available <= floor.saturating_add(margin)
    } else {
        available < floor
    };
    let quiet_for = if state.low { 7 * DAY } else { DAY };
    let due = state.last_alert.is_none_or(|t| now - t >= quiet_for);
    if !(low && recoverable > 0 && due) {
        let unchanged = WatchState {
            low,
            last_alert: state.last_alert,
        };
        return (unchanged, None);
    }
    let alerted = WatchState {
        low,
        last_alert: Some(now),
    };
    let alert = Alert {
        available,
        recoverable,
    };
    (alerted, Some(alert))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const FLOOR: u64 = 40 * GB;
    const T0: i64 = 1_800_000_000;

    #[test]
    fn floor_defaults() {
        assert_eq!(default_floor(494 * GB), 50 * GB);
        assert_eq!(default_floor(256 * GB), 25 * GB);
        assert_eq!(default_floor(120 * GB), 10 * GB);
        assert_eq!(default_floor(2_000 * GB), 50 * GB);
        assert_eq!(default_floor(60 * GB), 10 * GB);
    }

    #[test]
    fn alerts_once_on_the_way_in_then_weekly() {
        let (s, a) = next(WatchState::default(), 30 * GB, FLOOR, 5 * GB, T0);
        assert!(s.low && a.is_some());
        let (s, a) = next(s, 29 * GB, FLOOR, 5 * GB, T0 + 3 * 3_600);
        assert!(s.low && a.is_none());
        let (s, a) = next(s, 29 * GB, FLOOR, 5 * GB, T0 + 6 * DAY);
        assert!(a.is_none());
        let (_, a) = next(s, 29 * GB, FLOOR, 5 * GB, T0 + 7 * DAY);
        assert!(a.is_some());
    }

    #[test]
    fn stays_low_until_clear_of_the_margin() {
        let low = WatchState {
            low: true,
            last_alert: Some(T0),
        };
        assert!(next(low, 43 * GB, FLOOR, 0, T0).0.low);
        assert!(!next(low, 45 * GB, FLOOR, 0, T0).0.low);
        assert!(!next(WatchState::default(), 41 * GB, FLOOR, 0, T0).0.low);
    }

    #[test]
    fn says_nothing_when_nothing_can_be_recovered() {
        let (s, a) = next(WatchState::default(), 5 * GB, FLOOR, 0, T0);
        assert!(s.low && a.is_none() && s.last_alert.is_none());
        let (_, a) = next(s, 5 * GB, FLOOR, 2 * GB, T0 + 60);
        assert!(a.is_some());
    }

    #[test]
    fn dipping_back_in_the_same_day_stays_quiet() {
        let (s, _) = next(WatchState::default(), 30 * GB, FLOOR, GB, T0);
        let (s, _) = next(s, 60 * GB, FLOOR, GB, T0 + 3_600);
        assert!(!s.low);
        let (s, a) = next(s, 30 * GB, FLOOR, GB, T0 + 7_200);
        assert!(s.low && a.is_none());
    }

    proptest! {
        #[test]
        fn never_more_than_one_alert_a_day(
            steps in proptest::collection::vec((0u64..80, 0u64..3, 0i64..DAY), 1..60)
        ) {
            let mut state = WatchState::default();
            let mut now = T0;
            let mut last: Option<i64> = None;
            for (free_gb, recoverable_gb, wait) in steps {
                now += wait;
                let (s, alert) = next(state, free_gb * GB, FLOOR, recoverable_gb * GB, now);
                if alert.is_some() {
                    prop_assert!(recoverable_gb > 0 && s.low);
                    if let Some(t) = last {
                        prop_assert!(now - t >= DAY);
                    }
                    last = Some(now);
                }
                state = s;
            }
        }
    }
}
