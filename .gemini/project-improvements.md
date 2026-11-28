# 改善履歴・教訓 - rsnkf

## YYYY-MM-DD (計画立案フェーズ)

- **教訓**: 詳細なドキュメント (要件定義、外部仕様、詳細仕様) が提供されている場合、それらを基に具体的な開発タスクを細分化することで、見通しの良い開発計画を立てることができる。
- **改善**: 各タスクを「小さく、テスト可能で、明確な開始と終了があり、ひとつの関心事に集中したもの」にすることを意識することで、後の開発フェーズでの手戻りを減らし、進捗管理を容易にすることが期待される。
- **教訓**: プロジェクト初期段階で、エラーハンドリング方針、ロギング方針、主要な外部クレートの選定など、基本的な設計方針を固めておくことが重要。
- **改善**: タスクリストには、各タスクのテスト方法や期待される成果物を明記することで、開発者間の認識齟齬を減らす。

## 2025-06-13 (タスク 0.1 完了)

- **実施内容**: プロジェクトの基本的な依存関係 (`clap`, `anyhow`, `thiserror`, `encoding_rs`, `log`, `env_logger`) を `Cargo.toml` に追加し、`src/main.rs` と `src/lib.rs` の初期ファイルを作成した。
- **確認**: `cargo build` および `cargo run` がエラーなく実行できることを確認。

## 2025-06-13 (タスク 0.2 完了)
- **実施内容**: `clap` を使用して、基本的なコマンドライン引数パーサーを `src/main.rs` に実装。バージョン表示 (`--version`, `-V`) とヘルプ表示 (`--help`, `-h`) のみを処理するようにした。
- **確認**: `cargo run -- --version` および `cargo run -- --help` が期待通り動作することを確認。

## 2025-06-13 (タスク 0.3 完了)
- **実施内容**: `src/error.rs` を作成し、`thiserror` を用いた基本的なカスタムエラー型 `NkfError` を定義。`src/lib.rs` でこのエラー型を使用するようにし、`main.rs` からテストエラーを発生させられるようにした。
- **確認**: `cargo run -- --test-error` でエラーメッセージが表示されプログラムが終了すること、`cargo run -- --test-error false` (または引数なし) で正常終了することを確認。
- **教訓 (2025-06-13)**: `clap` で定義したフラグは、引数を取るようには定義されていない場合、フラグの存在自体が真偽値を表す。フラグに `false` などの引数を渡すと、`clap` は予期しない引数として扱い、引数エラーが発生する。
- **改善 (2025-06-13)**: フラグの存在のみで処理を分岐するように `src/main.rs` を修正。`--test-error` フラグがある場合は `true` を、ない場合は `false` を `lib.rs` の関数に渡すように変更。

## 2025-06-13 (タスク 0.3 再修正完了)
- **確認**: `--test-error` フラグの有無によるエラー発生の切り替えが、`cargo run -- --test-error` と `cargo run` (または `cargo run -- --test-error false`) で期待通り動作することを確認。
- **教訓 (2025-06-13)**: `src/main.rs` から `src/lib.rs` の要素を参照する際、`Cargo.toml` の `[package].name` と正確に一致するクレート名を使用する必要がある。タイポ (`rsnkf` vs `rnkf`) が原因でコンパイルエラー `E0432` が発生した。
- **改善 (2025-06-13)**: `Cargo.toml` の `edition` は、特別な理由がない限り、安定版 (例: `"2021"`) を使用する。`"2024"` はまだ不安定な可能性があるため、安定版に変更。
- **教訓 (2025-06-13)**: プロジェクト名やクレート名に関する記述は、ドキュメント (`gemini.md`, `context.md` 等) と `Cargo.toml` で一貫性を保つことが重要。現状、`gemini.md` では `rsnkf` となっている箇所があるため、後ほど `rnkf` に統一することを検討。

## 2025-06-13 (タスク 0.4 完了)
- **実施内容**: `env_logger::init()` を `main.rs` に追加し、基本的なロギング (`info!`, `debug!`) を設定した。
- **確認**: `RUST_LOG=info cargo run` でINFOレベルのログが、`RUST_LOG=debug cargo run` でDEBUGレベルのログも表示されることを確認。

## 2025-06-13 (タスク 1.1 完了)
- **実施内容**: `src/config.rs` を作成し、初期の `Config` 構造体を定義した。主要なエンコーディング指定 (`from_encoding`, `to_encoding`) と出力ファイルパス (`output_path`) のフィールドを含む。`src/lib.rs` で `config` モジュールを公開した。
- **確認**: `cargo build` がエラーなく成功することを確認。

## 2025-06-13 (タスク 1.2 完了)
- **実施内容**: `Args` 構造体を `src/lib.rs` に移動し公開。`src/main.rs` でコマンドライン引数 (`--to`, `--from`, `-O`, `[FILES...]`) をパースし、`src/config.rs` の `Config::from_args` で `Config` 構造体に変換するロジックを実装。エンコーディング名は文字列として受け取り、`Config` にはプレースホルダー的に `encoding_rs::Encoding` を設定（UTF-8, Shift_JIS, EUC-JP のみ仮対応）。
- **課題**: `Config::from_args` 内でのエンコーディング名から `&'static Encoding` への変換はタスク 2.1 で本格的に実装するため、現在は限定的なマッピング。
- **確認**: `cargo run -- --to utf8 --from sjis -O output.txt file1.txt file2.txt` のようなコマンドで、パースされた引数と生成された `Config` がデバッグログに正しく表示されることを確認。
- **教訓 (2025-06-13)**: バイナリクレート (`main.rs`) とライブラリクレート (`lib.rs`, `config.rs` など) 間で型を共有する場合、共有する型 (今回は `Args`) をライブラリクレート (`lib.rs`) 側で `pub` で定義し、バイナリクレートから `use crate_name::TypeName;` の形で参照するのが一般的で、可視性の問題を避けやすい。
- **教訓 (2025-06-13)**: `Option<String>` 型の値を `match` で受ける際、`Some(ref s)` とすると `s` は `&String` 型になる。ここから `&str` を得るには `s.as_str()` や `&*s` (deref coercion) を使う。

## 2025-06-13 (タスク 2.1 完了)
- **実施内容**: `src/encoding.rs` を作成し、エンコーディング名と `encoding_rs::Encoding` のマッピング関数 `get_encoding_from_name` を実装。`encoding_rs` の定数名 (例: `SHIFT_JIS` for "sjis", `UTF_8` for "ascii", `WINDOWS_1252` for "latin1") を正しく使用するように修正。ユニットテストを追加・更新。`src/config.rs` がこの新しいマッピング関数を使用するように変更し、関連するエラー処理 (`NkfError::InvalidEncodingName`) を実装。
- **確認**: `cargo test` が成功し、主要なエンコーディング名が正しくマッピングされることを確認。`cargo build` がエラーなく成功することを確認。
- **教訓**: `encoding_rs` クレートでは、一般的なエンコーディング名 (例: "ASCII", "ISO-8859-1", "Windows-31J") と直接対応する定数名が異なる場合がある。ドキュメントを確認し、適切な定数 (`UTF_8`, `WINDOWS_1252`, `SHIFT_JIS` など) を使用することが重要。以前の `E0432` エラーは、これらの不正確な定数名を参照しようとしたことが原因。

## 2025-06-14 (Config 構造体と関連処理の改善)
- **実施内容**: `src/config.rs` の `Config` 構造体および `Config::from_args` メソッドを改善。
    - `Config` 構造体の `input_files` フィールド名を `Args` 構造体に合わせて `files` に変更し、一貫性を向上。
    - `Config::from_args` の引数型を `crate::Args` から `Args` に簡略化（`use` されているため）。
    - `Config.to_encoding` フィールドのコメントを現状の実装（デフォルトUTF-8、必須）に合わせて修正。
    - `Config::from_args` 内で `NkfError::InvalidEncodingName` に渡すエンコーディング名文字列の不要な `.clone()` を削除。
- **教訓**: 構造体のフィールド名や関数のシグネチャは、関連する箇所で一貫性を持たせることで、コードの可読性と保守性を高めることができる。コメントは実装の現状を正確に反映するように維持することが重要。

## 2025-06-14 (cargo test エラーと警告の修正)
- **実施内容**: `cargo test` 実行時に発生していたコンパイルエラーと警告を修正。
    - **`src/lib.rs`**:
        - 重複していた `pub mod encoding;` 宣言を削除。
        - `main.rs` から呼び出すための `pub fn process(config: &config::Config) -> Result<(), NkfError>` を実装。この関数は `config.test_error` に基づいて内部エラーを発生させる。
        - 既存の `placeholder_function` を `trigger_internal_error` にリネームし、非公開のヘルパー関数に変更。
    - **`src/config.rs`**:
        - `use crate::{Args, NkfError};` を `use crate::NkfError;` に変更し、`Config::from_args` の引数型を `crate::Args` とすることで、`Args` の未使用インポート警告を解消。
- **確認**: `cargo test` がエラーなく成功することを確認。
- **教訓**: ライブラリの公開API (`pub fn process`) は `src/lib.rs` のルートレベルで定義し、`main.rs` から `crate_name::function_name` として参照する。モジュール内の型を参照する際は、`use` 文が冗長にならないよう、型の解決パスを意識する。`crate::TypeName` のように明示的にパスを指定することで、意図しない警告を避けられる場合がある。

## 2025-06-14 (ファイルI/O基本実装)
- **実施内容**:
    - **`src/error.rs`**: `NkfError` に `Io(#[from] std::io::Error)` バリアントを追加し、ファイルI/Oエラーをラップできるようにした。バリアント名を `IoError` から `Io` に変更。
    - **`src/lib.rs`**:
        - `process` 関数の引数 `config` の型を `&Config` に変更 (伴い `use crate::config::Config;` を追加)。
        - `config.test_error` の処理を `process` 関数の冒頭に配置。
        - `config.input_files` が空の場合の暫定処理（メッセージ表示）を追加。
        - `config.input_files` に指定されたファイルを読み込み (`fs::read`)、`config.output_path` があればファイルへ書き出し (`fs::write`)、なければ標準出力へ書き出す (`io::stdout().write_all`) 基本ロジックを実装。
- **確認**:
    - `cargo run -- test_file.txt` で `test_file.txt` の内容が標準出力されること。
    - `cargo run -- test_file.txt -O output.txt` で `test_file.txt` の内容が `output.txt` に書き出されること。
    - `cargo run -- --test-error test_file.txt` でエラーメッセージが表示されること。
    - `cargo run` で「No input files...」メッセージが表示されること。
- **教訓/課題**:
    - 複数の入力ファイルと単一の出力ファイル (`-O`) が指定された場合、現状では最後のファイルの内容で出力ファイルが上書きされる。これは `nkf` の挙動と異なる可能性があり、今後の課題 (タスクとして管理)。
    - 標準入力からの読み込みは未実装 (タスクとして管理)。
    - エンコーディング変換ロジックは未実装 (タスクとして管理)。

## 2025-06-14 (標準入力対応)
- **実施内容**:
    - **`src/lib.rs` (`process` 関数)**:
        - コマンドラインで入力ファイルが指定されなかった場合、標準入力 (`std::io::stdin()`) からデータを読み込むように変更。
        - ファイル入力と標準入力のデータを統一的に扱うため、`Vec<Vec<u8>>` 型の `input_data_list` を使用するように変更。
        - 入力データが全くない場合（ファイル指定なし、かつ標準入力も空）の処理を追加。
    - **`src/config.rs` (`Config` 構造体)**:
        - フィールド名を `input_files` から `files` に変更し、`Args` 構造体との一貫性を確保（`lib.rs` の修正に追従）。
- **確認**:
    - `echo "hello stdin" | cargo run` で "hello stdin" が標準出力されること。
    - `echo "hello stdin to file" | cargo run -- -O output_stdin.txt` で "hello stdin to file" が `output_stdin.txt` に書き出されること。
    - （パイプなしで）`cargo run` を実行し、入力待ち状態になり、Ctrl+D (Unix系) や Ctrl+Z -> Enter (Windows) で入力を終えると、入力した内容が出力されること（または「No input data」メッセージ）。
- **課題**:
    - 複数の入力ファイルと単一出力ファイル (`-O`) の場合の挙動は引き続き要検討。現状は上書き。

## 2025-06-14 (Clippy 警告修正)
- **実施内容**: `src/config.rs` の `Config::from_args` 内で、`Option::ok_or_else` を使用していた箇所を `Option::ok_or` に修正。
    - `to_encoding` 取得時のエラーハンドリング
    - `from_encoding` 取得時のエラーハンドリング
- **理由**: Clippy (v1.87.0 時点) の `unnecessary_lazy_evaluations` lint に従い、クロージャによる遅延評価が不要なケースでより直接的な `ok_or` を使用するようにした。
- **確認**: `cargo clippy --all` で該当の警告が解消されることを確認。
