//! Major modes chosen by file name, and keyword-based syntax highlighting.
//!
//! Highlighting is computed for the visible lines only. Multi-line comments
//! and strings are tracked by scanning a bounded number of lines above the
//! window (see [`SCAN_BACK`]).

use std::path::Path;

use rustmacs_core::Buffer;

/// How many lines above the window are scanned to find out whether the
/// first visible line starts inside a block comment or multi-line string.
pub const SCAN_BACK: usize = 1000;

/// Longer lines are not highlighted (and do not change the multi-line state).
pub const MAX_LINE: usize = 10_000;

/// What a highlighted span is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyntaxKind {
    Keyword,
    Type,
    Constant,
    String,
    Comment,
    Number,
}

/// A highlighted span of a line, as char offsets within the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub kind: SyntaxKind,
}

/// A construct that may span lines: block comments, multi-line strings.
#[derive(Debug)]
pub(crate) struct Block {
    open: &'static str,
    close: &'static str,
    kind: SyntaxKind,
}

#[derive(Debug, Default)]
pub(crate) struct Syntax {
    keywords: &'static [&'static str],
    types: &'static [&'static str],
    constants: &'static [&'static str],
    line_comments: &'static [&'static str],
    blocks: &'static [Block],
    quotes: &'static [char],
    /// `'` starts a char literal only when it looks like one (`'a'`, `'\n'`);
    /// otherwise it is a lifetime (Rust).
    lifetimes: bool,
    /// Identifiers starting with an upper-case letter are types.
    capitalized_types: bool,
}

#[derive(Debug)]
pub(crate) struct Mode {
    /// Command name, e.g. `rust-mode`.
    pub name: &'static str,
    /// Shown in the mode line, e.g. `Rust`.
    pub display: &'static str,
    extensions: &'static [&'static str],
    file_names: &'static [&'static str],
    pub syntax: Option<Syntax>,
}

const C_BLOCK: &[Block] = &[Block {
    open: "/*",
    close: "*/",
    kind: SyntaxKind::Comment,
}];

const C_KEYWORDS: &[&str] = &[
    "auto", "break", "case", "const", "continue", "default", "do", "else", "enum", "extern", "for",
    "goto", "if", "inline", "register", "restrict", "return", "sizeof", "static", "struct",
    "switch", "typedef", "union", "volatile", "while", "#include", "#define", "#if", "#ifdef",
    "#ifndef", "#else", "#elif", "#endif", "#pragma", "#undef",
];
const C_TYPES: &[&str] = &[
    "bool", "char", "double", "float", "int", "long", "short", "signed", "unsigned", "void",
    "size_t", "ssize_t", "int8_t", "int16_t", "int32_t", "int64_t", "uint8_t", "uint16_t",
    "uint32_t", "uint64_t", "FILE",
];
const CPP_KEYWORDS: &[&str] = &[
    "auto",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "constexpr",
    "continue",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "explicit",
    "extern",
    "for",
    "friend",
    "goto",
    "if",
    "inline",
    "mutable",
    "namespace",
    "new",
    "noexcept",
    "operator",
    "override",
    "private",
    "protected",
    "public",
    "return",
    "sizeof",
    "static",
    "static_cast",
    "struct",
    "switch",
    "template",
    "this",
    "throw",
    "try",
    "typedef",
    "typename",
    "union",
    "using",
    "virtual",
    "volatile",
    "while",
    "#include",
    "#define",
    "#if",
    "#ifdef",
    "#ifndef",
    "#else",
    "#elif",
    "#endif",
    "#pragma",
];
const JS_KEYWORDS: &[&str] = &[
    "async",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "export",
    "extends",
    "finally",
    "for",
    "from",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "let",
    "new",
    "of",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
];
const TS_KEYWORDS: &[&str] = &[
    "abstract",
    "as",
    "async",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "declare",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "finally",
    "for",
    "from",
    "function",
    "if",
    "implements",
    "import",
    "in",
    "infer",
    "instanceof",
    "interface",
    "is",
    "keyof",
    "let",
    "namespace",
    "new",
    "of",
    "private",
    "protected",
    "public",
    "readonly",
    "return",
    "satisfies",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "try",
    "type",
    "typeof",
    "var",
    "void",
    "while",
    "yield",
];
const TS_TYPES: &[&str] = &[
    "any", "bigint", "boolean", "never", "number", "object", "string", "symbol", "unknown",
];
const JS_CONSTANTS: &[&str] = &["true", "false", "null", "undefined", "NaN", "Infinity"];
const JS_BLOCKS: &[Block] = &[
    Block {
        open: "/*",
        close: "*/",
        kind: SyntaxKind::Comment,
    },
    Block {
        open: "`",
        close: "`",
        kind: SyntaxKind::String,
    },
];

static MODES: &[Mode] = &[
    Mode {
        name: "fundamental-mode",
        display: "Fundamental",
        extensions: &[],
        file_names: &[],
        syntax: None,
    },
    Mode {
        name: "text-mode",
        display: "Text",
        extensions: &["txt", "text"],
        file_names: &[],
        syntax: None,
    },
    Mode {
        name: "markdown-mode",
        display: "Markdown",
        extensions: &["md", "markdown"],
        file_names: &[],
        syntax: Some(Syntax {
            blocks: &[Block {
                open: "```",
                close: "```",
                kind: SyntaxKind::String,
            }],
            ..Syntax::EMPTY
        }),
    },
    Mode {
        name: "rust-mode",
        display: "Rust",
        extensions: &["rs"],
        file_names: &[],
        syntax: Some(Syntax {
            keywords: &[
                "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else",
                "enum", "extern", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod",
                "move", "mut", "pub", "ref", "return", "self", "static", "struct", "super",
                "trait", "type", "unsafe", "use", "where", "while", "yield",
            ],
            types: &[
                "bool", "char", "str", "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16",
                "i32", "i64", "i128", "isize", "f32", "f64",
            ],
            constants: &["true", "false"],
            line_comments: &["//"],
            blocks: C_BLOCK,
            quotes: &['"', '\''],
            lifetimes: true,
            capitalized_types: true,
        }),
    },
    Mode {
        name: "typescript-mode",
        display: "TypeScript",
        extensions: &["ts", "tsx", "mts", "cts"],
        file_names: &[],
        syntax: Some(Syntax {
            keywords: TS_KEYWORDS,
            types: TS_TYPES,
            constants: JS_CONSTANTS,
            line_comments: &["//"],
            blocks: JS_BLOCKS,
            quotes: &['"', '\''],
            capitalized_types: true,
            ..Syntax::EMPTY
        }),
    },
    Mode {
        name: "javascript-mode",
        display: "JavaScript",
        extensions: &["js", "jsx", "mjs", "cjs"],
        file_names: &[],
        syntax: Some(Syntax {
            keywords: JS_KEYWORDS,
            constants: JS_CONSTANTS,
            line_comments: &["//"],
            blocks: JS_BLOCKS,
            quotes: &['"', '\''],
            capitalized_types: true,
            ..Syntax::EMPTY
        }),
    },
    Mode {
        name: "json-mode",
        display: "JSON",
        extensions: &["json", "jsonc"],
        file_names: &[],
        syntax: Some(Syntax {
            constants: &["true", "false", "null"],
            line_comments: &["//"],
            blocks: C_BLOCK,
            quotes: &['"'],
            ..Syntax::EMPTY
        }),
    },
    Mode {
        name: "python-mode",
        display: "Python",
        extensions: &["py", "pyi"],
        file_names: &[],
        syntax: Some(Syntax {
            keywords: &[
                "and", "as", "assert", "async", "await", "break", "class", "continue", "def",
                "del", "elif", "else", "except", "finally", "for", "from", "global", "if",
                "import", "in", "is", "lambda", "match", "case", "nonlocal", "not", "or", "pass",
                "raise", "return", "try", "while", "with", "yield", "self",
            ],
            types: &[
                "int", "float", "str", "bytes", "bool", "list", "dict", "set", "tuple", "object",
            ],
            constants: &["True", "False", "None"],
            line_comments: &["#"],
            blocks: &[
                Block {
                    open: "\"\"\"",
                    close: "\"\"\"",
                    kind: SyntaxKind::String,
                },
                Block {
                    open: "'''",
                    close: "'''",
                    kind: SyntaxKind::String,
                },
            ],
            quotes: &['"', '\''],
            capitalized_types: true,
            ..Syntax::EMPTY
        }),
    },
    Mode {
        name: "c-mode",
        display: "C",
        extensions: &["c", "h"],
        file_names: &[],
        syntax: Some(Syntax {
            keywords: C_KEYWORDS,
            types: C_TYPES,
            constants: &["NULL", "true", "false"],
            line_comments: &["//"],
            blocks: C_BLOCK,
            quotes: &['"', '\''],
            ..Syntax::EMPTY
        }),
    },
    Mode {
        name: "c++-mode",
        display: "C++",
        extensions: &["cc", "cpp", "cxx", "hh", "hpp", "hxx"],
        file_names: &[],
        syntax: Some(Syntax {
            keywords: CPP_KEYWORDS,
            types: C_TYPES,
            constants: &["nullptr", "NULL", "true", "false"],
            line_comments: &["//"],
            blocks: C_BLOCK,
            quotes: &['"', '\''],
            capitalized_types: true,
            ..Syntax::EMPTY
        }),
    },
    Mode {
        name: "go-mode",
        display: "Go",
        extensions: &["go"],
        file_names: &[],
        syntax: Some(Syntax {
            keywords: &[
                "break",
                "case",
                "chan",
                "const",
                "continue",
                "default",
                "defer",
                "else",
                "fallthrough",
                "for",
                "func",
                "go",
                "goto",
                "if",
                "import",
                "interface",
                "map",
                "package",
                "range",
                "return",
                "select",
                "struct",
                "switch",
                "type",
                "var",
            ],
            types: &[
                "bool",
                "byte",
                "complex64",
                "complex128",
                "error",
                "float32",
                "float64",
                "int",
                "int8",
                "int16",
                "int32",
                "int64",
                "rune",
                "string",
                "uint",
                "uint8",
                "uint16",
                "uint32",
                "uint64",
                "uintptr",
                "any",
            ],
            constants: &["true", "false", "nil", "iota"],
            line_comments: &["//"],
            blocks: &[
                Block {
                    open: "/*",
                    close: "*/",
                    kind: SyntaxKind::Comment,
                },
                Block {
                    open: "`",
                    close: "`",
                    kind: SyntaxKind::String,
                },
            ],
            quotes: &['"', '\''],
            ..Syntax::EMPTY
        }),
    },
    Mode {
        name: "php-mode",
        display: "PHP",
        extensions: &["php"],
        file_names: &[],
        syntax: Some(Syntax {
            keywords: &[
                "abstract",
                "and",
                "array",
                "as",
                "break",
                "case",
                "catch",
                "class",
                "clone",
                "const",
                "continue",
                "declare",
                "default",
                "do",
                "echo",
                "else",
                "elseif",
                "empty",
                "enum",
                "extends",
                "final",
                "finally",
                "fn",
                "for",
                "foreach",
                "function",
                "global",
                "if",
                "implements",
                "include",
                "include_once",
                "instanceof",
                "interface",
                "isset",
                "list",
                "match",
                "namespace",
                "new",
                "or",
                "print",
                "private",
                "protected",
                "public",
                "readonly",
                "require",
                "require_once",
                "return",
                "static",
                "switch",
                "throw",
                "trait",
                "try",
                "unset",
                "use",
                "var",
                "while",
                "yield",
            ],
            types: &[
                "bool", "int", "float", "string", "void", "mixed", "never", "object", "iterable",
                "callable", "self",
            ],
            constants: &["true", "false", "null", "TRUE", "FALSE", "NULL"],
            line_comments: &["//", "#"],
            blocks: C_BLOCK,
            quotes: &['"', '\''],
            capitalized_types: true,
            ..Syntax::EMPTY
        }),
    },
    Mode {
        name: "css-mode",
        display: "CSS",
        extensions: &["css", "scss"],
        file_names: &[],
        syntax: Some(Syntax {
            keywords: &[
                "@media",
                "@import",
                "@font-face",
                "@keyframes",
                "@supports",
                "@use",
                "@include",
                "@mixin",
                "!important",
            ],
            line_comments: &[],
            blocks: C_BLOCK,
            quotes: &['"', '\''],
            ..Syntax::EMPTY
        }),
    },
    Mode {
        name: "sh-mode",
        display: "Shell-script",
        extensions: &["sh", "bash", "zsh"],
        file_names: &[
            ".bashrc",
            ".bash_profile",
            ".zshrc",
            ".zprofile",
            ".profile",
        ],
        syntax: Some(Syntax {
            keywords: &[
                "if", "then", "else", "elif", "fi", "for", "while", "until", "do", "done", "case",
                "esac", "in", "function", "return", "local", "export", "readonly", "set", "unset",
                "shift", "exit", "source", "echo",
            ],
            constants: &["true", "false"],
            line_comments: &["#"],
            quotes: &['"', '\''],
            ..Syntax::EMPTY
        }),
    },
    Mode {
        name: "makefile-mode",
        display: "Makefile",
        extensions: &["mk"],
        file_names: &["Makefile", "makefile", "GNUmakefile"],
        syntax: Some(Syntax {
            keywords: &[
                "ifeq", "ifneq", "ifdef", "ifndef", "else", "endif", "include", "define", "endef",
                "export", ".PHONY",
            ],
            line_comments: &["#"],
            ..Syntax::EMPTY
        }),
    },
    Mode {
        name: "toml-mode",
        display: "TOML",
        extensions: &["toml"],
        file_names: &["Cargo.lock"],
        syntax: Some(Syntax {
            constants: &["true", "false"],
            line_comments: &["#"],
            blocks: &[Block {
                open: "\"\"\"",
                close: "\"\"\"",
                kind: SyntaxKind::String,
            }],
            quotes: &['"', '\''],
            ..Syntax::EMPTY
        }),
    },
    Mode {
        name: "yaml-mode",
        display: "YAML",
        extensions: &["yml", "yaml"],
        file_names: &[],
        syntax: Some(Syntax {
            constants: &["true", "false", "null", "yes", "no", "on", "off"],
            line_comments: &["#"],
            quotes: &['"', '\''],
            ..Syntax::EMPTY
        }),
    },
];

/// Modes of special buffers; not chosen by file name nor offered by `M-x`.
static SPECIAL: &[Mode] = &[
    Mode {
        name: "buffer-menu-mode",
        display: "Buffer Menu",
        extensions: &[],
        file_names: &[],
        syntax: None,
    },
    Mode {
        name: "messages-buffer-mode",
        display: "Messages",
        extensions: &[],
        file_names: &[],
        syntax: None,
    },
];

impl Syntax {
    const EMPTY: Self = Self {
        keywords: &[],
        types: &[],
        constants: &[],
        line_comments: &[],
        blocks: &[],
        quotes: &[],
        lifetimes: false,
        capitalized_types: false,
    };
}

/// The major modes a user can choose.
pub(crate) fn all() -> &'static [Mode] {
    MODES
}

/// The mode named `name`; fundamental-mode if unknown.
pub(crate) fn by_name(name: &str) -> &'static Mode {
    MODES
        .iter()
        .chain(SPECIAL)
        .find(|m| m.name == name)
        .unwrap_or(&MODES[0])
}

/// The mode for a file, by file name or extension.
pub(crate) fn for_path(path: &Path) -> &'static Mode {
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    MODES
        .iter()
        .find(|m| m.file_names.contains(&file_name))
        .or_else(|| {
            MODES
                .iter()
                .find(|m| m.extensions.iter().any(|e| e.eq_ignore_ascii_case(ext)))
        })
        .unwrap_or(&MODES[0])
}

/// Highlights consecutive lines, carrying multi-line state from one to the next.
pub struct Highlighter {
    syntax: &'static Syntax,
    /// Index into `syntax.blocks` of the construct the next line starts in.
    open_block: Option<usize>,
}

impl Highlighter {
    /// A highlighter for `buffer` positioned at `first_line`, or `None` when
    /// the buffer's mode has no syntax rules.
    pub fn new(buffer: &Buffer, first_line: usize) -> Option<Self> {
        let syntax = by_name(buffer.major_mode()).syntax.as_ref()?;
        let mut h = Self {
            syntax,
            open_block: None,
        };
        if !syntax.blocks.is_empty() && first_line > 0 {
            // One copy of the scanned range is much cheaper than a copy per line.
            let start = buffer.line_to_char(first_line.saturating_sub(SCAN_BACK));
            let end = buffer.line_to_char(first_line);
            let text = buffer.slice(start, end);
            for line in text.strip_suffix('\n').unwrap_or(&text).split('\n') {
                h.skip_line(line);
            }
        }
        Some(h)
    }

    /// Updates the multi-line state for a line without computing spans.
    /// Works on bytes: every delimiter is ASCII, so it is much faster than
    /// [`Highlighter::line`] and is used for the lines above the window.
    fn skip_line(&mut self, text: &str) {
        if text.len() > MAX_LINE {
            return;
        }
        let bytes = text.as_bytes();
        let syn = self.syntax;
        let mut i = 0;
        if let Some(b) = self.open_block {
            let close = syn.blocks[b].close;
            match find_bytes(bytes, 0, close) {
                Some(end) => {
                    i = end + close.len();
                    self.open_block = None;
                }
                None => return,
            }
        }
        while i < bytes.len() {
            let c = bytes[i];
            if let Some((b, block)) = syn
                .blocks
                .iter()
                .enumerate()
                .find(|(_, b)| bytes[i..].starts_with(b.open.as_bytes()))
            {
                match find_bytes(bytes, i + block.open.len(), block.close) {
                    Some(end) => i = end + block.close.len(),
                    None => {
                        self.open_block = Some(b);
                        return;
                    }
                }
            } else if syn
                .line_comments
                .iter()
                .any(|p| bytes[i..].starts_with(p.as_bytes()))
            {
                return;
            } else if c.is_ascii() && syn.quotes.contains(&char::from(c)) {
                if c == b'\'' && syn.lifetimes {
                    // `i` is a char boundary: `'` is ASCII.
                    let mut rest = text[i + 1..].chars();
                    let literal = match rest.next() {
                        Some('\\') => true,
                        Some(_) => rest.next() == Some('\''),
                        None => false,
                    };
                    if !literal {
                        i += 1;
                        continue;
                    }
                }
                i += 1;
                while i < bytes.len() && bytes[i] != c {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
            } else {
                i += 1;
            }
        }
    }

    /// Spans of the next line, in order.
    pub fn line(&mut self, text: &str) -> Vec<Span> {
        if text.len() > MAX_LINE {
            return Vec::new();
        }
        let chars: Vec<char> = text.chars().collect();
        let n = chars.len();
        let syn = self.syntax;
        let mut spans = Vec::new();
        let mut i = 0;
        if let Some(b) = self.open_block {
            let block = &syn.blocks[b];
            match find(&chars, 0, block.close) {
                Some(end) => {
                    let end = end + block.close.chars().count();
                    spans.push(span(0, end, block.kind));
                    self.open_block = None;
                    i = end;
                }
                None => {
                    spans.push(span(0, n, block.kind));
                    return spans;
                }
            }
        }
        while i < n {
            let c = chars[i];
            if let Some((b, block)) = syn
                .blocks
                .iter()
                .enumerate()
                .find(|(_, b)| starts_with(&chars, i, b.open))
            {
                let body = i + block.open.chars().count();
                match find(&chars, body, block.close) {
                    Some(end) => {
                        let end = end + block.close.chars().count();
                        spans.push(span(i, end, block.kind));
                        i = end;
                    }
                    None => {
                        spans.push(span(i, n, block.kind));
                        self.open_block = Some(b);
                        return spans;
                    }
                }
            } else if syn.line_comments.iter().any(|p| starts_with(&chars, i, p)) {
                spans.push(span(i, n, SyntaxKind::Comment));
                return spans;
            } else if syn.quotes.contains(&c) {
                if c == '\'' && syn.lifetimes && !is_char_literal(&chars, i) {
                    i += 1;
                    continue;
                }
                let end = string_end(&chars, i, c);
                spans.push(span(i, end, SyntaxKind::String));
                i = end;
            } else if c.is_ascii_digit() && (i == 0 || !is_word(chars[i - 1])) {
                let mut end = i + 1;
                while end < n
                    && (is_word(chars[end])
                        || (chars[end] == '.'
                            && chars.get(end + 1).is_some_and(char::is_ascii_digit)))
                {
                    end += 1;
                }
                spans.push(span(i, end, SyntaxKind::Number));
                i = end;
            } else if is_word_start(c) && (i == 0 || !is_word(chars[i - 1])) {
                let mut end = i + 1;
                while end < n && (is_word(chars[end]) || (chars[end] == '-' && c == '@')) {
                    end += 1;
                }
                let word: String = chars[i..end].iter().collect();
                let kind = if syn.keywords.contains(&word.as_str()) {
                    Some(SyntaxKind::Keyword)
                } else if syn.types.contains(&word.as_str())
                    || (syn.capitalized_types
                        && c.is_uppercase()
                        && word.chars().any(char::is_lowercase))
                {
                    Some(SyntaxKind::Type)
                } else if syn.constants.contains(&word.as_str()) {
                    Some(SyntaxKind::Constant)
                } else {
                    None
                };
                if !is_word(c) && kind != Some(SyntaxKind::Keyword) {
                    // `!x`, `@Decorator`, `.field`: classify what follows.
                    i += 1;
                    continue;
                }
                if let Some(kind) = kind {
                    spans.push(span(i, end, kind));
                }
                i = end;
            } else {
                i += 1;
            }
        }
        spans
    }
}

fn span(start: usize, end: usize, kind: SyntaxKind) -> Span {
    Span { start, end, kind }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Keywords may start with `#` (C preprocessor), `@` (CSS) or `.` / `!`
/// (`.PHONY`, `!important`).
fn is_word_start(c: char) -> bool {
    is_word(c) || matches!(c, '#' | '@' | '.' | '!')
}

fn starts_with(chars: &[char], at: usize, pat: &str) -> bool {
    !pat.is_empty()
        && pat
            .chars()
            .enumerate()
            .all(|(k, p)| chars.get(at + k) == Some(&p))
}

fn find_bytes(bytes: &[u8], from: usize, pat: &str) -> Option<usize> {
    let pat = pat.as_bytes();
    (from..bytes.len()).find(|&i| bytes[i..].starts_with(pat))
}

/// Position of the first occurrence of `pat` at or after `from`.
fn find(chars: &[char], from: usize, pat: &str) -> Option<usize> {
    (from..chars.len()).find(|&i| starts_with(chars, i, pat))
}

/// End (exclusive) of the string starting with quote `q` at `start`; strings
/// end at the end of the line if unterminated.
fn string_end(chars: &[char], start: usize, q: char) -> usize {
    let mut i = start + 1;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 2,
            c if c == q => return i + 1,
            _ => i += 1,
        }
    }
    chars.len()
}

/// `'a'` or `'\n'` (rather than a lifetime `'a`).
fn is_char_literal(chars: &[char], i: usize) -> bool {
    match chars.get(i + 1) {
        Some('\\') => true,
        Some(_) => chars.get(i + 2) == Some(&'\''),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spans(mode: &str, lines: &[&str]) -> Vec<Vec<(String, SyntaxKind)>> {
        let mut b = Buffer::from_text("t", &lines.join("\n"));
        b.set_major_mode(mode);
        let mut h = Highlighter::new(&b, 0).unwrap();
        lines
            .iter()
            .map(|l| {
                let chars: Vec<char> = l.chars().collect();
                h.line(l)
                    .into_iter()
                    .map(|s| (chars[s.start..s.end].iter().collect(), s.kind))
                    .collect()
            })
            .collect()
    }

    fn s(text: &str, kind: SyntaxKind) -> (String, SyntaxKind) {
        (text.to_owned(), kind)
    }

    #[test]
    fn modes_by_file_name() {
        assert_eq!(for_path(Path::new("/a/main.rs")).name, "rust-mode");
        assert_eq!(for_path(Path::new("x.TS")).name, "typescript-mode");
        assert_eq!(for_path(Path::new("Makefile")).name, "makefile-mode");
        assert_eq!(for_path(Path::new("notes")).name, "fundamental-mode");
        assert_eq!(by_name("nope").name, "fundamental-mode");
    }

    #[test]
    fn rust_tokens() {
        use SyntaxKind::*;
        let out = spans(
            "rust-mode",
            &["fn main<'a>(x: &'a str) -> Vec<u8> { let c = 'x'; \"s\\\"\" } // hi 1"],
        );
        assert_eq!(
            out[0],
            vec![
                s("fn", Keyword),
                s("str", Type),
                s("Vec", Type),
                s("u8", Type),
                s("let", Keyword),
                s("'x'", String),
                s("\"s\\\"\"", String),
                s("// hi 1", Comment),
            ]
        );
    }

    #[test]
    fn block_comments_span_lines() {
        use SyntaxKind::*;
        let out = spans("c-mode", &["int x = 0x1F; /* a", "still */ return 1.5;"]);
        assert_eq!(
            out[0],
            vec![s("int", Type), s("0x1F", Number), s("/* a", Comment)]
        );
        assert_eq!(
            out[1],
            vec![
                s("still */", Comment),
                s("return", Keyword),
                s("1.5", Number)
            ]
        );
    }

    #[test]
    fn starts_inside_comment_found_by_scanning_back() {
        let mut b = Buffer::from_text("t", "/*\nx\ny */ z");
        b.set_major_mode("rust-mode");
        let mut h = Highlighter::new(&b, 1).unwrap();
        assert_eq!(h.line("x")[0].kind, SyntaxKind::Comment);
        assert_eq!(h.line("y */ z").len(), 1);
    }

    #[test]
    fn fast_scan_tracks_the_same_state() {
        let lines = [
            "let a = '\"'; /* open",
            "still \"*/\" closed? */ let s = \"/*\";",
            "let c = 'é'; let l: &'a str; /* x */ /*",
            "*/ // /* not a block",
            "`template /* in string",
            "*/ still template` /* real",
        ];
        for mode in ["rust-mode", "javascript-mode"] {
            let syntax = by_name(mode).syntax.as_ref().unwrap();
            let mut slow = Highlighter {
                syntax,
                open_block: None,
            };
            let mut fast = Highlighter {
                syntax,
                open_block: None,
            };
            for line in lines {
                slow.line(line);
                fast.skip_line(line);
                assert_eq!(slow.open_block, fast.open_block, "{mode}: {line}");
            }
        }
    }

    #[test]
    fn no_syntax_for_fundamental() {
        assert!(Highlighter::new(&Buffer::new("t"), 0).is_none());
    }
}
