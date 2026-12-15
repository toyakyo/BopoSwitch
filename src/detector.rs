/// 大千式注音鍵盤對照：鍵盤字元 -> 注音符號（用 ASCII 代稱）
/// 聲調鍵：' '=1聲, '6'=2聲, '3'=3聲, '4'=4聲, '7'=輕聲
///
/// 注音符號以單字母縮寫表示，方便寫進字串常數：
///   b=ㄅ p=ㄆ m=ㄇ f=ㄈ d=ㄉ t=ㄊ n=ㄋ l=ㄌ
///   g=ㄍ k=ㄎ h=ㄏ j=ㄐ q=ㄑ x=ㄒ zh=ㄓ ch=ㄔ sh=ㄕ r=ㄖ z=ㄗ c=ㄘ s=ㄙ
///   i=ㄧ u=ㄨ v=ㄩ
///   a=ㄚ o=ㄛ e=ㄜ E=ㄝ ai=ㄞ ei=ㄟ ao=ㄠ ou=ㄡ
///   an=ㄢ en=ㄣ ang=ㄤ eng=ㄥ er=ㄦ

use std::collections::HashSet;

/// 大千式按鍵 -> 注音代稱（None 表示非注音鍵）
pub fn key_to_bopomofo(ch: char) -> Option<&'static str> {
    match ch {
        '1' => Some("b"),  // ㄅ
        'q' => Some("p"),  // ㄆ
        'a' => Some("m"),  // ㄇ
        'z' => Some("f"),  // ㄈ
        '2' => Some("d"),  // ㄉ
        'w' => Some("t"),  // ㄊ
        's' => Some("n"),  // ㄋ
        'x' => Some("l"),  // ㄌ
        'e' => Some("g"),  // ㄍ
        'd' => Some("k"),  // ㄎ
        'c' => Some("h"),  // ㄏ
        'r' => Some("j"),  // ㄐ
        'f' => Some("q"),  // ㄑ
        'v' => Some("x"),  // ㄒ
        '5' => Some("zh"), // ㄓ
        't' => Some("ch"), // ㄔ
        'g' => Some("sh"), // ㄕ
        'b' => Some("r"),  // ㄖ
        'y' => Some("z"),  // ㄗ
        'h' => Some("c"),  // ㄘ
        'n' => Some("s"),  // ㄙ
        'u' => Some("i"),  // ㄧ
        'j' => Some("u"),  // ㄨ
        'm' => Some("v"),  // ㄩ
        '8' => Some("a"),  // ㄚ
        'i' => Some("o"),  // ㄛ
        'k' => Some("e"),  // ㄜ
        ',' => Some("E"),  // ㄝ
        '9' => Some("ai"), // ㄞ
        'o' => Some("ei"), // ㄟ
        'l' => Some("ao"), // ㄠ
        '.' => Some("ou"), // ㄡ
        '0' => Some("an"), // ㄢ
        'p' => Some("en"), // ㄣ
        ';' => Some("ang"),// ㄤ
        '/' => Some("eng"),// ㄥ
        '-' => Some("er"), // ㄦ
        _ => None,
    }
}

pub fn is_tone_key(ch: char) -> bool {
    matches!(ch, ' ' | '3' | '4' | '6' | '7')
}

pub fn tone_value(ch: char) -> u8 {
    match ch {
        ' ' => 1,
        '6' => 2,
        '3' => 3,
        '4' => 4,
        '7' => 0, // 輕聲
        _ => 1,
    }
}

/// 合法注音音節表（聲母+韻母組合，不含聲調，約 410 個）
/// 格式：聲母縮寫 + 韻母縮寫，無聲母時只有韻母
fn build_syllable_table() -> HashSet<&'static str> {
    // 單獨韻母（無聲母）
    let bare: &[&str] = &[
        "i", "u", "v",
        "a", "o", "e", "ai", "ei", "ao", "ou",
        "an", "en", "ang", "eng", "er",
        "ia", "iao", "ie", "iai", "iou",
        "ian", "in", "iang", "ing",
        "ua", "uo", "uai", "uei",
        "uan", "un", "uang", "ong",
        "ve", "van", "vn", "iong",
    ];

    // 聲母 + 可搭配韻母清單
    let initials: &[(&str, &[&str])] = &[
        ("b",  &["a","o","e","ai","ei","ao","ou","an","en","ang","eng","i","ia","iao","ie","in","ing"]),
        ("p",  &["a","o","e","ai","ei","ao","ou","an","en","ang","eng","i","ia","iao","ie","in","ing"]),
        ("m",  &["a","o","e","ai","ei","ao","ou","an","en","ang","eng","i","ia","iao","ie","iou","in","ing"]),
        ("f",  &["a","o","e","ei","ou","an","en","ang","eng"]),
        ("d",  &["a","o","e","ai","ei","ao","ou","an","en","ang","eng","i","ia","iao","ie","iou","ian","in","ing","u","ua","uo","uai","uei","uan","un"]),
        ("t",  &["a","o","e","ai","ei","ao","ou","an","en","ang","eng","i","ia","iao","ie","iou","ian","in","ing","u","ua","uo","uai","uei","uan","un"]),
        ("n",  &["a","o","e","ai","ei","ao","ou","an","en","ang","eng","i","ia","iao","ie","iou","ian","in","iang","ing","u","uan","un","v","ve","van","vn"]),
        ("l",  &["a","o","e","ai","ei","ao","ou","an","en","ang","eng","i","ia","iao","ie","iou","ian","in","iang","ing","u","ua","uo","uai","uan","un","v","ve","van","vn"]),
        ("g",  &["a","o","e","ai","ei","ao","ou","an","en","ang","eng","u","ua","uo","uai","uei","uan","un","uang","ong"]),
        ("k",  &["a","o","e","ai","ei","ao","ou","an","en","ang","eng","u","ua","uo","uai","uei","uan","un","uang","ong"]),
        ("h",  &["a","o","e","ai","ei","ao","ou","an","en","ang","eng","u","ua","uo","uai","uei","uan","un","uang","ong"]),
        ("j",  &["i","ia","iao","ie","iou","ian","in","iang","ing","u","v","ve","van","vn","iong"]),
        ("q",  &["i","ia","iao","ie","iou","ian","in","iang","ing","u","v","ve","van","vn","iong"]),
        ("x",  &["i","ia","iao","ie","iou","ian","in","iang","ing","u","v","ve","van","vn","iong"]),
        ("zh", &["a","o","e","ai","ei","ao","ou","an","en","ang","eng","i","u","ua","uo","uai","uei","uan","un","uang","ong"]),
        ("ch", &["a","o","e","ai","ei","ao","ou","an","en","ang","eng","i","u","ua","uo","uai","uei","uan","un","uang","ong"]),
        ("sh", &["a","o","e","ai","ei","ao","ou","an","en","ang","eng","i","u","ua","uo","uai","uei","uan","un","uang"]),
        ("r",  &["a","o","e","ao","ou","an","en","ang","eng","i","u","uo","uan","un","ong"]),
        ("z",  &["a","o","e","ai","ei","ao","ou","an","en","ang","eng","i","u","ua","uo","uai","uei","uan","un","uang","ong"]),
        ("c",  &["a","o","e","ai","ei","ao","ou","an","en","ang","eng","i","u","ua","uo","uai","uei","uan","un","uang","ong"]),
        ("s",  &["a","o","e","ai","ei","ao","ou","an","en","ang","eng","i","u","ua","uo","uai","uei","uan","un","uang","ong"]),
    ];

    let mut set = HashSet::new();
    for s in bare {
        set.insert(*s);
    }
    for (init, finals) in initials {
        for fin in *finals {
            // 用 Box::leak 把組合字串存成 'static —— 只在啟動時呼叫一次，沒有洩漏問題
            let combined: &'static str = Box::leak(format!("{}{}", init, fin).into_boxed_str());
            set.insert(combined);
        }
    }
    set
}

/// 音節資料（啟動時建立一次）
pub struct Detector {
    syllables: HashSet<&'static str>,
    pub config: Config,
}

#[derive(Clone)]
pub struct Config {
    pub min_syllables: usize,
    pub min_keys: usize,
    pub require_strong_tone: bool,
    pub idle_reset_ms: u64,
    pub settle_ms: u64,
    pub shift_fallback: bool,
    pub exceptions: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            min_syllables: 2,
            min_keys: 5,
            require_strong_tone: true,
            idle_reset_ms: 3000,
            settle_ms: 50,
            shift_fallback: true,
            exceptions: vec![
                "mp3".into(), "h264".into(), "x86".into(), "x64".into(),
                "ipv4".into(), "ipv6".into(), "k8s".into(),
            ],
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Decision {
    /// 觸發自動修正
    Switch,
    /// 明確不是注音
    Pass,
    /// 資料不足，繼續累積
    Accumulate,
}

impl Detector {
    pub fn new(config: Config) -> Self {
        Detector {
            syllables: build_syllable_table(),
            config,
        }
    }

    /// 分析按鍵緩衝區（全部小寫的鍵盤字元），回傳決定
    pub fn analyze(&self, keys: &[char]) -> Decision {
        // 例外字串優先檢查（不受長度限制）
        let key_str: String = keys.iter().collect();
        if self.config.exceptions.iter().any(|ex| key_str.contains(ex.as_str())) {
            return Decision::Pass;
        }

        if keys.len() < self.config.min_keys {
            return Decision::Accumulate;
        }

        // 有大寫 → Shift 壓著打，一定是英文
        // （注意：這裡 keys 存的是 vk/scan 轉出的小寫字元；
        //  shift 旗標由呼叫端另行傳入，這裡簡化）

        // 切音節：遇到聲調鍵就切一段
        let mut syllable_count = 0usize;
        let mut strong_tone = false; // 含 3/4/6/7 的段
        let mut seg_buf = String::new();

        let mut i = 0;
        while i < keys.len() {
            let ch = keys[i];
            if is_tone_key(ch) {
                let tone = tone_value(ch);
                if matches!(ch, '3' | '4' | '6' | '7') {
                    strong_tone = true;
                }
                // 嘗試解析 seg_buf 為合法音節
                if self.is_valid_syllable(&seg_buf) {
                    syllable_count += 1;
                } else if !seg_buf.is_empty() {
                    // 遇到不合法段：歸零
                    syllable_count = 0;
                    strong_tone = false;
                }
                let _ = tone; // 未來可用來記分
                seg_buf.clear();
            } else {
                // 把按鍵轉成注音代稱後加入
                if let Some(bopo) = key_to_bopomofo(ch) {
                    seg_buf.push_str(bopo);
                } else {
                    // 非注音鍵（例如數字以外的符號）→ 歸零
                    syllable_count = 0;
                    strong_tone = false;
                    seg_buf.clear();
                }
            }
            i += 1;
        }

        if syllable_count < self.config.min_syllables {
            return Decision::Accumulate;
        }

        if self.config.require_strong_tone && !strong_tone && syllable_count < 3 {
            return Decision::Accumulate;
        }

        Decision::Switch
    }

    fn is_valid_syllable(&self, seg: &str) -> bool {
        !seg.is_empty() && self.syllables.contains(seg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn det() -> Detector {
        Detector::new(Config::default())
    }

    fn keys(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    #[test]
    fn ni_hao() {
        // su3cl3 → ㄋㄧˇ ㄏㄠˇ（你好）
        assert_eq!(det().analyze(&keys("su3cl3")), Decision::Switch);
    }

    #[test]
    fn wo() {
        // ji3 → ㄨㄛˇ（我）：只有 1 個音節，不觸發
        assert_eq!(det().analyze(&keys("ji3")), Decision::Accumulate);
    }

    #[test]
    fn too_short() {
        assert_eq!(det().analyze(&keys("su3")), Decision::Accumulate);
    }

    #[test]
    fn mp3_exception() {
        // mp3 湊出ㄩㄣˇ但在例外清單
        assert_eq!(det().analyze(&keys("mp3")), Decision::Pass);
    }
}
