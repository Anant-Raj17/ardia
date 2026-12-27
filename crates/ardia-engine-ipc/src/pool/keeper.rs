use std::io;
use std::sync::mpsc::{Receiver, Sender, SyncSender, sync_channel};
use std::thread;

use super::plan::EngineLease;
use crate::{EngineClient, EngineHost, EngineLaunch, HostConfig, Teardown, TeardownError};

pub(super) type Report = (EngineLease, Result<(), TeardownError>);

pub(super) struct LiveEngine {
    pub(super) lease: EngineLease,
    pub(super) client: EngineClient,
    _stops_when_dropped: SyncSender<EngineHost>,
}

pub(super) fn start(
    lease: EngineLease,
    launch: EngineLaunch,
    config: HostConfig,
    stopped: Sender<Report>,
) -> io::Result<LiveEngine> {
    let (keeper, hosts) = sync_channel(1);
    thread::Builder::new()
        .name(format!("ardia-engine-keeper-{}", lease.serial))
        .spawn(move || keep(lease, hosts, stopped))?;
    let (host, client) = EngineHost::start(launch, config)?;
    let handed_over = keeper.try_send(host);
    handed_over.map_err(|_| io::Error::other("the engine keeper stopped too early"))?;
    Ok(LiveEngine {
        lease,
        client,
        _stops_when_dropped: keeper,
    })
}

fn keep(lease: EngineLease, hosts: Receiver<EngineHost>, stopped: Sender<Report>) {
    let Ok(host) = hosts.recv() else {
        return report(lease, Teardown::default(), &stopped);
    };
    while hosts.recv().is_ok() {}
    report(lease, host.shutdown(), &stopped);
}

pub(super) fn report(lease: EngineLease, teardown: Teardown, stopped: &Sender<Report>) {
    let outcome = teardown.outcome();
    let pool_is_gone = stopped.send((lease, outcome)).is_err();
    if outcome.is_err() && !pool_is_gone && teardown.wait_until_gone().is_ok() {
        let _ignored_once_the_pool_is_gone = stopped.send((lease, Ok(())));
    }
}
