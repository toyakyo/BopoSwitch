//! 開機時啟動：寫入 HKCU\...\Run，不需要系統管理員權限。

use std::ptr::{null, null_mut};

use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};

use super::util::w;

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "BopoSwitch";

fn open(access: u32) -> Option<HKEY> {
    let key = w(RUN_KEY);
    let mut h: HKEY = null_mut();
    let rc = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, key.as_ptr(), 0, access, &mut h) };
    (rc == 0).then_some(h)
}

pub fn is_enabled() -> bool {
    let Some(h) = open(KEY_QUERY_VALUE) else { return false };
    let name = w(VALUE_NAME);
    let rc = unsafe { RegQueryValueExW(h, name.as_ptr(), null(), null_mut(), null_mut(), null_mut()) };
    unsafe { RegCloseKey(h) };
    rc == 0
}

pub fn set_enabled(on: bool) {
    let Some(h) = open(KEY_SET_VALUE) else { return };
    let name = w(VALUE_NAME);
    unsafe {
        if on {
            if let Ok(exe) = std::env::current_exe() {
                let data = w(&format!("\"{}\"", exe.display()));
                RegSetValueExW(h, name.as_ptr(), 0, REG_SZ, data.as_ptr() as *const u8, (data.len() * 2) as u32);
            }
        } else {
            RegDeleteValueW(h, name.as_ptr());
        }
        RegCloseKey(h);
    }
}
