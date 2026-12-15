//! 判斷一串按鍵的結尾是不是「在英文模式下打出的注音」。

use crate::zhuyin::{is_strong_tone, is_tone, is_valid_syllable};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Params {
    /// 結尾至少要有幾個連續的合法音節
    pub min_syllables: usize,
    /// 結尾至少要有幾個按鍵
    pub min_keys: usize,
    /// 是否要求至少一個音節用 3/4/6/7 結尾（英文單字裡幾乎不會出現）
    pub require_strong_tone: bool,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            min_syllables: 2,
            min_keys: 5,
            require_strong_tone: true,
        }
    }
}

/// 回傳結尾要修正的按鍵數；不該修正就回傳 `None`。
///
/// `buf` 是自上次清空以來在英文模式下打的字元（小寫字母、數字、`;,./-`、空白，
/// 大寫字母或其他符號代表確定是英文）。只在最後一鍵是聲調鍵時才有意義。
pub fn evaluate(buf: &[u8], params: &Params, exceptions: &[String]) -> Option<usize> {
    let (&last, _) = buf.split_last()?;
    if !is_tone(last) {
        return None;
    }

    // 依聲調鍵把整串切成音節，從尾端往前數連續合法的音節
    let mut ends: Vec<usize> = Vec::new(); // 每個音節結尾（不含）的位置
    for (i, &c) in buf.iter().enumerate() {
        if is_tone(c) {
            ends.push(i + 1);
        }
    }

    let mut syllables = 0usize;
    let mut start = buf.len();
    let mut strong = false;
    for idx in (0..ends.len()).rev() {
        let end = ends[idx];
        let begin = if idx == 0 { 0 } else { ends[idx - 1] };
        let chunk = &buf[begin..end];
        if !is_valid_syllable(chunk) {
            break;
        }
        syllables += 1;
        start = begin;
        if is_strong_tone(chunk[chunk.len() - 1]) {
            strong = true;
        }
    }

    let len = buf.len() - start;
    if syllables < params.min_syllables || len < params.min_keys {
        return None;
    }
    if params.require_strong_tone && !strong {
        return None;
    }

    // 例外字：mp3、x86 這類英文縮寫剛好也是合法注音
    let suffix = &buf[start..];
    let hit_exception = suffix
        .split(|&c| c == b' ')
        .filter(|t| !t.is_empty())
        .any(|t| exceptions.iter().any(|e| e.as_bytes().eq_ignore_ascii_case(t)));
    if hit_exception {
        return None;
    }

    Some(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(s: &str) -> Option<usize> {
        let ex: Vec<String> = ["mp3", "x86"].iter().map(|s| s.to_string()).collect();
        evaluate(s.as_bytes(), &Params::default(), &ex)
    }

    #[test]
    fn detects_zhuyin() {
        assert_eq!(ev("su3cl3"), Some(6)); // 你好
        assert_eq!(ev("ji3su3"), Some(6)); // 我你
        assert_eq!(ev("1u4u3"), Some(5)); // 必以
        assert_eq!(ev("hello su3cl3"), Some(6)); // 只修正注音那段
        assert_eq!(ev("ji3ru04"), Some(7));
    }

    #[test]
    fn ignores_english() {
        for s in [
            "hello world ",
            "the cat sat ",
            "u ",
            "su3",
            "2024 ",
            "u3 u4",
            "i am ",
            "Su3cl3",
            "a3 b4",
            "abc",
        ] {
            assert_eq!(ev(s), None, "{s:?} 不該觸發");
        }
    }

    #[test]
    fn space_only_tones_need_flag() {
        // 「ㄊㄚ ㄕㄨ 」全是一聲：預設不觸發，關掉 require_strong_tone 才觸發
        assert_eq!(ev("w8 gj "), None);
        let p = Params {
            require_strong_tone: false,
            ..Params::default()
        };
        assert_eq!(evaluate(b"w8 gj ", &p, &[]), Some(6));
    }

    #[test]
    fn exceptions_block() {
        assert_eq!(ev("mp3 "), None);
        assert_eq!(ev("x86"), None);
    }
    #[test]
    fn common_rimes() {
        // 謝謝、印贏、共共、問問、月月、知是一、子次一：0.2.0 會漏認的韻母與空韻
        assert_eq!(ev("vu,4vu,4"), Some(8));
        assert_eq!(ev("up4u/6"), Some(6));
        assert_eq!(ev("ej/3ej/3"), Some(8));
        assert_eq!(ev("jp4jp4"), Some(6));
        assert_eq!(ev("m,4m,4"), Some(6));
        assert_eq!(ev("5 g4u "), Some(6));
        assert_eq!(ev("y3h4u "), Some(6));
    }

    #[test]
    fn invalid_orders_rejected() {
        // ㄙㄏㄠ、ㄚㄧ 不是合法音節，不能湊成兩個音節
        assert_eq!(ev("ncl3su3"), None);
        assert_eq!(ev("8u4su3"), None);
    }
}
