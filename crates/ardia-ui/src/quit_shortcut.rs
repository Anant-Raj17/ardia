use std::sync::Arc;

use ardia_state::WindowId;
use ardia_state::commands::Command;

use crate::host::UiHost;

pub const PRESSED: &str = "quit:shortcut";
pub const HELD: &str = "quit:heldShortcut";

pub(crate) fn run(id: &str, host: &Arc<dyn UiHost>, window: &WindowId) -> bool {
    if id != Command::Quit.id() {
        return false;
    }
    let press = if gpui::key_repeats() { HELD } else { PRESSED };
    host.run_app_command(window.clone(), press);
    true
}
