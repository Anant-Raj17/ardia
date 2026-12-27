use std::thread;
use std::time::{Duration, Instant};

use crate::{EngineEpoch, EngineLaunch, EngineProcess};

const DEADLINE: Duration = Duration::from_secs(20);

#[test]
fn a_tree_whose_leader_died_is_gone_only_after_its_last_descendant() {
    let mut launch = EngineLaunch::new("/bin/sh");
    launch.args = ["-c", "sleep 600 & exit 0"].map(Into::into).into();
    let spawned = EngineProcess::spawn(&launch, EngineEpoch::FIRST);
    assert!(spawned.is_ok(), "{:?}", spawned.as_ref().err());
    let Ok((mut engine, _channel)) = spawned else {
        return;
    };
    let begin = Instant::now();
    while !engine.has_exited() && begin.elapsed() < DEADLINE {
        thread::park_timeout(DEADLINE.saturating_sub(begin.elapsed()));
    }
    assert!(engine.has_exited());
    assert!(matches!(engine.tree.is_empty(&engine.child), Ok(false)));
    assert_eq!(engine.kill_tree(), Ok(()));
    assert!(matches!(engine.tree.is_empty(&engine.child), Ok(true)));
}
