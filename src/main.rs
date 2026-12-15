#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod win;

fn main() {
    #[cfg(windows)]
    win::run();

    #[cfg(not(windows))]
    eprintln!("BopoSwitch 只能在 Windows 上執行；其他平台只能跑 cargo test。");
}
