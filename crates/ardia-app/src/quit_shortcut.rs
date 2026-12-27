use ardia_state::Action;
use ardia_state::commands::Command;
use ardia_state::windows::{Toast, ToastKind};
use ardia_ui::quit_shortcut::{HELD, PRESSED};

use crate::coordinator::AppCoordinator;

pub(crate) const HINT_MS: i64 = 2_000;
const HINT_PAINT_SLACK_MS: i64 = 250;
pub(crate) const SECOND_PRESS_MS: i64 =
    HINT_MS + ardia_ui::popovers::toast_motion::LEAVE_MS + HINT_PAINT_SLACK_MS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum QuitPress {
    First,
    Again,
}

#[derive(Debug, Default)]
pub(crate) struct QuitPresses {
    armed_until: Option<i64>,
}

impl QuitPresses {
    fn press(&mut self, now: i64) -> QuitPress {
        if self.armed_until.take().is_some_and(|until| now <= until) {
            return QuitPress::Again;
        }
        self.armed_until = Some(now + SECOND_PRESS_MS);
        QuitPress::First
    }

    pub(crate) fn disarm(&mut self) {
        self.armed_until = None;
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
            PRESSED => self.quit_shortcut_pressed_at(ardia_state::store::now_ms()),
            HELD => {}
            _ => return false,
        }
        true
    }

    pub(crate) fn quit_shortcut_pressed_at(&self, now: i64) {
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
            self.quit_presses.lock().disarm();
            return self.request_quit_from_user();
        };
        let press = self.quit_presses.lock().press(now);
        if press == QuitPress::Again {
            ardia_telemetry::counts::count("quit_shortcut_second_presses");
            return self.request_quit();
        }
        let toast = hint(&keys, now);
        if self
            .dispatch_quietly(Action::PushToast { window, toast })
            .is_none()
        {
            self.quit_presses.lock().disarm();
            return self.request_quit_from_user();
        }
        ardia_telemetry::counts::count("quit_shortcut_hints_shown");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Step {
        Press,
        Question,
        ShortWait,
        WaitForTheHint,
    }

    const STEPS: [Step; 4] = [
        Step::Press,
        Step::Question,
        Step::ShortWait,
        Step::WaitForTheHint,
    ];
    const SHORT_WAIT_MS: i64 = 1_000;

    fn quits_after(steps: &[Step]) -> bool {
        let since = steps
            .iter()
            .rposition(|step| *step == Step::Question)
            .map_or(0, |at| at + 1);
        let mut waited_since_hint = None;
        let mut quits = false;
        for step in &steps[since..] {
            match step {
                Step::Press => {
                    quits = waited_since_hint.is_some_and(|waited| waited <= SECOND_PRESS_MS);
                    waited_since_hint = (!quits).then_some(0);
                }
                Step::ShortWait => {
                    waited_since_hint = waited_since_hint.map(|waited| waited + SHORT_WAIT_MS);
                }
                Step::WaitForTheHint => {
                    waited_since_hint = waited_since_hint.map(|waited| waited + SECOND_PRESS_MS);
                }
                Step::Question => unreachable!(),
            }
        }
        quits && steps.last() == Some(&Step::Press)
    }

    #[test]
    fn only_a_second_press_while_the_hint_shows_quits_in_every_order_of_steps() {
        const LENGTH: u32 = 8;
        for plan in 0..STEPS.len().pow(LENGTH) {
            let mut presses = QuitPresses::default();
            let mut now = 0;
            let mut done = Vec::with_capacity(LENGTH as usize);
            for at in 0..LENGTH {
                let step = STEPS[plan / STEPS.len().pow(at) % STEPS.len()];
                done.push(step);
                let mut quits = false;
                match step {
                    Step::Press => quits = presses.press(now) == QuitPress::Again,
                    Step::Question => presses.disarm(),
                    Step::ShortWait => now += SHORT_WAIT_MS,
                    Step::WaitForTheHint => now += SECOND_PRESS_MS,
                }
                assert_eq!(quits, quits_after(&done), "{done:?}");
            }
        }
    }

    #[test]
    fn a_second_press_counts_until_the_hint_has_faded_out_and_no_longer() {
        let faded_out = HINT_MS + ardia_ui::popovers::toast_motion::LEAVE_MS;
        for (after, press) in [
            (0, QuitPress::Again),
            (faded_out, QuitPress::Again),
            (SECOND_PRESS_MS, QuitPress::Again),
            (SECOND_PRESS_MS + 1, QuitPress::First),
        ] {
            let mut presses = QuitPresses::default();
            assert_eq!(presses.press(1_000), QuitPress::First);
            assert_eq!(presses.press(1_000 + after), press, "{after} ms");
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
