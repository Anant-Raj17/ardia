use std::cell::Cell;

use super::*;

const NOW: Millis = 1_790_000_000_000;
const HOUR: Millis = 3_600_000;
const DAY: Millis = 24 * HOUR;

thread_local! {
    static WALL: Cell<Millis> = const { Cell::new(0) };
    static PASSED: Cell<Millis> = const { Cell::new(0) };
}

#[derive(Default)]
struct StuckFiles {
    clock_jumps: Cell<Millis>,
    none_damaged: bool,
}

impl Transport for StuckFiles {
    fn write(&self, _: &str, _: &str) -> Result<String, TransportError> {
        unreachable!()
    }

    fn read(&self, _: &str, _: &[String]) -> Result<Listing, TransportError> {
        WALL.set(WALL.get() + self.clock_jumps.take());
        let mut files = Listing {
            pending: vec!["slow".to_owned()],
            present: vec!["slow".to_owned(), "damaged".to_owned()],
            ..Listing::default()
        };
        if !self.none_damaged {
            files.damaged.push(("damaged".to_owned(), 0));
        }
        Ok(files)
    }

    fn remove(&self, _: &str, _: &[String]) -> Result<(), TransportError> {
        Ok(())
    }
}

fn round(state: &mut ScopeState, folder: &StuckFiles) {
    let mut adapters: Vec<Box<dyn Adapter>> = Vec::new();
    let mut clock = Clock::with_now("ME", None, || WALL.get());
    sync_scope(SyncScopeArgs {
        scope: "app",
        state,
        transport: folder,
        adapters: &mut adapters,
        clock: &mut clock,
        device: "ME",
        now: &|| WALL.get(),
        options: ScopeOptions {
            through_sleep: || PASSED.get(),
            ..ScopeOptions::default()
        },
    })
    .unwrap();
}

fn joining() -> ScopeState {
    ScopeState {
        await_remote: Some(true),
        seen: BTreeMap::from([("OTHER".to_owned(), NOW)]),
        ..ScopeState::default()
    }
}

#[derive(Clone, Copy, Debug)]
enum Before {
    Nothing,
    Reload,
    Restart,
}

#[test]
fn the_waits_take_a_day_of_real_time_whatever_the_clock_does() {
    let mut steps = Vec::new();
    for passes in [HOUR, 11 * HOUR, 23 * HOUR] {
        steps.push((passes, 0, false, Before::Restart));
        for before in [Before::Nothing, Before::Reload] {
            steps.push((passes, 0, false, before));
            for jump in [-5 * DAY, 5 * DAY] {
                steps.push((passes, jump, false, before));
                steps.push((passes, jump, true, before));
            }
        }
    }
    let (mut ended, mut tried) = (0, 0);
    for code in 0..steps.len().pow(3) * 2 {
        let (none_damaged, code) = (code % 2 == 0, code / 2);
        let steps = [0, 1, 2].map(|at| steps[code / steps.len().pow(at) % steps.len()]);
        let folder = StuckFiles {
            none_damaged,
            ..StuckFiles::default()
        };
        WALL.set(NOW);
        PASSED.set(7);
        let mut state = joining();
        round(&mut state, &folder);
        let mut passed = 0;
        for (passes, jump, while_reading, before) in steps {
            passed += passes;
            PASSED.set(7 + passed);
            WALL.set(WALL.get() + passes + if while_reading { 0 } else { jump });
            folder.clock_jumps.set(if while_reading { jump } else { 0 });
            match before {
                Before::Nothing => {}
                Before::Restart => state = state.clone(),
                Before::Reload => {
                    let saved = IndexMap::from([("app".to_owned(), state.clone())]);
                    let mut scopes = IndexMap::from([("app".to_owned(), state)]);
                    put_back(&mut scopes, saved);
                    state = scopes.shift_remove("app").unwrap();
                }
            }
            round(&mut state, &folder);
            let over = passed > DAY;
            let case = format!("{steps:?} after {passed}, {none_damaged}");
            assert_eq!(state.damaged.is_empty(), over || none_damaged, "{case}");
            assert_eq!(holds_back(&state, WALL.get(), DAY), !over, "{case}");
            assert_eq!(state.joined, over, "{case}");
            if over {
                ended += 1;
                break;
            }
        }
        tried += 1;
    }
    assert_eq!(tried, 2 * 33_usize.pow(3));
    assert!(ended > 10_000, "{ended}");
}

#[test]
fn a_clock_that_drifts_a_little_moves_nothing_until_it_adds_up() {
    let mut state = ScopeState {
        await_since: Some(NOW),
        ..ScopeState::default()
    };
    for (second, moved) in [(0, 0), (30, 0), (59, 0), (61, 61), (100, 61), (-20, -20)] {
        state.follow_clock(NOW + second * 1000, 0);
        assert_eq!(state.await_since, Some(NOW + moved * 1000), "{second}");
        assert_eq!(state.clock_moved(), moved * 1000, "{second}");
    }
}
