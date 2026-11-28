# rnkf - Network Kanji Filter in Rust

[![Build Status](https://github.com/Protom512/rnkf/workflows/CI/badge.svg)](https://github.com/Protom512/rnkf/actions)
[![Crates.io](https://img.shields.io/crates/v/rnkf.svg)](https://crates.io/crates/rnkf)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE)

`rnkf` is a modern, safe, and fast implementation of the classic `nkf` (Network Kanji Filter) utility, written in Rust. It provides robust character encoding detection and conversion for Japanese text, handling major encodings like Shift_JIS, EUC-JP, ISO-2022-JP (JIS), and UTF-8.

This project aims to be a reliable drop-in replacement for the original `nkf` for many use cases, while offering a more intuitive command-line interface and the memory safety guarantees of Rust.

## Features

*   **Encoding Conversion**: Convert between `Shift_JIS`, `EUC-JP`, `JIS`, `UTF-8`, `UTF-16`, and more.
*   **Automatic Encoding Detection**: Reliably guess the encoding of input files.
*   **MIME Support**: Decode and encode Base64 and Quoted-Printable streams.
*   **Line Ending Conversion**: Convert between LF, CRLF, and CR.
*   **Character Set Conversion**:
    *   Hiragana <-> Katakana
    *   Full-width <-> Half-width (Zenkaku/Hankaku)
*   **Modern CLI**: User-friendly command-line options powered by `clap`.
*   **Cross-Platform**: Works on Linux, macOS, and Windows.
*   **Safe & Fast**: Built with Rust for memory safety and high performance.

## Installation

### From Crates.io (Recommended)

Once published, you can install `rnkf` using `cargo`:

```bash
cargo install rnkf
```

### From Source

1.  Clone the repository:
    ```bash
    git clone https://github.com/Protom512/rnkf.git
    cd rnkf
    ```
2.  Build and install the binary:
    ```bash
    cargo install --path .
    ```

## Usage

### Basic Conversion

-   Convert a file from Shift_JIS to UTF-8 (auto-detects input):
    ```bash
    rnkf --to utf8 sjis_file.txt > utf8_file.txt
    ```

-   Specify both input and output encodings:
    ```bash
    rnkf --from euc-jp --to sjis euc_file.txt > sjis_file.txt
    ```

-   Convert from stdin:
    ```bash
    cat file.txt | rnkf --to euc-jp
    ```

### Guess Encoding

Check the encoding of a file:

```bash
rnkf --guess my_file.txt
# Output: my_file.txt: Shift_JIS (CRLF)
```

### In-place Conversion

Convert a file and overwrite it. A backup `file.txt.bak` will be created.

```bash
rnkf --to utf8 --in-place .bak file.txt
```

### Other Examples

-   Convert Hiragana to Katakana:
    ```bash
    echo "あいうえお" | rnkf --to-katakana
    # Output: アイウエオ
    ```

-   Decode a Base64 MIME stream:
    ```bash
    echo "GyRCJUYlOSVIGyhC" | rnkf --mime-decode base64
    # Output: 日本語
    ```

-   Convert line endings to Windows format (CRLF):
    ```bash
    rnkf --line-break crlf unix_file.txt > windows_file.txt
    ```

For a full list of options, run:

```bash
rnkf --help
```

## License

This project is licensed under the MIT License. See the [LICENSE](./LICENSE) file for details.

## Contributing

Contributions are welcome! Please feel free to open an issue or submit a pull request.

## Acknowledgements

This project is heavily inspired by the original `nkf` and its long history of contributions from the community.