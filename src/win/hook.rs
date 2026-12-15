//! 低階鍵盤／滑鼠 hook。回呼只做很輕的事：更新緩衝、跑偵測規則，真正的修正丟給工作執行緒。

use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetForegroundWindow, SetWindowsHookExW, UnhookWindowsHookEx, HC_ACTION, HHOOK,
    KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_XBUTTONDOWN,
};

use boposwitch::config::Config;
use boposwitch::detector;
use boposwitch::zhuyin::is_tone;

use super::util::{KeyEvent, MARKER_HELD, MARKER_SELF};
use super::Job;

/// 緩衝中的一個按鍵：偵測用的字元，加上重打用的原始鍵碼。
#[derive(Clone, Copy, Debug)]
pub struct KeyRec {
    pub ch: u8,
    pub vk: u16,
    pub scan: u16,
}

const MAX_BUF: usize = 64;

pub struct State {
    pub buf: Vec<KeyRec>,
    buf_hwnd: isize,
    last_tick: u64,
    shift: bool,
    ctrl: bool,
    alt: bool,
    win: bool,
    lone_shift: bool,
    /// 工作執行緒確認過目前是中文模式；在使用者切換或換視窗前不必再偵測
    pub known_native: bool,
    pub paused: bool,
    /// 使用者按「復原」的字會加進 config.exceptions（只存在記憶體，重新載入設定後清掉）
    pub config: Config,
}

impl State {
    fn clear(&mut self) {
        self.buf.clear();
    }
}

pub static STATE: OnceLock<Mutex<State>> = OnceLock::new();
static SENDER: OnceLock<Sender<Job>> = OnceLock::new();

/// 修正進行中：攔下使用者新打的實體按鍵，修正完再放回去。
pub static CORRECTING: AtomicBool = AtomicBool::new(false);
pub static CORRECTING_SINCE: AtomicU64 = AtomicU64::new(0);
pub static HELD: Mutex<Vec<KeyEvent>> = Mutex::new(Vec::new());
/// 最後一次 hook 被呼叫的時間，看門狗用來判斷 hook 是否被系統移除
pub static LAST_HOOK_TICK: AtomicU64 = AtomicU64::new(0);
/// 鏡像 config.allow_injected，讓 hook 回呼不必鎖 state 也能快速讀取
pub static ALLOW_INJECTED: AtomicBool = AtomicBool::new(false);

static KB_HOOK: AtomicIsize = AtomicIsize::new(0);
static MOUSE_HOOK: AtomicIsize = AtomicIsize::new(0);

/// 攔截最長時間；超過就放行，避免工作執行緒出問題時鍵盤沒反應
const MAX_HOLD_MS: u64 = 800;

pub fn init(config: Config, tx: Sender<Job>) {
    ALLOW_INJECTED.store(config.allow_injected, Ordering::Relaxed);
    let _ = STATE.set(Mutex::new(State {
        buf: Vec::with_capacity(MAX_BUF),
        buf_hwnd: 0,
        last_tick: 0,
        shift: false,
        ctrl: false,
        alt: false,
        win: false,
        lone_shift: false,
        known_native: false,
        paused: false,
        config,
    }));
    let _ = SENDER.set(tx);
}

pub fn state() -> std::sync::MutexGuard<'static, State> {
    match STATE.get().expect("state").lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    }
}

pub fn install() {
    unsafe {
        let hmod = GetModuleHandleW(null_mut());
        let kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kb_proc), hmod, 0);
        let ms = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), hmod, 0);
        KB_HOOK.store(kb as isize, Ordering::SeqCst);
        MOUSE_HOOK.store(ms as isize, Ordering::SeqCst);
        LAST_HOOK_TICK.store(GetTickCount64(), Ordering::Relaxed);
    }
}

pub fn uninstall() {
    unsafe {
        for h in [&KB_HOOK, &MOUSE_HOOK] {
            let p = h.swap(0, Ordering::SeqCst) as HHOOK;
            if !p.is_null() {
                UnhookWindowsHookEx(p);
            }
        }
    }
}

pub fn reinstall() {
    uninstall();
    install();
}

unsafe extern "system" fn kb_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let k = &*(lparam as *const KBDLLHOOKSTRUCT);
        if on_key(k, wparam as u32) {
            return 1;
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        LAST_HOOK_TICK.store(GetTickCount64(), Ordering::Relaxed);
        let msg = wparam as u32;
        if matches!(msg, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN) {
            let m = &*(lparam as *const MSLLHOOKSTRUCT);
            if m.flags & 1 == 0 {
                // 點滑鼠可能移動了游標或點了語言列：清空緩衝、重新確認模式
                if let Ok(mut st) = STATE.get().expect("state").try_lock() {
                    st.clear();
                    st.known_native = false;
                }
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

fn is_shift(vk: u16) -> bool {
    matches!(vk, VK_SHIFT | VK_LSHIFT | VK_RSHIFT)
}

enum Mapped {
    Char(u8),
    Back,
    Other,
}

fn map_vk(vk: u16, upper: bool, shift: bool) -> Mapped {
    match vk {
        0x41..=0x5A => {
            let c = vk as u8;
            Mapped::Char(if upper { c } else { c.to_ascii_lowercase() })
        }
        0x30..=0x39 => Mapped::Char(if shift { b'#' } else { vk as u8 }),
        VK_SPACE => Mapped::Char(b' '),
        VK_OEM_1 => Mapped::Char(if shift { b'#' } else { b';' }),
        VK_OEM_COMMA => Mapped::Char(if shift { b'#' } else { b',' }),
        VK_OEM_MINUS => Mapped::Char(if shift { b'#' } else { b'-' }),
        VK_OEM_PERIOD => Mapped::Char(if shift { b'#' } else { b'.' }),
        VK_OEM_2 => Mapped::Char(if shift { b'#' } else { b'/' }),
        VK_BACK => Mapped::Back,
        _ => Mapped::Other,
    }
}

/// 回傳 true 代表這個按鍵要攔下（不送給程式）。
unsafe fn on_key(k: &KBDLLHOOKSTRUCT, msg: u32) -> bool {
    let now = GetTickCount64();
    LAST_HOOK_TICK.store(now, Ordering::Relaxed);

    let injected = k.flags & LLKHF_INJECTED != 0;
    if injected && k.dwExtraInfo == MARKER_SELF {
        return false;
    }
    let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    let vk = k.vkCode as u16;

    // 修正進行中：先把使用者的按鍵存起來（遠端桌面模式下也存合成按鍵）
    let allow_inj = ALLOW_INJECTED.load(Ordering::Relaxed);
    let is_user_key = !injected || (allow_inj && k.dwExtraInfo != MARKER_HELD);
    if is_user_key && CORRECTING.load(Ordering::Acquire) {
        if now.saturating_sub(CORRECTING_SINCE.load(Ordering::Acquire)) < MAX_HOLD_MS {
            if let Ok(mut held) = HELD.lock() {
                held.push(KeyEvent {
                    vk,
                    scan: k.scanCode as u16,
                    extended: k.flags & LLKHF_EXTENDED != 0,
                    up: !down,
                });
                return true;
            }
        } else {
            CORRECTING.store(false, Ordering::Release);
        }
    }

    let Ok(mut st) = STATE.get().expect("state").lock() else {
        return false;
    };

    // 修飾鍵狀態
    match vk {
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT => st.shift = down,
        VK_CONTROL | VK_LCONTROL | VK_RCONTROL => st.ctrl = down,
        VK_MENU | VK_LMENU | VK_RMENU => st.alt = down,
        VK_LWIN | VK_RWIN => st.win = down,
        _ => {}
    }
    if is_shift(vk) {
        if down {
            st.lone_shift = true;
        } else if st.lone_shift {
            // 單按 Shift：使用者自己切了中英，重新計算
            st.lone_shift = false;
            st.clear();
            st.known_native = false;
        }
        return false;
    }
    if !down {
        return false;
    }
    st.lone_shift = false;

    // 其他工具送來的模擬按鍵：不確定內容，清空比較安全
    // allow_injected 開啟時（例如遠端桌面），保留這些按鍵繼續偵測
    if injected && k.dwExtraInfo != MARKER_HELD && !allow_inj {
        st.clear();
        return false;
    }
    if st.ctrl || st.alt || st.win {
        st.clear();
        return false;
    }

    let fg = GetForegroundWindow() as isize;
    if fg != st.buf_hwnd {
        st.clear();
        st.buf_hwnd = fg;
        st.known_native = false;
    }
    if now.saturating_sub(st.last_tick) > st.config.idle_reset_ms {
        st.clear();
        st.known_native = false;
    }
    st.last_tick = now;

    if st.paused || st.known_native {
        st.clear();
        return false;
    }

    let caps = GetKeyState(VK_CAPITAL as i32) & 1 != 0;
    let ch = match map_vk(vk, st.shift ^ caps, st.shift) {
        Mapped::Char(c) => c,
        Mapped::Back => {
            st.buf.pop();
            return false;
        }
        Mapped::Other => {
            st.clear();
            return false;
        }
    };

    if st.buf.len() >= MAX_BUF {
        st.buf.remove(0);
    }
    st.buf.push(KeyRec { ch, vk, scan: k.scanCode as u16 });

    if !is_tone(ch) {
        return false;
    }
    let chars: Vec<u8> = st.buf.iter().map(|r| r.ch).collect();
    if let Some(n) = detector::evaluate(&chars, &st.config.params, &st.config.exceptions) {
        let keys = st.buf[st.buf.len() - n..].to_vec();
        st.clear();
        if let Some(tx) = SENDER.get() {
            let _ = tx.send(Job::Fix { keys, hwnd: fg });
        }
    }
    false
}
