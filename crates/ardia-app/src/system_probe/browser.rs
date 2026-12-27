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

#[cfg(test)]
const BROWSER_SETTINGS_CASE: &str = "ARDIA_TEST_BROWSER_SETTINGS_CASE";

#[test]
fn settings_is_offered_the_default_browser_and_login_item_on_linux_and_windows() {
    use crate::system_probe::*;

    if std::env::var_os(BROWSER_SETTINGS_CASE).is_none() {
        return check_browser_settings(None);
    }
    let offered = login_item_supported() && !is_login_item_isolated();
    assert_eq!(settings_can_change_system(), offered);
    let is_default = reprobe_default_browser();
    let probed = reprobe_login_item();
    assert!(default_browser_probed());
    assert!(login_item_probed());
    let expected = offered.then_some(is_default);
    assert_eq!(cached_default_browser(|| {}), expected);
    let (heard, answers) = std::sync::mpsc::channel();
    prewarm_default_browser_then(move |answer| heard.send(answer).unwrap());
    assert_eq!(answers.recv().ok(), expected);
    if login_item_supported() {
        assert_eq!(cached_login_item(|| {}), Some(probed));
    } else {
        assert_eq!(cached_login_item(|| {}), None);
    }
}

#[cfg(test)]
pub(crate) fn check_browser_settings(case: Option<(&str, &str)>) {
    let inside = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "platform::browser_settings::settings_is_offered_the_default_browser_and_login_item_on_linux_and_windows",
        ])
        .env_remove(ardia_state::persistence::DATA_DIR_ENV)
        .env_remove("FLATPAK_ID")
        .env(BROWSER_SETTINGS_CASE, "1")
        .envs(case)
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
    check_browser_settings(Some((
        ardia_state::persistence::DATA_DIR_ENV,
        "a-scratch-data-dir",
    )));
}
