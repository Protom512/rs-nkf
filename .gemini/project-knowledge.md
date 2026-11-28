# 技術的知見・パターン - rsnkf

## アーキテクチャ

- **ストリームベースの変換パイプライン**:
  大きなファイルでも少ないメモリ使用量で効率的に処理するため、入力から読み込み、一連の変換処理を適用し、出力へ書き出すストリームベースのアーキテクチャを採用します。
  処理フロー: `Read -> デコード -> 変換群 -> エンコード -> Write`

## 主要モジュール構成案 (詳細は `docs/3_detailed_specification.md` 参照)

- `main.rs`: CLI引数解析、`Config`構築、入出力準備、`lib::process`呼び出し。
- `lib.rs`: メイン処理関数 `process` を提供。
- `config.rs`: `Config`構造体定義、引数解釈。
- `encoding.rs`: `encoding_rs`ラッパー、エンコーディング名と`Encoding`型のマッピング、デコード/エンコードストリーム処理。
- `guess.rs`: エンコーディング自動判別ロジック。
- `transform.rs`: 文字列変換処理 (ひらがな/カタカナ、折り返し等)。
- `mime.rs`: MIMEエンコード/デコード処理。
- `error.rs`: カスタムエラー型定義。

## 主要な外部クレート (タスク 0.1 で追加)

- `clap = { version = "4.5.15", features = ["derive"] }`: コマンドライン引数解析。
- `anyhow = "1.0"`: エラーハンドリングの簡素化。
- `thiserror = "1.0"`: カスタムエラー型の定義を容易に。
- `encoding_rs = "0.8"`: 主要な文字エンコーディング変換。
- `log = "0.4"`: ロギングファサード。
- `env_logger = "0.11"`: `log` のためのシンプルなロガー実装。

## エラーハンドリング方針

- `anyhow::Result` を `main` や上位レベルの関数の戻り値として統一的に使用し、`?` 演算子でエラーを伝播させる。
- ライブラリモジュール内では、`thiserror` を用いて具体的なカスタムエラー型 (`NkfError` など) を定義し、`Result<T, CustomError>` を返す。これにより、ライブラリ利用者はエラーの種類に応じた詳細なハンドリングが可能になる。
- ファイルI/Oエラー、エンコーディングエラー、引数エラーなど、エラーの種類に応じて適切なメッセージをユーザーに表示する。

## `Config` 構造体 (タスク 1.2 時点)

`src/config.rs` にて定義。アプリケーションの動作設定を保持します。
```rust
pub struct Config {
    pub from_encoding: Option<&'static encoding_rs::Encoding>,
    pub to_encoding: &'static encoding_rs::Encoding,
    pub output_path: Option<std::path::PathBuf>,
    // ... 他のオプションフィールドが順次追加される
}
```
