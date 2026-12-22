use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use rustmacs_editor::{Config, Editor};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const USAGE: &str = "\
Usage: rustmacs [OPTIONS] [FILE]...

Options:
  -h, --help       Print help
  -V, --version    Print version
";

#[derive(Debug, PartialEq, Eq)]
enum Action {
    Help,
    Version,
    Edit(Vec<String>),
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Action, String> {
    let mut files = Vec::new();
    let mut only_files = false;
    for arg in args {
        if only_files {
            files.push(arg);
            continue;
        }
        match arg.as_str() {
            "-h" | "--help" => return Ok(Action::Help),
            "-V" | "--version" => return Ok(Action::Version),
            "--" => only_files = true,
            s if s.starts_with('-') && s != "-" => return Err(format!("unknown option: {s}")),
            _ => files.push(arg),
        }
    }
    Ok(Action::Edit(files))
}

fn main() -> ExitCode {
    match parse_args(std::env::args().skip(1)) {
        Ok(Action::Help) => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Action::Version) => {
            println!("rustmacs {VERSION}");
            ExitCode::SUCCESS
        }
        Ok(Action::Edit(files)) => edit(&files),
        Err(msg) => {
            eprintln!("rustmacs: {msg}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn edit(files: &[String]) -> ExitCode {
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        eprintln!("rustmacs: standard input and output must be a terminal");
        return ExitCode::FAILURE;
    }
    let (config, config_error) = load_config();
    let mut editor = Editor::new(config);
    let mut errors = Vec::new();
    // Open in reverse so the first file ends up displayed.
    for file in files.iter().rev() {
        if let Err(e) = editor.open_file(Path::new(file)) {
            errors.push(e);
        }
    }
    if let Some(e) = errors.into_iter().next().or(config_error) {
        editor.message(e);
    } else if editor.current_message().is_none() {
        editor.message(format!("Welcome to rustmacs {VERSION} — C-x C-c to quit"));
    }
    match rustmacs_tui::run(&mut editor) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("rustmacs: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `$XDG_CONFIG_HOME/rustmacs/config.toml`, falling back to `~/.config/rustmacs/config.toml`.
fn config_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(|home| PathBuf::from(home).join(".config"))
        })?;
    Some(base.join("rustmacs").join("config.toml"))
}

/// Loads the config; on error, returns defaults and the message to show.
fn load_config() -> (Config, Option<String>) {
    let Some(path) = config_path() else {
        return (Config::default(), None);
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => match Config::from_toml(&text) {
            Ok(config) => (config, None),
            Err(e) => (Config::default(), Some(format!("{}: {e}", path.display()))),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Config::default(), None),
        Err(e) => (Config::default(), Some(format!("{}: {e}", path.display()))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Action, String> {
        parse_args(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn no_args_opens_nothing() {
        assert_eq!(parse(&[]), Ok(Action::Edit(vec![])));
    }

    #[test]
    fn help_and_version() {
        assert_eq!(parse(&["--help"]), Ok(Action::Help));
        assert_eq!(parse(&["-V"]), Ok(Action::Version));
    }

    #[test]
    fn files_and_double_dash() {
        assert_eq!(
            parse(&["a.txt", "--", "-b.txt"]),
            Ok(Action::Edit(vec!["a.txt".into(), "-b.txt".into()]))
        );
    }

    #[test]
    fn unknown_option_is_error() {
        assert!(parse(&["--bogus"]).is_err());
    }
}
