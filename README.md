# rustmacs

A lightweight, terminal-based text editor written in Rust, with Emacs keybindings and (in the future) TypeScript-powered macros.

> **Status:** Phases 1–2 are implemented: the core Emacs editing keys, multiple buffers and split windows, regexp search and replace, keyword syntax highlighting, external-change detection and OSC 52 clipboard copy. TypeScript macros are planned for Phase 4. See the [roadmap](docs/roadmap.md).
>
> 日本語版: [README.jp.md](README.jp.md)

## Goals

- **Emacs keybindings out of the box** — `C-f`, `C-b`, `C-x C-f`, `C-x C-s`, `C-s`, `C-space`, `C-w`, `C-y`, `M-x` and friends work the way your fingers expect.
- **Lightweight** — starts instantly, small single binary, low memory use, handles large files smoothly.
- **Recognizable at a glance** — an orange mode line that starts with `rustmacs`, one-line ASCII animations (a fish, a pulse, a scanner) playing at its right end, a start-up screen, and a `rustmacs — <buffer>` terminal title.
- **Scriptable in TypeScript** — define commands, keybindings and hooks in TypeScript instead of Emacs Lisp (planned).

## Non-goals

- Being a full Emacs clone or running Emacs Lisp.
- A GUI front-end (terminal first; a GUI may be considered much later).
- Bundling an LSP client, package manager, etc. in the core. These belong to macros/extensions.

## Documentation

| Topic | English | 日本語 |
|---|---|---|
| Architecture | [docs/architecture.md](docs/architecture.md) | [docs/architecture.jp.md](docs/architecture.jp.md) |
| Keybindings | [docs/keybindings.md](docs/keybindings.md) | [docs/keybindings.jp.md](docs/keybindings.jp.md) |
| Configuration | [docs/configuration.md](docs/configuration.md) | [docs/configuration.jp.md](docs/configuration.jp.md) |
| TypeScript macros | [docs/macros.md](docs/macros.md) | [docs/macros.jp.md](docs/macros.jp.md) |
| Roadmap | [docs/roadmap.md](docs/roadmap.md) | [docs/roadmap.jp.md](docs/roadmap.jp.md) |

## Usage

```sh
cargo install --path crates/rustmacs
rustmacs path/to/file.txt
```

Exit with `C-x C-c`. Static settings (tab width, colors, ...) go in `~/.config/rustmacs/config.toml`; see [docs/configuration.md](docs/configuration.md).

In Phase 4, macros and keybindings will be written in `~/.config/rustmacs/init.ts`:

```ts
import { defineCommand, bindKey } from "rustmacs";

defineCommand("insert-date", (ctx) => {
  ctx.buffer.insert(new Date().toISOString().slice(0, 10));
});

bindKey("C-c d", "insert-date");
```

## Development

Requires a stable Rust toolchain (1.85+, see `rust-toolchain.toml`).

```sh
cargo build                              # debug build (with macros feature)
cargo build --no-default-features        # without the TypeScript runtime
cargo test --workspace                   # run all tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo bench --workspace                  # criterion benchmarks
scripts/check-size.sh [--macros]         # binary-size check (same as CI)
```

Crate layout is described in [docs/architecture.md](docs/architecture.md#3-crate-layout-cargo-workspace).

## License

TBD (MIT or Apache-2.0 dual license is planned).
