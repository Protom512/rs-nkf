

# 画面仕様書 - Rust版nkf (rnkf)

本仕様書は、`rnkf` のコマンドラインインターフェース（CLI）におけるユーザーへの表示内容（画面出力）について定義する。

## 1. ヘルプメッセージ

`rnkf --help` を実行した際に表示されるメッセージ。`clap` の機能を用いて自動生成される。

```text
rnkf 2.1.5-rust
Network Kanji Filter in Rust

USAGE:
    rnkf [OPTIONS] [FILES...]

ARGS:
    <FILES...>    Input files to process [default: stdin]

OPTIONS:
    -h, --help                     Print help information
    -V, --version                  Print version information

  [ENCODING]
        --to <ENCODING>        Set output encoding [default: utf8]
                               [possible values: jis, sjis, euc, utf8, utf16, utf16le, utf16be, ...]
        --from <ENCODING>      Set input encoding [default: auto-detect]
        --guess                Guess character encoding of files
        --with-bom             Add a BOM to the output
        --no-bom               Do not add a BOM to the output (default)

  [MIME]
        --mime-decode [TYPE]   Decode MIME stream. TYPE is one of [auto, base64, quoted]
        --mime-encode <TYPE>   Encode to MIME stream. TYPE is one of [base64, quoted]
        --strict-mime          Use strict MIME decoding rules

  [FORMATTING]
        --line-break <TYPE>      Convert line breaks. TYPE is one of [lf, crlf, cr]
        --fold [WIDTH]           Fold lines [default: 60]
        --fold-margin <MARGIN>   Set margin for folding [default: 10]

  [CHARACTER CONVERSION]
        --to-hiragana            Convert Katakana to Hiragana
        --to-katakana            Convert Hiragana to Katakana
        --full-to-half           Convert full-width alphanum to half-width
        --preserve-hankaku-kana  Preserve half-width Katakana

  [INPUT DECODING]
        --url-decode             Decode URL-encoded input
        --char-ref-decode        Decode numeric character reference (e.g. &#1234;)

  [FILE I/O]
    -O, --output <FILE>          Set output file [default: stdout]
        --in-place [SUFFIX]      Overwrite the input file in-place, with an optional backup suffix
```

## 2. バージョン情報

`rnkf --version` を実行した際に表示されるメッセージ。

```text
rnkf 2.1.5-rust
```
(バージョン番号は `nkf` の最終バージョンを参考にし、`-rust` を付与)

## 3. エラーメッセージ

エラー発生時には、標準エラー出力に分かりやすいメッセージを表示する。

- **ファイルが見つからない場合**:
  ```text
  Error: Failed to open file 'no_such_file.txt': No such file or directory
  ```

- **不正なオプションが指定された場合**:
  ```text
  Error: Invalid value 'foo' for '--to <ENCODING>'.
  
  Possible values:
  - jis
  - sjis
  - euc
  - utf8
  
  For more information try --help
  ```
  (`clap` が自動生成)

- **エンコーディング変換に失敗した場合**:
  ```text
  Error: Failed to decode 'input.txt' as Shift_JIS. The file may be corrupted or in a different encoding.
  ```

## 4. `--guess` の出力

`rnkf --guess <FILE>` を実行した際の出力形式。

```text
<FILE_PATH>: <ENCODING> (<LINE_BREAK_TYPE>)
```

- **例1 (UTF-8, LF)**:
  ```text
  document.txt: UTF-8 (LF)
  ```

- **例2 (Shift_JIS, CRLF)**:
  ```text
  legacy_data.csv: Shift_JIS (CRLF)
  ```

- **例3 (複数ファイル)**:
  ```text
  doc1.txt: UTF-8 (LF)
  doc2.txt: EUC-JP (LF)
  doc3.txt: Shift_JIS (CRLF)
  ```
