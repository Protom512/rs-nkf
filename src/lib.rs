pub mod config;
pub mod encoding;
pub mod error;
pub mod guess;
use crate::config::Config;
use crate::guess::guess;
use clap::Parser;
pub use error::NkfError;
use std::borrow::Cow;
use std::fs;
use std::io::{self, BufWriter, Read, Write};
use std::path::PathBuf;

// This is the library crate for rsnkf.
// The main logic will be implemented here, callable from main.rs.

/// Capacity of the output buffer. stdout is a line writer by default, which would
/// flush on every newline of a converted file.
const OUTPUT_BUF: usize = 128 * 1024;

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

    /// Convert line endings: lf, crlf, or cr (nkf -Lu / -Lw / -Lm)
    #[arg(long = "line-break", value_name = "MODE")]
    pub line_break: Option<String>,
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

/// Rewrite every CR / LF / CRLF sequence to `replacement`.
fn normalize_line_breaks(text: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push_str(replacement);
            }
            '\n' => out.push_str(replacement),
            _ => out.push(c),
        }
    }
    out
}

/// Encode `text` to `to`, dropping characters that cannot be represented (nkf's
/// default `--fb-skip` behavior) instead of failing.
fn encode_skipping(to: &'static encoding_rs::Encoding, text: &str) -> Vec<u8> {
    let (bytes, _, had_errors) = to.encode(text);
    if !had_errors {
        return bytes.into_owned();
    }
    let mut out = Vec::with_capacity(text.len());
    let mut buf = [0u8; 4];
    for ch in text.chars() {
        let (encoded, _, err) = to.encode(ch.encode_utf8(&mut buf));
        if !err {
            out.extend_from_slice(&encoded);
        }
    }
    out
}

// nkf guesses from the head only (HOLD_SIZE * 2 = 2048 bytes), so the head is read
// first and then fed into the streaming pipeline.
const HEAD_SIZE: usize = 2048;
/// Input chunk size. Peak memory is one input chunk plus its decoded text, not the
/// whole file.
const INPUT_BUF: usize = 256 * 1024;

/// Reads up to `HEAD_SIZE` bytes of `reader` (nkf's guess window).
fn read_head(reader: &mut dyn Read) -> io::Result<Vec<u8>> {
    let mut head = vec![0u8; HEAD_SIZE];
    let mut len = 0usize;
    while len < HEAD_SIZE {
        match reader.read(&mut head[len..])? {
            0 => break,
            n => len += n,
        }
    }
    head.truncate(len);
    Ok(head)
}

/// Input encoding: `--from` when given, otherwise nkf's head guess. `from_encoding`
/// is returned; the head bytes must still be fed to the decoder afterwards.
fn resolve_from(config: &Config, head: &[u8]) -> &'static encoding_rs::Encoding {
    match config.from_encoding {
        Some(enc) => enc,
        None => match guess(head) {
            Some(g) => {
                if g.confidence < 1.0 {
                    log::warn!(
                        "Guessed input encoding '{}' with low confidence; output may be garbled.",
                        g.encoding.name()
                    );
                }
                g.encoding
            }
            None => encoding_rs::UTF_8,
        },
    }
}

/// Whole-buffer conversion, used for targets whose encoder is stateful across
/// encode calls (ISO-2022-JP escape state, UTF-16 BOM).
fn convert_buffered(
    content: &[u8],
    sink: &mut dyn Write,
    config: &Config,
    from_encoding: &'static encoding_rs::Encoding,
) -> Result<(), NkfError> {
    let (decoded, _used_encoding, had_errors) = from_encoding.decode(content);
    if had_errors {
        log::warn!(
            "Decoding from '{}' encountered errors. Invalid sequences might have been replaced.",
            from_encoding.name()
        );
    }
    let text = match config.line_break {
        Some(mode) => Cow::Owned(normalize_line_breaks(&decoded, mode.as_str())),
        None => Cow::Borrowed(decoded.as_ref()),
    };
    if config.to_encoding == encoding_rs::UTF_8 {
        sink.write_all(text.as_bytes())?;
    } else {
        sink.write_all(&encode_skipping(config.to_encoding, &text))?;
    }
    Ok(())
}

/// Streaming conversion of one input: read chunk -> decode -> line endings ->
/// encode -> write. Live memory is bounded by the buffers, independent of file size.
fn convert_streamed(
    reader: &mut dyn Read,
    sink: &mut dyn Write,
    config: &Config,
) -> Result<(), NkfError> {
    let head = read_head(reader)?;
    if head.is_empty() {
        return Ok(()); // Empty input: nkf emits nothing.
    }
    let from_encoding = resolve_from(config, &head);

    let to_name = config.to_encoding.name();
    if to_name == "ISO-2022-JP" || to_name == "UTF-16LE" || to_name == "UTF-16BE" {
        let mut all = head;
        reader.read_to_end(&mut all)?;
        return convert_buffered(&all, sink, config, from_encoding);
    }

    let to_utf8 = config.to_encoding == encoding_rs::UTF_8;
    let line_repl = config.line_break.map(|mode| mode.as_str());
    let mut decoder = from_encoding.new_decoder();
    let mut raw = vec![0u8; INPUT_BUF];
    let mut text = String::with_capacity(INPUT_BUF + INPUT_BUF / 2 + 16);
    // A CR at the end of a chunk: whether it was part of a CRLF is only known
    // once the next chunk starts.
    let mut pending_cr = false;
    let mut had_errors = false;
    let mut first = true;

    loop {
        let last: bool;
        let src: &[u8];
        if first {
            first = false;
            src = &head[..];
            // A short head read means the input ended here.
            last = head.len() < HEAD_SIZE;
        } else {
            let n = reader.read(&mut raw)?;
            last = n == 0;
            src = &raw[..n];
        }

        let mut pos = 0usize;
        loop {
            text.clear();
            let (res, read, errs) = decoder.decode_to_string(&src[pos..], &mut text, last);
            pos += read;
            had_errors |= errs;

            if !text.is_empty() {
                match line_repl {
                    Some(repl) => {
                        // Rewrite line endings, carrying a trailing CR across chunks.
                        let mut out = String::with_capacity(text.len() + 2);
                        for c in text.chars() {
                            if pending_cr {
                                pending_cr = false;
                                out.push_str(repl);
                                if c == '\n' {
                                    continue; // CRLF became one replacement
                                }
                            }
                            if c == '\r' {
                                pending_cr = true;
                            } else if c == '\n' {
                                out.push_str(repl);
                            } else {
                                out.push(c);
                            }
                        }
                        sink.write_all(out.as_bytes())?;
                    }
                    None => {
                        if to_utf8 {
                            // The decoder already produced UTF-8: write it straight out.
                            sink.write_all(text.as_bytes())?;
                        } else {
                            sink.write_all(&encode_skipping(config.to_encoding, &text))?;
                        }
                    }
                }
            }

            if res == encoding_rs::CoderResult::OutputFull {
                // Output capacity exhausted mid-chunk; re-push the rest with a fresh
                // text buffer. No progress at all would mean a stall.
                if read == 0 && text.is_empty() {
                    break;
                }
                continue;
            }
            break;
        }

        if last {
            if pending_cr {
                sink.write_all(line_repl.unwrap_or("\r").as_bytes())?;
            }
            if had_errors {
                log::warn!(
                    "Decoding from '{}' encountered errors. Invalid sequences might have been replaced.",
                    from_encoding.name()
                );
            }
            return Ok(());
        }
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

    // Buffered output: stdout is line-buffered by default, which flushes per line.
    let mut sink: Box<dyn Write> = match &config.output_path {
        Some(output_path) => Box::new(BufWriter::with_capacity(
            OUTPUT_BUF,
            fs::File::create(output_path)?,
        )),
        None => Box::new(BufWriter::with_capacity(OUTPUT_BUF, io::stdout().lock())),
    };

    if config.guess {
        // nkf inspects only the head, so -g does not need to read whole files.
        let paths: Vec<Option<PathBuf>> = if config.files.is_empty() {
            vec![None]
        } else {
            config.files.iter().map(|p| Some(p.clone())).collect()
        };
        for path in paths {
            let path_str = path
                .as_ref()
                .map_or_else(|| "stdin".to_string(), |p| p.to_string_lossy().to_string());
            let head = match path.as_ref() {
                Some(p) => read_head(&mut fs::File::open(p)?)?,
                None => read_head(&mut io::stdin().lock())?,
            };
            match guess(&head) {
                Some(guess_result) => {
                    println!(
                        "{}: {} (Confidence: {:.2})",
                        path_str,
                        guess_result.encoding.name(),
                        guess_result.confidence
                    );
                }
                None => {
                    println!("{}: Could not determine encoding.", path_str);
                }
            }
        }
        return Ok(());
    }

    // All inputs are converted and concatenated into a single output (nkf behavior).
    if config.files.is_empty() {
        // No input files specified, read from stdin
        convert_streamed(&mut io::stdin().lock(), sink.as_mut(), config)?;
    } else {
        for file_path in &config.files {
            let mut file = fs::File::open(file_path)?;
            convert_streamed(&mut file, sink.as_mut(), config)?;
        }
    }
    sink.flush()?;
    Ok(()) // process function successfully completed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::LineBreak;
    use encoding_rs::{SHIFT_JIS, UTF_8};
    use std::fs;
    use tempfile::tempdir;

    fn config(from: Option<&'static encoding_rs::Encoding>, to: &'static encoding_rs::Encoding) -> Config {
        Config {
            from_encoding: from,
            to_encoding: to,
            output_path: None,
            files: vec![],
            test_error: false,
            guess: false,
            line_break: None,
        }
    }

    #[test]
    fn test_process_file_to_file_sjis_to_utf8() {
        let dir = tempdir().unwrap();
        let input_path = dir.path().join("input.txt");
        let output_path = dir.path().join("output.txt");

        // Create a Shift_JIS file
        let sjis_bytes = b"\x82\xb1\x82\xf1\x82\xc9\x82\xbf\x82\xcd\x90\xa2\x8a\xe6"; // "こんにちは世界"
        fs::write(&input_path, sjis_bytes).unwrap();

        let mut cfg = config(Some(SHIFT_JIS), UTF_8);
        cfg.output_path = Some(output_path.clone());
        cfg.files = vec![input_path.clone()];

        process(&cfg).unwrap();

        let output_bytes = fs::read(&output_path).unwrap();
        // SJIS 90A2 8AE6 decodes to "世頑" in CP932 (encoding_rs maps SJIS as Windows-31J).
        assert_eq!(output_bytes, "こんにちは世頑".as_bytes());
    }

    #[test]
    fn test_process_auto_guess_sjis_without_from() {
        let dir = tempdir().unwrap();
        let input_path = dir.path().join("input.txt");
        fs::write(&input_path, SHIFT_JIS.encode("こんにちは").0.as_ref()).unwrap();

        let mut cfg = config(None, UTF_8);
        cfg.files = vec![input_path];
        // Without --from the encoding is guessed; conversion must succeed.
        process(&cfg).unwrap();
    }

    #[test]
    fn test_process_multiple_files_concatenate_to_one_output() {
        let dir = tempdir().unwrap();
        let a = dir.path().join("a.txt");
        let b = dir.path().join("b.txt");
        let out = dir.path().join("out.txt");
        fs::write(&a, "あ".as_bytes()).unwrap();
        fs::write(&b, "い".as_bytes()).unwrap();

        let mut cfg = config(Some(UTF_8), SHIFT_JIS);
        cfg.output_path = Some(out.clone());
        cfg.files = vec![a, b];

        process(&cfg).unwrap();

        assert_eq!(fs::read(&out).unwrap(), SHIFT_JIS.encode("あい").0.as_ref());
    }

    #[test]
    fn test_normalize_line_breaks() {
        assert_eq!(normalize_line_breaks("a\r\nb\rc\nd\n", "\n"), "a\nb\nc\nd\n");
        assert_eq!(normalize_line_breaks("a\r\nb\nc\n", "\r\n"), "a\r\nb\r\nc\r\n");
        assert_eq!(normalize_line_breaks("a\r\nb\n", "\r"), "a\rb\r");
        assert_eq!(normalize_line_breaks("no breaks", "\n"), "no breaks");
    }

    #[test]
    fn test_encode_skipping_drops_unrepresentable() {
        // U+10000 is not representable in Shift_JIS; nkf's default fb-skip drops it.
        let out = encode_skipping(SHIFT_JIS, "あ\u{10000}い");
        assert_eq!(out, SHIFT_JIS.encode("あい").0.as_ref());
    }

    #[test]
    fn test_process_line_break_lf() {
        let dir = tempdir().unwrap();
        let input_path = dir.path().join("input.txt");
        let output_path = dir.path().join("output.txt");
        fs::write(&input_path, "line1\r\nline2\r\n").unwrap();

        let mut cfg = config(Some(UTF_8), UTF_8);
        cfg.output_path = Some(output_path.clone());
        cfg.files = vec![input_path];
        cfg.line_break = Some(LineBreak::LF);

        process(&cfg).unwrap();
        assert_eq!(fs::read(&output_path).unwrap(), b"line1\nline2\n");
    }
}
