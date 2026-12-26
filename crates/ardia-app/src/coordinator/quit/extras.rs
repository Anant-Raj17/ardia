use std::sync::mpsc::sync_channel;
use std::time::{Duration, Instant};

use crate::coordinator::AppCoordinator;
use crate::quit_steps::Step;
use crate::shutdown_watchdog::{self, during};

pub(super) fn quit_limits(sync_wait: Duration) -> (Instant, Instant) {
    limits_from(Instant::now(), sync_wait, shutdown_watchdog::deadline())
}

fn limits_from(now: Instant, sync_wait: Duration, quit_by: Option<Instant>) -> (Instant, Instant) {
    let quit_by = quit_by.unwrap_or(now + crate::boot::QUIT_DRAIN.total);
    ((now + sync_wait).min(quit_by), quit_by)
}

impl AppCoordinator {
    pub fn stop_extras_by(&self, deadline: Instant) -> bool {
        let Some(app) = self.weak().upgrade() else {
            return self.stop_extras_here(deadline);
        };
        let scope = crate::control_scope::ControlScope::current();
        let (stopped, ended) = sync_channel(1);
        let started =
            crate::counted::thread_under("ardia-quit-extras", crate::counted::token(), move || {
                let all = scope.run(|| app.stop_extras_here(deadline));
                drop(app);
                let _ = stopped.send(all);
            });
        if started.is_err() {
            return self.stop_extras_here(deadline);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        let all = ended.recv_timeout(left).unwrap_or(false);
        if !all {
            log::warn!(
                "the quit goes on while plugins, folder watchers or the control socket may still be stopping"
            );
        }
        all
    }

    pub(crate) fn stop_extras_here(&self, deadline: Instant) -> bool {
        let Some(mut one_left_running) = self.extra_left_running.try_lock_until(deadline) else {
            return false;
        };
        during(Step::Extras, || {
            crate::config_theme::stop();
            let scripts = self.user_scripts.lock().take();
            if let Some(scripts) = scripts {
                scripts.stop();
            }
            *one_left_running |= !self.retire_plugins_v3_by(deadline);
            self.plugin_ui.disconnect();
            self.stop_control_socket();
        });
        !*one_left_running
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[test]
    fn every_limit_ends_with_the_quit() {
        let now = Instant::now();
        let after = |seconds| now + Duration::from_secs(seconds);
        let limits = |quit_by| limits_from(now, Duration::from_secs(3), quit_by);
        assert_eq!(
            limits(None),
            (after(3), now + crate::boot::QUIT_DRAIN.total)
        );
        assert_eq!(limits(Some(after(8))), (after(3), after(8)));
        assert_eq!(limits(Some(after(1))), (after(1), after(1)));
        assert_eq!(limits(Some(now)), (now, now));
    }

    #[test]
    fn a_quit_out_of_time_never_waits_for_an_extra_that_is_still_stopping() {
        let engine: Arc<dyn ardia_engine::BrowserEngine> =
            Arc::new(ardia_engine::MockBrowserEngine::started());
        let store = Arc::new(ardia_state::BrowserStore::in_memory(
            ardia_state::BrowserState::default(),
            ardia_state::ids::IdGen::with_launch("extras"),
        ));
        let app = AppCoordinator::new(store, engine, crate::CoordinatorConfig::default());
        let far = Instant::now() + Duration::from_secs(60);
        assert!(app.stop_extras_by(far), "nothing is running");
        let stuck = app.user_scripts.lock();
        let (stopped, answer) = sync_channel(1);
        let quitting = Arc::clone(&app);
        std::thread::spawn(move || {
            let limit = Instant::now() + Duration::from_millis(100);
            let _ = stopped.send(quitting.stop_extras_by(limit));
        });
        let answer = answer.recv_timeout(Duration::from_secs(20));
        drop(stuck);
        assert_eq!(answer, Ok(false), "the quit waits without a limit");
        assert!(app.stop_extras_by(far));
        *app.extra_left_running.lock() = true;
        assert!(
            !app.stop_extras_by(far),
            "a later stop forgets what is left"
        );
    }
}
