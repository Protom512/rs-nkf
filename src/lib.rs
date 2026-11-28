pub mod config;
pub mod error;
pub mod encoding;
pub mod guess;
use crate::config::Config; // Use Config directly
use crate::guess::guess;
use clap::Parser;
pub use error::NkfError;
use std::fs;
use std::borrow::Cow;
use std::path::PathBuf;
use std::io::{self, Read, Write}; // Added Read for future stdin, Write for stdout/file

// This is the library crate for rsnkf.
// The main logic will be implemented here, callable from main.rs.

/// A modern, safe, and fast nkf implementation in Rust.
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
pub struct Args {
    /// Flag to trigger a test error for demonstration purposes.
    #[arg(long)]
    pub test_error: bool,

    /// Specify output encoding (e.g., utf8, sjis, eucjp)
    #[arg(long = "to", value_name = "ENCODING")]
    pub to_encoding: Option<String>,

    /// Specify input encoding (e.g., utf8, sjis, eucjp)
    #[arg(long = "from", value_name = "ENCODING")]
    pub from_encoding: Option<String>,

    /// Output to <FILE> instead of stdout
    #[arg(short = 'O', long = "output", value_name = "FILE")]
    pub output_path: Option<PathBuf>,

      /// Input files to process (stdin if not specified or '-')
    pub files: Vec<PathBuf>,

    /// Guess the input encoding and print it
    #[arg(short = 'g', long = "guess")]
    pub guess: bool,
}

// Renamed from placeholder_function and made private, as it's an internal helper.
fn trigger_internal_error(should_error: bool) -> Result<(), NkfError> {
    if should_error {
        Err(NkfError::Generic(
            "This is a test error triggered from lib.rs via config".to_string(),
        ))
    } else {
        Ok(())
    }
}

/// Processes the input based on the provided configuration.
/// This is the main entry point for the library's functionality.
pub fn process(config: &Config) -> Result<(), NkfError> {
    // Use the test_error flag from the config to potentially trigger an error.
    if config.test_error {
        // If test_error is true, trigger the error and return immediately.
        return trigger_internal_error(true);
    }

    let mut input_data_list: Vec<(Option<PathBuf>, Vec<u8>)> = Vec::new();

    if config.files.is_empty() {
        // No input files specified, read from stdin
        let mut buffer = Vec::new();
        io::stdin().read_to_end(&mut buffer)?;
        if !buffer.is_empty() {
            input_data_list.push((None, buffer));
        }
    } else {
        for file_path in &config.files {
            let content_bytes = fs::read(file_path)?;
            input_data_list.push((Some(file_path.clone()), content_bytes));
        }
    }

    if input_data_list.is_empty() {
        // No input from files or stdin
        if config.output_path.is_none() { // Only print to stdout if not writing to a file
            println!("No input data to process.");
        }
        return Ok(()); // Nothing to process
    }

    if config.guess {
        for (path, bytes) in input_data_list {
            let result = guess(&bytes);
            let path_str = path.map_or_else(|| "stdin".to_string(), |p| p.to_string_lossy().to_string());
            match result {
                Some(guess_result) => {
                    println!("{}: {} (Confidence: {:.2})", path_str, guess_result.encoding.name(), guess_result.confidence);
                }
                None => {
                    println!("{}: Could not determine encoding.", path_str);
                }
            }
        }
        return Ok(());
    }

    // Note: If multiple input files are specified with a single output_path,
    // this loop will overwrite the output_path with the content of each file sequentially.
    // The final content of output_path will be from the last processed input data.
    // This behavior might need adjustment based on `nkf`'s actual behavior for -O with multiple inputs.
    for (_path, content_bytes) in input_data_list {
        // The 'content_bytes' variable from the outer loop already holds the data
        // from a single file or from stdin.

        let decoded_string: Cow<str>;

        if let Some(from_enc) = config.from_encoding {
            let (cow_str, _used_encoding, had_errors) = from_enc.decode(&content_bytes);
            decoded_string = cow_str;
            if had_errors {
                log::warn!(
                    "Decoding from '{}' encountered errors. Invalid sequences might have been replaced.",
                    from_enc.name()
                );
            }
        } else {
            // If from_encoding is not specified, try decoding as UTF-8.
            // This is a placeholder for future auto-detection logic.
            // nkf's default behavior is often to guess or assume a common encoding.
            let (cow_str, _used_encoding, had_errors) = encoding_rs::UTF_8.decode(&content_bytes);
            decoded_string = cow_str;
            if had_errors {
                log::warn!(
                    "Input encoding not specified. Tried decoding as UTF-8 and encountered errors. Invalid sequences might have been replaced."
                );
            }
        }

        // Encode the (potentially modified) string to the target encoding
        let (encoded_bytes_cow, _used_to_encoding, encoding_had_errors) = config.to_encoding.encode(&decoded_string);

        if encoding_had_errors {
            return Err(NkfError::Encoding(format!(
                "Failed to encode to '{}'. Input might contain characters not representable in the target encoding.",
                config.to_encoding.name()
            )));
        }

        let processed_bytes = encoded_bytes_cow.into_owned();

        if let Some(output_path) = &config.output_path {
            fs::write(output_path, &processed_bytes)?;
        } else {
            match io::stdout().write_all(&processed_bytes) {
                Ok(_) => (),
                Err(e) => {
                    // Check for the specific Windows console error for non-UTF-8 output
                    if cfg!(windows) && e.kind() == std::io::ErrorKind::Other {
                        // The error message from Windows is somewhat generic,
                        // so we check if it's likely the console encoding issue.
                        // A more robust check might involve looking at the OS error code if possible.
                        return Err(NkfError::ConsoleWriteError {
                            output_encoding: config.to_encoding.name().to_string(),
                            original_error: e.to_string(),
                        });
                    }
                    // For other I/O errors, or non-Windows, propagate as a generic I/O error
                    return Err(NkfError::Io(e));
                }
            }
            io::stdout().flush()?;
        }
    }
    Ok(()) // process function successfully completed
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use tempfile::tempdir;
    use encoding_rs::{SHIFT_JIS, UTF_8};

    #[test]
    fn test_process_file_to_file_sjis_to_utf8() {
        let dir = tempdir().unwrap();
        let input_path = dir.path().join("input.txt");
        let output_path = dir.path().join("output.txt");

        // Create a Shift_JIS file
        let sjis_bytes = b"\x82\xb1\x82\xf1\x82\xc9\x82\xbf\x82\xcd\x90\xa2\x8a\xe6"; // "こんにちは世界"
        fs::write(&input_path, sjis_bytes).unwrap();

        let config = Config {
            from_encoding: Some(SHIFT_JIS),
            to_encoding: UTF_8,
            output_path: Some(output_path.clone()),
            files: vec![input_path.clone()],
            test_error: false,
        };

        process(&config).unwrap();

        let output_bytes = fs::read(&output_path).unwrap();
        assert_eq!(output_bytes, b"\xe3\x81\x93\xe3\x82\x93\xe3\x81\xab\xe3\x81\xa1\xe3\x81\xaf\xe4\xb8\x96\xe7\x95\x8c"); // "こんにちは世界" in UTF-8
    }
}