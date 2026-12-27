use std::sync::Arc;

use parking_lot::Mutex;

use crate::control_scope::PerScope;
use crate::system_setup::{PlatformSystem, SystemCalls};

pub fn app_version() -> Option<String> {
    None
}

pub fn is_default_browser() -> bool {
    !cfg!(test) && PlatformSystem.is_default_browser()
}

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Opening,
    Waiting(std::thread::Thread),
    Reopen,
}

struct Prompt(Arc<Mutex<State>>);

impl Prompt {
    fn request(state: &Arc<Mutex<State>>) -> Option<Self> {
        let mut current = state.lock();
        match &*current {
            State::Idle => {
                *current = State::Opening;
                Some(Self(Arc::clone(state)))
            }
            State::Waiting(worker) => {
                worker.unpark();
                *current = State::Reopen;
                None
            }
            State::Opening | State::Reopen => None,
        }
    }

    fn choose<F>(&self, mut request: impl FnMut() -> Option<F>)
    where
        F: FnOnce(&dyn Fn() -> bool) -> bool,
    {
        while let Some(confirm) = request() {
            *self.0.lock() = State::Waiting(std::thread::current());
            let accepted = confirm(&|| matches!(*self.0.lock(), State::Waiting(_)));
            let finished = std::mem::replace(&mut *self.0.lock(), State::Opening);
            if accepted || !matches!(finished, State::Reopen) {
                break;
            }
        }
    }
}

impl Drop for Prompt {
    fn drop(&mut self) {
        *self.0.lock() = State::Idle;
    }
}

pub fn make_default_browser(done: impl FnOnce() + Send + 'static) {
    make_default_browser_with(done, || {
        if cfg!(test) {
            return None;
        }
        crate::system_setup::set_default_from_settings()
    });
}

fn make_default_browser_with(
    done: impl FnOnce() + Send + 'static,
    request: impl FnMut() -> Option<crate::system_setup::ConfirmDefault> + Send + 'static,
) {
    static STATE: PerScope<Arc<Mutex<State>>> = PerScope::new();
    let Some(prompt) = STATE.with(|state| Prompt::request(state)) else {
        return;
    };
    let started = crate::counted::thread_under(
        "ardia-default-browser",
        crate::counted::token(),
        move || {
            if crate::system_probe::settings_can_change_system() {
                if !cfg!(test) {
                    ardia_telemetry::counts::count("default_browser_prompts_opened");
                }
                prompt.choose(request);
            }
            done();
            drop(prompt);
        },
    );
    if let Err(problem) = started {
        log::warn!("[system] Ardia wasn't made the default browser: {problem}");
    }
}

#[cfg(test)]
const BROWSER_SETTINGS_CASE: &str = "ARDIA_TEST_BROWSER_SETTINGS_CASE";

#[test]
fn settings_is_offered_the_default_browser_and_login_item_on_linux_and_windows() {
    use crate::system_probe::*;

    let Ok(case) = std::env::var(BROWSER_SETTINGS_CASE) else {
        return check_browser_settings("normal", None);
    };
    note_instance(case == "scratch");
    let offered = case == "normal";
    assert_eq!(settings_can_change_system(), offered, "{case}");
    assert!(!default_browser_probed());
    let (heard, answers) = std::sync::mpsc::channel();
    prewarm_default_browser_then(move |answer| heard.send(answer).unwrap());
    let expected = offered.then_some(false);
    assert_eq!(answers.recv().ok(), expected);
    assert!(default_browser_probed());
    assert_eq!(cached_default_browser(|| {}), expected);
    assert!(!reprobe_default_browser());
    assert_eq!(cached_default_browser(|| {}), expected);
    let (wrote, writes) = std::sync::mpsc::channel();
    let (done, finished) = std::sync::mpsc::channel();
    make_default_browser_with(
        move || done.send(()).unwrap(),
        move || {
            wrote.send(()).unwrap();
            None
        },
    );
    finished.recv().unwrap();
    assert_eq!(writes.into_iter().count(), usize::from(offered));
    let probed = reprobe_login_item();
    assert!(login_item_probed());
    if login_item_supported() {
        assert_eq!(cached_login_item(|| {}), Some(probed));
    } else {
        assert_eq!(cached_login_item(|| {}), None);
    }
}

#[cfg(test)]
pub(crate) fn check_browser_settings(case: &str, environment: Option<(&str, &str)>) {
    let root = tempfile::tempdir().unwrap();
    let applications = root.path().join("applications");
    std::fs::create_dir(&applications).unwrap();
    if case != "missing-entry" {
        std::fs::write(applications.join("ardia.desktop"), "").unwrap();
    }
    let exe = std::env::current_exe().unwrap();
    if case != "missing-tool" {
        let tool = root.path().join("xdg-settings");
        std::fs::write(&tool, "").unwrap();
        std::fs::set_permissions(&tool, exe.metadata().unwrap().permissions()).unwrap();
    }
    let original = std::env::var_os("PATH").unwrap_or_default();
    let mut path = vec![root.path().to_path_buf()];
    if case != "missing-tool" {
        path.extend(std::env::split_paths(&original));
    }
    let inside = std::process::Command::new(exe)
        .env("XDG_DATA_HOME", root.path())
        .env("XDG_DATA_DIRS", root.path())
        .env("XDG_CONFIG_HOME", root.path())
        .env("PATH", std::env::join_paths(path).unwrap())
        .args([
            "--exact",
            "platform::browser_settings::settings_is_offered_the_default_browser_and_login_item_on_linux_and_windows",
        ])
        .env_remove(ardia_state::persistence::DATA_DIR_ENV)
        .env_remove("FLATPAK_ID")
        .env(BROWSER_SETTINGS_CASE, case)
        .envs(environment)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&inside.stdout);
    assert!(
        inside.status.success(),
        "{said}{}",
        String::from_utf8_lossy(&inside.stderr)
    );
    assert!(said.contains("1 passed"), "{said}");
}

#[test]
fn a_scratch_instance_neither_offers_nor_changes_the_default_browser() {
    check_browser_settings("scratch", None);
    check_browser_settings(
        "custom",
        Some((ardia_state::persistence::DATA_DIR_ENV, "a-scratch-data-dir")),
    );
}

#[test]
fn repeated_requests_share_one_worker_and_only_reopen_while_waiting() {
    for opened in [false, true] {
        for accepted in [false, true] {
            for clicks in 0..=2 {
                let state = Arc::new(Mutex::new(State::Idle));
                let prompt = Prompt::request(&state).unwrap();
                let mut opens = 0;
                let waits = std::cell::Cell::new(0);
                let confirm = |waiting: &dyn Fn() -> bool| {
                    assert!(waiting());
                    waits.set(waits.get() + 1);
                    if waits.get() == 1 {
                        for _ in 0..clicks {
                            assert!(Prompt::request(&state).is_none());
                            assert!(!waiting());
                        }
                    }
                    accepted
                };
                prompt.choose(|| {
                    opens += 1;
                    assert!(opens <= 2);
                    assert!(Prompt::request(&state).is_none());
                    opened.then_some(confirm)
                });
                assert_eq!(opens, 1 + usize::from(opened && !accepted && clicks > 0));
                assert_eq!(waits.get(), if opened { opens } else { 0 });
                assert!(Prompt::request(&state).is_none());
                drop(prompt);
                assert!(Prompt::request(&state).is_some());
            }
        }
    }
}

#[test]
fn a_retry_wakes_the_chooser_and_checks_for_acceptance_before_reopening() {
    use std::sync::mpsc::channel;
    use std::time::Duration;

    for accepted in [false, true] {
        let state = Arc::new(Mutex::new(State::Idle));
        let prompt = Prompt::request(&state).unwrap();
        let (ready, waiting) = channel();
        let (done, result) = channel();
        crate::counted::thread_under("test-chooser", crate::counted::token(), move || {
            let mut opens = 0;
            let confirm = |active: &dyn Fn() -> bool| {
                let woke = std::cell::Cell::new(false);
                crate::system_setup::confirm_default_while(
                    || woke.get() && accepted,
                    active,
                    |_| {
                        ready.send(()).unwrap();
                        loop {
                            std::thread::park();
                            if !active() {
                                break;
                            }
                        }
                        woke.set(true);
                    },
                )
            };
            prompt.choose(|| {
                opens += 1;
                (opens == 1).then_some(confirm)
            });
            drop(prompt);
            done.send(opens).unwrap();
        })
        .unwrap();
        waiting.recv().unwrap();
        assert!(Prompt::request(&state).is_none());
        assert_eq!(
            result.recv_timeout(Duration::from_secs(5)).unwrap(),
            if accepted { 1 } else { 2 }
        );
        assert!(Prompt::request(&state).is_some());
    }
}
