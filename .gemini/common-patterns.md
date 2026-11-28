# 頻用コマンドパターン - rsnkf

## ビルドと実行

- 通常ビルド: `cargo build`
- リリースビルド: `cargo build --release`
- 実行: `cargo run -- [OPTIONS] [FILES...]`
- リリース版実行: `target/release/rsnkf [OPTIONS] [FILES...]`

## テスト

- 全テスト実行: `cargo test`
- 特定のテスト実行: `cargo test my_test_function`

## 依存関係の追加

- `cargo add <crate_name>`
- `cargo add <crate_name> --features <feature_name>`
## `clap` 基本パターン (例)
```rust
// main.rs や config.rs での clap 構造体定義の例
// use clap::Parser;
// #[derive(Parser, Debug)]
// struct Args { /* ... fields ... */ }
```

## `encoding_rs` 基本パターン (例)
```rust
// encoding.rs でのデコード・エンコードの基本的な使い方の例
// use encoding_rs::{UTF_8, SHIFT_JIS};
// let (cow, encoding_used, had_errors) = UTF_8.decode(byte_slice);
// let (cow, encoding_used, had_errors) = SHIFT_JIS.encode(str_slice);
```

## `thiserror` と `anyhow` を使ったエラー処理パターン

```rust
// src/error.rs
// use thiserror::Error;
// #[derive(Error, Debug)]
// pub enum MyError {
//     #[error("An I/O error occurred: {0}")]
//     Io(#[from] std::io::Error),
//     #[error("A custom error: {0}")]
//     Custom(String),
// }

// src/lib.rs or other modules
// pub fn do_something_fallible() -> Result<(), MyError> {
//     // ...
//     Err(MyError::Custom("Something went wrong".to_string()))
// }

// src/main.rs
// use anyhow::Result;
// fn main() -> Result<()> {
//     my_lib::do_something_fallible()?; // Error is converted to anyhow::Error
//     Ok(())
// }
```

## ライブラリクレートの参照 (同一パッケージ内)
`src/main.rs` から同じパッケージ内の `src/lib.rs` の要素を参照する場合:
- `Cargo.toml` の `[package].name` (例: `my_crate`) を確認する。
- `main.rs` では `use my_crate::some_module::some_function;` や `my_crate::some_function();` のように、正しいクレート名を使用する。

## `env_logger` と `log` の基本パターン

```rust
// main.rs
// use log::{info, debug, error, warn, trace};
// fn main() {
//     env_logger::init(); // Initialize logger, reads RUST_LOG environment variable
//     info!("This is an info message.");
//     debug!("This is a debug message (visible if RUST_LOG=debug).");
// }
```
```
```
