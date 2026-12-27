use crate::system_setup::{PlatformSystem, SystemCalls, confirmed_default};

pub fn app_version() -> Option<String> {
    None
}

pub fn is_default_browser() -> bool {
    PlatformSystem.is_default_browser()
}

pub fn make_default_browser(done: impl FnOnce() + Send + 'static) {
    let started = crate::counted::thread_under(
        "ardia-default-browser",
        crate::counted::token(),
        move || {
            if crate::system_probe::settings_can_change_system()
                && !PlatformSystem.set_default_browser()
            {
                confirmed_default(&PlatformSystem);
            }
            done();
        },
    );
    if let Err(problem) = started {
        log::warn!("[system] Ardia wasn't made the default browser: {problem}");
    }
}

#[test]
fn settings_is_offered_the_default_browser_and_login_item_on_linux_and_windows() {
    use crate::system_probe::*;

    assert_eq!(
        settings_can_change_system(),
        login_item_supported() && !is_login_item_isolated(),
        "the row is offered only where its button works"
    );
    let is_default = reprobe_default_browser();
    let probed = reprobe_login_item();
    assert!(default_browser_probed());
    assert!(login_item_probed());
    assert_eq!(
        cached_default_browser(|| {}),
        settings_can_change_system().then_some(is_default)
    );
    let (heard, answers) = std::sync::mpsc::channel();
    prewarm_default_browser_then(move |answer| heard.send(answer).unwrap());
    assert_eq!(
        answers.recv().ok(),
        settings_can_change_system().then_some(is_default)
    );
    if login_item_supported() {
        assert_eq!(cached_login_item(|| {}), Some(probed));
    } else {
        assert_eq!(cached_login_item(|| {}), None);
    }
}

#[cfg(test)]
pub(crate) fn assert_default_browser_is_left_out_with(name: &str, value: &str) {
    let inside = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "platform::browser_settings::settings_is_offered_the_default_browser_and_login_item_on_linux_and_windows",
        ])
        .env(name, value)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&inside.stdout);
    assert!(inside.status.success(), "{said}");
    assert!(said.contains("1 passed"), "{said}");
}

#[test]
fn a_scratch_instance_neither_offers_nor_counts_the_default_browser() {
    assert_default_browser_is_left_out_with(
        ardia_state::persistence::DATA_DIR_ENV,
        "a-scratch-data-dir",
    );
}
