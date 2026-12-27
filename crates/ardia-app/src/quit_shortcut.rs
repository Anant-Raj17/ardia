use std::time::{Duration, Instant};

use ardia_state::commands::Command;
use ardia_state::windows::{Toast, ToastKind};
use ardia_state::{Action, WindowId};
use ardia_ui::quit_shortcut::{HELD, PRESSED};

use crate::coordinator::AppCoordinator;

pub(crate) const HINT_MS: i64 = 2_000;
const HINT_PAINT_SLACK_MS: i64 = 250;
pub(crate) const SECOND_PRESS: Duration = Duration::from_millis(
    (HINT_MS + ardia_ui::popovers::toast_motion::LEAVE_MS + HINT_PAINT_SLACK_MS) as u64,
);

#[derive(Clone, Debug, PartialEq, Eq)]
struct ShownHint {
    window: WindowId,
    toast: u64,
    until: Instant,
}

#[derive(Debug, Default)]
pub(crate) struct QuitPresses {
    hint: Option<ShownHint>,
}

impl QuitPresses {
    fn show(&mut self, window: WindowId, toast: u64, now: Instant) {
        self.hint = Some(ShownHint {
            window,
            toast,
            until: now + SECOND_PRESS,
        });
    }

    fn take_showing(&mut self, showing: impl FnOnce(&ShownHint) -> bool) -> Option<ShownHint> {
        self.hint.take().filter(showing)
    }
}

fn hint(keys: &str, now: i64) -> Toast {
    let message = ardia_ui::i18n::tf("Press {keys} again to quit", &[("keys", keys)]);
    let mut toast = ardia_ui::popovers::toast::toast(message, ToastKind::Info, None, now);
    toast.expires_at = Some(now + HINT_MS);
    toast
}

impl AppCoordinator {
    pub(crate) fn take_quit_shortcut(&self, command: &str) -> bool {
        match command {
            PRESSED => self.quit_shortcut_pressed(),
            HELD => {}
            _ => return false,
        }
        true
    }

    pub(crate) fn withdraw_quit_hint(&self) -> Option<Instant> {
        let state = self.store().snapshot();
        let hint = self.quit_presses.lock().take_showing(|hint| {
            state
                .window(hint.window.as_str())
                .is_some_and(|window| window.chrome.toasts.iter().any(|t| t.id == hint.toast))
        })?;
        self.dispatch_quietly(Action::DismissToast {
            window: hint.window,
            id: hint.toast,
        });
        Some(hint.until)
    }

    pub(crate) fn quit_shortcut_pressed(&self) {
        let now = self.clock_now();
        let confirmed = self.withdraw_quit_hint().is_some_and(|until| now <= until);
        let state = self.store().snapshot();
        let can_hint = state.settings.warn_before_quitting
            && !self.is_shutting_down()
            && !self.has_key_utility()
            && !self.settings_is_key()
            && self.downloads_in_progress() == 0
            && self.quit_attempt.lock().is_none();
        let hint_in = can_hint
            .then(|| crate::approval_notices::notice_window(&state))
            .flatten()
            .zip(ardia_ui::keybindings::hint(&state, Command::Quit.id()));
        let Some((window, keys)) = hint_in else {
            return self.request_quit_from_user();
        };
        if confirmed {
            ardia_telemetry::counts::count("quit_shortcut_second_presses");
            return self.request_quit();
        }
        let toast = hint(&keys, ardia_state::store::now_ms());
        let id = toast.id;
        let shown = self.dispatch_quietly(Action::PushToast {
            window: window.clone(),
            toast,
        });
        if shown.is_none() {
            return self.request_quit_from_user();
        }
        self.quit_presses.lock().show(window, id, now);
        ardia_telemetry::counts::count("quit_shortcut_hints_shown");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Step {
        Press,
        HintLeaves,
        ShortWait,
        WaitForTheHint,
    }

    const STEPS: [Step; 4] = [
        Step::Press,
        Step::HintLeaves,
        Step::ShortWait,
        Step::WaitForTheHint,
    ];
    const SHORT_WAIT: Duration = Duration::from_millis(1_000);

    fn quits_after(steps: &[Step]) -> bool {
        let mut waited_since_hint = None;
        let mut quits = false;
        for step in steps {
            quits = false;
            match step {
                Step::Press => {
                    quits = waited_since_hint.is_some_and(|waited| waited <= SECOND_PRESS);
                    waited_since_hint = (!quits).then_some(Duration::ZERO);
                }
                Step::HintLeaves => waited_since_hint = None,
                Step::ShortWait => {
                    waited_since_hint = waited_since_hint.map(|waited| waited + SHORT_WAIT);
                }
                Step::WaitForTheHint => {
                    waited_since_hint = waited_since_hint.map(|waited| waited + SECOND_PRESS);
                }
            }
        }
        quits
    }

    #[test]
    fn only_a_second_press_while_the_hint_shows_quits_in_every_order_of_steps() {
        const LENGTH: u32 = 8;
        let start = Instant::now();
        for plan in 0..STEPS.len().pow(LENGTH) {
            let mut presses = QuitPresses::default();
            let mut on_screen = None;
            let mut now = start;
            let mut done = Vec::with_capacity(LENGTH as usize);
            for at in 0..LENGTH {
                let step = STEPS[plan / STEPS.len().pow(at) % STEPS.len()];
                done.push(step);
                let mut quits = false;
                match step {
                    Step::Press => {
                        quits = presses
                            .take_showing(|hint| on_screen == Some(hint.toast))
                            .is_some_and(|hint| now <= hint.until);
                        on_screen = (!quits).then_some(u64::from(at));
                        if let Some(toast) = on_screen {
                            presses.show(WindowId::from("w"), toast, now);
                        }
                    }
                    Step::HintLeaves => on_screen = None,
                    Step::ShortWait => now += SHORT_WAIT,
                    Step::WaitForTheHint => now += SECOND_PRESS,
                }
                assert_eq!(quits, quits_after(&done), "{done:?}");
            }
        }
    }

    #[test]
    fn the_hint_names_the_shortcut_and_shows_for_two_seconds() {
        let toast = hint("⌘Q", 7);
        assert_eq!(toast.message, "Press ⌘Q again to quit");
        assert_eq!(toast.kind, ToastKind::Info);
        assert_eq!(toast.action, None);
        assert_eq!(toast.expires_at, Some(7 + HINT_MS));
    }
}
