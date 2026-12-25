# 設定

English: [configuration.md](configuration.md)

rustmacs は起動時に `config.toml` から静的な設定を読み込みます。

- `$XDG_CONFIG_HOME/rustmacs/config.toml`
- `XDG_CONFIG_HOME` が未設定の場合は `~/.config/rustmacs/config.toml`

ファイルは省略可能で、各キーも省略すると既定値になります。未知のキーや不正な値があった場合は、起動時にエコーエリアへ表示し、既定値で起動します。

TypeScript による設定（`init.ts`）はフェーズ 4 で対応します。[macros.jp.md](macros.jp.md) を参照してください。

## 設定項目

| キー | 型 | 既定値 | 説明 |
|---|---|---|---|
| `tab_width` | 整数（1〜16） | `8` | TAB 文字の表示幅 |
| `indent_tabs_mode` | 真偽値 | `false` | `TAB` で次のタブ位置までの空白の代わりに TAB 文字を挿入する |
| `truncate_lines` | 真偽値 | `false` | 長い行を折り返さず（折り返しは `\` で表示）、切り詰める（隠れた部分は `$` で表示）。実行中は `C-x x t` で切り替え可能 |
| `mode_line_animation` | 真偽値 | `true` | モードライン右端の固定位置（11 桁の枠）に 1 行アニメーションを表示する。泳ぐ魚（`~~><>~~`）、鼓動のパルス（`-^v^-`）、スキャナーの光（`[--.oO----]`）からランダムに選び、3 回繰り返したら別のものに切り替わる。毎秒約 8 フレームで、変化したセルだけを再描画する。`false` のときは `.ooOOOOOoo.` を静止表示。アニメーションは選択中のウィンドウのモードラインにだけ表示 |
| `clipboard` | 真偽値 | `true` | キルしたテキスト（`C-k`、`C-w`、`M-w` など）を OSC 52 エスケープシーケンスでシステムのクリップボードにコピーする。SSH 越しでも動作し、tmux では `set-clipboard on` が必要。100 KB を超えるキルはコピーしない。OSC 52 に対応していない端末（macOS のターミナル.app など）では無視される |

## テーマ

`[theme]` 以下の各フェイスには `fg`、`bg`、`bold`、`reverse`、`underline` を指定できます。指定したフェイスは既定のフェイスを丸ごと置き換えます。

| フェイス | 用途 | 既定値 |
|---|---|---|
| `region` | アクティブなリージョン | 青地に白 |
| `isearch` | 現在の検索一致箇所 | マゼンタ地に白 |
| `lazy_highlight` | 画面上のその他の一致箇所 | シアン地に黒 |
| `mode_line` | 選択中のウィンドウのモードライン（起動画面のアクセント色にも使用） | オレンジ地に太字の白（パレット番号 `166`、`#d75f00`） |
| `mode_line_inactive` | それ以外のウィンドウのモードライン | 濃い灰色地に明るい灰色（パレット `239` 地に `252`） |
| `minibuffer_prompt` | エコーエリアのプロンプト | 太字のシアン |
| `fringe` | 行の `\` / `$` マーカー、左右に並んだウィンドウの間の `\|` 区切り線 | 明るい黒（灰色） |
| `keyword` | キーワード（シンタックスハイライト） | オレンジ（パレット `208`） |
| `type` | 型名 | シアン |
| `constant` | `true`、`false`、`null` など | マゼンタ |
| `string` | 文字列・文字リテラル | 緑 |
| `comment` | コメント | 明るい黒（灰色） |
| `number` | 数値 | マゼンタ |

シンタックスハイライトはキーワードベースで、ファイル名から選ばれるメジャーモードによって決まります: Rust、TypeScript、JavaScript、JSON、Python、C、C++、Go、PHP、CSS、Shell-script、Makefile、TOML、YAML、Markdown、Text。それ以外のファイルは Fundamental モード（ハイライトなし）になります。`M-x <名前>-mode` で変更できます。

色は次の形式で指定できます。

- ANSI の色名: `black`、`red`、`green`、`yellow`、`blue`、`magenta`、`cyan`、`white`、それぞれの `bright_` 付き（例: `bright_blue`）、`grey`
- 256 色パレットの番号: `0`〜`255`
- 24 ビット RGB: `"#rrggbb"`

## 例

```toml
tab_width = 4
truncate_lines = false

[theme.region]
bg = "#264f78"

[theme.mode_line]
fg = "black"
bg = "bright_white"
bold = true
```
