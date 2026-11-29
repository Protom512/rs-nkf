pub mod config;
pub mod encoding;
pub mod error;
pub mod guess;
use crate::config::Config;
use crate::guess::guess;
pub use error::NkfError;
use std::ffi::OsStr;
use std::process::exit;
use std::borrow::Cow;
use std::fs;
use std::io::{self, BufWriter, Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};

// This is the library crate for rsnkf.
// The main logic will be implemented here, callable from main.rs.

/// Capacity of the output buffer. stdout is a line writer by default, which would
/// flush on every newline of a converted file.
const OUTPUT_BUF: usize = 131_072; // 128 KiB

/// A modern, safe, and fast nkf implementation in Rust.
#[derive(Debug)]
pub struct Args {
    /// Flag to trigger a test error for demonstration purposes.
    pub test_error: bool,

    /// Specify output encoding (e.g., utf8, sjis, eucjp)
    pub to_encoding: Option<String>,

    /// Specify input encoding (e.g., utf8, sjis, eucjp)
    pub from_encoding: Option<String>,

    /// Output to <FILE> instead of stdout
    pub output_path: Option<PathBuf>,

    /// Input files to process (stdin if not specified)
    pub files: Vec<PathBuf>,

    /// Guess the input encoding and print it
    pub guess: bool,

    /// Convert line endings: lf, crlf, or cr (nkf -Lu / -Lw / -Lm)
    pub line_break: Option<String>,
}

const USAGE: &str =
    "usage: rnkf [--to=ENC] [--from=ENC] [--line-break=lf|crlf|cr] [-O FILE] [-g] [FILE...]\n";

impl Args {
    /// Parses `argv` (program name included).
    ///
    /// Hand-rolled instead of clap: clap's derived command schema costs megabytes
    /// of mapped image and milliseconds of startup, a large share of a conversion
    /// run whose whole conversion cost is ~20 ms for 14 MB.
    pub fn parse_from<I>(argv: I) -> Result<Args, NkfError>
    where
        I: IntoIterator,
        I::Item: AsRef<OsStr>,
    {
        let mut args = Args {
            test_error: false,
            to_encoding: None,
            from_encoding: None,
            output_path: None,
            files: vec![],
            guess: false,
            line_break: None,
        };
        let mut it = argv.into_iter().skip(1);
        while let Some(raw) = it.next() {
            let arg = raw.as_ref().to_string_lossy().into_owned();
            // `--flag value` takes the next argument; `--flag=value` carries it inline.
            let mut next_value = |flag: &str| -> Result<String, NkfError> {
                match it.next() {
                    Some(v) => Ok(v.as_ref().to_string_lossy().into_owned()),
                    None => Err(NkfError::Generic(format!("{flag} requires a value"))),
                }
            };
            match arg.as_str() {
                "--test-error" => args.test_error = true,
                "--guess" | "-g" => args.guess = true,
                "--help" | "-h" => {
                    print!("{USAGE}");
                    exit(0);
                }
                "--version" | "-V" => {
                    println!("rnkf {}", env!("CARGO_PKG_VERSION"));
                    exit(0);
                }
                "--to" => args.to_encoding = Some(next_value("--to")?),
                "--from" => args.from_encoding = Some(next_value("--from")?),
                "--line-break" => args.line_break = Some(next_value("--line-break")?),
                "--output" => args.output_path = Some(PathBuf::from(next_value("--output")?)),
                _ if arg.starts_with("--to=") => args.to_encoding = Some(arg[5..].to_string()),
                _ if arg.starts_with("--from=") => {
                    args.from_encoding = Some(arg[7..].to_string())
                }
                _ if arg.starts_with("--line-break=") => {
                    args.line_break = Some(arg[13..].to_string())
                }
                _ if arg.starts_with("--output=") => {
                    args.output_path = Some(PathBuf::from(arg[9..].to_string()))
                }
                _ if arg.starts_with("-O") => {
                    let v = arg[2..].trim_start_matches('=');
                    if v.is_empty() {
                        args.output_path = Some(PathBuf::from(next_value("-O")?));
                    } else {
                        args.output_path = Some(PathBuf::from(v.to_string()));
                    }
                }
                _ if arg.starts_with('-') && arg != "-" => {
                    eprint!("error: unknown option '{arg}'\n{USAGE}");
                    return Err(NkfError::Generic(format!("unknown option '{arg}'")));
                }
                _ => args.files.push(PathBuf::from(arg)),
            }
        }
        Ok(args)
    }

    /// Parses the process arguments.
    pub fn parse() -> Result<Args, NkfError> {
        Self::parse_from(std::env::args_os())
    }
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
/// Encode `text` to `to`, dropping characters that cannot be represented (nkf's
/// default `--fb-skip`). The fast path encodes whole runs of representable text;
/// only characters the target cannot map are handled one by one. SJIS and EUC-JP
/// cover the CJK range the corpora use, so the slow path is rare.
fn encode_skipping(to: &'static encoding_rs::Encoding, text: &str) -> Vec<u8> {
    let (bytes, _, had_errors) = to.encode(text);
    if !had_errors {
        return bytes.into_owned();
    }
    let mut out = Vec::with_capacity(text.len());
    let mut encoder = to.new_encoder();
    let mut buf = [0u8; 4];
    let mut scratch = [0u8; 8];
    let mut run_start = 0usize;
    for (i, ch) in text.char_indices() {
        let utf8 = ch.encode_utf8(&mut buf);
        let (res, consumed, _) =
            encoder.encode_from_utf8_without_replacement(utf8, &mut scratch, true);
        if !matches!(res, encoding_rs::EncoderResult::InputEmpty) || consumed != utf8.len() {
            // Flush the representable run before this character, then drop it.
            out.extend_from_slice(&to.encode(&text[run_start..i]).0);
            run_start = i + ch.len_utf8();
        }
    }
    if run_start < text.len() {
        out.extend_from_slice(&to.encode(&text[run_start..]).0);
    }
    out
}

// nkf guesses from the head only (HOLD_SIZE * 2 = 2048 bytes), so the head is read
// first and then fed into the streaming pipeline.
const HEAD_SIZE: usize = 2048;
/// Input chunk size. Peak memory is one input chunk plus its decoded text, not the
/// whole file.
const INPUT_BUF: usize = 262_144; // 256 KiB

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

/// One input chunk plus the end-of-input flag.
struct Chunk {
    data: Vec<u8>,
    last: bool,
}

/// Chunk producer running on a background thread, so the kernel copy of the next
/// chunk overlaps decode+write of the current one. Buffers circulate between the
/// threads, so memory stays bounded at a couple of chunks regardless of file size.
struct ChunkReader {
    rx: Receiver<io::Result<Chunk>>,
    free_tx: SyncSender<Vec<u8>>,
}

fn spawn_chunk_reader(mut reader: Box<dyn Read + Send>) -> ChunkReader {
    // One chunk in flight to the consumer plus one waiting to be filled: the reader
    // always has a buffer, so reading overlaps conversion. Two buffers circulate.
    let (data_tx, rx) = sync_channel::<io::Result<Chunk>>(1);
    let (free_tx, free_rx) = sync_channel::<Vec<u8>>(2);
    free_tx.send(vec![0u8; INPUT_BUF]).ok();
    free_tx.send(vec![0u8; INPUT_BUF]).ok();
    // Small stack: the thread only loops on read().
    let _ = std::thread::Builder::new().stack_size(65_536).spawn(move || { // 64 KiB
        loop {
            let mut data = match free_rx.recv() {
                Ok(buf) => buf,
                Err(_) => return,
            };
            let mut len = 0usize;
            let mut last = false;
            while len < data.len() {
                match reader.read(&mut data[len..]) {
                    Ok(0) => {
                        last = true;
                        break;
                    }
                    Ok(n) => len += n,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Err(e) => {
                        data_tx.send(Err(e)).ok();
                        return;
                    }
                }
            }
            data.truncate(len);
            if data_tx.send(Ok(Chunk { data, last })).is_err() {
                return;
            }
            if last {
                return;
            }
        }
    });
    ChunkReader { rx, free_tx }
}

/// Streaming conversion of one input: read chunk -> decode -> line endings ->
/// encode -> write. Live memory is bounded by the buffers, independent of file size.
fn convert_streamed(
    reader: Box<dyn Read + Send>,
    sink: &mut dyn Write,
    config: &Config,
) -> Result<(), NkfError> {
    let to_name = config.to_encoding.name();
    if to_name == "ISO-2022-JP" || to_name == "UTF-16LE" || to_name == "UTF-16BE" {
        // Stateful targets need the whole input (escape state / single BOM).
        let mut reader = reader;
        let mut all = Vec::new();
        reader.read_to_end(&mut all)?;
        if all.is_empty() {
            return Ok(()); // Empty input: nkf emits nothing.
        }
        let head = &all[..all.len().min(HEAD_SIZE)];
        return convert_buffered(&all, sink, config, resolve_from(config, head));
    }

    let mut cr = spawn_chunk_reader(reader);
    let first = recv_chunk(&mut cr.rx)?;
    if first.data.is_empty() {
        return Ok(()); // Empty input: nkf emits nothing.
    }
    // nkf guesses from the head only (HOLD_SIZE * 2 = 2048 bytes).
    let from_encoding = resolve_from(config, &first.data[..first.data.len().min(HEAD_SIZE)]);

    let to_utf8 = config.to_encoding == encoding_rs::UTF_8;
    let line_repl = config.line_break.map(|mode| mode.as_str());
    // UTF-8 output without line-ending rewriting: decode straight into the output
    // buffer, so decoded bytes are touched once instead of String + writer copy.
    let direct = to_utf8 && line_repl.is_none();
    let mut decoder = from_encoding.new_decoder();
    let mut out = vec![0u8; OUTPUT_BUF];
    let mut out_len = 0usize;
    // Only the rewriting paths need a decoded-text buffer.
    let mut text = if direct {
        String::new()
    } else {
        String::with_capacity(INPUT_BUF + INPUT_BUF / 2 + 16)
    };
    // A CR at the end of a chunk: whether it was part of a CRLF is only known
    // once the next chunk starts.
    let mut pending_cr = false;
    let mut had_errors = false;
    let mut chunk = first;

    loop {
        let src: &[u8] = &chunk.data;
        let last = chunk.last;

        let mut pos = 0usize;
        loop {
            if direct {
                // Keep at least one character (and one U+FFFD) of output space free,
                // so decode_to_utf8 always makes progress.
                if out.len() - out_len < 8 {
                    sink.write_all(&out[..out_len])?;
                    out_len = 0;
                }
                let (res, read, written, errs) =
                    decoder.decode_to_utf8(&src[pos..], &mut out[out_len..], last);
                pos = pos.saturating_add(read);
                out_len += written;
                had_errors |= errs;
                if res == encoding_rs::CoderResult::OutputFull {
                    // The 8-byte reserve above guarantees the decoder consumes input
                    // whenever output room exists. Consuming nothing with no room left
                    // would spin forever, so fail instead of looping.
                    if read == 0 && written == 0 {
                        return Err(NkfError::Generic(
                            "decoder made no progress with output space exhausted".to_string(),
                        ));
                    }
                    continue;
                }
                break;
            }

            text.clear();
            let (res, read, errs) = decoder.decode_to_string(&src[pos..], &mut text, last);
            pos = pos.saturating_add(read);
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

        // Hand the buffer back to the reader thread; it is reused as is.
        cr.free_tx.send(chunk.data).ok();

        if last {
            if direct {
                if out_len > 0 {
                    sink.write_all(&out[..out_len])?;
                }
            } else if pending_cr {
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
        chunk = recv_chunk(&mut cr.rx)?;
    }
}

/// Next chunk from the reader thread, surfacing its I/O errors.
fn recv_chunk(rx: &mut Receiver<io::Result<Chunk>>) -> Result<Chunk, io::Error> {
    rx.recv()
        .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "input reader stopped"))?
}

/// Processes the input based on the provided configuration.
/// This is the main entry point for the library's functionality.
pub fn process(config: &Config) -> Result<(), NkfError> {
    // Use the test_error flag from the config to potentially trigger an error.
    if config.test_error {
        // If test_error is true, trigger the error and return immediately.
        return trigger_internal_error(true);
    }

    // Buffered output: stdout is line-buffered by default, which would flush on
    // every newline. A file needs no buffer of our own — chunks go straight to it.
    let mut sink: Box<dyn Write> = match &config.output_path {
        Some(output_path) => Box::new(fs::File::create(output_path)?),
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
        convert_streamed(Box::new(io::stdin()), sink.as_mut(), config)?;
    } else {
        for file_path in &config.files {
            convert_streamed(Box::new(fs::File::open(file_path)?), sink.as_mut(), config)?;
        }
    }
    sink.flush()?;
    Ok(()) // process function successfully completed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::LineBreak;
    use encoding_rs::{ISO_2022_JP, SHIFT_JIS, UTF_16BE, UTF_16LE, UTF_8};
    use std::fs;
    use std::sync::{Arc, Mutex, OnceLock};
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

    fn os(args: &[&str]) -> Vec<String> {
        std::iter::once("rnkf".to_string())
            .chain(args.iter().map(|a| a.to_string()))
            .collect()
    }

    #[test]
    fn test_parse_flags_both_value_forms() {
        let a = Args::parse_from(os(&["--to=utf8", "--from", "sjis", "--line-break=lf", "-g"])).unwrap();
        assert_eq!(a.to_encoding.as_deref(), Some("utf8"));
        assert_eq!(a.from_encoding.as_deref(), Some("sjis"));
        assert_eq!(a.line_break.as_deref(), Some("lf"));
        assert!(a.guess);

        let b = Args::parse_from(os(&["-Oout.bin", "in.txt"])).unwrap();
        assert_eq!(b.output_path, Some(PathBuf::from("out.bin")));
        assert_eq!(b.files, vec![PathBuf::from("in.txt")]);

        let c = Args::parse_from(os(&["-O", "out.bin", "in.txt"])).unwrap();
        assert_eq!(c.output_path, Some(PathBuf::from("out.bin")));

        let d = Args::parse_from(os(&["--output=out.bin", "--test-error"])).unwrap();
        assert_eq!(d.output_path, Some(PathBuf::from("out.bin")));
        assert!(d.test_error);
    }

    #[test]
    fn test_parse_flags_space_separated_values_are_accepted() {
        // Each space-separated flag must actually store its value. Asserting only
        // "no error" would not notice a deleted match arm, because the flag then
        // falls through to the unknown-option error, which is also an `Err`.
        let a = Args::parse_from(os(&[
            "--to",
            "utf8",
            "--line-break",
            "lf",
            "--output",
            "out.bin",
        ]))
        .unwrap();
        assert_eq!(a.to_encoding.as_deref(), Some("utf8"));
        assert_eq!(a.line_break.as_deref(), Some("lf"));
        assert_eq!(a.output_path, Some(PathBuf::from("out.bin")));
    }

    #[test]
    fn test_parse_rejects_unknown_flag_and_missing_value() {
        assert!(Args::parse_from(os(&["--bogus"])).is_err());
        assert!(Args::parse_from(os(&["--to"])).is_err());
        assert!(Args::parse_from(os(&["-O"])).is_err());
    }

    #[test]
    fn test_process_streamed_line_break_across_chunk_boundary() {
        // A CRLF pair split by the input chunk boundary must still collapse to one
        // replacement, and a trailing CR at EOF must be converted.
        let dir = tempdir().unwrap();
        let input_path = dir.path().join("input.txt");
        let output_path = dir.path().join("output.txt");
        // Pad so a "\r" lands exactly at the end of the first INPUT_BUF chunk.
        let filler = "x".repeat(INPUT_BUF - 1);
        let data = format!("{filler}\r\ny\r\nz\r");
        fs::write(&input_path, data.as_bytes()).unwrap();

        let mut cfg = config(Some(UTF_8), UTF_8);
        cfg.output_path = Some(output_path.clone());
        cfg.files = vec![input_path];
        cfg.line_break = Some(LineBreak::LF);

        process(&cfg).unwrap();
        assert_eq!(fs::read(&output_path).unwrap(), format!("{filler}\ny\nz\n").into_bytes());
    }

    #[test]
    fn test_process_streamed_multichunk_sjis_to_utf8() {
        let dir = tempdir().unwrap();
        let input_path = dir.path().join("input.txt");
        let output_path = dir.path().join("output.txt");
        // Several megabytes: forces many chunks and mid-character chunk splits.
        let text = "こんにちは世界、これはテストです。".repeat(120_000);
        fs::write(&input_path, SHIFT_JIS.encode(&text).0.as_ref()).unwrap();

        let mut cfg = config(None, UTF_8);
        cfg.output_path = Some(output_path.clone());
        cfg.files = vec![input_path];

        process(&cfg).unwrap();
        assert_eq!(fs::read(&output_path).unwrap(), text.as_bytes());
    }

    #[test]
    fn test_read_head_stops_at_head_size() {
        assert_eq!(read_head(&mut io::Cursor::new(b"abc")).unwrap(), b"abc");

        let long = vec![0x82u8; HEAD_SIZE + 500];
        let head = read_head(&mut RefusesEmptyRead {
            inner: io::Cursor::new(long),
        })
        .unwrap();
        assert_eq!(head.len(), HEAD_SIZE);
        assert!(head.iter().all(|b| *b == 0x82));
    }

    #[test]
    fn test_process_test_error_flag_returns_error() {
        let mut cfg = config(None, UTF_8);
        cfg.test_error = true;
        assert!(process(&cfg).is_err());
    }

    /// Reports `Interrupted` a few times, then behaves like a normal reader.
    struct InterruptedThen {
        data: Vec<u8>,
        interrupted_left: usize,
        pos: usize,
    }

    impl Read for InterruptedThen {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.interrupted_left > 0 {
                self.interrupted_left -= 1;
                return Err(io::Error::new(io::ErrorKind::Interrupted, "try again"));
            }
            if self.pos >= self.data.len() {
                return Ok(0);
            }
            let n = buf.len().min(self.data.len() - self.pos);
            buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }
    }

    #[test]
    fn test_convert_streamed_retries_interrupted_reads() {
        let mut sink = Vec::new();
        let cfg = config(Some(SHIFT_JIS), UTF_8);
        let sjis = SHIFT_JIS.encode("こんにちは").0.into_owned();
        let reader = InterruptedThen {
            data: sjis,
            interrupted_left: 3,
            pos: 0,
        };
        convert_streamed(Box::new(reader), &mut sink, &cfg).unwrap();
        assert_eq!(sink, "こんにちは".as_bytes());
    }

    #[test]
    fn test_convert_to_jis_uses_one_escape_state_across_chunks() {
        // 300 KB of Shift_JIS spans two input chunks. The ISO-2022-JP encoder is
        // stateful across calls, so the whole input must be encoded at once:
        // per-chunk encoding would emit an extra shift-in/shift-out pair.
        let text = "あ".repeat(150_000);
        let mut sink = Vec::new();
        let cfg = config(Some(SHIFT_JIS), ISO_2022_JP);
        let sjis = SHIFT_JIS.encode(&text).0.into_owned();
        convert_streamed(Box::new(io::Cursor::new(sjis)), &mut sink, &cfg).unwrap();
        assert_eq!(sink, ISO_2022_JP.encode(&text).0.as_ref());
        assert_eq!(sink.iter().filter(|b| **b == 0x1B).count(), 2); // one \x1b$B and one \x1b(B
    }

    #[test]
    fn test_convert_to_utf16_emits_one_bom_across_chunks() {
        let text = "あ".repeat(150_000);
        let sjis = SHIFT_JIS.encode(&text).0.into_owned();
        for enc in [UTF_16LE, UTF_16BE] {
            let mut sink = Vec::new();
            let cfg = config(Some(SHIFT_JIS), enc);
            convert_streamed(Box::new(io::Cursor::new(sjis.clone())), &mut sink, &cfg).unwrap();
            assert_eq!(sink, enc.encode(&text).0.as_ref(), "{}", enc.name());
        }
    }

    #[test]
    fn test_convert_to_utf16_with_line_break() {
        // The buffered path also handles the line-ending rewrite for UTF-16 targets.
        let mut sink = Vec::new();
        let mut cfg = config(Some(SHIFT_JIS), UTF_16BE);
        cfg.line_break = Some(LineBreak::LF);
        let crlf = "あ\r\nあ\r\n";
        let sjis = SHIFT_JIS.encode(crlf).0.into_owned();
        convert_streamed(Box::new(io::Cursor::new(sjis)), &mut sink, &cfg).unwrap();
        assert_eq!(sink, UTF_16BE.encode("あ\nあ\n").0.as_ref());
    }

    /// Records warn-level messages into a shared Vec, so tests can assert on them.
    struct RecordingLogger {
        lines: Arc<Mutex<Vec<String>>>,
    }

    impl log::Log for RecordingLogger {
        fn enabled(&self, metadata: &log::Metadata) -> bool {
            metadata.level() <= log::Level::Warn
        }
        fn log(&self, record: &log::Record) {
            if self.enabled(record.metadata()) {
                self.lines.lock().unwrap().push(record.args().to_string());
            }
        }
        fn flush(&self) {}
    }

    /// Installs a process-global logger that records warn-level messages, so tests
    /// can assert on them. nextest runs each test in its own process; under plain
    /// `cargo test` the logger is shared, which only this test reads.
    fn warn_log() -> Arc<Mutex<Vec<String>>> {
        static WARN_LOG: OnceLock<Arc<Mutex<Vec<String>>>> = OnceLock::new();
        WARN_LOG
            .get_or_init(|| {
                let lines = Arc::new(Mutex::new(Vec::new()));
                let _ = log::set_boxed_logger(Box::new(RecordingLogger {
                    lines: Arc::clone(&lines),
                }));
                log::set_max_level(log::LevelFilter::Warn);
                lines
            })
            .clone()
    }

    #[test]
    fn test_decode_error_warning_survives_clean_decode_calls() {
        // had_errors must survive across decode calls: an invalid byte in one call
        // and clean input in the next still warns at the end. `&=` would reset the
        // flag on the first clean call and drop the warning.
        let logs = warn_log();
        let mut data = SHIFT_JIS.encode("こんにちは").0.into_owned();
        data[1] = 0xFF; // invalid trail byte in Shift_JIS: decodes to U+FFFD with errors
        data.extend_from_slice(&vec![b'a'; INPUT_BUF]); // spans two chunks, second is clean

        for to in [UTF_8, SHIFT_JIS] {
            let cfg = config(Some(SHIFT_JIS), to);
            let mut sink = Vec::new();
            logs.lock().unwrap().clear();
            convert_streamed(Box::new(io::Cursor::new(data.clone())), &mut sink, &cfg).unwrap();
            assert!(
                logs
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|l| l.contains("encountered errors")),
                "{}: no decode-error warning logged",
                to.name()
            );
        }
    }

    /// Counts the writes a conversion issues, so tests can tell the streaming path
    /// (one write per chunk) from the whole-input path (one write in total).
    struct CountingSink {
        write_sizes: Vec<usize>,
        data: Vec<u8>,
    }

    impl Write for CountingSink {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.write_sizes.push(buf.len());
            self.data.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn test_utf16_multi_chunk_input_converts_through_whole_input_path() {
        // UTF-16 targets take the whole-input path even for multi-chunk input, the
        // same route the stateful ISO-2022-JP target uses. Per-chunk encoding must
        // not be reachable for them, which here means exactly one write of the
        // complete output.
        let text = "あ".repeat(150_000); // 300 KB of Shift_JIS: more than one chunk
        let sjis = SHIFT_JIS.encode(&text).0.into_owned();
        for enc in [UTF_16LE, UTF_16BE] {
            let mut sink = CountingSink {
                write_sizes: Vec::new(),
                data: Vec::new(),
            };
            let cfg = config(Some(SHIFT_JIS), enc);
            convert_streamed(Box::new(io::Cursor::new(sjis.clone())), &mut sink, &cfg).unwrap();
            assert_eq!(
                sink.write_sizes,
                vec![enc.encode(&text).0.len()],
                "{}: output was not written in one whole-input write",
                enc.name()
            );
            assert_eq!(sink.data, enc.encode(&text).0.as_ref(), "{}", enc.name());
        }
    }

    /// Panics when a caller hands Read a zero-length buffer: read_head must stop
    /// at HEAD_SIZE instead of asking a reader to fill no space.
    struct RefusesEmptyRead<R> {
        inner: R,
    }

    impl<R: Read> Read for RefusesEmptyRead<R> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            assert!(!buf.is_empty(), "read issued with a zero-length buffer");
            self.inner.read(buf)
        }
    }

    /// Returns one permanent error, then panics if called again: a permanent read
    /// error must surface immediately, never be retried.
    struct OnePermanentError {
        errored: bool,
    }

    impl Read for OnePermanentError {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            if self.errored {
                panic!("read retried after a permanent error");
            }
            self.errored = true;
            Err(io::Error::new(io::ErrorKind::UnexpectedEof, "permanent failure"))
        }
    }

    #[test]
    fn test_permanent_read_error_surfaces_without_retry() {
        // Retrying every error instead of only Interrupted spins here: the panicking
        // second read kills the reader thread, so the surfaced error kind changes
        // from the reader's own to BrokenPipe and this assertion fails.
        let mut sink = Vec::new();
        let cfg = config(Some(SHIFT_JIS), UTF_8);
        let err = convert_streamed(
            Box::new(OnePermanentError { errored: false }),
            &mut sink,
            &cfg,
        )
        .expect_err("permanent read error must propagate");
        let NkfError::Io(err) = err else {
            panic!("expected the reader's io error, got {err:?}");
        };
        assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);
    }
}
