# rustmacs

Rust で書かれた、Emacs キーバインドの軽量ターミナルテキストエディタです。将来的に TypeScript でマクロを記述できるようにします。

> **ステータス:** フェーズ 1〜2 を実装済み。Emacs の基本的な編集キー、複数バッファとウィンドウ分割、正規表現の検索・置換、キーワードによるシンタックスハイライト、外部での変更検出、OSC 52 によるクリップボードへのコピーを備えています。TypeScript マクロはフェーズ 4 で予定しています。[ロードマップ](docs/roadmap.jp.md) を参照してください。
>
> English: [README.md](README.md)

## 目標

- **最初から Emacs キーバインド** — `C-f`、`C-b`、`C-x C-f`、`C-x C-s`、`C-s`、`C-space`、`C-w`、`C-y`、`M-x` などが指の覚えている通りに動く。
- **軽量** — 即座に起動し、単一の小さなバイナリ、少ないメモリ使用量、大きなファイルも快適に扱える。
- **一目で分かる見た目** — `rustmacs` で始まるオレンジ色のモードライン、その右端で動く 1 行アニメーション（魚・鼓動・スキャナー）、起動画面、`rustmacs — <バッファ名>` という端末タイトル。
- **TypeScript でスクリプト可能** — Emacs Lisp の代わりに TypeScript でコマンド・キーバインド・フックを定義できる（予定）。

## やらないこと

- Emacs の完全なクローンや Emacs Lisp の実行。
- GUI フロントエンド（まずはターミナル。GUI はずっと先に検討）。
- LSP クライアントやパッケージマネージャなどをコアに同梱すること。これらはマクロ／拡張の役割とする。

## ドキュメント

| トピック | English | 日本語 |
|---|---|---|
| アーキテクチャ | [docs/architecture.md](docs/architecture.md) | [docs/architecture.jp.md](docs/architecture.jp.md) |
| キーバインド | [docs/keybindings.md](docs/keybindings.md) | [docs/keybindings.jp.md](docs/keybindings.jp.md) |
| 設定 | [docs/configuration.md](docs/configuration.md) | [docs/configuration.jp.md](docs/configuration.jp.md) |
| TypeScript マクロ | [docs/macros.md](docs/macros.md) | [docs/macros.jp.md](docs/macros.jp.md) |
| ロードマップ | [docs/roadmap.md](docs/roadmap.md) | [docs/roadmap.jp.md](docs/roadmap.jp.md) |

## 使い方

```sh
cargo install --path crates/rustmacs
rustmacs path/to/file.txt
```

`C-x C-c` で終了します。タブ幅や配色などの静的な設定は `~/.config/rustmacs/config.toml` に書きます。[docs/configuration.jp.md](docs/configuration.jp.md) を参照してください。

フェーズ 4 では、マクロとキーバインドを `~/.config/rustmacs/init.ts` に書けるようにする予定です。

```ts
import { defineCommand, bindKey } from "rustmacs";

defineCommand("insert-date", (ctx) => {
  ctx.buffer.insert(new Date().toISOString().slice(0, 10));
});

bindKey("C-c d", "insert-date");
```

## 開発

stable の Rust ツールチェーン（1.85 以上、`rust-toolchain.toml` 参照）が必要です。

```sh
cargo build                              # デバッグビルド（macros feature あり）
cargo build --no-default-features        # TypeScript ランタイムなし
cargo test --workspace                   # 全テストを実行
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo bench --workspace                  # criterion ベンチマーク
scripts/check-size.sh [--macros]         # バイナリサイズチェック（CI と同じ）
```

クレート構成は [docs/architecture.jp.md](docs/architecture.jp.md#3-クレート構成cargo-workspace) を参照してください。

## ライセンス

未定（MIT / Apache-2.0 のデュアルライセンスを予定）。
