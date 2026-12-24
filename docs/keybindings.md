# Keybindings

日本語版: [keybindings.jp.md](keybindings.jp.md)

rustmacs ships with Emacs-compatible default bindings. The table below lists the bindings planned for each phase (see [roadmap.md](roadmap.md)). All bindings map to named commands and can be changed from `init.ts`.

Notation: `C-` = Control, `M-` = Meta (Alt/Option, or `ESC` prefix), `S-` = Shift, `RET` = Enter, `SPC` = Space.

## Phase 1 (MVP)

### Movement

| Key | Command |
|---|---|
| `C-f` / `C-b` | `forward-char` / `backward-char` |
| `C-n` / `C-p` | `next-line` / `previous-line` |
| `C-a` / `C-e` | `move-beginning-of-line` / `move-end-of-line` |
| `M-f` / `M-b` | `forward-word` / `backward-word` |
| `C-v` / `M-v` | `scroll-up-command` / `scroll-down-command` |
| `M-<` / `M->` | `beginning-of-buffer` / `end-of-buffer` |
| `C-l` | `recenter-top-bottom` |
| `M-g g`, `M-g M-g` | `goto-line` |
| Arrow keys, `Home`, `End`, `PageUp`, `PageDown` | equivalent commands |

### Editing

| Key | Command |
|---|---|
| any printable key | `self-insert-command` |
| `RET`, `C-j` | `newline` |
| `C-d` / `DEL` | `delete-char` / `delete-backward-char` |
| `M-d` / `M-DEL` | `kill-word` / `backward-kill-word` |
| `C-k` | `kill-line` |
| `C-SPC`, `C-@` | `set-mark-command` (`C-u C-SPC` jumps to the mark and pops the mark ring) |
| `C-x C-x` | `exchange-point-and-mark` |
| `C-w` / `M-w` | `kill-region` / `kill-ring-save` |
| `C-y` / `M-y` | `yank` / `yank-pop` |
| `C-/`, `C-_`, `C-x u` | `undo` |
| `C-t` / `M-t` | `transpose-chars` / `transpose-words` |
| `M-u` / `M-l` / `M-c` | `upcase-word` / `downcase-word` / `capitalize-word` |
| `C-o` | `open-line` |
| `TAB` | `indent-for-tab-command` |
| `C-q` | `quoted-insert` |

### Files and editor

| Key | Command |
|---|---|
| `C-x C-f` | `find-file` |
| `C-x C-s` | `save-buffer` |
| `C-x C-w` | `write-file` |
| `C-x C-c` | `save-buffers-kill-terminal` |
| `C-g` | `keyboard-quit` |
| `M-x` | `execute-extended-command` |
| `C-u` | `universal-argument` (`C-u 5`, `C-u C-u`, `C-u -`) |
| `M-0` … `M-9` / `M--` | `digit-argument` / `negative-argument` |
| `C-x x t` | `toggle-truncate-lines` |

### Search

| Key | Command |
|---|---|
| `C-s` / `C-r` | `isearch-forward` / `isearch-backward` |
| `M-%` | `query-replace` |

Inside incremental search: `C-s` / `C-r` next / previous match (wraps after a failing search; `C-s C-s` reuses the last search string), `DEL` undo the last step, `C-w` add the word at point, `RET` exit, `C-g` cancel. Any other key exits the search and runs normally.

Inside query-replace: `y` / `SPC` replace, `n` / `DEL` skip, `!` replace all remaining, `.` replace and exit, `q` / `RET` exit, `?` help.

### Minibuffer

| Key | Command |
|---|---|
| `RET`, `C-j` | `exit-minibuffer` |
| `TAB` | `minibuffer-complete` (command names, file names, buffer names) |
| `M-p`, `<up>` / `M-n`, `<down>` | `previous-history-element` / `next-history-element` |
| `C-g` | cancel |

All editing keys (`C-a`, `C-k`, `C-y`, `M-DEL`, ...) work in the minibuffer as well.

## Phase 2 (buffers and windows)

### Buffers

| Key | Command |
|---|---|
| `C-x b` | `switch-to-buffer` (`RET` alone: the most recent other buffer; a new name creates a buffer; `TAB` completes) |
| `C-x k` | `kill-buffer` (asks before killing a modified file) |
| `C-x C-b` | `list-buffers` |
| `C-x <left>` / `C-x <right>` | `previous-buffer` / `next-buffer` |
| `C-x s` | `save-some-buffers` |
| `C-x h` | `mark-whole-buffer` |
| `M-x revert-buffer` | reload the file from disk |
| `M-x rust-mode`, `M-x text-mode`, ... | change the major mode |

`*scratch*` is the start-up buffer; `*Messages*` keeps the last 1000 echo-area messages.

Inside `*Buffer List*`: `RET` / `f` show the buffer on the line, `o` show it in another window, `d` / `k` mark it for killing, `u` unmark, `x` kill the marked buffers, `g` refresh, `n` / `p` / `SPC` move, `q` quit (deletes the window opened for the list). Columns: `C` `.` = the buffer that was current, `D` = marked; `R` `%` = read-only; `M` `*` = modified.

### Windows

| Key | Command |
|---|---|
| `C-x 2` / `C-x 3` | `split-window-below` / `split-window-right` |
| `C-x o` | `other-window` (with a prefix argument, that many windows; negative goes back) |
| `C-x 0` / `C-x 1` | `delete-window` / `delete-other-windows` |
| `C-M-v` | `scroll-other-window` (`M-x scroll-other-window-down` scrolls back) |

### Regexp search and replace

| Key | Command |
|---|---|
| `C-M-s` / `C-M-r` | `isearch-forward-regexp` / `isearch-backward-regexp` |
| `C-M-%` | `query-replace-regexp` |
| `M-x replace-string` / `M-x replace-regexp` | replace every match from point to the end, without asking |

Inside incremental search, `M-r` switches between literal and regexp search. While a regexp is incomplete (e.g. `(foo`), the prompt says why in brackets.

Regexps use Rust [`regex` syntax](https://docs.rs/regex/latest/regex/#syntax): `(…)` groups, `\d`, `\w`, `\s`, `\b`, `[…]`, `|`, `*?`. `^` and `$` match at line boundaries. Case is ignored unless the regexp contains an upper-case letter (outside escapes such as `\S`). In the replacement, `\&` is the whole match, `\1` … `\9` are groups and `\\` is a backslash.

Many terminals cannot send `C-M-%`; use `M-x query-replace-regexp`.

## Phase 3 (keyboard macros and rectangles)

| Key | Command |
|---|---|
| `C-x (` / `C-x )` | `kmacro-start-macro` / `kmacro-end-macro` |
| `C-x e` | `kmacro-end-and-call-macro` |
| `C-x r k` / `C-x r y` | `kill-rectangle` / `yank-rectangle` |
| `C-x r t` | `string-rectangle` |
| `C-x r SPC` / `C-x r j` | `point-to-register` / `jump-to-register` |

> **Note:** *Keyboard macros* (`C-x (` ... `C-x )`) record key sequences, like Emacs. *TypeScript macros* (see [macros.md](macros.md)) are programmable extensions. A recorded keyboard macro can be exported as a TypeScript command (planned: `kmacro-to-typescript`).

## Customizing

```ts
import { bindKey, unbindKey } from "rustmacs";

bindKey("C-c l", "goto-line");
bindKey("C-h", "delete-backward-char"); // popular terminal-friendly override
unbindKey("C-z");
```

Mode-specific bindings:

```ts
bindKey("C-c C-c", "compile", { mode: "rust-mode" });
```

## Terminal limitations

Terminals send `C-/` as `C-_`; both run `undo`. `ESC` followed by a key is always accepted as Meta, so `M-x` works even when the Option/Alt key is not configured to send Meta.

Some terminals cannot distinguish certain keys (e.g. `C-i` vs `TAB`, `C-m` vs `RET`, `C-SPC` on some setups). Phase 3 will enable the *kitty keyboard protocol* via crossterm, where available, to disambiguate them, falling back to traditional behaviour otherwise.
