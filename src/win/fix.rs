//! 工作執行緒：確認輸入法狀態、刪掉打錯的字、切成中文、重打。

use std::sync::atomic::Ordering;
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::UI::Input::Ime::ImmGetDefaultIMEWnd;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, MapVirtualKeyW, MAPVK_VK_TO_VSC, VK_BACK, VK_ESCAPE, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, PostMessageW, SendMessageTimeoutW, SMTO_ABORTIFHUNG, SMTO_BLOCK,
    WM_IME_CONTROL,
};

use super::hook::{self, KeyRec, CORRECTING, HELD, HOLD_UNTIL};
use super::util::{self, KeyEvent, MARKER_HELD, MARKER_SELF};
use super::{main_hwnd, WM_APP_FIXED};

// imm.h / ime.h 的 WM_IME_CONTROL 子命令。微軟現行 Win32 文件沒有列出，需實測。
const IMC_GETCONVERSIONMODE: usize = 0x0001;
const IMC_SETCONVERSIONMODE: usize = 0x0002;
const IMC_GETOPENSTATUS: usize = 0x0005;
const IMC_SETOPENSTATUS: usize = 0x0006;
const IME_CMODE_NATIVE: usize = 0x0001;

const LANG_ZH_TW: usize = 0x0404;
const UNDO_WINDOW: Duration = Duration::from_secs(5);

pub enum Job {
    Fix { keys: Vec<KeyRec>, hwnd: isize },
    Undo,
}

struct LastFix {
    keys: Vec<KeyRec>,
    hwnd: isize,
    ime: HWND,
    at: Instant,
}

pub struct Worker {
    last: Option<LastFix>,
    self_elevated: bool,
}

/// 查詢輸入法狀態。逾時或失敗回傳 None。
fn ime_query(ime: HWND, cmd: usize, lparam: isize) -> Option<usize> {
    let mut result: usize = 0;
    let ok = unsafe {
        SendMessageTimeoutW(
            ime,
            WM_IME_CONTROL,
            cmd,
            lparam,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            100,
            &mut result,
        )
    };
    if ok == 0 {
        None
    } else {
        Some(result)
    }
}

fn is_native(ime: HWND) -> Option<bool> {
    let open = ime_query(ime, IMC_GETOPENSTATUS, 0)?;
    let conv = ime_query(ime, IMC_GETCONVERSIONMODE, 0)?;
    Some(open != 0 && conv & IME_CMODE_NATIVE != 0)
}

fn set_native(ime: HWND, native: bool) {
    if native {
        let _ = ime_query(ime, IMC_SETOPENSTATUS, 1);
    }
    if let Some(conv) = ime_query(ime, IMC_GETCONVERSIONMODE, 0) {
        let new = if native { conv | IME_CMODE_NATIVE } else { conv & !IME_CMODE_NATIVE };
        let _ = ime_query(ime, IMC_SETCONVERSIONMODE, new as isize);
    }
}

fn scan(vk: u16) -> u16 {
    unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) as u16 }
}

fn wait(ms: u64) {
    if ms > 0 {
        sleep(Duration::from_millis(ms));
    }
}

/// 把模式切到 native（或反過來），必要時用 Shift 備案，回傳是否確認成功。
fn switch_mode(ime: HWND, native: bool, settle: u64, shift_fallback: bool) -> bool {
    set_native(ime, native);
    wait(settle);
    if is_native(ime) == Some(native) {
        return true;
    }
    if shift_fallback {
        util::send_keys(&util::tap(VK_SHIFT, scan(VK_SHIFT), 1), MARKER_SELF);
        wait(settle * 2);
        return is_native(ime) == Some(native);
    }
    false
}

/// 開始暫存使用者按鍵，最多 budget_ms 毫秒（依修正長度計算，見 Config::hold_budget_ms）。
fn begin_hold(budget_ms: u64) {
    if let Ok(mut h) = HELD.lock() {
        h.clear();
    }
    HOLD_UNTIL.store(unsafe { GetTickCount64() } + budget_ms, Ordering::Release);
    CORRECTING.store(true, Ordering::Release);
}

fn end_hold() {
    CORRECTING.store(false, Ordering::Release);
    let held: Vec<KeyEvent> = match HELD.lock() {
        Ok(mut h) => std::mem::take(&mut *h),
        Err(_) => Vec::new(),
    };
    util::send_keys(&held, MARKER_HELD);
}

fn replay(keys: &[KeyRec]) {
    let mut ev = Vec::with_capacity(keys.len() * 2);
    for k in keys {
        ev.push(KeyEvent { vk: k.vk, scan: k.scan, extended: false, up: false });
        ev.push(KeyEvent { vk: k.vk, scan: k.scan, extended: false, up: true });
    }
    util::send_keys(&ev, MARKER_SELF);
}

fn set_known_native(v: bool) {
    hook::state().known_native = v;
}

impl Worker {
    pub fn new() -> Self {
        Worker { last: None, self_elevated: util::self_elevated() }
    }

    pub fn handle(&mut self, job: Job) {
        match job {
            Job::Fix { keys, hwnd } => self.fix(keys, hwnd),
            Job::Undo => self.undo(),
        }
    }

    /// 前景還是同一個視窗、是繁中鍵盤、沒被排除，就回傳輸入法視窗。
    fn eligible_ime(&self, hwnd: isize) -> Option<HWND> {
        let fg = unsafe { GetForegroundWindow() };
        if fg as isize != hwnd || fg.is_null() {
            return None;
        }
        let t = util::target_of(fg)?;
        let layout = unsafe { GetKeyboardLayout(t.thread) } as usize;
        if layout & 0xFFFF != LANG_ZH_TW {
            return None;
        }
        let config = hook::state().config.clone();
        if let Some(name) = util::exe_name(t.pid) {
            if config.is_excluded(&name) {
                return None;
            }
        }
        if util::fullscreen_busy() {
            return None;
        }
        if !self.self_elevated && util::is_elevated(t.pid) {
            return None;
        }
        let ime = unsafe { ImmGetDefaultIMEWnd(t.focus) };
        if ime.is_null() {
            None
        } else {
            Some(ime)
        }
    }

    fn fix(&mut self, keys: Vec<KeyRec>, hwnd: isize) {
        let Some(ime) = self.eligible_ime(hwnd) else { return };
        match is_native(ime) {
            Some(true) => {
                // 本來就是中文模式，輸入法已正確組字
                set_known_native(true);
                return;
            }
            Some(false) => {}
            None => return, // 讀不到狀態就不動手
        }
        let (settle, shift_fallback, budget) = {
            let st = hook::state();
            (st.config.settle_ms, st.config.shift_fallback, st.config.hold_budget_ms(keys.len()))
        };

        begin_hold(budget);
        wait(settle); // 讓最後一個聲調鍵先送到程式
        // 逐字刪除：每送一個 Backspace 就等 settle ms，
        // 確保 Notepad Win11、WebView2 等新式文字引擎每次都有時間更新
        let bs = util::tap(VK_BACK, scan(VK_BACK), 1);
        for _ in 0..keys.len() {
            util::send_keys(&bs, MARKER_SELF);
            wait(settle);
        }
        let ok = switch_mode(ime, true, settle, shift_fallback);
        // 成功就用中文模式重打；失敗就原樣打回去，畫面恢復原狀
        replay(&keys);
        wait(settle);
        end_hold();

        if ok {
            set_known_native(true);
            self.last = Some(LastFix { keys, hwnd, ime, at: Instant::now() });
            unsafe {
                PostMessageW(main_hwnd(), WM_APP_FIXED, 1, 0);
            }
        } else {
            unsafe {
                PostMessageW(main_hwnd(), WM_APP_FIXED, 0, 0);
            }
        }
    }

    /// 復原上一次修正：清掉組字、切回英文、重打原本的按鍵，並把這串記成例外。
    fn undo(&mut self) {
        let Some(last) = self.last.take() else { return };
        if last.at.elapsed() > UNDO_WINDOW {
            return;
        }
        let fg = unsafe { GetForegroundWindow() } as isize;
        if fg != last.hwnd {
            return;
        }
        let (settle, shift_fallback, budget) = {
            let st = hook::state();
            (st.config.settle_ms, st.config.shift_fallback, st.config.hold_budget_ms(last.keys.len()))
        };
        begin_hold(budget);
        util::send_keys(&util::tap(VK_ESCAPE, scan(VK_ESCAPE), 1), MARKER_SELF);
        wait(settle);
        let ok = switch_mode(last.ime, false, settle, shift_fallback);
        if ok {
            replay(&last.keys);
            wait(settle);
        }
        end_hold();

        let text: Vec<u8> = last.keys.iter().map(|k| k.ch).collect();
        let mut st = hook::state();
        st.known_native = false;
        for t in text.split(|&c| c == b' ').filter(|t| !t.is_empty()) {
            let s = String::from_utf8_lossy(t).to_string();
            if !st.config.exceptions.contains(&s) {
                st.config.exceptions.push(s);
            }
        }
    }
}
