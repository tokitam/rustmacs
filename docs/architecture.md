# Architecture

日本語版: [architecture.jp.md](architecture.jp.md)

## 1. Design principles

1. **Lightweight first.** Every dependency and feature must justify its cost in startup time, binary size and memory.
2. **Emacs model, not Emacs implementation.** Adopt Emacs concepts (buffers, windows, point/mark, kill ring, minibuffer, commands, keymaps, hooks) but implement them in idiomatic Rust.
3. **Everything is a command.** Every key binding resolves to a named command. Built-in Rust commands and TypeScript macro commands share one registry, so `M-x` and `bindKey` treat them identically.
4. **Pure core, thin shell.** Editing logic is free of terminal I/O and fully unit-testable. The terminal front-end only translates input events and draws.
5. **Scripting is optional.** The TypeScript runtime is behind a Cargo feature and loaded lazily. The editor must be fully usable without it.

## 2. Performance targets

| Metric | Target |
|---|---|
| Cold startup (no macros) | < 20 ms |
| Cold startup (with `init.ts`) | < 80 ms |
| Release binary size (no macros feature) | < 5 MB |
| Release binary size (with macros feature) | < 15 MB |
| Resident memory, empty buffer | < 10 MB |
| Open a 100 MB file | usable in < 1 s, typing latency unaffected |
| Keystroke → screen update | < 1 frame (16 ms), typically < 1 ms |

## 3. Crate layout (Cargo workspace)

```
rustmacs/
├── Cargo.toml                 # workspace
├── crates/
│   ├── rustmacs-core/         # buffers, text model, point/mark, undo, kill ring, search
│   ├── rustmacs-keymap/       # key parsing ("C-x C-f"), keymaps, prefix-key resolution
│   ├── rustmacs-editor/       # editor state, windows, minibuffer, command registry, built-in commands
│   ├── rustmacs-tui/          # terminal I/O (crossterm), layout, diff renderer
│   ├── rustmacs-script/       # TypeScript macro runtime (feature = "macros")
│   └── rustmacs/              # binary: CLI args, config loading, main loop
├── runtime/
│   └── rustmacs.d.ts          # TypeScript type definitions for the macro API
└── docs/
```

Dependency direction (no cycles):

```
rustmacs (bin)
 ├─> rustmacs-tui ──────┐
 ├─> rustmacs-script ───┤
 └──────────────────────┴─> rustmacs-editor ─> rustmacs-keymap
                                            └─> rustmacs-core
```

## 4. Core components

### 4.1 Text buffer (`rustmacs-core`)

- Storage: **rope** via the [`ropey`](https://crates.io/crates/ropey) crate. O(log n) insert/delete, cheap line indexing, cheap clones (useful for undo snapshots and async save).
- Encoding: UTF-8 internally. Positions are **char indices** in the public API; grapheme clusters (via `unicode-segmentation`) are used for cursor movement, and display width (via `unicode-width`) for rendering, so CJK and emoji behave correctly.
- Line endings: detected on load (LF / CRLF) and preserved on save.
- Loading streams the file into the rope in 64 KiB chunks (decoding UTF-8 and CRLF on the fly), so peak memory stays close to the size of the rope itself.
- Buffer metadata: name, file path, modified flag, read-only flag, major mode name, buffer-local variables.

### 4.2 Point, mark and region

- Each window has its own **point** (cursor); each buffer remembers the last point.
- **Mark** and a **mark ring** per buffer (`C-space`, `C-u C-space`, `C-x C-x`).
- Region = text between point and mark. Transient-mark-mode style highlighting.

### 4.3 Undo

- Emacs-style linear undo where undo operations themselves are recorded (so you can "redo" by undoing an undo).
- Changes are grouped per command (one command = one undo boundary), with consecutive self-insert characters merged up to ~20 chars, like Emacs.
- Stored as a list of inverse edits (not full snapshots) to keep memory low.

### 4.4 Kill ring

- Global kill ring (default 60 entries). Consecutive kills append to the same entry.
- `C-y` yanks, `M-y` rotates.
- System clipboard sync (via OSC 52 escape sequence, so it works over SSH without extra dependencies): every kill sets `Editor::take_clipboard`, and the front-end writes the sequence after drawing. Write-only and on by default (`clipboard` in `config.toml`); pasting from the system clipboard goes through the terminal's bracketed paste.

### 4.5 Keymap and input (`rustmacs-keymap`)

- Key notation follows Emacs: `C-x`, `M-f`, `C-M-a`, `<f1>`, `RET`, `TAB`, `SPC`.
- A keymap is a tree: each node maps a key to either a command name or a nested keymap (prefix key such as `C-x`).
- Lookup order: minor-mode keymaps → major-mode keymap → global keymap.
- Prefix arguments: `C-u` and `M-<digit>` produce a numeric prefix passed to the command.
- `C-g` always aborts the current key sequence / minibuffer / running macro.
- Meta handling: both `ESC` prefix and Alt/Option modifier are accepted.

### 4.6 Command registry (`rustmacs-editor`)

```rust
pub struct CommandContext<'a> {
    pub editor: &'a mut Editor,
    pub prefix_arg: Option<i64>,
}

pub type CommandFn = fn(&mut CommandContext) -> Result<(), CommandError>;

pub enum Command {
    Builtin(CommandFn),
    Script(ScriptHandle),   // provided by rustmacs-script
}
```

- Commands are registered by name (`forward-char`, `save-buffer`, ...).
- The editor records `last_command` and `this_command` so commands like `C-k` (kill-line append) and `C-l` (recenter cycling) can behave contextually.

### 4.7 Windows, frames and minibuffer

- One terminal = one frame. A frame contains a binary tree of windows (horizontal / vertical splits: `C-x 2`, `C-x 3`, `C-x 1`, `C-x 0`, `C-x o`); each split divides its area in half, and side-by-side windows are separated by a one-column `|` divider. Layout is recomputed from the tree and the terminal size whenever it is needed, so resizing needs no bookkeeping.
- Each window shows a buffer and has its own scroll position and a **mode line**. The selected window's point is the buffer's point; other windows store their own point and hand it to the buffer when selected (like Emacs's `window-point`).
- Scroll geometry (`view::Geom`) works on any window, so every window — not only the selected one — is kept scrolled to its point after each command.
- Buffers are remembered in most-recently-shown order for `C-x b`'s default. `*Messages*` logs the echo area (undo disabled, last 1000 lines); `*Buffer List*` uses `buffer-menu-mode`, the first major mode with its own keymap.
- The **minibuffer** is a special one-line buffer at the bottom used for `M-x`, `C-x C-f`, `C-x b`, isearch prompt, and messages (echo area). It supports history and basic completion (prefix + substring).

### 4.8 Search

- Incremental search (`C-s`, `C-r`) with wrap-around and highlighting.
- `M-%` query-replace.
- Regex search (`C-M-s`, `C-M-%`) via [`regex-cursor`](https://crates.io/crates/regex-cursor), which runs the `regex` crate's engines directly over rope chunks, so the buffer is never copied into a `String`. Backward search looks at a growing window before point (4 KiB, then doubling) and takes the last match.
- `rustmacs_core::search::Searcher` hides whether a search is literal or a regexp from isearch, query-replace and lazy highlighting.

### 4.9 Rendering (`rustmacs-tui`)

- Terminal backend: [`crossterm`](https://crates.io/crates/crossterm) (portable across macOS / Linux / Windows).
- No heavyweight TUI framework. A small in-house renderer:
  1. Build a cell grid (`char`, width, style) for the visible area only.
  2. Diff against the previous frame.
  3. Emit only changed cells, batched into one write.
- Render only on demand (after input or timer events), never in a busy loop.
- Long lines: soft wrap (default) or truncate (`toggle-truncate-lines`).

### 4.10 Event loop

```
loop {
    event = wait(terminal input | file-system event | timer | script message)
    match event {
        Key      => keymap resolve → run command → mark dirty
        Resize   => relayout → mark dirty
        Timer    => run hooks (e.g. auto-save)
    }
    if dirty { render() }
}
```

- Single-threaded editor state (no locks on the hot path).
- Background threads only for blocking I/O: loading/saving large files, and (later) external processes. They communicate through a channel.

### 4.11 Modes and syntax highlighting

- Major mode chosen by file name or extension (`fundamental-mode`, `text-mode`, `rust-mode`, `typescript-mode`, ...); every mode is also an `M-x` command.
- Phase 2: keyword-based highlighting (keywords, types, constants, strings, comments, numbers), computed only for visible lines. A mode's syntax is a small table: keyword lists, line-comment prefixes, multi-line blocks (block comments, template literals, triple-quoted strings) and quote characters.
- Whether the first visible line starts inside a multi-line block is found by scanning up to 1000 lines above the window with a byte-level pass that tracks only that state; it costs about 1 ms per frame in the middle of a 100 MB file.
- Later (optional Cargo feature): tree-sitter based highlighting, with grammars loaded on demand so they do not bloat the base binary.

### 4.12 Files and persistence

- Save is atomic: write to a temp file in the same directory, then rename.
- Backup files (`file~`) and auto-save (`#file#`) are optional and off by default for the MVP.
- Detect external modification: each buffer records the file's modification time and size when read or written. Visible buffers are checked when the terminal regains focus (focus events), when switching buffers, and at most every 2 s while typing. Unmodified buffers are reverted (undo history cleared); modified ones get a one-time warning, and `save-buffer` asks before overwriting.

## 5. Configuration

- Location: `$XDG_CONFIG_HOME/rustmacs/` (fallback `~/.config/rustmacs/`).
- `init.ts` — user macros and keybindings (requires the `macros` feature).
- `config.toml` — simple static settings available without the script runtime (tab width, theme, clipboard, etc.). Reference: [configuration.md](configuration.md).

## 6. TypeScript macros

See [macros.md](macros.md). Summary: embedded **QuickJS** (via `rquickjs`) + TypeScript type stripping via **oxc**, exposed through a typed `rustmacs` module.

## 7. Testing strategy

- `rustmacs-core` / `rustmacs-keymap`: unit tests and property tests (`proptest`) for edit/undo invariants.
- `rustmacs-editor`: scenario tests driving the editor with key sequences against a headless (in-memory) screen.
- `rustmacs-tui`: render tests that draw the editor onto an in-memory cell grid and assert on its rows, faces and cursor.
- Performance: `criterion` benchmarks for large-file load, insert, search, and render; tracked in CI to prevent regressions.

## 8. Key dependency choices

| Purpose | Crate | Reason |
|---|---|---|
| Rope | `ropey` | Mature, fast, low memory |
| Terminal | `crossterm` | Cross-platform, small |
| Unicode | `unicode-segmentation`, `unicode-width` | Correct cursor movement and column widths |
| Regex | `regex-cursor` (the `regex` engines over ropes) | Linear-time, no backtracking blowups, searches the rope without copying |
| JS engine | `rquickjs` (QuickJS) | ~1 MB, fast startup, embeddable |
| TS → JS | `oxc` (transformer) | Fast pure-Rust type stripping |
| Config | `toml`, `serde` | Standard |
| Errors | `thiserror`, `anyhow` (binary only) | Standard |
