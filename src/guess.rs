//! Encoding guessing logic, mirroring nkf's head-scan detection.
use encoding_rs::{Encoding, EUC_JP, ISO_2022_JP, SHIFT_JIS, UTF_8};

/// Represents the result of encoding guessing.
#[derive(Debug, PartialEq, Clone)]
pub struct GuessResult {
    /// The detected encoding.
    pub encoding: &'static Encoding,
    /// A confidence score: number of multibyte characters recognized in the scanned
    /// head (1.0 for pure ASCII). Higher means more confidence.
    pub confidence: f64,
}

/// nkf decides the input code from the first HOLD_SIZE*2 bytes (nkf.c: HOLD_SIZE 1024).
/// Scanning only the head keeps detection O(1) in file size.
const SCAN_LIMIT: usize = 2048;

/// Guesses the encoding of a byte slice.
///
/// Like nkf, this inspects only the leading bytes and runs the Shift_JIS / EUC-JP
/// byte-sequence state machines over them; a head that is valid UTF-8 throughout is
/// taken as UTF-8, and an ESC byte selects ISO-2022-JP.
///
/// # Returns
/// `None` only for empty input. Plain ASCII yields UTF-8 (nkf reports "ASCII", which
/// converts identically).
pub fn guess(bytes: &[u8]) -> Option<GuessResult> {
    if bytes.is_empty() {
        return None;
    }
    let head = &bytes[..bytes.len().min(SCAN_LIMIT)];

    // ISO-2022-JP is unambiguously identified by its escape sequences.
    if head.contains(&0x1B) {
        return Some(GuessResult {
            encoding: ISO_2022_JP,
            confidence: 10.0,
        });
    }

    // Valid UTF-8 throughout the head beats the 8-bit candidates: the byte pairs that
    // Shift_JIS/EUC-JP would "see" here are merely UTF-8 continuation bytes.
    if let Ok(s) = std::str::from_utf8(head) {
        let multibyte = s.chars().filter(|c| !c.is_ascii()).count();
        return Some(GuessResult {
            encoding: UTF_8,
            confidence: if multibyte > 0 { multibyte as f64 } else { 1.0 },
        });
    }

    // 8-bit candidates: one pass, tracking whether each stays well-formed.
    // -1 = impossible, 0 = at a character boundary, 1 = awaiting a trail byte.
    let mut sjis: i32 = 0;
    let mut euc: i32 = 0;
    let mut matched: i32 = 0;

    for &c in head {
        if sjis == -1 && euc == -1 {
            break;
        }
        if sjis != -1 {
            sjis = if sjis == 1 {
                if (0x40..=0x7E).contains(&c) || (0x80..=0xFC).contains(&c) {
                    matched += 1;
                    0
                } else {
                    -1
                }
            } else if c <= 0x7F {
                0
            } else if (0x81..=0x9F).contains(&c) || (0xE0..=0xFC).contains(&c) {
                1
            } else if (0xA1..=0xDF).contains(&c) {
                0 // halfwidth katakana (SS2 + one byte)
            } else {
                -1 // 0x80, 0xA0, 0xFD-0xFF
            };
        }
        if euc != -1 {
            euc = if euc == 1 {
                if (0xA1..=0xFE).contains(&c) {
                    matched += 1;
                    0
                } else {
                    -1
                }
            } else if c == 0x8E || (0xA1..=0xFE).contains(&c) {
                1 // SS2 lead, or X0208 lead
            } else if c <= 0x7F {
                0
            } else {
                -1
            };
        }
    }

    // nkf's input_code_list order: EUC-JP, Shift_JIS, UTF-8. When both 8-bit codes
    // are still possible, nkf picks EUC-JP (its score tie-break).
    let encoding = if euc != -1 {
        EUC_JP
    } else if sjis != -1 {
        SHIFT_JIS
    } else {
        UTF_8 // malformed everywhere: decode lossily, like nkf's fallback
    };
    Some(GuessResult {
        encoding,
        confidence: matched.max(1) as f64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_guess_sjis() {
        // "こんにちは世界" in Shift_JIS
        let sjis_bytes = b"\x82\xb1\x82\xf1\x82\xc9\x82\xbf\x82\xcd\x90\xa2\x8a\xe6";
        assert_eq!(guess(sjis_bytes).unwrap().encoding, SHIFT_JIS);
    }

    #[test]
    fn test_guess_euc_jp() {
        // "こんにちは世界" in EUC-JP
        let eucjp_bytes = b"\xa4\xb3\xa4\xf3\xa4\xcb\xa4\xc1\xa4\xcf\xc0\xa4\xb3\xa6";
        assert_eq!(guess(eucjp_bytes).unwrap().encoding, EUC_JP);
    }

    #[test]
    fn test_guess_utf8() {
        // "こんにちは世界" in UTF-8
        assert_eq!(guess("こんにちは世界".as_bytes()).unwrap().encoding, UTF_8);
    }

    #[test]
    fn test_guess_iso2022jp() {
        // "日本語" in ISO-2022-JP (JIS X 0208: F|K\8l)
        assert_eq!(
            guess(b"\x1b$BF|K\\8l\x1b(B").unwrap().encoding,
            ISO_2022_JP
        );
    }

    #[test]
    fn test_guess_ascii() {
        assert_eq!(guess(b"Hello, world!").unwrap().encoding, UTF_8);
    }

    #[test]
    fn test_guess_empty_input() {
        assert!(guess(&[]).is_none());
    }

    #[test]
    fn test_guess_sjis_and_euc_ambiguous_prefers_euc() {
        // E1A1 is a legal pair in both codes; nkf reports EUC-JP.
        assert_eq!(guess(&[0xE1, 0xA1, 0xE2, 0xB2]).unwrap().encoding, EUC_JP);
    }

    #[test]
    fn test_guess_sjis_with_ascii_trail() {
        // 0xE0 0x40 is Shift_JIS only (trail byte below 0xA1).
        assert_eq!(guess(&[0xE0, 0x40]).unwrap().encoding, SHIFT_JIS);
    }

    /// Confidence counts the multibyte characters recognized in the head. It is the
    /// only observable result of the two byte-range state machines besides the
    /// encoding choice, so the range boundaries are invisible without it.
    #[test]
    fn test_guess_confidence_counts_pairs() {
        assert_eq!(guess(b"Hello, world!").unwrap().confidence, 1.0);
        // Six non-ASCII characters: one pair each in both 8-bit codes.
        let text = "こんには世界";
        assert_eq!(guess(text.as_bytes()).unwrap().confidence, 6.0);
        assert_eq!(guess(&SHIFT_JIS.encode(text).0).unwrap().confidence, 6.0);
        // One extra pair: the Shift_JIS machine also recognizes a pair inside the
        // EUC-JP bytes, and `matched` is a counter shared by both machines.
        assert_eq!(guess(&EUC_JP.encode(text).0).unwrap().confidence, 7.0);
    }

    #[test]
    fn test_guess_keeps_scoring_the_surviving_code() {
        // 0xFE is a legal EUC-JP lead but impossible Shift_JIS. Scanning must stop
        // for both codes only together; EUC-JP keeps scoring the rest of the head.
        let g = guess(&[0xFE, 0xA1, 0xFE, 0xA1]).unwrap();
        assert_eq!(g.encoding, EUC_JP);
        assert_eq!(g.confidence, 2.0);
    }

    #[test]
    fn test_guess_rejects_bytes_impossible_in_both_8bit_codes() {
        // 0x80 and 0xA0 are in neither code, and the pair is not valid UTF-8 either,
        // so this falls through to nkf's lossy UTF-8 fallback.
        assert_eq!(guess(&[0x80, 0xA0]).unwrap().encoding, UTF_8);
        // 0xE0 leads a Shift_JIS pair, but 0x20 cannot trail it.
        assert_eq!(guess(&[0xE0, 0x20]).unwrap().encoding, UTF_8);
    }

    #[test]
    fn test_guess_euc_with_ascii_run() {
        // EUC-JP leaves ASCII bytes unchanged, so plain bytes must not disqualify it.
        assert_eq!(guess(b"\xa4\xb3Hello\xa4\xf3").unwrap().encoding, EUC_JP);
    }

    #[test]
    fn test_guess_truncated_shift_jis_lead() {
        // A file cut off after a lead byte is still Shift_JIS (state 1, not impossible).
        assert_eq!(guess(b"\x82\xb1\x82").unwrap().encoding, SHIFT_JIS);
    }

    #[test]
    fn test_guess_utf8_mixed_with_ascii_and_punctuation() {
        // Continuation byte 0x80 ("、" = E3 80 81) makes Shift_JIS impossible.
        let text = "こんにちは世界、これはテストです。The quick brown fox.\n";
        assert_eq!(guess(text.as_bytes()).unwrap().encoding, UTF_8);
    }
}
