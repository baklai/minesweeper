//! Best times and play statistics per level (stored by the `settings` module).

use std::time::Duration;

pub type Records = [Option<Duration>; 3];

/// Results of finished games on one level. Abandoned games are not counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub won: u32,
    pub lost: u32,
    /// Sum of the times of all won games, used for the average.
    pub win_time: Duration,
}

impl Stats {
    pub fn played(&self) -> u32 {
        self.won.saturating_add(self.lost)
    }

    /// Share of won games, rounded to a whole percent.
    pub fn win_percent(&self) -> Option<u32> {
        let played: u64 = self.played() as u64;
        (played > 0).then(|| ((self.won as u64 * 100 + played / 2) / played) as u32)
    }

    pub fn average_win_time(&self) -> Option<Duration> {
        (self.won > 0).then(|| self.win_time / self.won)
    }
}

/// Stores `time` if it beats the current record. Returns `true` on a new record.
pub fn update(records: &mut Records, level: usize, time: Duration) -> bool {
    let Some(slot) = records.get_mut(level) else {
        return false;
    };
    if slot.is_none_or(|best| time < best) {
        *slot = Some(time);
        true
    } else {
        false
    }
}

/// Counts one finished game. `time` only matters for a win.
pub fn record_game(stats: &mut [Stats; 3], level: usize, won: bool, time: Duration) {
    let Some(s) = stats.get_mut(level) else {
        return;
    };
    if won {
        s.won = s.won.saturating_add(1);
        s.win_time = s.win_time.saturating_add(time);
    } else {
        s.lost = s.lost.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_only_accepts_better_times() {
        let mut r: Records = [None; 3];
        assert!(update(&mut r, 1, Duration::from_secs(50)));
        assert!(!update(&mut r, 1, Duration::from_secs(60)));
        assert!(!update(&mut r, 1, Duration::from_secs(50)));
        assert!(update(&mut r, 1, Duration::from_secs(40)));
        assert_eq!(r[1], Some(Duration::from_secs(40)));
        assert_eq!(r[0], None);
    }

    #[test]
    fn update_ignores_unknown_levels() {
        let mut r: Records = [None; 3];
        assert!(!update(&mut r, 7, Duration::from_secs(1)));
        assert_eq!(r, [None; 3]);
    }

    #[test]
    fn an_empty_history_has_no_percentage_and_no_average() {
        let s = Stats::default();
        assert_eq!(s.played(), 0);
        assert_eq!(s.win_percent(), None);
        assert_eq!(s.average_win_time(), None);
    }

    #[test]
    fn games_are_counted_per_level() {
        let mut st = [Stats::default(); 3];
        record_game(&mut st, 1, true, Duration::from_secs(30));
        record_game(&mut st, 1, true, Duration::from_secs(50));
        record_game(&mut st, 1, false, Duration::from_secs(5));
        assert_eq!(st[1].won, 2);
        assert_eq!(st[1].lost, 1);
        assert_eq!(st[1].played(), 3);
        assert_eq!(st[0], Stats::default());
        assert_eq!(st[2], Stats::default());
    }

    #[test]
    fn percentage_is_rounded_and_average_ignores_losses() {
        let mut st = [Stats::default(); 3];
        record_game(&mut st, 0, true, Duration::from_secs(30));
        record_game(&mut st, 0, true, Duration::from_secs(50));
        record_game(&mut st, 0, false, Duration::from_secs(999));
        assert_eq!(st[0].win_percent(), Some(67));
        assert_eq!(st[0].average_win_time(), Some(Duration::from_secs(40)));
    }

    #[test]
    fn unknown_levels_are_ignored_when_counting() {
        let mut st = [Stats::default(); 3];
        record_game(&mut st, 9, true, Duration::from_secs(1));
        assert_eq!(st, [Stats::default(); 3]);
    }
}
