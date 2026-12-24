# キーバインド

English: [keybindings.md](keybindings.md)

rustmacs は Emacs 互換の既定キーバインドを備えます。以下は各フェーズ（[roadmap.jp.md](roadmap.jp.md) 参照）で予定しているキーバインドです。すべてのキーバインドは名前付きコマンドに対応し、`init.ts` から変更できます。

表記: `C-` = Control、`M-` = Meta（Alt/Option、または `ESC` プレフィックス）、`S-` = Shift、`RET` = Enter、`SPC` = Space。

## フェーズ 1（MVP）

### 移動

| キー | コマンド |
|---|---|
| `C-f` / `C-b` | `forward-char` / `backward-char` |
| `C-n` / `C-p` | `next-line` / `previous-line` |
| `C-a` / `C-e` | `move-beginning-of-line` / `move-end-of-line` |
| `M-f` / `M-b` | `forward-word` / `backward-word` |
| `C-v` / `M-v` | `scroll-up-command` / `scroll-down-command` |
| `M-<` / `M->` | `beginning-of-buffer` / `end-of-buffer` |
| `C-l` | `recenter-top-bottom` |
| `M-g g`、`M-g M-g` | `goto-line` |
| 矢印キー、`Home`、`End`、`PageUp`、`PageDown` | 対応するコマンド |

### 編集

| キー | コマンド |
|---|---|
| 印字可能なキー | `self-insert-command` |
| `RET`、`C-j` | `newline` |
| `C-d` / `DEL` | `delete-char` / `delete-backward-char` |
| `M-d` / `M-DEL` | `kill-word` / `backward-kill-word` |
| `C-k` | `kill-line` |
| `C-SPC`、`C-@` | `set-mark-command`（`C-u C-SPC` でマークへ移動し、マークリングを戻す） |
| `C-x C-x` | `exchange-point-and-mark` |
| `C-w` / `M-w` | `kill-region` / `kill-ring-save` |
| `C-y` / `M-y` | `yank` / `yank-pop` |
| `C-/`、`C-_`、`C-x u` | `undo` |
| `C-t` / `M-t` | `transpose-chars` / `transpose-words` |
| `M-u` / `M-l` / `M-c` | `upcase-word` / `downcase-word` / `capitalize-word` |
| `C-o` | `open-line` |
| `TAB` | `indent-for-tab-command` |
| `C-q` | `quoted-insert` |

### ファイルとエディタ

| キー | コマンド |
|---|---|
| `C-x C-f` | `find-file` |
| `C-x C-s` | `save-buffer` |
| `C-x C-w` | `write-file` |
| `C-x C-c` | `save-buffers-kill-terminal` |
| `C-g` | `keyboard-quit` |
| `M-x` | `execute-extended-command` |
| `C-u` | `universal-argument`（`C-u 5`、`C-u C-u`、`C-u -`） |
| `M-0` … `M-9` / `M--` | `digit-argument` / `negative-argument` |
| `C-x x t` | `toggle-truncate-lines` |

### 検索

| キー | コマンド |
|---|---|
| `C-s` / `C-r` | `isearch-forward` / `isearch-backward` |
| `M-%` | `query-replace` |

インクリメンタル検索中: `C-s` / `C-r` で次／前の一致へ（見つからなかった後にもう一度押すと先頭／末尾から再検索。`C-s C-s` で前回の検索文字列を再利用）、`DEL` で 1 手戻る、`C-w` でポイント位置の単語を追加、`RET` で終了、`C-g` で取り消し。それ以外のキーを押すと検索を終了し、そのキーを通常どおり実行します。

query-replace 中: `y` / `SPC` で置換、`n` / `DEL` でスキップ、`!` で残りをすべて置換、`.` で置換して終了、`q` / `RET` で終了、`?` でヘルプ。

### ミニバッファ

| キー | コマンド |
|---|---|
| `RET`、`C-j` | `exit-minibuffer` |
| `TAB` | `minibuffer-complete`（コマンド名、ファイル名、バッファ名） |
| `M-p`、`<up>` / `M-n`、`<down>` | `previous-history-element` / `next-history-element` |
| `C-g` | 取り消し |

ミニバッファ内でも通常の編集キー（`C-a`、`C-k`、`C-y`、`M-DEL` など）がすべて使えます。

## フェーズ 2（バッファとウィンドウ）

### バッファ

| キー | コマンド |
|---|---|
| `C-x b` | `switch-to-buffer`（`RET` だけなら直前の別バッファへ。新しい名前を入れるとバッファを作成。`TAB` で補完） |
| `C-x k` | `kill-buffer`（変更済みのファイルは確認してから削除） |
| `C-x C-b` | `list-buffers` |
| `C-x <left>` / `C-x <right>` | `previous-buffer` / `next-buffer` |
| `C-x s` | `save-some-buffers` |
| `C-x h` | `mark-whole-buffer` |
| `M-x revert-buffer` | ファイルをディスクから読み直す |
| `M-x rust-mode`、`M-x text-mode` など | メジャーモードを変更 |

`*scratch*` は起動時のバッファです。`*Messages*` にはエコーエリアのメッセージが直近 1000 行まで残ります。

`*Buffer List*` の中では: `RET` / `f` でその行のバッファを表示、`o` で別のウィンドウに表示、`d` / `k` で削除の印を付ける、`u` で印を外す、`x` で印を付けたバッファを削除、`g` で更新、`n` / `p` / `SPC` で移動、`q` で終了（一覧のために開いたウィンドウは閉じます）。列の意味: `C` の `.` = 一覧を開く前のカレントバッファ、`D` = 削除の印。`R` の `%` = 読み取り専用。`M` の `*` = 変更あり。

### ウィンドウ

| キー | コマンド |
|---|---|
| `C-x 2` / `C-x 3` | `split-window-below` / `split-window-right` |
| `C-x o` | `other-window`（前置引数でその数だけ進む。負なら戻る） |
| `C-x 0` / `C-x 1` | `delete-window` / `delete-other-windows` |
| `C-M-v` | `scroll-other-window`（戻すには `M-x scroll-other-window-down`） |

### 正規表現の検索と置換

| キー | コマンド |
|---|---|
| `C-M-s` / `C-M-r` | `isearch-forward-regexp` / `isearch-backward-regexp` |
| `C-M-%` | `query-replace-regexp` |
| `M-x replace-string` / `M-x replace-regexp` | ポイントから末尾までのマッチを確認なしですべて置換 |

インクリメンタル検索中に `M-r` を押すと、文字列検索と正規表現検索が切り替わります。正規表現が途中（例: `(foo`）のときは、その理由をプロンプトの `[...]` に表示します。

正規表現は Rust の [`regex` 構文](https://docs.rs/regex/latest/regex/#syntax) です: `(…)` のグループ、`\d`、`\w`、`\s`、`\b`、`[…]`、`|`、`*?`。`^` と `$` は行の境界にマッチします。正規表現に大文字が含まれない限り（`\S` のようなエスケープ内は除く）大文字小文字を区別しません。置換文字列では `\&` がマッチ全体、`\1`〜`\9` がグループ、`\\` がバックスラッシュです。

多くの端末は `C-M-%` を送れないため、`M-x query-replace-regexp` を使ってください。

## フェーズ 3（キーボードマクロと矩形）

| キー | コマンド |
|---|---|
| `C-x (` / `C-x )` | `kmacro-start-macro` / `kmacro-end-macro` |
| `C-x e` | `kmacro-end-and-call-macro` |
| `C-x r k` / `C-x r y` | `kill-rectangle` / `yank-rectangle` |
| `C-x r t` | `string-rectangle` |
| `C-x r SPC` / `C-x r j` | `point-to-register` / `jump-to-register` |

> **注:** *キーボードマクロ*（`C-x (` ... `C-x )`）は Emacs と同様にキーシーケンスを記録するものです。*TypeScript マクロ*（[macros.jp.md](macros.jp.md) 参照）はプログラム可能な拡張です。記録したキーボードマクロを TypeScript のコマンドとして書き出す機能も予定しています（`kmacro-to-typescript`）。

## カスタマイズ

```ts
import { bindKey, unbindKey } from "rustmacs";

bindKey("C-c l", "goto-line");
bindKey("C-h", "delete-backward-char"); // 端末でよく使われる上書き
unbindKey("C-z");
```

モード固有のキーバインド:

```ts
bindKey("C-c C-c", "compile", { mode: "rust-mode" });
```

## 端末の制約

端末は `C-/` を `C-_` として送るため、どちらも `undo` になります。`ESC` に続くキーは常に Meta として扱うため、Option/Alt キーが Meta を送る設定になっていなくても `M-x` などが使えます。

端末によっては一部のキーを区別できません（例: `C-i` と `TAB`、`C-m` と `RET`、環境によっては `C-SPC`）。フェーズ 3 で、利用可能な場合は crossterm 経由で *kitty keyboard protocol* を有効にして区別し、そうでない場合は従来の挙動にフォールバックする予定です。
