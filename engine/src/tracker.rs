//! Decides when a file has stopped changing.
//!
//! Browsers can stamp a download with the server's old date, so a file's own
//! timestamps cannot prove it is finished. We watch it stay the same instead.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub len: u64,
    pub modified: u64,
}

#[derive(Default)]
pub struct Tracker {
    seen: HashMap<PathBuf, (Stamp, Duration)>,
}

impl Tracker {
    /// How long until the next file has settled. None if none are waiting.
    pub fn next(&self, now: Duration, settle: Duration) -> Option<Duration> {
        (self.seen.values())
            .map(|(_, since)| settle.saturating_sub(now.saturating_sub(*since)))
            .min()
    }

    pub fn any_newer_than(&self, now: Duration, age: Duration) -> bool {
        (self.seen.values()).any(|(_, since)| now.saturating_sub(*since) < age)
    }

    /// Stops following a file that has been dealt with.
    pub fn forget(&mut self, path: &Path) {
        self.seen.remove(path);
    }

    /// `now` is any steadily increasing clock. Returns files unchanged for at
    /// least `settle`; files that have disappeared are forgotten.
    pub fn settled(
        &mut self,
        now: Duration,
        settle: Duration,
        current: impl IntoIterator<Item = (PathBuf, Stamp)>,
    ) -> Vec<PathBuf> {
        let mut next = HashMap::new();
        let mut ready = Vec::new();
        for (path, stamp) in current {
            let since = match self.seen.get(&path) {
                Some((old, since)) if *old == stamp => *since,
                _ => now,
            };
            if now.saturating_sub(since) >= settle {
                ready.push(path.clone());
            }
            next.insert(path, (stamp, since));
        }
        self.seen = next;
        ready
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_until_unchanged_and_restarts_on_change() {
        let mut t = Tracker::default();
        let mut at = |secs, len| {
            let file = (PathBuf::from("a"), Stamp { len, modified: 0 });
            t.settled(Duration::from_secs(secs), Duration::from_secs(60), [file])
                .len()
        };
        assert_eq!(at(0, 1), 0);
        assert_eq!(at(59, 1), 0);
        assert_eq!(at(60, 2), 0, "grew, so the wait restarts");
        assert_eq!(at(119, 2), 0);
        assert_eq!(at(120, 2), 1);
    }
}
