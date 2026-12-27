use std::io::{ErrorKind, Read, Result};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::Duration;

const READ_AT_ONCE: usize = 1 << 20;
const PAUSE: Duration = Duration::from_millis(20);

pub(crate) struct Keeps {
    pub(crate) stdout: Option<usize>,
    pub(crate) stderr: Option<usize>,
    pub(crate) stops_children: bool,
}

pub(crate) struct Answer {
    pub(crate) status: Option<ExitStatus>,
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: Vec<u8>,
}

struct Output<P> {
    pipe: Option<P>,
    kept: Vec<u8>,
    limit: usize,
}

impl<P: Read + AsRawFd> Output<P> {
    fn new(pipe: Option<P>, limit: Option<usize>) -> Self {
        Self {
            pipe: pipe.filter(never_waits),
            kept: Vec::new(),
            limit: limit.unwrap_or(0),
        }
    }

    fn take_ready(&mut self) {
        let Some(pipe) = &mut self.pipe else {
            return;
        };
        let mut buffer = [0; 4096];
        for _ in 0..READ_AT_ONCE / buffer.len() {
            match pipe.read(&mut buffer) {
                Ok(0) => return,
                Ok(read) => {
                    let room = self.limit - self.kept.len();
                    self.kept.extend_from_slice(&buffer[..read.min(room)]);
                }
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => return,
            }
        }
    }
}

pub(crate) fn answer(
    command: &mut Command,
    keeps: Keeps,
    mut expired: impl FnMut() -> bool,
) -> Result<Answer> {
    let piped = |limit: Option<usize>| limit.map_or_else(Stdio::null, |_| Stdio::piped());
    command
        .stdin(Stdio::null())
        .stdout(piped(keeps.stdout))
        .stderr(piped(keeps.stderr));
    if keeps.stops_children {
        command.process_group(0);
    }
    let mut child = crate::spawn::spawn(command)?;
    let mut stdout = Output::new(child.stdout.take(), keeps.stdout);
    let mut stderr = Output::new(child.stderr.take(), keeps.stderr);
    let mut may_stop = true;
    let status = loop {
        let ended = child.try_wait();
        stdout.take_ready();
        stderr.take_ready();
        match ended {
            Ok(Some(status)) => break Some(status),
            Ok(None) if !may_stop || !expired() => std::thread::sleep(PAUSE),
            _ if stop(&mut child, &keeps) => {
                let _ = child.wait();
                break None;
            }
            Ok(None) => may_stop = false,
            Err(error) => return Err(error),
        }
    };
    Ok(Answer {
        status,
        stdout: stdout.kept,
        stderr: stderr.kept,
    })
}

fn stop(child: &mut Child, keeps: &Keeps) -> bool {
    if keeps.stops_children {
        return unsafe { libc::killpg(child.id() as libc::pid_t, libc::SIGKILL) == 0 };
    }
    child.kill().is_ok()
}

fn never_waits(pipe: &impl AsRawFd) -> bool {
    let fd = pipe.as_raw_fd();
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    flags >= 0 && unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } >= 0
}
