use super::SnapshotDisk;
use super::cache::Index;
use parking_lot::Mutex;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

pub(super) enum Job {
    Load(String, u64),
    Write(String, u64),
    Remove(String),
    Sweep(Vec<String>),
    Settle(Sender<()>),
}

pub(super) struct Worker<D> {
    pub(super) disk: D,
    pub(super) index: Arc<Mutex<Index>>,
    pub(super) jobs: Receiver<Job>,
    pub(super) stuck: Vec<String>,
}

impl<D: SnapshotDisk> Worker<D> {
    pub(super) fn run(mut self) {
        while let Ok(job) = self.jobs.recv() {
            self.perform(job);
        }
    }

    pub(super) fn perform(&mut self, job: Job) {
        let stuck = std::mem::take(&mut self.stuck);
        self.remove(stuck);
        match job {
            Job::Load(name, ticket) => {
                let most = self.index.lock().limits.each;
                let picture = self.disk.read(&name, most);
                let gone = self.index.lock().loaded(name, ticket, picture);
                self.remove(gone);
            }
            Job::Write(name, ticket) => {
                let unwritten = self.index.lock().unwritten(ticket);
                let Some(picture) = unwritten else { return };
                let written = self.disk.write(&name, &picture);
                if written {
                    self.stuck.retain(|stuck| *stuck != name);
                }
                let gone = self.index.lock().written(name, ticket, written);
                self.remove(gone);
            }
            Job::Remove(name) => self.remove(vec![name]),
            Job::Sweep(keep) => self.disk.sweep(&keep),
            Job::Settle(done) => {
                let _ = done.send(());
            }
        }
    }

    fn remove(&mut self, mut names: Vec<String>) {
        names.retain(|name| !self.disk.remove(name));
        self.stuck.append(&mut names);
    }
}
