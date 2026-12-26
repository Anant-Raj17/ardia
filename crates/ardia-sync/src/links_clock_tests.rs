use ardia_state::sync_engine::scope::{
    Listing, ScopeOptions, SyncScopeArgs, Transport, TransportError, sync_scope,
};
use ardia_state::sync_engine::{Adapter, Clock};

use super::*;

const NOW: i64 = 1_790_000_000_000;
const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;

struct EmptyFolder;

impl Transport for EmptyFolder {
    fn write(&self, _: &str, _: &str) -> Result<String, TransportError> {
        unreachable!()
    }
    fn read(&self, _: &str, _: &[String]) -> Result<Listing, TransportError> {
        Ok(Listing::default())
    }
    fn remove(&self, _: &str, _: &[String]) -> Result<(), TransportError> {
        Ok(())
    }
}

fn joining() -> SyncDoc {
    SyncDoc {
        joining: true,
        setup_at: Some(NOW),
        ..SyncDoc::default()
    }
}

fn syncs(scopes: &mut Scopes, now: i64) {
    let mut adapters: Vec<Box<dyn Adapter>> = Vec::new();
    sync_scope(SyncScopeArgs {
        scope: APP_SCOPE,
        state: scopes.get_mut(APP_SCOPE).unwrap(),
        transport: &EmptyFolder,
        adapters: &mut adapters,
        clock: &mut Clock::new("ME", None),
        device: "ME",
        now: &|| now,
        options: ScopeOptions::default(),
    })
    .unwrap();
}

#[test]
fn a_corrected_clock_does_not_end_the_wait_before_pairing() {
    for moved in [-300 * DAY, -2 * DAY, 2 * DAY, 300 * DAY] {
        for during_the_sync in [false, true] {
            let (mut doc, mut scopes) = (joining(), Scopes::new());
            app_scope_of(&mut doc, &mut scopes, NOW);
            syncs(&mut scopes, NOW);
            if !during_the_sync {
                app_scope_of(&mut doc, &mut scopes, NOW + moved);
            }
            syncs(&mut scopes, NOW + moved);
            let waits = |doc: &SyncDoc, scopes: &Scopes| {
                let app = &scopes[APP_SCOPE];
                app.await_remote == Some(true) && !ready_to_pair(doc, app, NOW + moved)
            };
            assert!(waits(&doc, &scopes), "{moved}, {during_the_sync}");
            app_scope_of(&mut doc, &mut scopes, NOW + moved);
            assert!(waits(&doc, &scopes), "{moved}, {during_the_sync}");
            let since = doc.setup_at.unwrap() - NOW - moved;
            assert!(since.abs() < 60_000, "{since}");
        }
    }
}

#[test]
fn the_wait_before_pairing_ends_after_a_day() {
    for (hours, over) in [(0, false), (24, false), (25, true)] {
        let (mut doc, mut scopes) = (joining(), Scopes::new());
        app_scope_of(&mut doc, &mut scopes, NOW + hours * HOUR);
        let app = &scopes[APP_SCOPE];
        assert_eq!(app.await_remote.is_none(), over, "{hours}");
        assert_eq!(ready_to_pair(&doc, app, NOW + hours * HOUR), over);
    }
}
