# ロードマップ

English: [roadmap.md](roadmap.md)

各フェーズの終わりには、使えるエディタになっていることを目指します。[architecture.jp.md](architecture.jp.md#2-パフォーマンス目標) のパフォーマンス目標は、各フェーズの終了時に確認します。

## フェーズ 0 — プロジェクトのセットアップ

- [x] [architecture.jp.md](architecture.jp.md#3-クレート構成cargo-workspace) に挙げたクレートで Cargo workspace を構成
- [x] CI（GitHub Actions）: macOS / Linux / Windows で `cargo fmt --check`、`cargo clippy -D warnings`、`cargo test`
- [x] サイズと速度に最適化したリリースプロファイル（`lto = "thin"`、`codegen-units = 1`、`strip = true`、`panic = "abort"`）
- [x] ベンチマーク基盤（`criterion`）と CI でのバイナリサイズチェック

## フェーズ 1 — MVP: 単一バッファの Emacs 風エディタ

- [x] ロープベースのバッファ、読み込み／保存（アトミック）、改行コードの維持
- [x] 端末のセットアップ／後始末（raw モード、代替スクリーン、パニック時も確実に復元）
- [x] 差分レンダラ、モードライン、エコーエリア
- [x] プレフィックスキー、`C-g`、`C-u` 前置引数に対応したキーマップエンジン
- [x] コマンドレジストリと補完付き `M-x`
- [x] 移動、編集、マーク／リージョン、キルリング、アンドゥ（[keybindings.jp.md](keybindings.jp.md) のフェーズ 1 の表）
- [x] インクリメンタル検索、query-replace
- [x] 履歴付きミニバッファ
- [x] Unicode: 書記素単位の移動、全角文字（CJK）
- [x] `config.toml`（タブ幅、配色）

**完了条件:** 単一ファイルの編集に日常的に使える。起動 20 ms 未満。100 MB のファイルを 1 秒未満で開ける。

**結果（macOS、リリースビルド、疑似端末上で計測）:**

| 指標 | 目標 | 実測 |
|---|---|---|
| 起動から最初の描画まで | 20 ms 未満 | 約 3〜4 ms |
| 105 MB のファイルを開いて最初の描画まで | 1 秒未満 | 約 50〜70 ms |
| 105 MB のファイルの保存 | — | 約 60〜90 ms |
| キー入力から画面更新まで | 16 ms 未満 | 1 ms 未満 |
| 常駐メモリ（空バッファ） | 10 MB 未満 | 2.2 MB |
| 常駐メモリ（33 MB のファイル） | — | 38 MB |
| リリースバイナリサイズ | 5 MB 未満 | 約 1.0 MB |

**フェーズ 1 の範囲に関する注記:**

- `C-x C-f` で追加のバッファを開けます（開いているファイルを指定するとそのバッファに切り替わります）。ただしバッファを切り替えるコマンドはまだなく、フェーズ 2 で追加します。
- `C-n` / `C-p` は論理行単位で移動します。Emacs の既定である画面上の行（visual line）単位ではありません。
- `toggle-truncate-lines` はバッファごとではなく全体に効きます。

## フェーズ 2 — 複数バッファとウィンドウ

- [ ] バッファ一覧、`C-x b`、`C-x k`、`*scratch*` / `*Messages*` バッファ
- [ ] ウィンドウ分割と移動
- [ ] 正規表現の検索／置換
- [ ] 拡張子によるメジャーモード、キーワードベースのシンタックスハイライト（可視行のみ）
- [ ] 外部での変更検出
- [ ] OSC 52 によるクリップボード連携

## フェーズ 3 — 高度な編集

- [ ] キーボードマクロ（`C-x (`、`C-x )`、`C-x e`）
- [ ] 矩形編集とレジスタ
- [ ] 簡易 `dired` ファイルブラウザ（オプション）
- [ ] 自動保存とバックアップファイル（オプトイン）
- [ ] kitty keyboard protocol への対応

## フェーズ 4 — TypeScript マクロ

[macros.jp.md](macros.jp.md) を参照。

- [ ] `rquickjs` + `oxc` による型除去を用いた `rustmacs-script` クレート（`macros` feature の背後）
- [ ] ランタイムの遅延起動、変換結果のキャッシュ
- [ ] `defineCommand`、`bindKey`、`addHook`、`Buffer` API
- [ ] タイムアウト／`C-g` による中断、メモリ上限、コマンドごとに 1 アンドゥグループ
- [ ] `runtime/rustmacs.d.ts` の公開（エディタ補完用に npm の型パッケージとしても）
- [ ] ソースマップ対応のスタックトレースによるエラー報告
- [ ] `kmacro-to-typescript`

## フェーズ 5 — エコシステム（将来）

- [ ] tree-sitter によるハイライト（オプション feature、文法はオンデマンド読み込み）
- [ ] 外部プロセス API（`compile`、`shell-command`）
- [ ] マクロパッケージの配布
- [ ] LSP クライアントをコアではなく TypeScript パッケージとして実装
- [ ] GUI フロントエンドの調査

## リスク

| リスク | 対策 |
|---|---|
| 端末でのキーの曖昧さ（`C-SPC`、`C-i`、Meta） | kitty keyboard protocol、`ESC` プレフィックスへのフォールバック、制約の文書化 |
| 重いマクロでの QuickJS の性能 | ホットパス（検索、描画）は Rust に残し、粒度の粗い API を公開する |
| `oxc` によるバイナリサイズの増加 | transformer 関連のクレートのみ使用、CI で計測、feature で切り替え |
| 「完全な Emacs」への機能肥大化 | README に「やらないこと」を明記し、機能はマクロ側に寄せる |
