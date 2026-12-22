//! File-name helpers: `~` expansion, abbreviation and completion.

use std::fs;
use std::path::{MAIN_SEPARATOR, Path, PathBuf};

pub(crate) fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

fn is_separator(c: char) -> bool {
    c == '/' || c == MAIN_SEPARATOR
}

/// Expands a leading `~` to the home directory.
pub(crate) fn expand_path(input: &str) -> PathBuf {
    if let Some(rest) = input.strip_prefix('~') {
        if rest.is_empty() || rest.starts_with(is_separator) {
            if let Some(home) = home_dir() {
                return home.join(rest.trim_start_matches(is_separator));
            }
        }
    }
    PathBuf::from(input)
}

/// Replaces the home directory prefix with `~`.
pub(crate) fn abbreviate(path: &Path) -> String {
    if let Some(home) = home_dir() {
        if let Ok(rest) = path.strip_prefix(&home) {
            return if rest.as_os_str().is_empty() {
                "~".into()
            } else {
                format!("~{MAIN_SEPARATOR}{}", rest.display())
            };
        }
    }
    path.display().to_string()
}

/// Directory to start file prompts in, with a trailing separator.
pub(crate) fn directory_prompt(dir: &Path) -> String {
    let mut s = abbreviate(dir);
    if !s.ends_with(is_separator) {
        s.push(MAIN_SEPARATOR);
    }
    s
}

/// Completion candidates for a file name being typed. Directories end with a separator.
pub(crate) fn file_candidates(input: &str) -> Vec<String> {
    let (dir_part, prefix) = match input.rfind(is_separator) {
        Some(i) => input.split_at(i + 1),
        None => ("", input),
    };
    let dir = if dir_part.is_empty() {
        PathBuf::from(".")
    } else {
        expand_path(dir_part)
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            if !name.starts_with(prefix) {
                return None;
            }
            let sep = if entry.path().is_dir() {
                MAIN_SEPARATOR.to_string()
            } else {
                String::new()
            };
            Some(format!("{dir_part}{name}{sep}"))
        })
        .collect();
    out.sort();
    out
}

/// The longest common prefix of `items` (by chars).
pub(crate) fn common_prefix(items: &[String]) -> String {
    let Some(first) = items.first() else {
        return String::new();
    };
    let mut len = first.len();
    for item in &items[1..] {
        len = first
            .char_indices()
            .zip(item.chars())
            .take_while(|((_, a), b)| a == b)
            .last()
            .map_or(0, |((i, a), _)| i + a.len_utf8())
            .min(len);
    }
    first[..len].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_prefix_of_candidates() {
        let v = |s: &[&str]| s.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            common_prefix(&v(&["forward-char", "forward-word"])),
            "forward-"
        );
        assert_eq!(common_prefix(&v(&["日本語", "日本"])), "日本");
        assert_eq!(common_prefix(&v(&["a", "b"])), "");
        assert_eq!(common_prefix(&v(&["same"])), "same");
    }

    #[test]
    fn completes_files_in_directory() {
        let dir = std::env::temp_dir().join(format!("rustmacs-complete-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("alpha.txt"), "").unwrap();
        fs::write(dir.join("beta.txt"), "").unwrap();
        let base = format!("{}{MAIN_SEPARATOR}", dir.display());
        assert_eq!(
            file_candidates(&format!("{base}al")),
            vec![format!("{base}alpha.txt")]
        );
        assert_eq!(
            file_candidates(&format!("{base}s")),
            vec![format!("{base}sub{MAIN_SEPARATOR}")]
        );
        assert_eq!(file_candidates(&base).len(), 3);
        let _ = fs::remove_dir_all(dir);
    }
}
