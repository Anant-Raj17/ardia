use super::*;

pub(super) const TURN: Millis = 2 * 60_000;
const MOST_TURNS: usize = 5;

fn turns_before(state: &ScopeState, device: &str) -> usize {
    let first = newest_snapshot(&state.files, None).map(|(_, file)| file.d.as_str());
    let mut devices: Vec<&str> = state.vv.keys().map(String::as_str).collect();
    devices.extend([device].into_iter().chain(first));
    devices.sort_unstable();
    devices.dedup();
    let place = |wanted: &str| devices.binary_search(&wanted).unwrap_or(0);
    let turns = place(device) + devices.len() - first.map_or(0, place);
    (turns % devices.len()).min(MOST_TURNS)
}

impl ScopeState {
    pub(super) fn may_write_snapshot(
        &mut self,
        device: &str,
        now: Millis,
        options: &ScopeOptions,
    ) -> bool {
        if !compaction_due(self, now, options) {
            self.runtime.snapshot_due_since = None;
            return false;
        }
        let wait = options.snapshot_turn * turns_before(self, device) as Millis;
        let clock = (options.through_sleep)();
        let since = *self.runtime.snapshot_due_since.get_or_insert(clock);
        clock.saturating_sub(since) >= wait
    }
}

#[cfg(test)]
#[path = "turns_tests.rs"]
mod tests;
