use super::*;
use crate::folder::MemoryFolder;
use crate::store::MemoryStore;

const NOW: Millis = 1_790_812_800_000;
const HOUR: Millis = 3_600_000;
const DAY: Millis = 24 * HOUR;
const FILE: &str = "maaaaaaaaaaaaaaaaaaaaaaaab";

#[test]
fn an_unreadable_file_waits_a_day_that_passed_whatever_the_wall_clock_says() {
    for corrected in [-30 * DAY, 0, 30 * DAY] {
        let entropy = [7; 32];
        let keys = SyncKeys::from_entropy(&entropy).unwrap();
        let folder = Arc::new(MemoryFolder::new());
        let path = format!("{}/{}/{FILE}.nns", keys.chain_tag(), keys.scope_tag("app"));
        folder.put(&path, b"damaged", NOW, true);
        let store = Arc::new(MemoryStore::new());
        let device = "phoneaaaaaaaaaaaaaaaaaaaaa";
        SyncEngine::prepare_fresh(store.as_ref(), device, &[]).unwrap();
        let shown = Arc::new(Mutex::new(Clocks {
            wall: NOW,
            passed: 0,
        }));
        let read = Arc::clone(&shown);
        let options = EngineOptions {
            clocks: Arc::new(move || *read.lock()),
            ..EngineOptions::default()
        };
        let mut engine =
            SyncEngine::new(device, &entropy, folder, "file:///sync/", store, options).unwrap();
        let mut waits_after = |wall: Millis, passed: Millis| {
            *shown.lock() = Clocks { wall, passed };
            let local = LocalBrowsing::default();
            engine.cycle(&local, false, None).unwrap();
            let state = engine.companion.state().unwrap();
            state.scopes["app"].damaged.contains_key(FILE)
        };
        assert!(waits_after(NOW, 0));
        let now = NOW + corrected;
        assert!(waits_after(now, 0), "{corrected}: corrected");
        assert!(waits_after(now + 23 * HOUR, 23 * HOUR), "{corrected}");
        assert!(!waits_after(now + 25 * HOUR, 25 * HOUR), "{corrected}");
    }
}
