# Roadmap

日本語版: [roadmap.jp.md](roadmap.jp.md)

Each phase ends with a usable editor. Performance targets from [architecture.md](architecture.md#2-performance-targets) are checked at the end of every phase.

## Phase 0 — Project setup

- [x] Cargo workspace with the crates listed in [architecture.md](architecture.md#3-crate-layout-cargo-workspace)
- [x] CI (GitHub Actions): `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` on macOS / Linux / Windows
- [x] Release profile tuned for size and speed (`lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`)
- [x] Benchmark harness (`criterion`) and binary-size check in CI

## Phase 1 — MVP: a single-buffer Emacs-style editor

- [x] Rope-based buffer, load/save (atomic), line-ending preservation
- [x] Terminal setup/teardown (raw mode, alternate screen, panic-safe restore)
- [x] Diff renderer, mode line, echo area
- [x] Keymap engine with prefix keys, `C-g`, `C-u` prefix argument
- [x] Command registry and `M-x` with completion
- [x] Movement, editing, mark/region, kill ring, undo (Phase 1 table in [keybindings.md](keybindings.md))
- [x] Incremental search, query-replace
- [x] Minibuffer with history
- [x] Unicode: grapheme-aware movement, wide characters (CJK)
- [x] `config.toml` (tab width, colors)

**Exit criteria:** daily-usable for editing a single file; startup < 20 ms; 100 MB file opens in < 1 s.

**Result (measured on macOS, release build, in a pseudo-terminal):**

| Metric | Target | Measured |
|---|---|---|
| Startup to first frame | < 20 ms | ~3–4 ms |
| Open a 105 MB file to first frame | < 1 s | ~50–70 ms |
| Save a 105 MB file | — | ~60–90 ms |
| Keystroke to screen update | < 16 ms | < 1 ms |
| Resident memory, empty buffer | < 10 MB | 2.2 MB |
| Resident memory, 33 MB file | — | 38 MB |
| Release binary size | < 5 MB | ~1.0 MB |

**Notes on Phase 1 scope:**

- `C-x C-f` already opens additional buffers (visiting an open file switches to it), but there are no commands yet to switch between them; those come in Phase 2.
- `C-n` / `C-p` move by logical lines, not by screen (visual) lines as Emacs does by default.
- `toggle-truncate-lines` is global rather than per buffer.

## Phase 2 — Multiple buffers and windows

- [ ] Buffer list, `C-x b`, `C-x k`, `*scratch*` / `*Messages*` buffers
- [ ] Window splitting and navigation
- [ ] Regex search / replace
- [ ] Major modes by file extension, keyword-based syntax highlighting (visible lines only)
- [ ] External modification detection
- [ ] OSC 52 clipboard integration

## Phase 3 — Power editing

- [ ] Keyboard macros (`C-x (`, `C-x )`, `C-x e`)
- [ ] Rectangles and registers
- [ ] `dired`-lite file browser (optional)
- [ ] Auto-save and backup files (opt-in)
- [ ] Kitty keyboard protocol support

## Phase 4 — TypeScript macros

See [macros.md](macros.md).

- [ ] `rustmacs-script` crate with `rquickjs` + `oxc` type stripping, behind `macros` feature
- [ ] Lazy runtime start, transpile cache
- [ ] `defineCommand`, `bindKey`, `addHook`, `Buffer` API
- [ ] Timeout / `C-g` interruption, memory limit, one undo group per command
- [ ] `runtime/rustmacs.d.ts` published (also as an npm types package for editor completion)
- [ ] Error reporting with source-mapped stack traces
- [ ] `kmacro-to-typescript`

## Phase 5 — Ecosystem (future)

- [ ] Tree-sitter highlighting (optional feature, grammars loaded on demand)
- [ ] External process API (`compile`, `shell-command`)
- [ ] Macro package distribution
- [ ] LSP client implemented as a TypeScript package rather than in the core
- [ ] GUI front-end investigation

## Risks

| Risk | Mitigation |
|---|---|
| Terminal key ambiguity (`C-SPC`, `C-i`, Meta) | Kitty keyboard protocol, `ESC` prefix fallback, documented limitations |
| QuickJS performance for heavy macros | Keep hot paths (search, rendering) in Rust; expose coarse-grained APIs |
| Binary size growth from `oxc` | Use only the transformer crates; measure in CI; feature-gate |
| Scope creep toward "full Emacs" | Non-goals in README; push features to macros |
