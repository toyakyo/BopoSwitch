//! BopoSwitch 的平台無關核心：注音音節判斷、偵測規則、設定檔。

pub mod config;
pub mod detector;
pub mod zhuyin;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
