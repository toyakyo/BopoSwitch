use std::ptr;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Sender},
};
use std::thread;
use windows_sys::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    UI::{
        Input::KeyboardAndMouse::{GetKeyState, VK_SHIFT},
        WindowsAndMessaging::{
            CallNextHookEx, DispatchMessageW, GetMessageW,
            SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx,
            WH_KEYBOARD_LL, WM_KEYDOWN, MSG, HHOOK,
            KBDLLHOOKSTRUCT, LLKHF_INJECTED,
        },
    },
};

use crate::detector::{Config, Decision, Detector};

/// 標記：這是本程式自己送的合成按鍵，hook 看到要忽略
const BOPOSWITCH_MAGIC: usize = 0x424F504F; // "BOPO"

static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
static mut TX: Option<Sender<KeyEvent>> = None;

#[derive(Debug)]
struct KeyEvent {
    vk: u32,
    shift: bool,
}

unsafe extern "system" fn low_level_keyboard_proc(
    n_code: i32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    if n_code >= 0 && w_param as u32 == WM_KEYDOWN {
        let ks = &*(l_param as *const KBDLLHOOKSTRUCT);

        let is_injected = (ks.flags & LLKHF_INJECTED) != 0;
        let is_ours = ks.dwExtraInfo == BOPOSWITCH_MAGIC;

        if !is_injected || !is_ours {
            if let Some(tx) = TX.as_ref() {
                let shift = (GetKeyState(VK_SHIFT as i32) & 0x8000u16 as i16) != 0;
                let _ = tx.send(KeyEvent { vk: ks.vkCode, shift });
            }
        }
    }
    CallNextHookEx(ptr::null_mut(), n_code, w_param, l_param)
}

/// 主入口：裝 hook、跑訊息迴圈
pub fn run() {
    let (tx, rx) = mpsc::channel::<KeyEvent>();

    thread::spawn(move || {
        let det = Detector::new(Config::default());
        let mut buf: Vec<char> = Vec::new();

        for ev in rx {
            if ev.shift {
                buf.clear();
                continue;
            }

            if let Some(c) = vk_to_char(ev.vk) {
                buf.push(c);

                match det.analyze(&buf) {
                    Decision::Switch => {
                        // TODO M3：送 Backspace、切中文、重送
                        eprintln!("[boposwitch] SWITCH: {}", buf.iter().collect::<String>());
                        buf.clear();
                    }
                    Decision::Pass => {
                        buf.clear();
                    }
                    Decision::Accumulate => {}
                }
            } else {
                buf.clear();
            }
        }
    });

    unsafe {
        TX = Some(tx);
        let hhook: HHOOK =
            SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), ptr::null_mut(), 0);
        if hhook == ptr::null_mut() {
            panic!("SetWindowsHookExW failed");
        }
        HOOK_ACTIVE.store(true, Ordering::SeqCst);

        let mut msg = std::mem::zeroed::<MSG>();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) != 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        UnhookWindowsHookEx(hhook);
    }
}

/// Windows 虛擬鍵碼 → 小寫鍵盤字元
fn vk_to_char(vk: u32) -> Option<char> {
    let c = match vk {
        0x30..=0x39 => (b'0' + (vk - 0x30) as u8) as char,
        0x41..=0x5A => (b'a' + (vk - 0x41) as u8) as char,
        0xBA => ';',
        0xBC => ',',
        0xBE => '.',
        0xBF => '/',
        0xBD => '-',
        0x20 => ' ',
        _ => return None,
    };
    Some(c)
}
