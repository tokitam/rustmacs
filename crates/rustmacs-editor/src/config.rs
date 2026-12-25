//! Static settings loaded from `config.toml`.

use std::fmt;
use std::str::FromStr;

use serde::Deserialize;

use crate::modes::SyntaxKind;

/// A terminal color: an ANSI palette index or 24-bit RGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "ColorSpec")]
pub enum Color {
    Ansi(u8),
    Rgb(u8, u8, u8),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ColorSpec {
    Index(u8),
    Name(String),
}

impl TryFrom<ColorSpec> for Color {
    type Error = String;

    fn try_from(spec: ColorSpec) -> Result<Self, Self::Error> {
        match spec {
            ColorSpec::Index(n) => Ok(Self::Ansi(n)),
            ColorSpec::Name(s) => s.parse(),
        }
    }
}

const COLOR_NAMES: [&str; 16] = [
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "magenta",
    "cyan",
    "white",
    "bright_black",
    "bright_red",
    "bright_green",
    "bright_yellow",
    "bright_blue",
    "bright_magenta",
    "bright_cyan",
    "bright_white",
];

impl FromStr for Color {
    type Err = String;

    /// Accepts `#rrggbb`, an ANSI color name (`blue`, `bright_red`, ...) or `grey`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if let Some(hex) = s.strip_prefix('#') {
            let channel = |i: usize| {
                hex.get(i..i + 2)
                    .and_then(|h| u8::from_str_radix(h, 16).ok())
            };
            return match (hex.len(), channel(0), channel(2), channel(4)) {
                (6, Some(r), Some(g), Some(b)) => Ok(Self::Rgb(r, g, b)),
                _ => Err(format!("invalid color: {s}")),
            };
        }
        let name = s.to_ascii_lowercase().replace(['-', ' '], "_");
        let name = match name.as_str() {
            "grey" | "gray" | "dark_grey" | "dark_gray" => "bright_black",
            other => other,
        };
        COLOR_NAMES
            .iter()
            .position(|n| *n == name)
            .map(|i| Self::Ansi(i as u8))
            .ok_or_else(|| format!("invalid color: {s}"))
    }
}

/// Display attributes. Unset colors use the terminal default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Face {
    pub fg: Option<Color>,
    pub bg: Option<Color>,
    pub bold: bool,
    pub reverse: bool,
    pub underline: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Theme {
    pub region: Face,
    pub isearch: Face,
    pub lazy_highlight: Face,
    pub mode_line: Face,
    /// Mode lines of windows other than the selected one.
    pub mode_line_inactive: Face,
    pub minibuffer_prompt: Face,
    /// The `\` and `$` markers for wrapped and truncated lines, and the
    /// divider between side-by-side windows.
    pub fringe: Face,
    pub keyword: Face,
    #[serde(rename = "type")]
    pub type_: Face,
    pub constant: Face,
    pub string: Face,
    pub comment: Face,
    pub number: Face,
}

impl Theme {
    /// The face for a syntax-highlighted span.
    pub fn syntax(&self, kind: SyntaxKind) -> Face {
        match kind {
            SyntaxKind::Keyword => self.keyword,
            SyntaxKind::Type => self.type_,
            SyntaxKind::Constant => self.constant,
            SyntaxKind::String => self.string,
            SyntaxKind::Comment => self.comment,
            SyntaxKind::Number => self.number,
        }
    }
}

fn fg(color: u8) -> Face {
    Face {
        fg: Some(Color::Ansi(color)),
        ..Face::default()
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            region: Face {
                fg: Some(Color::Ansi(15)),
                bg: Some(Color::Ansi(4)),
                ..Face::default()
            },
            isearch: Face {
                fg: Some(Color::Ansi(15)),
                bg: Some(Color::Ansi(5)),
                ..Face::default()
            },
            lazy_highlight: Face {
                fg: Some(Color::Ansi(0)),
                bg: Some(Color::Ansi(6)),
                ..Face::default()
            },
            // Rust orange (#d75f00 in the 256-color palette).
            mode_line: Face {
                fg: Some(Color::Ansi(231)),
                bg: Some(Color::Ansi(166)),
                bold: true,
                ..Face::default()
            },
            mode_line_inactive: Face {
                fg: Some(Color::Ansi(252)),
                bg: Some(Color::Ansi(239)),
                ..Face::default()
            },
            minibuffer_prompt: Face {
                fg: Some(Color::Ansi(6)),
                bold: true,
                ..Face::default()
            },
            fringe: fg(8),
            // Rust orange again, a shade lighter than the mode line.
            keyword: fg(208),
            type_: fg(6),
            constant: fg(5),
            string: fg(2),
            comment: fg(8),
            number: fg(5),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub tab_width: usize,
    /// Insert a TAB character for `indent-for-tab-command` instead of spaces.
    pub indent_tabs_mode: bool,
    /// Truncate long lines instead of wrapping them.
    pub truncate_lines: bool,
    /// Move the `.ooOOOOOoo.` wave along the mode line.
    pub mode_line_animation: bool,
    /// Copy killed text to the system clipboard with OSC 52.
    pub clipboard: bool,
    pub theme: Theme,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            tab_width: 8,
            indent_tabs_mode: false,
            truncate_lines: false,
            mode_line_animation: true,
            clipboard: true,
            theme: Theme::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigError(String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Parses `config.toml` contents.
    pub fn from_toml(s: &str) -> Result<Self, ConfigError> {
        let config: Self = toml::from_str(s).map_err(|e| ConfigError(e.message().to_owned()))?;
        if !(1..=16).contains(&config.tab_width) {
            return Err(ConfigError("tab_width must be between 1 and 16".into()));
        }
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_is_default() {
        assert_eq!(Config::from_toml("").unwrap(), Config::default());
    }

    #[test]
    fn parse_settings_and_theme() {
        let c = Config::from_toml(
            r##"
            tab_width = 4
            truncate_lines = true
            [theme.region]
            bg = "#203040"
            fg = 15
            [theme.mode_line]
            bg = "bright_blue"
            bold = true
            [theme.type]
            fg = "yellow"
            "##,
        )
        .unwrap();
        assert_eq!(c.tab_width, 4);
        assert!(c.truncate_lines);
        assert_eq!(c.theme.region.bg, Some(Color::Rgb(0x20, 0x30, 0x40)));
        assert_eq!(c.theme.region.fg, Some(Color::Ansi(15)));
        assert_eq!(c.theme.mode_line.bg, Some(Color::Ansi(12)));
        assert_eq!(c.theme.isearch, Theme::default().isearch);
        assert_eq!(c.theme.syntax(SyntaxKind::Type).fg, Some(Color::Ansi(3)));
    }

    #[test]
    fn rejects_unknown_and_invalid() {
        assert!(Config::from_toml("tab_widht = 4").is_err());
        assert!(Config::from_toml("tab_width = 0").is_err());
        assert!(Config::from_toml("[theme.region]\nbg = \"#12\"").is_err());
    }
}
