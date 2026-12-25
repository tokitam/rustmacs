# Configuration

日本語版: [configuration.jp.md](configuration.jp.md)

rustmacs reads static settings from `config.toml` at startup:

- `$XDG_CONFIG_HOME/rustmacs/config.toml`, or
- `~/.config/rustmacs/config.toml` when `XDG_CONFIG_HOME` is not set.

The file is optional. Every key is optional and falls back to its default. Unknown keys and invalid values are reported in the echo area at startup, and the defaults are used instead.

TypeScript configuration (`init.ts`) arrives in Phase 4; see [macros.md](macros.md).

## Settings

| Key | Type | Default | Description |
|---|---|---|---|
| `tab_width` | integer (1–16) | `8` | Display width of a TAB character |
| `indent_tabs_mode` | boolean | `false` | `TAB` inserts a TAB character instead of spaces up to the next tab stop |
| `truncate_lines` | boolean | `false` | Truncate long lines (`$` marks hidden text) instead of wrapping them (`\` marks a continued line). Toggle at runtime with `C-x x t` |
| `mode_line_animation` | boolean | `true` | Play a one-line animation in a fixed 11-column window at the right end of the mode line: a swimming fish (`~~><>~~`), a heartbeat pulse (`-^v^-`) or a scanner light (`[--.oO----]`). One is chosen at random, plays three loops, then a different one follows. About 8 frames per second; only the changed cells are redrawn. When `false`, `.ooOOOOOoo.` is shown still. Only the selected window's mode line plays it |
| `clipboard` | boolean | `true` | Copy killed text (`C-k`, `C-w`, `M-w`, ...) to the system clipboard with the OSC 52 escape sequence. Works over SSH; in tmux, set `set-clipboard on`. Kills over 100 KB are not copied. Terminals without OSC 52 support (e.g. macOS Terminal.app) ignore it |

## Theme

Each face under `[theme]` accepts `fg`, `bg`, `bold`, `reverse` and `underline`. A face you specify replaces the default face entirely.

| Face | Used for | Default |
|---|---|---|
| `region` | The active region | white on blue |
| `isearch` | The current search match | white on magenta |
| `lazy_highlight` | Other visible matches | black on cyan |
| `mode_line` | The mode line of the selected window (and the start-up screen accent) | bold white on Rust orange (palette index `166`, `#d75f00`) |
| `mode_line_inactive` | Mode lines of the other windows | light grey on dark grey (palette `252` on `239`) |
| `minibuffer_prompt` | Prompts in the echo area | bold cyan |
| `fringe` | The `\` and `$` line markers, and the `\|` divider between side-by-side windows | bright black |
| `keyword` | Keywords (syntax highlighting) | orange (palette `208`) |
| `type` | Type names | cyan |
| `constant` | `true`, `false`, `null`, ... | magenta |
| `string` | String and char literals | green |
| `comment` | Comments | bright black |
| `number` | Numbers | magenta |

Syntax highlighting is keyword based and depends on the major mode, which is chosen from the file name: Rust, TypeScript, JavaScript, JSON, Python, C, C++, Go, PHP, CSS, Shell-script, Makefile, TOML, YAML, Markdown and Text. Other files use Fundamental mode (no highlighting). Change it with `M-x <name>-mode`.

Colors can be:

- an ANSI color name: `black`, `red`, `green`, `yellow`, `blue`, `magenta`, `cyan`, `white`, their `bright_` variants (e.g. `bright_blue`), or `grey`;
- a 256-color palette index: `0`–`255`;
- 24-bit RGB: `"#rrggbb"`.

## Example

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
