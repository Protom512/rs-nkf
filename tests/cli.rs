//! End-to-end checks of the binary.
//!
//! `--help` and `--version` print and exit inside `Args::parse_from`, so they
//! cannot be exercised from an in-process unit test (the test process itself
//! would exit). They are checked by running the built binary instead.

use std::process::Command;

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_rnkf"))
        .args(args)
        .output()
        .expect("failed to run rnkf")
}

#[test]
fn help_flags_print_usage_and_exit_zero() {
    for flag in ["--help", "-h"] {
        let out = run(&[flag]);
        assert!(out.status.success(), "{flag} exited with {:?}", out.status);
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            stdout.contains("usage: rnkf"),
            "{flag} did not print usage; stdout was {stdout:?}"
        );
    }
}

#[test]
fn version_flags_print_version_and_exit_zero() {
    for flag in ["--version", "-V"] {
        let out = run(&[flag]);
        assert!(out.status.success(), "{flag} exited with {:?}", out.status);
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            stdout.starts_with(&format!("rnkf {}", env!("CARGO_PKG_VERSION"))),
            "{flag} did not print the version; stdout was {stdout:?}"
        );
    }
}

#[test]
fn unknown_flag_exits_nonzero_with_usage() {
    let out = run(&["--bogus"]);
    assert!(!out.status.success(), "unknown flag must fail");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("unknown option '--bogus'"),
        "stderr was {stderr:?}"
    );
}

#[test]
fn converts_file_to_output_file() {
    // Shift_JIS bytes for "こんにちは" converted to UTF-8, via the real binary.
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in.bin");
    let output = dir.path().join("out.bin");
    let text = "こんにちは";
    std::fs::write(&input, encoding_rs::SHIFT_JIS.encode(text).0.as_ref()).unwrap();

    let out = run(&["--to=utf8", "--from=sjis", "-O", output.to_str().unwrap(), input.to_str().unwrap()]);
    assert!(out.status.success(), "convert failed: {:?}", out);
    assert_eq!(std::fs::read(&output).unwrap(), "こんにちは".as_bytes());
}
