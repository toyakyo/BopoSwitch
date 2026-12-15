//! 小工具函式：寬字串、程式名稱、權限、全螢幕判斷、送出按鍵。

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
};
use windows_sys::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetGUIThreadInfo, GetWindowThreadProcessId, GUITHREADINFO,
};

/// 自己送出的按鍵（重打、Backspace、Shift）帶這個標記，hook 會略過。
pub const MARKER_SELF: usize = 0x426F_706F; // "Bopo"
/// 修正期間攔下、事後放回去的使用者按鍵帶這個標記，hook 當成一般按鍵處理。
pub const MARKER_HELD: usize = 0x426F_7048;

pub fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn copy_wide(dst: &mut [u16], s: &str) {
    let src: Vec<u16> = s.encode_utf16().collect();
    let n = src.len().min(dst.len() - 1);
    dst[..n].copy_from_slice(&src[..n]);
    dst[n] = 0;
}

/// 前景視窗的「實際有焦點的子視窗」、執行緒與行程 ID。
pub struct Target {
    pub focus: HWND,
    pub thread: u32,
    pub pid: u32,
}

pub fn target_of(fg: HWND) -> Option<Target> {
    unsafe {
        let mut pid = 0u32;
        let thread = GetWindowThreadProcessId(fg, &mut pid);
        if thread == 0 {
            return None;
        }
        let mut gti: GUITHREADINFO = zeroed();
        gti.cbSize = size_of::<GUITHREADINFO>() as u32;
        let focus = if GetGUIThreadInfo(thread, &mut gti) != 0 && !gti.hwndFocus.is_null() {
            gti.hwndFocus
        } else {
            fg
        };
        Some(Target { focus, thread, pid })
    }
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0) };
        }
    }
}

/// 行程的執行檔名稱（不含路徑）。
pub fn exe_name(pid: u32) -> Option<String> {
    unsafe {
        let h = Handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid));
        if h.0.is_null() {
            return None;
        }
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        if QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        Some(path.rsplit('\\').next().unwrap_or(&path).to_string())
    }
}

fn token_elevated(process: HANDLE) -> Option<bool> {
    unsafe {
        let mut tok: HANDLE = null_mut();
        if OpenProcessToken(process, TOKEN_QUERY, &mut tok) == 0 {
            return None;
        }
        let tok = Handle(tok);
        let mut elev: TOKEN_ELEVATION = zeroed();
        let mut ret = 0u32;
        let ok = GetTokenInformation(
            tok.0,
            TokenElevation,
            &mut elev as *mut _ as *mut c_void,
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret,
        );
        if ok == 0 {
            return None;
        }
        Some(elev.TokenIsElevated != 0)
    }
}

pub fn self_elevated() -> bool {
    token_elevated(unsafe { GetCurrentProcess() }).unwrap_or(false)
}

/// 目標行程是否以系統管理員權限執行；查不到時當作是（保守略過）。
pub fn is_elevated(pid: u32) -> bool {
    unsafe {
        let h = Handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid));
        if h.0.is_null() {
            return true;
        }
        token_elevated(h.0).unwrap_or(true)
    }
}

/// 有全螢幕程式（遊戲、簡報、全螢幕影片）在前景。
pub fn fullscreen_busy() -> bool {
    unsafe {
        let mut state = 0;
        if SHQueryUserNotificationState(&mut state) != 0 {
            return false;
        }
        state == QUNS_BUSY || state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE
    }
}

#[derive(Clone, Copy, Debug)]
pub struct KeyEvent {
    pub vk: u16,
    pub scan: u16,
    pub extended: bool,
    pub up: bool,
}

pub fn send_keys(events: &[KeyEvent], marker: usize) {
    if events.is_empty() {
        return;
    }
    let inputs: Vec<INPUT> = events
        .iter()
        .map(|e| {
            let mut flags = 0;
            if e.up {
                flags |= KEYEVENTF_KEYUP;
            }
            if e.extended {
                flags |= KEYEVENTF_EXTENDEDKEY;
            }
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: e.vk,
                        wScan: e.scan,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: marker,
                    },
                },
            }
        })
        .collect();
    unsafe {
        SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32);
    }
}

/// 按下再放開一個鍵。
pub fn tap(vk: u16, scan: u16, times: usize) -> Vec<KeyEvent> {
    let mut v = Vec::with_capacity(times * 2);
    for _ in 0..times {
        v.push(KeyEvent { vk, scan, extended: false, up: false });
        v.push(KeyEvent { vk, scan, extended: false, up: true });
    }
    v
}
