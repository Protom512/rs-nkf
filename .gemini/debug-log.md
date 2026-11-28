# 重要なデバッグ記録 - rsnkf

(開発中に発生した特筆すべき問題とその解決策をここに記録します)

## 2025-06-13: コンパイルエラー E0432 (unresolved import)
- **現象**: `cargo build` または `cargo run` 時に `error[E0432]: unresolved import \`rsnkf\`` が発生。
- **原因**: `src/main.rs` 内でライブラリクレートを参照する際に `rsnkf` と記述していたが、`Cargo.toml` でのパッケージ名は `rnkf` であったため、名前の不一致（タイポ）が原因だった。
- **解決策**: `src/main.rs` 内の `use rsnkf;` および `rsnkf::function_call()` を `use rnkf;` および `rnkf::function_call()` に修正。また、安定性のため `Cargo.toml` の `edition` を `"2024"` から `"2021"` に変更。

## 2025-06-13: `clap` フラグの引数エラー
- **現象**: `cargo run -- --test-error false` を実行すると、`error: unexpected argument 'false' found` が発生し、終了コード 2 で終了する。
- **原因**: `clap` で `--test-error` フラグを引数を取るようには定義していなかったため、`false` が予期しない引数として解釈された。
- **解決策**: `src/main.rs` を修正し、`--test-error` フラグの有無のみで処理を分岐するように変更。`lib.rs` の関数には、フラグの有無に対応する真偽値を渡すようにした。

## 2025-06-13: コンパイルエラー E0412 (cannot find type `Args`) および E0277 (unsized local variable)
- **現象**: `src/config.rs` から `main.rs` で定義された `Args` 型を参照しようとして `E0412` が発生。また、これに起因する可能性のある型推論の問題で `E0277` も発生。
- **原因**: `main.rs` で定義された型は、直接他のモジュールから `crate::TypeName` の形では参照できない。
- **解決策**: `Args` 構造体を `src/main.rs` から `src/lib.rs` に移動し、`pub` で公開。`src/main.rs` と `src/config.rs` の両方から `crate::Args` (または `use rnkf::Args;` の後 `Args`) として参照するように修正。これにより両エラーが解消。
  `Option<String>` のパターンマッチは `Some(ref name_string)` とし、`name_string.as_str()` で `&str` を取得するようにした。

## 2025-06-13: コンパイルエラー E0432 (unresolved imports in encoding.rs) - 解決
- **現象**: `cargo build` 時に `encoding_rs` の特定の定数 (例: `WINDOWS_31J`, `ASCII`, `ISO_8859_1`) のインポートで `E0432` エラーが発生していた。
- **原因**: `encoding_rs` クレートでは、これらの一般的な名前と直接一致する定数名が提供されていない、またはWeb Standardに基づいた別の名前 (例: `SHIFT_JIS`, `UTF_8`, `WINDOWS_1252`) で提供されているため。
- **解決策**: `src/encoding.rs` の `use`宣言とマッピングロジックを修正。一般的なエンコーディング名 "sjis" には `encoding_rs::SHIFT_JIS` を、"ascii" には `encoding_rs::UTF_8` (ASCIIがサブセットであるため) を、"latin1" には `encoding_rs::WINDOWS_1252` を使用するようにした。これにより `E0432` エラーは解消。
