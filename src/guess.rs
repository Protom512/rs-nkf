//! Encoding guessing logic.
use encoding_rs::{Encoding, EUC_JP, ISO_2022_JP, SHIFT_JIS, UTF_8};

/// Represents the result of an encoding guess.
#[derive(Debug, PartialEq, Clone)]
pub struct GuessResult {
    /// The detected encoding.
    pub encoding: &'static Encoding,
    /// A confidence score. A higher score means higher confidence.
    pub confidence: f64,
}

/// Guesses the encoding of a byte slice.
///
/// This function analyzes the byte patterns in the input data to guess which
/// character encoding is most likely being used. It's inspired by the logic
/// from the original `nkf`.
///
/// # Arguments
///
/// * `bytes` - A byte slice to analyze.
///
/// # Returns
///
/// An `Option<GuessResult>` containing the most likely encoding and a confidence score.
/// Returns `None` if the input is empty or no encoding could be confidently determined.
pub fn guess(bytes: &[u8]) -> Option<GuessResult> {
    if bytes.is_empty() {
        return None;
    }

    let mut scores = [
        (SHIFT_JIS, 0.0),
        (EUC_JP, 0.0),
        (ISO_2022_JP, 0.0),
        (UTF_8, 0.0),
    ];

    // UTF-8 is often a good default, give it a slight initial boost.
    scores[3].1 = 0.1;

    for window in bytes.windows(2) {
        let c1 = window[0];
        let c2 = window[1];

        // Score Shift_JIS
        if ((0x81..=0x9F).contains(&c1) || (0xE0..=0xFC).contains(&c1))
            && ((0x40..=0x7E).contains(&c2) || (0x80..=0xFC).contains(&c2))
        {
            scores[0].1 += 1.0;
        }

        // Score EUC-JP
        if (0xA1..=0xFE).contains(&c1) && (0xA1..=0xFE).contains(&c2) {
            scores[1].1 += 1.0;
        }
        // EUC-JP half-width katakana (SS2)
        if c1 == 0x8E && (0xA1..=0xDF).contains(&c2) {
            scores[1].1 += 1.0;
        }
    }

    // Score ISO-2022-JP (JIS) by looking for escape sequences
    if bytes.windows(3).any(|w| w == b"\x1B$B") {
        // JIS X 0208-1983
        scores[2].1 += 10.0; // High confidence
    }
    if bytes.windows(3).any(|w| w == b"\x1B(J") {
        // ASCII
        scores[2].1 += 1.0;
    }

    // Score UTF-8: strict full-input validation.
    // shortcut: whole-buffer check; upgrade to streaming when process() streams large files (task 10.1).
    match std::str::from_utf8(bytes) {
        Ok(s) => scores[3].1 += s.chars().count() as f64,
        Err(_) => scores[3].1 -= 2.0,
    }

    // SJIS and EUC-JP byte pairs overlap in 0xA1-0xFE. Break the tie by decoding the
    // whole input as both: a wrong decode yields replacement characters (U+FFFD).
    if scores[0].1 > 0.0 && scores[1].1 > 0.0 {
        for (idx, enc) in [(0, SHIFT_JIS), (1, EUC_JP)] {
            let (text, _, _) = enc.decode(bytes);
            scores[idx].1 += text.chars().count() as f64 - text.matches('\u{FFFD}').count() as f64;
        }
    }

    // A valid UTF-8 sequence never continues with ASCII, so a trailing [0x40-0x7E] byte
    // (e.g. SJIS "世界" = 90A2 8AE6) rules out UTF-8 entirely.
    let ascii_tail_after_lead = bytes.windows(2).any(|w| {
        ((0x81..=0x9F).contains(&w[0]) || (0xE0..=0xFC).contains(&w[0]))
            && (0x40..=0x7E).contains(&w[1])
    });
    if ascii_tail_after_lead {
        scores[3].1 = -2.0;
    }

    // Valid UTF-8 wins over SJIS/EUC-JP pattern scores: those byte pairs are merely
    // possible UTF-8 continuation bytes, while a full UTF-8 validation is definitive.
    if std::str::from_utf8(bytes).is_ok() {
        scores[0].1 = 0.0;
        scores[1].1 = 0.0;
    }

    // ISO-2022-JP is unambiguously identified by its escape sequences; UTF-8 never contains ESC.
    if scores[2].1 > 0.0 {
        scores[3].1 = 0.0;
    }

    // Find the encoding with the highest score
    scores
        .iter()
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(encoding, score)| GuessResult {
            encoding,
            confidence: *score,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_guess_sjis() {
        // "こんにちは世界" in Shift_JIS
        let sjis_bytes = b"\x82\xb1\x82\xf1\x82\xc9\x82\xbf\x82\xcd\x90\xa2\x8a\xe6";
        let result = guess(sjis_bytes).unwrap();
        assert_eq!(result.encoding, SHIFT_JIS);
    }

    #[test]
    fn test_guess_euc_jp() {
        // "こんにちは世界" in EUC-JP
        let eucjp_bytes = b"\xa4\xb3\xa4\xf3\xa4\xcb\xa4\xc1\xa4\xcf\xc0\xa4\xb3\xa6";
        let result = guess(eucjp_bytes).unwrap();
        assert_eq!(result.encoding, EUC_JP);
    }

    #[test]
    fn test_guess_utf8() {
        // "こんにちは世界" in UTF-8
        let utf8_bytes = "こんにちは世界".as_bytes();
        let result = guess(utf8_bytes).unwrap();
        assert_eq!(result.encoding, UTF_8);
    }

    #[test]
    fn test_guess_iso2022jp() {
        // "日本語" in ISO-2022-JP (JIS X 0208: F|K\\8l)
        let iso2022jp_bytes = b"\x1b$BF|K\\8l\x1b(B";
        let result = guess(iso2022jp_bytes).unwrap();
        assert_eq!(result.encoding, ISO_2022_JP);
    }

    #[test]
    fn test_guess_ascii() {
        let ascii_bytes = b"Hello, world!";
        let result = guess(ascii_bytes).unwrap();
        // Should default to UTF-8 for plain ASCII
        assert_eq!(result.encoding, UTF_8);
    }

    #[test]
    fn test_guess_empty_input() {
        assert!(guess(&[]).is_none());
    }
}
