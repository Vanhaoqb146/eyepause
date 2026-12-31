pub mod activity;
pub mod audio;
pub mod autostart;
pub mod canvas;
pub mod host;
pub mod overlay;
pub mod task_popup;
pub mod tray;

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

pub fn wide(value: impl AsRef<OsStr>) -> Vec<u16> {
    value.as_ref().encode_wide().chain(Some(0)).collect()
}
