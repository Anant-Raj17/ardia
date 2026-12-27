use std::sync::atomic::{AtomicU8, Ordering};

use crate::system_setup::{PlatformSystem, SystemCalls};

pub fn app_version() -> Option<String> {
    None
}

pub fn is_default_browser() -> bool {
    !cfg!(test) && PlatformSystem.is_default_browser()
}

const IDLE: u8 = 0;
const OPENING: u8 = 1;
const WAITING: u8 = 2;
const REOPEN: u8 = 3;

struct Prompt<'a>(&'a AtomicU8);

impl<'a> Prompt<'a> {
    fn request(state: &'a AtomicU8) -> Option<Self> {
        let previous = state.try_update(
            Ordering::AcqRel,
            Ordering::Acquire,
            |current| match current {
                IDLE => Some(OPENING),
                WAITING => Some(REOPEN),
                _ => None,
            },
        );
        match previous {
            Ok(IDLE) => Some(Self(state)),
            _ => None,
        }
    }

    fn choose<F>(&self, mut request: impl FnMut() -> Option<F>)
    where
        F: FnOnce(&dyn Fn() -> bool) -> bool,
    {
        while let Some(confirm) = request() {
            self.0.store(WAITING, Ordering::Release);
            let accepted = confirm(&|| self.0.load(Ordering::Acquire) == WAITING);
            if self.0.swap(OPENING, Ordering::AcqRel) != REOPEN || accepted {
                break;
            }
        }
    }
}

impl Drop for Prompt<'_> {
    fn drop(&mut self) {
        self.0.store(IDLE, Ordering::Release);
    }
}

fn change_if_supported(change: impl FnOnce()) {
    if crate::system_probe::settings_can_change_system() {
        change();
    }
}

pub fn make_default_browser(done: impl FnOnce() + Send + 'static) {
    static STATE: AtomicU8 = AtomicU8::new(IDLE);
    let Some(prompt) = Prompt::request(&STATE) else {
        return;
    };
    let started = crate::counted::thread_under(
        "ardia-default-browser",
        crate::counted::token(),
        move || {
            change_if_supported(|| {
                if !cfg!(test) {
                    ardia_telemetry::counts::count("default_browser_prompts_opened");
                    prompt.choose(crate::system_setup::set_default_from_settings);
                }
            });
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
    let mut writes = 0;
    change_if_supported(|| writes += 1);
    assert_eq!(writes, usize::from(offered));
    assert!(!default_browser_probed());
    let (heard, answers) = std::sync::mpsc::channel();
    prewarm_default_browser_then(move |answer| heard.send(answer).unwrap());
    let expected = offered.then_some(false);
    assert_eq!(answers.recv().ok(), expected);
    assert!(default_browser_probed());
    assert_eq!(cached_default_browser(|| {}), expected);
    assert!(!reprobe_default_browser());
    assert_eq!(cached_default_browser(|| {}), expected);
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
    let inside = std::process::Command::new(std::env::current_exe().unwrap())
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
fn a_scratch_instance_neither_offers_nor_counts_the_default_browser() {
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
                let state = AtomicU8::new(IDLE);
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
