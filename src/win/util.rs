use std::ptr;
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{
        Input::KeyboardAndMouse::GetKeyboardLayout,
        WindowsAndMessaging::{GetForegroundWindow, GetGUIThreadInfo, GUITHREADINFO},
    },
};

/// 取得前景視窗焦點的執行緒 ID 與視窗 handle
pub fn foreground_thread_and_window() -> Option<(u32, HWND)> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd == ptr::null_mut() {
            return None;
        }
        let mut gi = std::mem::zeroed::<GUITHREADINFO>();
        gi.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        if GetGUIThreadInfo(0, &mut gi) == 0 {
            return None;
        }
        Some((0, gi.hwndFocus))
    }
}

/// 判斷目前鍵盤配置語言碼是否為繁體中文（0x0404）
pub fn is_traditional_chinese(thread_id: u32) -> bool {
    unsafe {
        let hkl = GetKeyboardLayout(thread_id);
        let lang = (hkl as usize) & 0xFFFF;
        lang == 0x0404
    }
}
