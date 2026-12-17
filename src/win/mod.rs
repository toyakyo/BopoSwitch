//! Windows 端：托盤圖示、熱鍵、看門狗、訊息迴圈。

mod autostart;
mod fix;
mod hook;
mod util;

use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetLastInputInfo, RegisterHotKey, LASTINPUTINFO, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
};
use windows_sys::Win32::UI::Shell::{
    ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use boposwitch::config::Config;
use boposwitch::VERSION;

pub use fix::Job;
use util::w;

pub const WM_APP_FIXED: u32 = WM_APP + 2;
const WM_APP_TRAY: u32 = WM_APP + 1;

const HOTKEY_PAUSE: i32 = 1;
const HOTKEY_UNDO: i32 = 2;
const TIMER_WATCHDOG: usize = 1;

const CMD_TOGGLE: usize = 100;
const CMD_OPEN_CONFIG: usize = 101;
const CMD_RELOAD: usize = 102;
const CMD_EXIT: usize = 103;
const CMD_AUTOSTART: usize = 104;

static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
static FIX_COUNT: AtomicU32 = AtomicU32::new(0);
static ICON_ACTIVE: AtomicIsize = AtomicIsize::new(0);
static ICON_PAUSED: AtomicIsize = AtomicIsize::new(0);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static SENDER: OnceLock<Sender<Job>> = OnceLock::new();

pub fn main_hwnd() -> HWND {
    MAIN_HWND.load(Ordering::Relaxed) as HWND
}

/// 從 exe 內嵌的資源載入托盤圖示（1 = 一般、2 = 暫停，見 build.rs），
/// 尺寸取系統小圖示大小（100% 縮放 16、150% 24、200% 32），各尺寸都是預先調好的點陣。
unsafe fn load_icon(id: u16) -> isize {
    let cx = GetSystemMetrics(SM_CXSMICON);
    let cy = GetSystemMetrics(SM_CYSMICON);
    let h = LoadImageW(GetModuleHandleW(null()), id as usize as *const u16, IMAGE_ICON, cx, cy, LR_DEFAULTCOLOR);
    if h.is_null() {
        LoadIconW(null_mut(), IDI_APPLICATION) as isize
    } else {
        h as isize
    }
}

/// 載入（或在縮放比例改變、檔案總管重啟後重新載入）托盤圖示，並釋放舊的。
unsafe fn reload_icons() {
    for (slot, id) in [(&ICON_ACTIVE, 1u16), (&ICON_PAUSED, 2u16)] {
        let old = slot.swap(load_icon(id), Ordering::Relaxed);
        if old != 0 {
            DestroyIcon(old as HICON);
        }
    }
}

fn config_path() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("BopoSwitch").join("config.ini")
}

/// 讀設定檔；不存在就寫出預設檔。
fn load_config() -> Config {
    let path = config_path();
    match std::fs::read_to_string(&path) {
        Ok(text) => Config::parse(&text),
        Err(_) => {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            // 加 UTF-8 BOM，讓舊版記事本也能正確顯示中文
            let mut text = String::from("\u{feff}");
            text.push_str(&Config::default_file());
            let _ = std::fs::write(&path, text);
            Config::default()
        }
    }
}

fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = unsafe { zeroed() };
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid
}

fn update_tray(hwnd: HWND, add: bool) {
    let paused = hook::state().paused;
    let mut nid = tray_data(hwnd);
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_APP_TRAY;
    nid.hIcon = if paused {
        ICON_PAUSED.load(Ordering::Relaxed)
    } else {
        ICON_ACTIVE.load(Ordering::Relaxed)
    } as HICON;
    let tip = format!(
        "BopoSwitch {VERSION}{}\n已修正 {} 次",
        if paused { "（已暫停）" } else { "" },
        FIX_COUNT.load(Ordering::Relaxed)
    );
    util::copy_wide(&mut nid.szTip, &tip);
    unsafe {
        Shell_NotifyIconW(if add { NIM_ADD } else { NIM_MODIFY }, &nid);
    }
}

fn toggle_pause(hwnd: HWND) {
    {
        let mut st = hook::state();
        st.paused = !st.paused;
        st.buf.clear();
    }
    update_tray(hwnd, false);
}

fn show_menu(hwnd: HWND) {
    unsafe {
        let menu = CreatePopupMenu();
        let paused = hook::state().paused;
        let toggle = w(if paused { "啟用（Ctrl+Alt+Shift+I）" } else { "暫停（Ctrl+Alt+Shift+I）" });
        let open = w("開啟設定檔");
        let reload = w("重新載入設定");
        let exit = w("結束");
        AppendMenuW(menu, MF_STRING, CMD_TOGGLE, toggle.as_ptr());
        AppendMenuW(menu, MF_STRING, CMD_OPEN_CONFIG, open.as_ptr());
        AppendMenuW(menu, MF_STRING, CMD_RELOAD, reload.as_ptr());
        let auto = w("開機時啟動");
        let auto_flags = if autostart::is_enabled() { MF_STRING | MF_CHECKED } else { MF_STRING };
        AppendMenuW(menu, auto_flags, CMD_AUTOSTART, auto.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, CMD_EXIT, exit.as_ptr());

        let mut pt = zeroed();
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            hwnd,
            null(),
        ) as usize;
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);

        match cmd {
            CMD_TOGGLE => toggle_pause(hwnd),
            CMD_OPEN_CONFIG => {
                let _ = load_config(); // 確保檔案存在
                let path = w(&config_path().to_string_lossy());
                let verb = w("open");
                ShellExecuteW(null_mut(), verb.as_ptr(), path.as_ptr(), null(), null(), SW_SHOWNORMAL);
            }
            CMD_RELOAD => {
                let cfg = load_config();
                hook::ALLOW_INJECTED.store(cfg.allow_injected, Ordering::Relaxed);
                let mut st = hook::state();
                st.config = cfg;
                st.buf.clear();
            }
            CMD_AUTOSTART => autostart::set_enabled(!autostart::is_enabled()),
            CMD_EXIT => {
                DestroyWindow(hwnd);
            }
            _ => {}
        }
    }
}

/// hook 可能因逾時被系統默默移除：最近有輸入、但 hook 很久沒被呼叫，就重新安裝。
fn watchdog() {
    unsafe {
        let mut lii: LASTINPUTINFO = zeroed();
        lii.cbSize = size_of::<LASTINPUTINFO>() as u32;
        if GetLastInputInfo(&mut lii) == 0 {
            return;
        }
        let now = GetTickCount64();
        let last_input_age = (now as u32).wrapping_sub(lii.dwTime) as u64;
        let hook_age = now.saturating_sub(hook::LAST_HOOK_TICK.load(Ordering::Relaxed));
        if last_input_age < 5_000 && hook_age > last_input_age + 2_000 {
            hook::reinstall();
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_APP_TRAY => {
            let ev = (lparam & 0xFFFF) as u32;
            if ev == WM_RBUTTONUP || ev == WM_LBUTTONUP || ev == WM_CONTEXTMENU {
                show_menu(hwnd);
            }
            0
        }
        WM_APP_FIXED => {
            if wparam == 1 {
                FIX_COUNT.fetch_add(1, Ordering::Relaxed);
                update_tray(hwnd, false);
            }
            0
        }
        WM_HOTKEY => {
            match wparam as i32 {
                HOTKEY_PAUSE => toggle_pause(hwnd),
                HOTKEY_UNDO => {
                    if let Some(tx) = SENDER.get() {
                        let _ = tx.send(Job::Undo);
                    }
                }
                _ => {}
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_WATCHDOG {
                watchdog();
            }
            0
        }
        WM_DESTROY => {
            let nid = tray_data(hwnd);
            Shell_NotifyIconW(NIM_DELETE, &nid);
            hook::uninstall();
            DestroyIcon(ICON_ACTIVE.load(Ordering::Relaxed) as HICON);
            DestroyIcon(ICON_PAUSED.load(Ordering::Relaxed) as HICON);
            PostQuitMessage(0);
            0
        }
        _ => {
            if msg != 0 && msg == TASKBAR_CREATED.load(Ordering::Relaxed) {
                // 檔案總管重啟（例如改了縮放比例）後，依新尺寸重新載入並放回托盤圖示
                reload_icons();
                update_tray(hwnd, true);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}

pub fn run() {
    unsafe {
        // 只允許一個執行個體
        let name = w("Local\\BopoSwitch.SingleInstance");
        let _mutex = CreateMutexW(null(), 0, name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }

        let (tx, rx) = channel::<Job>();
        hook::init(load_config(), tx.clone());
        let _ = SENDER.set(tx);

        std::thread::Builder::new()
            .name("fix".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                let mut worker = fix::Worker::new();
                while let Ok(job) = rx.recv() {
                    worker.handle(job);
                }
            })
            .expect("worker thread");

        let hinst = GetModuleHandleW(null());
        let class = w("BopoSwitchWindow");
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = hinst;
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        let title = w("BopoSwitch");
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        MAIN_HWND.store(hwnd as isize, Ordering::Relaxed);
        TASKBAR_CREATED.store(RegisterWindowMessageW(w("TaskbarCreated").as_ptr()), Ordering::Relaxed);
        reload_icons();

        update_tray(hwnd, true);
        RegisterHotKey(hwnd, HOTKEY_PAUSE, MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, 'I' as u32);
        RegisterHotKey(hwnd, HOTKEY_UNDO, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'Z' as u32);
        SetTimer(hwnd, TIMER_WATCHDOG, 10_000, None);
        hook::install();

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
