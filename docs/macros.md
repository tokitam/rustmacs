# TypeScript Macros (design)

日本語版: [macros.jp.md](macros.jp.md)

> **Status:** Planned for Phase 4 (see [roadmap.md](roadmap.md)). This document fixes the direction early so the core is designed to accommodate it.

## 1. Goals

- Write editor extensions in **TypeScript** with full type checking and editor completion (via a shipped `rustmacs.d.ts`).
- Keep the editor **lightweight**: the script runtime must not noticeably affect startup or typing latency, and must be removable at build time.
- Macro commands are **first-class commands**: bindable to keys, callable from `M-x`, undoable as one unit.

## 2. Runtime choice

| Option | Size | Startup | Notes |
|---|---|---|---|
| **QuickJS (`rquickjs`)** ✅ | ~1 MB | < 5 ms | Small, embeddable, ES2023, interrupt handler for timeouts |
| Boa | ~5–10 MB | fast | Pure Rust, but slower execution and less complete |
| V8 (`deno_core`) | 30 MB+ | slower | Very fast execution, but too heavy for our goals |

**Decision:** QuickJS via `rquickjs`.

TypeScript is not executed directly. On load, `.ts` files are **type-stripped** to JavaScript with the `oxc` transformer (pure Rust, very fast). No type checking happens inside the editor; users type-check with `tsc` in their own toolchain using `rustmacs.d.ts`.

Transpiled output is cached at `$XDG_CACHE_HOME/rustmacs/` keyed by content hash, so unchanged scripts are not re-transpiled on startup.

## 3. Build and loading

- Cargo feature `macros` (enabled by default in release builds, can be disabled: `cargo build --no-default-features`).
- The runtime is initialized **lazily**: only when `init.ts` exists or a macro command is first invoked. The first frame is drawn before `init.ts` runs, so the user never waits for scripts to see the screen.
- Module resolution: `import ... from "rustmacs"` resolves to the built-in API; relative imports resolve within `~/.config/rustmacs/`. No npm resolution in the first version.

## 4. API sketch

```ts
// runtime/rustmacs.d.ts (excerpt)
declare module "rustmacs" {
  export interface Position { line: number; column: number }

  export interface Buffer {
    readonly name: string;
    readonly path: string | null;
    readonly modified: boolean;
    text(start?: number, end?: number): string;
    lineCount(): number;
    line(n: number): string;
    insert(text: string, at?: number): void;
    delete(start: number, end: number): void;
    point(): number;
    setPoint(offset: number): void;
    mark(): number | null;
    region(): [number, number] | null;
    positionOf(offset: number): Position;
    offsetOf(pos: Position): number;
  }

  export interface CommandContext {
    buffer: Buffer;
    prefixArg: number | null;
    message(text: string): void;
    prompt(label: string, opts?: { initial?: string; completions?: string[] }): Promise<string | null>;
    run(command: string, prefixArg?: number): void;
  }

  export function defineCommand(
    name: string,
    fn: (ctx: CommandContext) => void | Promise<void>,
    opts?: { description?: string },
  ): void;

  export function bindKey(keys: string, command: string, opts?: { mode?: string }): void;
  export function unbindKey(keys: string, opts?: { mode?: string }): void;

  export type HookName =
    | "after-init" | "before-save" | "after-save"
    | "buffer-open" | "buffer-close" | "after-change" | "mode-enter";
  export function addHook(name: HookName, fn: (ctx: CommandContext) => void): void;

  export function setOption(name: string, value: unknown): void;
}
```

### Example: `~/.config/rustmacs/init.ts`

```ts
import { defineCommand, bindKey, addHook } from "rustmacs";

defineCommand("duplicate-line", (ctx) => {
  const b = ctx.buffer;
  const { line } = b.positionOf(b.point());
  b.insert(b.line(line) + "\n", b.offsetOf({ line, column: 0 }));
}, { description: "Duplicate the current line" });

bindKey("C-c C-d", "duplicate-line");

addHook("before-save", (ctx) => {
  // delete trailing whitespace
  ctx.run("delete-trailing-whitespace");
});
```

## 5. Execution model

- Scripts run **on the editor thread**, synchronously, between input events. This avoids locking the editor state and keeps semantics simple (like Emacs Lisp).
- Each command invocation is one undo group, regardless of how many edits it makes.
- **Time budget:** QuickJS's interrupt handler aborts a script that runs longer than a configurable limit (default 500 ms) or when the user presses `C-g`. The partial edits are rolled back with undo.
- `async` commands (e.g. awaiting `ctx.prompt`) are supported by driving the QuickJS job queue from the event loop; the editor remains responsive while waiting for input.
- Errors are shown in the echo area and logged to a `*Messages*` buffer with a stack trace (source maps from oxc map lines back to the `.ts` file).

## 6. Safety

- No filesystem, network or process access by default in the first version. Selected capabilities (`fs.readFile`, `process.spawn`, ...) will be added later behind explicit APIs.
- Memory limit per runtime (QuickJS `set_memory_limit`, default 64 MB).

## 7. Relationship with keyboard macros

- `C-x (` / `C-x )` keyboard macros record key sequences in Rust, without the JS runtime.
- `kmacro-to-typescript` (planned) converts a recorded keyboard macro into a `defineCommand` snippet, giving users a path from recording to programming.

## 8. Open questions

- Package distribution (npm-compatible? git URLs?) — deferred.
- Whether to expose a text-property / overlay API for highlighting from scripts.
- Whether to allow defining major modes in TypeScript in the first scripting release.
