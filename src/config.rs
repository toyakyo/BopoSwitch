//! 設定檔（key=value，# 開頭為註解）。不依賴 Windows，方便測試。

use crate::detector::Params;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub params: Params,
    /// 停頓多久（毫秒）就清空緩衝
    pub idle_reset_ms: u64,
    /// 修正時每一步之間等待的毫秒數，讓目標程式先處理完前面的按鍵
    pub settle_ms: u64,
    /// 直接設定輸入法模式失敗時，改用模擬按一下 Shift
    pub shift_fallback: bool,
    /// 不處理的程式（執行檔名稱，不分大小寫）
    pub exclude: Vec<String>,
    /// 剛好是合法注音的英文字
    pub exceptions: Vec<String>,
    /// 允許遠端桌面（AnyDesk、RDP 等）送來的合成按鍵也觸發偵測
    pub allow_injected: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            params: Params::default(),
            idle_reset_ms: 3000,
            settle_ms: 40,
            shift_fallback: true,
            exclude: split_list(DEFAULT_EXCLUDE),
            exceptions: split_list(DEFAULT_EXCEPTIONS),
            allow_injected: false,
        }
    }
}

impl Config {
    /// 一次修正（或復原）最多要花多久，修正期間就暫存使用者按鍵這麼久。
    /// 修正步驟：等 1 次、每個鍵 1 次 Backspace 各等 1 次、切模式最多等 3 次、重打後等 1 次，
    /// 再加上輸入法查詢的逾時（最多 4 次 × 100 ms）與餘裕。上限 5 秒，避免卡住鍵盤。
    pub fn hold_budget_ms(&self, keys: usize) -> u64 {
        let steps = keys as u64 + 5;
        (self.settle_ms.saturating_mul(steps) + 600).clamp(800, 5000)
    }
}

const DEFAULT_EXCLUDE: &str = "WindowsTerminal.exe, cmd.exe, powershell.exe, pwsh.exe, conhost.exe, \
Code.exe, devenv.exe, idea64.exe, pycharm64.exe, rider64.exe, mstsc.exe, msrdc.exe, vmconnect.exe, \
VirtualBoxVM.exe, vmware.exe, KeePass.exe, KeePassXC.exe, 1Password.exe";

const DEFAULT_EXCEPTIONS: &str = "mp3, mp4, x86, x64, h264, h265, ipv4, ipv6, k8s, i18n, l10n, \
utf8, win32, win64, 3d, 4k, 1080p, b2b, p2p";

fn split_list(s: &str) -> Vec<String> {
    s.split(',')
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

fn parse_bool(v: &str) -> Option<bool> {
    match v.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

impl Config {
    /// 解析設定檔內容；看不懂的行直接略過，沒寫的項目用預設值。
    pub fn parse(text: &str) -> Config {
        let mut c = Config::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "min_syllables" => {
                    if let Ok(n) = v.parse::<usize>() {
                        c.params.min_syllables = n.max(1);
                    }
                }
                "min_keys" => {
                    if let Ok(n) = v.parse() {
                        c.params.min_keys = n;
                    }
                }
                "require_strong_tone" => {
                    if let Some(b) = parse_bool(v) {
                        c.params.require_strong_tone = b;
                    }
                }
                "idle_reset_ms" => {
                    if let Ok(n) = v.parse() {
                        c.idle_reset_ms = n;
                    }
                }
                "settle_ms" => {
                    if let Ok(n) = v.parse::<u64>() {
                        c.settle_ms = n.min(500);
                    }
                }
                "shift_fallback" => {
                    if let Some(b) = parse_bool(v) {
                        c.shift_fallback = b;
                    }
                }
                "exclude" => c.exclude = split_list(v),
                "exceptions" => c.exceptions = split_list(v),
                "allow_injected" => {
                    if let Some(b) = parse_bool(v) {
                        c.allow_injected = b;
                    }
                }
                _ => {}
            }
        }
        c
    }

    /// 第一次執行時寫出的預設設定檔。
    pub fn default_file() -> String {
        let d = Config::default();
        format!(
            "# BopoSwitch 設定檔。改完後在托盤選單按「重新載入設定」。\n\
             \n\
             # 結尾至少要有幾個連續合法的注音音節才修正\n\
             min_syllables={}\n\
             # 結尾至少要有幾個按鍵才修正\n\
             min_keys={}\n\
             # 是否要求至少一個字是二、三、四聲或輕聲（3/4/6/7）。關掉會更早觸發，但較容易誤判\n\
             require_strong_tone={}\n\
             # 停頓多久（毫秒）就重新計算\n\
             idle_reset_ms={}\n\
             # 修正時每一步之間等待的毫秒數；修正後字被吃掉或順序亂掉時調大\n\
             settle_ms={}\n\
             # 無法直接切換輸入法模式時，改用模擬按一下 Shift\n\
             shift_fallback={}\n\
             # 不處理的程式（執行檔名稱，以逗號分隔）\n\
             exclude={}\n\
             # 剛好是合法注音的英文字，不修正（以逗號分隔）\n\
             exceptions={}\n\
             # 允許遠端桌面（AnyDesk、RDP）送來的合成按鍵也觸發偵測（預設 false）\n\
             allow_injected={}\n",
            d.params.min_syllables,
            d.params.min_keys,
            d.params.require_strong_tone,
            d.idle_reset_ms,
            d.settle_ms,
            d.shift_fallback,
            DEFAULT_EXCLUDE,
            DEFAULT_EXCEPTIONS,
            d.allow_injected,
        )
    }

    pub fn is_excluded(&self, exe_name: &str) -> bool {
        self.exclude.iter().any(|e| e.eq_ignore_ascii_case(exe_name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_file_round_trips() {
        assert_eq!(Config::parse(&Config::default_file()), Config::default());
    }

    #[test]
    fn parses_values() {
        let c = Config::parse("min_syllables=3\nrequire_strong_tone=off\nexclude=a.exe, B.exe\n# x=1\nbogus");
        assert_eq!(c.params.min_syllables, 3);
        assert!(!c.params.require_strong_tone);
        assert!(c.is_excluded("b.EXE"));
        assert!(!c.is_excluded("cmd.exe"));
    }

    #[test]
    fn hold_budget_covers_slow_settings() {
        let mut c = Config::default();
        assert_eq!(c.hold_budget_ms(0), 800); // 下限
        c.settle_ms = 80;
        // 8 個鍵：80 × 13 + 600 = 1640，比舊的固定 800 ms 長
        assert_eq!(c.hold_budget_ms(8), 1640);
        c.settle_ms = 1000;
        assert_eq!(c.hold_budget_ms(64), 5000); // 上限
    }
}
