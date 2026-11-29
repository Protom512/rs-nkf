use encoding_rs::{
    Encoding,
    EUC_JP,
    ISO_2022_JP,
    SHIFT_JIS, // "sjis", "cp932"などに対応（Windows-31Jの代わり）
    UTF_16BE,
    UTF_16LE,
    UTF_8,        // ASCIIの代わり
    WINDOWS_1252, // Latin-1（ISO-8859-1の代わり）
};

// Note: encoding_rs::SHIFT_JIS is typically Windows-31J/CP932 by default,
// unless the `strict-sjis` cargo feature is enabled for the encoding_rs crate.

/// Maps an encoding name string to an `encoding_rs::Encoding` static reference.
///
/// The matching is case-insensitive and ignores hyphens and underscores.
///
/// # Arguments
/// * `name` - The string name of the encoding (e.g., "utf8", "sjis", "euc-jp").
///
/// # Returns
/// `Some(&'static Encoding)` if a mapping is found, otherwise `None`.
pub fn get_encoding_from_name(name: &str) -> Option<&'static Encoding> {
    // Normalize the input name: lowercase, remove hyphens and underscores.
    let normalized_name = name.to_lowercase().replace(['-', '_'], "");

    match normalized_name.as_str() {
        "utf8" | "utf8bom" => Some(UTF_8),
        "sjis" | "shiftjis" | "windows31j" | "cp932" | "mskanji" => Some(SHIFT_JIS),
        "eucjp" | "euc" | "eucjpms" | "cp51932" => Some(EUC_JP),
        "jis" | "iso2022jp" => Some(ISO_2022_JP),
        "utf16be" | "utf16" => Some(UTF_16BE), // Default "utf16" to Big Endian
        "utf16le" => Some(UTF_16LE),
        // UTF-32 is not directly supported by encoding_rs. This needs to be handled separately if required.
        // "utf32be" | "utf32" => None,
        // "utf32le" => None,
        "usascii" | "ascii" => Some(UTF_8), // ASCII is a subset of UTF-8
        "iso88591" | "latin1" => Some(WINDOWS_1252),
        // For cases where strict SHIFT_JIS (JIS X 0208) is needed, distinct from CP932.
        "shiftjis0208" => Some(SHIFT_JIS),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_encoding_from_name_main_encodings() {
        assert_eq!(get_encoding_from_name("utf8").unwrap().name(), UTF_8.name());
        assert_eq!(
            get_encoding_from_name("UTF-8").unwrap().name(),
            UTF_8.name()
        );
        assert_eq!(
            get_encoding_from_name("sjis").unwrap().name(),
            SHIFT_JIS.name()
        );
        assert_eq!(
            get_encoding_from_name("Shift_JIS").unwrap().name(),
            SHIFT_JIS.name()
        );
        assert_eq!(
            get_encoding_from_name("cp932").unwrap().name(),
            SHIFT_JIS.name()
        );
        assert_eq!(
            get_encoding_from_name("eucjp").unwrap().name(),
            EUC_JP.name()
        );
        assert_eq!(
            get_encoding_from_name("EUC-JP").unwrap().name(),
            EUC_JP.name()
        );
        assert_eq!(
            get_encoding_from_name("jis").unwrap().name(),
            ISO_2022_JP.name()
        );
        assert_eq!(
            get_encoding_from_name("iso-2022-jp").unwrap().name(),
            ISO_2022_JP.name()
        );
        assert_eq!(
            get_encoding_from_name("utf16be").unwrap().name(),
            UTF_16BE.name()
        );
        assert_eq!(
            get_encoding_from_name("utf16le").unwrap().name(),
            UTF_16LE.name()
        );
        assert_eq!(
            get_encoding_from_name("utf16").unwrap().name(),
            UTF_16BE.name()
        ); // Default
        assert_eq!(
            get_encoding_from_name("ascii").unwrap().name(),
            UTF_8.name()
        );
        assert_eq!(
            get_encoding_from_name("latin1").unwrap().name(),
            WINDOWS_1252.name()
        );
    }

    #[test]
    fn test_get_encoding_from_name_aliases_and_normalization() {
        assert_eq!(
            get_encoding_from_name("UTF_8").unwrap().name(),
            UTF_8.name()
        );
        assert_eq!(
            get_encoding_from_name("shift-jis").unwrap().name(),
            SHIFT_JIS.name()
        );
        assert_eq!(
            get_encoding_from_name("euc_jp").unwrap().name(),
            EUC_JP.name()
        );
        assert_eq!(
            get_encoding_from_name("mskanji").unwrap().name(),
            SHIFT_JIS.name()
        );
        assert_eq!(
            get_encoding_from_name("US-ASCII").unwrap().name(),
            UTF_8.name()
        );
        assert_eq!(
            get_encoding_from_name("iso8859-1").unwrap().name(),
            WINDOWS_1252.name()
        );
    }

    #[test]
    fn test_get_encoding_from_name_shift_jis_0208() {
        // nkf's `--shift-jis-0208` style name maps to the same Windows-31J codec.
        assert_eq!(
            get_encoding_from_name("shiftjis0208").unwrap().name(),
            SHIFT_JIS.name()
        );
        assert_eq!(
            get_encoding_from_name("Shift-JIS-0208").unwrap().name(),
            SHIFT_JIS.name()
        );
    }

    #[test]
    fn test_get_encoding_from_name_unknown() {
        assert!(get_encoding_from_name("unknown-encoding").is_none());
        assert!(get_encoding_from_name("utf32").is_none()); // UTF-32 not in encoding_rs
    }
}
