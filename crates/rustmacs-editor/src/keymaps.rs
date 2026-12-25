//! Default key bindings. See `docs/keybindings.md`.

use std::collections::HashMap;

use rustmacs_keymap::Keymap;

const GLOBAL: &[(&str, &str)] = &[
    // Movement
    ("C-f", "forward-char"),
    ("<right>", "forward-char"),
    ("C-b", "backward-char"),
    ("<left>", "backward-char"),
    ("C-n", "next-line"),
    ("<down>", "next-line"),
    ("C-p", "previous-line"),
    ("<up>", "previous-line"),
    ("C-a", "move-beginning-of-line"),
    ("<home>", "move-beginning-of-line"),
    ("C-e", "move-end-of-line"),
    ("<end>", "move-end-of-line"),
    ("M-f", "forward-word"),
    ("M-b", "backward-word"),
    ("C-v", "scroll-up-command"),
    ("<next>", "scroll-up-command"),
    ("M-v", "scroll-down-command"),
    ("<prior>", "scroll-down-command"),
    ("M-<", "beginning-of-buffer"),
    ("M->", "end-of-buffer"),
    ("C-l", "recenter-top-bottom"),
    ("M-g g", "goto-line"),
    ("M-g M-g", "goto-line"),
    // Editing
    ("RET", "newline"),
    ("C-j", "newline"),
    ("C-d", "delete-char"),
    ("<delete>", "delete-char"),
    ("DEL", "delete-backward-char"),
    ("M-d", "kill-word"),
    ("M-DEL", "backward-kill-word"),
    ("C-k", "kill-line"),
    ("C-SPC", "set-mark-command"),
    ("C-@", "set-mark-command"),
    ("C-x C-x", "exchange-point-and-mark"),
    ("C-w", "kill-region"),
    ("M-w", "kill-ring-save"),
    ("C-y", "yank"),
    ("M-y", "yank-pop"),
    ("C-/", "undo"),
    ("C-_", "undo"),
    ("C-x u", "undo"),
    ("C-t", "transpose-chars"),
    ("M-t", "transpose-words"),
    ("M-u", "upcase-word"),
    ("M-l", "downcase-word"),
    ("M-c", "capitalize-word"),
    ("C-o", "open-line"),
    ("TAB", "indent-for-tab-command"),
    ("C-q", "quoted-insert"),
    // Files and editor
    ("C-x C-f", "find-file"),
    ("C-x C-s", "save-buffer"),
    ("C-x C-w", "write-file"),
    ("C-x C-c", "save-buffers-kill-terminal"),
    ("C-g", "keyboard-quit"),
    ("M-x", "execute-extended-command"),
    ("C-u", "universal-argument"),
    ("M--", "negative-argument"),
    ("C-x x t", "toggle-truncate-lines"),
    ("C-x h", "mark-whole-buffer"),
    ("C-x s", "save-some-buffers"),
    // Buffers
    ("C-x b", "switch-to-buffer"),
    ("C-x k", "kill-buffer"),
    ("C-x C-b", "list-buffers"),
    ("C-x <left>", "previous-buffer"),
    ("C-x <right>", "next-buffer"),
    // Windows
    ("C-x 2", "split-window-below"),
    ("C-x 3", "split-window-right"),
    ("C-x 0", "delete-window"),
    ("C-x 1", "delete-other-windows"),
    ("C-x o", "other-window"),
    ("C-M-v", "scroll-other-window"),
    // Search
    ("C-s", "isearch-forward"),
    ("C-r", "isearch-backward"),
    ("C-M-s", "isearch-forward-regexp"),
    ("C-M-r", "isearch-backward-regexp"),
    ("M-%", "query-replace"),
    ("C-M-%", "query-replace-regexp"),
];

/// `*Buffer List*` (`buffer-menu-mode`).
const BUFFER_MENU: &[(&str, &str)] = &[
    ("RET", "buffer-menu-select"),
    ("f", "buffer-menu-select"),
    ("o", "buffer-menu-other-window"),
    ("d", "buffer-menu-delete"),
    ("k", "buffer-menu-delete"),
    ("u", "buffer-menu-unmark"),
    ("x", "buffer-menu-execute"),
    ("g", "buffer-menu-refresh"),
    ("q", "quit-window"),
    ("n", "next-line"),
    ("p", "previous-line"),
    ("SPC", "next-line"),
];

const MINIBUFFER: &[(&str, &str)] = &[
    ("RET", "exit-minibuffer"),
    ("C-j", "exit-minibuffer"),
    ("TAB", "minibuffer-complete"),
    ("M-p", "previous-history-element"),
    ("<up>", "previous-history-element"),
    ("M-n", "next-history-element"),
    ("<down>", "next-history-element"),
];

fn build(bindings: &[(&str, &str)]) -> Keymap {
    let mut map = Keymap::new();
    for (keys, command) in bindings {
        // The tables are constant and covered by tests.
        if map.bind_str(keys, *command).is_err() {
            debug_assert!(false, "invalid key notation: {keys}");
        }
    }
    map
}

pub(crate) fn global() -> Keymap {
    let mut map = build(GLOBAL);
    for d in '0'..='9' {
        map.bind(&[rustmacs_keymap::Key::meta(d)], "digit-argument");
    }
    map
}

pub(crate) fn minibuffer() -> Keymap {
    build(MINIBUFFER)
}

/// Major-mode keymaps, looked up before the global map.
pub(crate) fn modes() -> HashMap<&'static str, Keymap> {
    HashMap::from([("buffer-menu-mode", build(BUFFER_MENU))])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::builtins;

    #[test]
    fn all_bindings_parse_and_name_existing_commands() {
        let registry = builtins();
        for (keys, command) in GLOBAL.iter().chain(MINIBUFFER).chain(BUFFER_MENU) {
            assert!(rustmacs_keymap::parse_keys(keys).is_ok(), "{keys}");
            assert!(registry.get(command).is_some(), "{command}");
        }
        assert!(registry.get("digit-argument").is_some());
    }
}
