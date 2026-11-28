use crate::encoding::get_encoding_from_name as get_encoding_from_name_lib;
use crate::NkfError; // Args is resolved via crate::Args directly in from_args
use encoding_rs::Encoding;
use std::path::PathBuf; // Assuming NkfError will have a variant for invalid encoding names

#[derive(Debug)]
pub struct Config {
    pub from_encoding: Option<&'static Encoding>,
    pub to_encoding: &'static Encoding, // Output encoding, defaults to UTF-8 if not specified.
    pub test_error: bool,
    pub guess: bool,

    pub output_path: Option<PathBuf>,
    pub files: Vec<PathBuf>, // Renamed to 'files' for consistency with Args and lib.rs usage
                             // pub in_place: Option<Option<String>>, // For later tasks
                             // Add other fields as per detailed specification and future tasks
}

impl Config {
    pub fn from_args(args: crate::Args) -> Result<Self, NkfError> {
        // Use crate::Args to be explicit
        let to_encoding_name = args.to_encoding.unwrap_or_else(|| "utf-8".to_string());
        let to_encoding = get_encoding_from_name_lib(&to_encoding_name)
            .ok_or(NkfError::InvalidEncodingName(to_encoding_name))?;

        let from_encoding = match args.from_encoding {
            Some(ref name_string) => {
                let enc = get_encoding_from_name_lib(name_string.as_str())
                    .ok_or(NkfError::InvalidEncodingName(name_string.clone()))?;
                Some(enc)
            }
            None => None, // Input encoding not specified; will be handled by auto-detection or other logic later.
        };

        Ok(Config {
            from_encoding,
            to_encoding,
            output_path: args.output_path,
            files: args.files,
            test_error: args.test_error,
            guess: args.guess,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Args;
    use encoding_rs::{SHIFT_JIS, UTF_8};
    use std::path::PathBuf;

    #[test]
    fn test_from_args_defaults() {
        let args = Args {
            test_error: false,
            to_encoding: None,
            from_encoding: None,
            output_path: None,
            files: vec![],
            guess: false,
        };
        let config = Config::from_args(args).unwrap();
        assert_eq!(config.to_encoding.name(), UTF_8.name());
        assert!(config.from_encoding.is_none());
        assert!(!config.test_error);
        assert!(!config.guess);
    }

    #[test]
    fn test_from_args_with_encodings() {
        let args = Args {
            test_error: false,
            to_encoding: Some("sjis".to_string()),
            from_encoding: Some("utf-8".to_string()),
            output_path: None,
            files: vec![],
            guess: true,
        };
        let config = Config::from_args(args).unwrap();
        assert_eq!(config.to_encoding.name(), SHIFT_JIS.name());
        assert_eq!(config.from_encoding.unwrap().name(), UTF_8.name());
        assert!(config.guess);
    }

    #[test]
    fn test_from_args_with_files() {
        let args = Args {
            test_error: false,
            to_encoding: None,
            from_encoding: None,
            output_path: Some(PathBuf::from("output.txt")),
            files: vec![PathBuf::from("input.txt")],
            guess: false,
        };
        let config = Config::from_args(args).unwrap();
        assert_eq!(config.output_path, Some(PathBuf::from("output.txt")));
        assert_eq!(config.files, vec![PathBuf::from("input.txt")]);
    }

    #[test]
    fn test_from_args_invalid_to_encoding() {
        let args = Args {
            test_error: false,
            to_encoding: Some("invalid-encoding".to_string()),
            from_encoding: None,
            output_path: None,
            files: vec![],
            guess: false,
        };
        let result = Config::from_args(args);
        assert!(matches!(result, Err(NkfError::InvalidEncodingName(_))));
    }

    #[test]
    fn test_from_args_invalid_from_encoding() {
        let args = Args {
            test_error: false,
            to_encoding: None,
            from_encoding: Some("invalid-encoding".to_string()),
            output_path: None,
            files: vec![],
            guess: false,
        };
        let result = Config::from_args(args);
        assert!(matches!(result, Err(NkfError::InvalidEncodingName(_))));
    }
}
