# TypeScript マクロ（設計）

English: [macros.md](macros.md)

> **ステータス:** フェーズ 4 で予定（[roadmap.jp.md](roadmap.jp.md) 参照）。コアをこれに対応できる設計にするため、方向性を先に決めておきます。

## 1. 目標

- **TypeScript** でエディタの拡張を書ける。同梱の `rustmacs.d.ts` により、型チェックとエディタ補完が効く。
- エディタを **軽量** に保つ: スクリプトランタイムが起動時間や入力遅延に目立った影響を与えないこと。ビルド時に取り外せること。
- マクロのコマンドは **第一級のコマンド**: キーに割り当てられ、`M-x` から呼び出せ、1 単位でアンドゥできる。

## 2. ランタイムの選定

| 選択肢 | サイズ | 起動 | 備考 |
|---|---|---|---|
| **QuickJS（`rquickjs`）** ✅ | 約 1 MB | 5 ms 未満 | 小さく組み込みやすい、ES2023、タイムアウト用の割り込みハンドラあり |
| Boa | 約 5〜10 MB | 速い | 純 Rust だが実行が遅く、仕様の網羅も不十分 |
| V8（`deno_core`） | 30 MB 以上 | 遅め | 実行は非常に速いが、目標に対して重すぎる |

**決定:** `rquickjs` 経由の QuickJS。

TypeScript を直接実行はしません。読み込み時に `oxc` transformer（純 Rust、非常に高速）で `.ts` ファイルの **型を除去** して JavaScript にします。エディタ内では型チェックを行いません。ユーザーは `rustmacs.d.ts` を使って自分のツールチェーンの `tsc` で型チェックします。

変換結果は内容のハッシュをキーにして `$XDG_CACHE_HOME/rustmacs/` にキャッシュし、変更のないスクリプトは起動時に再変換しません。

## 3. ビルドと読み込み

- Cargo feature `macros`（リリースビルドでは既定で有効、`cargo build --no-default-features` で無効化可能）。
- ランタイムは **遅延初期化**: `init.ts` が存在するとき、またはマクロのコマンドが初めて呼ばれたときのみ。`init.ts` の実行前に最初のフレームを描画するため、ユーザーがスクリプトのせいで画面表示を待つことはありません。
- モジュール解決: `import ... from "rustmacs"` は組み込み API に解決。相対 import は `~/.config/rustmacs/` 内で解決。初版では npm の解決は行いません。

## 4. API のスケッチ

```ts
// runtime/rustmacs.d.ts（抜粋）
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

### 例: `~/.config/rustmacs/init.ts`

```ts
import { defineCommand, bindKey, addHook } from "rustmacs";

defineCommand("duplicate-line", (ctx) => {
  const b = ctx.buffer;
  const { line } = b.positionOf(b.point());
  b.insert(b.line(line) + "\n", b.offsetOf({ line, column: 0 }));
}, { description: "Duplicate the current line" });

bindKey("C-c C-d", "duplicate-line");

addHook("before-save", (ctx) => {
  // 行末の空白を削除
  ctx.run("delete-trailing-whitespace");
});
```

## 5. 実行モデル

- スクリプトは **エディタスレッド上で** 、入力イベントの合間に同期的に実行します。エディタ状態のロックが不要になり、意味論も単純になります（Emacs Lisp と同様）。
- 1 回のコマンド呼び出しは、内部で何回編集しても 1 つのアンドゥグループになります。
- **時間制限:** QuickJS の割り込みハンドラにより、設定した上限（既定 500 ms）を超えたスクリプトや、ユーザーが `C-g` を押したスクリプトを中断します。途中までの編集はアンドゥでロールバックします。
- `async` コマンド（例: `ctx.prompt` を await する）は、イベントループから QuickJS のジョブキューを駆動することでサポートします。入力待ちの間もエディタは応答し続けます。
- エラーはエコーエリアに表示し、スタックトレース付きで `*Messages*` バッファに記録します（oxc のソースマップで `.ts` ファイルの行に対応付け）。

## 6. 安全性

- 初版では既定でファイルシステム・ネットワーク・プロセスへのアクセスを提供しません。必要な機能（`fs.readFile`、`process.spawn` など）は、後に明示的な API として追加します。
- ランタイムごとのメモリ上限（QuickJS の `set_memory_limit`、既定 64 MB）。

## 7. キーボードマクロとの関係

- `C-x (` / `C-x )` のキーボードマクロは Rust 側でキーシーケンスを記録し、JS ランタイムを使いません。
- `kmacro-to-typescript`（予定）は記録したキーボードマクロを `defineCommand` のスニペットに変換し、「記録」から「プログラミング」への道筋を提供します。

## 8. 未解決の論点

- パッケージ配布（npm 互換？ git URL？）— 後回し。
- スクリプトからハイライトするためのテキストプロパティ／オーバーレイ API を公開するか。
- 最初のスクリプト対応リリースで、TypeScript によるメジャーモード定義を許可するか。
