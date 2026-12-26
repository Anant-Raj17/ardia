use super::*;

const LEAST_MOVE: Millis = 60_000;

#[derive(Clone, Copy, Default)]
pub(super) struct ClockWatch {
    apart: Option<Millis>,
    moved: Millis,
}

impl ScopeState {
    pub(super) fn follow_clock(&mut self, now: Millis, through_sleep: Millis) {
        let apart = now.saturating_sub(through_sleep);
        let before = *self.runtime.clock.apart.get_or_insert(apart);
        let moved = apart.saturating_sub(before);
        if moved.saturating_abs() < LEAST_MOVE {
            return;
        }
        self.runtime.clock.apart = Some(apart);
        self.runtime.clock.moved = self.runtime.clock.moved.saturating_add(moved);
        let pending = self.pending_since.iter_mut().flat_map(IndexMap::values_mut);
        let saved = self.damaged.values_mut().chain(pending);
        for since in saved.chain(self.await_since.as_mut()) {
            *since = since.saturating_add(moved);
        }
    }

    pub fn clock_moved(&self) -> Millis {
        self.runtime.clock.moved
    }

    pub fn move_with_clock(&mut self, since: &mut Option<Millis>, now: Millis) {
        self.follow_clock(now, crate::clocks::through_sleep_ms());
        let moved = std::mem::take(&mut self.runtime.clock.moved);
        *since = since.map(|since| since.saturating_add(moved));
    }
}

pub fn note_file_health(
    state: &mut ScopeState,
    read: &[String],
    unreadable: &[String],
    pending: &[String],
    present: &HashSet<String>,
    now: Millis,
    give_up: Millis,
) {
    let set_aside =
        |state: &ScopeState, id: &str| state.files.get(id).is_some_and(|f| f.k == FileKind::Bad);
    for id in read {
        state.damaged.shift_remove(id);
    }
    for id in unreadable {
        if set_aside(state, id) {
            continue;
        }
        let since = state.damaged.get(id).copied().unwrap_or(now).min(now);
        if now.saturating_sub(since) > give_up {
            state.files.insert(
                id.clone(),
                FileMeta {
                    d: String::new(),
                    k: FileKind::Bad,
                    s: None,
                    vv: None,
                    at: now,
                    b: None,
                },
            );
            state.damaged.shift_remove(id);
        } else {
            state.damaged.insert(id.clone(), since);
        }
    }
    state.damaged.retain(|id, _| present.contains(id));
    let pending: Vec<&String> = pending.iter().filter(|id| !set_aside(state, id)).collect();
    state.pending = pending.len() as u64;
    if pending.is_empty() {
        state.pending_since = None;
    } else {
        let before = state.pending_since.take().unwrap_or_default();
        state.pending_since = Some(
            pending
                .iter()
                .map(|id| {
                    (
                        (*id).clone(),
                        before.get(*id).copied().unwrap_or(now).min(now),
                    )
                })
                .collect(),
        );
    }
}

pub fn holds_back(state: &ScopeState, now: Millis, window: Millis) -> bool {
    !state.damaged.is_empty()
        || state
            .pending_since
            .as_ref()
            .is_some_and(|p| p.values().any(|at| now.saturating_sub(*at) <= window))
}

pub fn pull_settled(state: &ScopeState) -> bool {
    state.pending == 0
        && state.damaged.is_empty()
        && !state.files.values().any(|f| f.k == FileKind::Bad)
}

#[cfg(test)]
#[path = "waits_tests.rs"]
mod tests;
