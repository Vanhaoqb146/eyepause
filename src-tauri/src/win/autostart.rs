use super::wide;
use eyepause_core::Storage;
use std::ptr::null_mut;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW, RegOpenKeyExW,
    RegSetValueExW,
};

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "EyePause";

pub fn restore_after_install() -> Result<(), String> {
    let settings = Storage::new(Storage::default_dir()).load_settings();
    if settings.read_only || !settings.value.autostart {
        return Ok(());
    }
    sync_autostart(true)
}

pub fn sync_autostart(enabled: bool) -> Result<(), String> {
    let subkey = wide(RUN_SUBKEY);
    let name = wide(VALUE_NAME);
    let mut hkey: HKEY = null_mut();
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut hkey) };
    if status != 0 {
        return Err(format!("Cannot open Run registry key (code {status})"));
    }

    let result = if enabled {
        let exe = std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
        let cmd = format!("\"{}\" --background", exe.display());
        let data = wide(cmd);
        let byte_len = (data.len() * 2) as u32;
        let set_status = unsafe {
            RegSetValueExW(
                hkey,
                name.as_ptr(),
                0,
                REG_SZ,
                data.as_ptr() as *const u8,
                byte_len,
            )
        };
        if set_status == 0 {
            Ok(())
        } else {
            Err(format!("RegSetValueExW failed (code {set_status})"))
        }
    } else {
        let del_status = unsafe { RegDeleteValueW(hkey, name.as_ptr()) };
        // ERROR_FILE_NOT_FOUND (2) is fine when disabling
        if del_status == 0 || del_status == 2 {
            Ok(())
        } else {
            Err(format!("RegDeleteValueW failed (code {del_status})"))
        }
    };

    unsafe { RegCloseKey(hkey) };
    result
}
