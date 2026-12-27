#[path = "background.rs"]
pub mod background;
use crate::platform::setup_driver as driver;

pub(crate) use driver::set_default_from_settings;
pub use driver::{PlatformSystem, desktop};

pub(crate) type ConfirmDefault = fn(&dyn Fn() -> bool) -> bool;
