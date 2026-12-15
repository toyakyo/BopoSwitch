//! 標準注音（大千）鍵盤配置與音節合法性判斷。
//!
//! 按鍵一律用「英文模式下會打出的 ASCII 字元」表示，例如 `su3` 代表 ㄋㄧˇ。

/// 聲調鍵：空白＝一聲、6＝二聲、3＝三聲、4＝四聲、7＝輕聲。
pub fn is_tone(c: u8) -> bool {
    matches!(c, b' ' | b'6' | b'3' | b'4' | b'7')
}

/// 非一聲的聲調鍵（英文單字裡幾乎不會出現在字母中間）。
pub fn is_strong_tone(c: u8) -> bool {
    matches!(c, b'6' | b'3' | b'4' | b'7')
}

/// 這個鍵在注音配置裡有沒有對應符號（含聲調鍵）。
pub fn is_zhuyin_key(c: u8) -> bool {
    is_tone(c) || initial(c).is_some() || is_medial(c) || is_final(c)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Init {
    B, P, M, F, D, T, N, L, G, K, H, J, Q, X, Zh, Ch, Sh, R, Z, C, S,
}

fn initial(c: u8) -> Option<Init> {
    use Init::*;
    Some(match c {
        b'1' => B,
        b'q' => P,
        b'a' => M,
        b'z' => F,
        b'2' => D,
        b'w' => T,
        b's' => N,
        b'x' => L,
        b'e' => G,
        b'd' => K,
        b'c' => H,
        b'r' => J,
        b'f' => Q,
        b'v' => X,
        b'5' => Zh,
        b't' => Ch,
        b'g' => Sh,
        b'b' => R,
        b'y' => Z,
        b'h' => C,
        b'n' => S,
        _ => return None,
    })
}

/// 介音 ㄧ(u) ㄨ(j) ㄩ(m)
fn is_medial(c: u8) -> bool {
    matches!(c, b'u' | b'j' | b'm')
}

/// 韻母 ㄚㄛㄜㄝㄞㄟㄠㄡㄢㄣㄤㄥㄦ
fn is_final(c: u8) -> bool {
    matches!(
        c,
        b'8' | b'i' | b'k' | b',' | b'9' | b'o' | b'l' | b'.' | b'0' | b'p' | b';' | b'/' | b'-'
    )
}

/// 韻（介音＋韻母）的拼音名稱對應的按鍵。
const RIMES: &[(&str, &str)] = &[
    ("", ""),
    ("a", "8"),
    ("o", "i"),
    ("e", "k"),
    ("ê", ","),
    ("ai", "9"),
    ("ei", "o"),
    ("ao", "l"),
    ("ou", "."),
    ("an", "0"),
    ("en", "p"),
    ("ang", ";"),
    ("eng", "/"),
    ("er", "-"),
    ("i", "u"),
    ("ia", "u8"),
    ("io", "ui"),
    ("ie", "u,"),
    ("iai", "u9"),
    ("iao", "ul"),
    ("iu", "u."),
    ("ian", "u0"),
    ("in", "up"),
    ("iang", "u;"),
    ("ing", "u/"),
    ("u", "j"),
    ("ua", "j8"),
    ("uo", "ji"),
    ("uai", "j9"),
    ("ui", "jo"),
    ("uan", "j0"),
    ("un", "jp"),
    ("uang", "j;"),
    ("ong", "j/"),
    ("ü", "m"),
    ("üe", "m,"),
    ("üan", "m0"),
    ("ün", "mp"),
    ("iong", "m/"),
];

fn rime_name(keys: &[u8]) -> Option<&'static str> {
    RIMES
        .iter()
        .find(|(_, k)| k.as_bytes() == keys)
        .map(|(name, _)| *name)
}

/// 各聲母可以接的韻（依拼音表整理，略偏寬鬆）。
fn allowed(init: Option<Init>) -> &'static [&'static str] {
    use Init::*;
    const GKH: &[&str] = &[
        "a", "e", "ai", "ei", "ao", "ou", "an", "en", "ang", "eng", "u", "ua", "uo", "uai", "ui",
        "uan", "un", "uang", "ong",
    ];
    const JQX: &[&str] = &[
        "i", "ia", "ie", "iao", "iu", "ian", "in", "iang", "ing", "ü", "üe", "üan", "ün", "iong",
    ];
    match init {
        None => &[
            "a", "o", "e", "ê", "ai", "ei", "ao", "ou", "an", "en", "ang", "eng", "er", "i", "ia",
            "io", "ie", "iai", "iao", "iu", "ian", "in", "iang", "ing", "u", "ua", "uo", "uai",
            "ui", "uan", "un", "uang", "ong", "ü", "üe", "üan", "ün", "iong",
        ],
        Some(B) => &[
            "a", "o", "ai", "ei", "ao", "an", "en", "ang", "eng", "i", "ie", "iao", "ian", "in",
            "ing", "u",
        ],
        Some(P) => &[
            "a", "o", "ai", "ei", "ao", "ou", "an", "en", "ang", "eng", "i", "ie", "iao", "ian",
            "in", "ing", "u",
        ],
        Some(M) => &[
            "a", "o", "e", "ai", "ei", "ao", "ou", "an", "en", "ang", "eng", "i", "ie", "iao",
            "iu", "ian", "in", "ing", "u",
        ],
        Some(F) => &["a", "o", "ei", "ou", "an", "en", "ang", "eng", "u"],
        Some(D) => &[
            "a", "e", "ai", "ei", "ao", "ou", "an", "en", "ang", "eng", "i", "ia", "ie", "iao",
            "iu", "ian", "ing", "u", "uo", "ui", "uan", "un", "ong",
        ],
        Some(T) => &[
            "a", "e", "ai", "ao", "ou", "an", "ang", "eng", "i", "ie", "iao", "ian", "ing", "u",
            "uo", "ui", "uan", "un", "ong",
        ],
        Some(N) => &[
            "a", "e", "ai", "ei", "ao", "ou", "an", "en", "ang", "eng", "i", "ie", "iao", "iu",
            "ian", "in", "iang", "ing", "u", "uo", "uan", "ong", "ü", "üe",
        ],
        Some(L) => &[
            "a", "o", "e", "ai", "ei", "ao", "ou", "an", "ang", "eng", "i", "ia", "ie", "iao",
            "iu", "ian", "in", "iang", "ing", "u", "uo", "uan", "un", "ong", "ü", "üe",
        ],
        Some(G) | Some(K) | Some(H) => GKH,
        Some(J) | Some(Q) | Some(X) => JQX,
        Some(Zh) => &[
            "", "a", "e", "ai", "ei", "ao", "ou", "an", "en", "ang", "eng", "u", "ua", "uo", "uai",
            "ui", "uan", "un", "uang", "ong",
        ],
        Some(Ch) => &[
            "", "a", "e", "ai", "ao", "ou", "an", "en", "ang", "eng", "u", "ua", "uo", "uai", "ui",
            "uan", "un", "uang", "ong",
        ],
        Some(Sh) => &[
            "", "a", "e", "ai", "ei", "ao", "ou", "an", "en", "ang", "eng", "u", "ua", "uo", "uai",
            "ui", "uan", "un", "uang",
        ],
        Some(R) => &[
            "", "e", "ao", "ou", "an", "en", "ang", "eng", "u", "ua", "uo", "ui", "uan", "un",
            "ong",
        ],
        Some(Z) => &[
            "", "a", "e", "ai", "ei", "ao", "ou", "an", "en", "ang", "eng", "u", "uo", "ui", "uan",
            "un", "ong",
        ],
        Some(C) | Some(S) => &[
            "", "a", "e", "ai", "ao", "ou", "an", "en", "ang", "eng", "u", "uo", "ui", "uan", "un",
            "ong",
        ],
    }
}

/// 一段按鍵（最後一鍵必須是聲調鍵）是不是合法的注音音節。
pub fn is_valid_syllable(chunk: &[u8]) -> bool {
    let Some((&tone, body)) = chunk.split_last() else {
        return false;
    };
    if !is_tone(tone) || body.is_empty() || body.len() > 4 {
        return false;
    }
    let mut i = 0;
    let init = initial(body[0]);
    if init.is_some() {
        i = 1;
    }
    let rime = &body[i..];
    // 韻的部分只能由介音、韻母組成，最多兩鍵
    if rime.len() > 2 || !rime.iter().all(|&c| is_medial(c) || is_final(c)) {
        return false;
    }
    let Some(name) = rime_name(rime) else {
        return false;
    };
    allowed(init).contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_syllables() {
        for s in ["su3", "cl3", "ji3", "u4", "u ", "1u4", "5k4", "fu/6", "vm/6", "-6", "5 ", "ru04", "xm,4"] {
            assert!(is_valid_syllable(s.as_bytes()), "{s} 應該合法");
        }
    }

    #[test]
    fn invalid_syllables() {
        for s in ["a3", "c4", "v4", "mp", " ", "3", "hello ", "the ", "2024", "eu3", "5u4", "zu4"] {
            assert!(!is_valid_syllable(s.as_bytes()), "{s} 應該不合法");
        }
    }
}
