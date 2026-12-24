//! The editor: buffers, the command loop and what the front-end displays.

use std::collections::{HashMap, HashSet};
use std::mem;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rustmacs_core::search::Searcher;
use rustmacs_core::{Buffer, KillRing, LineEnding};
use rustmacs_keymap::{Key, KeyCode, Keymap, Lookup, format_keys};

use crate::commands::{self, CommandContext, CommandError, CommandResult, Registry};
use crate::config::Config;
use crate::isearch::{self, Isearch};
use crate::keymaps;
use crate::minibuffer::{Completion, Minibuffer};
use crate::modes;
use crate::replace::{self, QueryReplace};
use crate::view::{self, Geom};
use crate::window::{MIN_HEIGHT, MIN_WIDTH, Node, Rect, Split, Window};

/// Lines kept in `*Messages*`.
const MESSAGE_LOG_MAX: usize = 1000;

/// How often visible buffers are checked for changes on disk while typing.
const DISK_CHECK_INTERVAL: Duration = Duration::from_secs(2);

pub(crate) const SCRATCH: &str = "*scratch*";
pub(crate) const MESSAGES: &str = "*Messages*";

/// A numeric prefix argument being entered (`C-u`, `C-u 5`, `M-3`, `M--`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PrefixArg {
    pub universal: u32,
    pub digits: Option<i64>,
    pub negative: bool,
}

impl PrefixArg {
    pub fn numeric(value: i64) -> Self {
        Self {
            universal: 0,
            digits: Some(value),
            negative: false,
        }
    }

    pub fn value(&self) -> i64 {
        let v = match self.digits {
            Some(d) => d,
            None if self.universal > 0 => 4i64.saturating_pow(self.universal),
            None => 1,
        };
        if self.negative { -v } else { v }
    }

    fn describe(&self) -> String {
        let sign = if self.negative { "-" } else { "" };
        match self.digits {
            Some(d) => format!("C-u {sign}{d}-"),
            None if self.universal > 0 => {
                format!("{}{sign}-", vec!["C-u"; self.universal as usize].join(" "))
            }
            None => format!("C-u {sign}-"),
        }
    }
}

pub(crate) type KeyHandler = Box<dyn FnOnce(&mut Editor, Key)>;
pub(crate) type AnswerHandler = Box<dyn FnOnce(&mut Editor, bool)>;

/// Reads a single key (for `y-or-n` questions and `quoted-insert`).
pub(crate) struct KeyReader {
    pub prompt: String,
    pub handler: KeyHandler,
}

/// Contents of the bottom line of the screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EchoLine {
    pub prompt: String,
    pub text: String,
    /// Display column of the cursor when it belongs in the echo area.
    pub cursor: Option<usize>,
}

/// Ranges (char positions in the current buffer) to highlight.
#[derive(Clone, Debug, Default)]
pub struct Highlights {
    pub region: Option<(usize, usize)>,
    pub current_match: Option<(usize, usize)>,
    /// Other occurrences of the search string or regexp.
    pub lazy: Option<Searcher>,
}

/// What the front-end needs to draw one window.
pub struct WindowView<'a> {
    pub buffer: &'a Buffer,
    pub window: Window,
    pub point: usize,
    /// The window's area; its last row is the mode line.
    pub rect: Rect,
    pub selected: bool,
    pub mode_line: String,
    /// Wrap width of text rows, or `None` when long lines are truncated.
    pub wrap: Option<usize>,
}

enum Found {
    Command(String),
    Prefix,
    Undefined,
}

pub struct Editor {
    pub(crate) buffers: Vec<Buffer>,
    /// Buffer indices, most recently shown first.
    pub(crate) buffer_order: Vec<usize>,
    pub(crate) windows: Vec<Window>,
    pub(crate) tree: Node,
    pub(crate) selected: usize,
    pub(crate) minibuffer: Option<Minibuffer>,
    pub(crate) kill_ring: KillRing,
    pub(crate) config: Config,
    global_map: Keymap,
    minibuffer_map: Keymap,
    mode_maps: HashMap<&'static str, Keymap>,
    commands: Registry,
    pending_keys: Vec<Key>,
    esc_pending: bool,
    pub(crate) prefix: Option<PrefixArg>,
    pub(crate) last_command: String,
    pub(crate) this_command: String,
    pub(crate) goal_column: Option<usize>,
    insert_streak: usize,
    pub(crate) recenter_step: usize,
    message: Option<String>,
    pub(crate) key_reader: Option<KeyReader>,
    pub(crate) isearch: Option<Isearch>,
    pub(crate) last_search: Option<String>,
    pub(crate) last_regex_search: Option<String>,
    pub(crate) query_replace: Option<QueryReplace>,
    pub(crate) histories: HashMap<&'static str, Vec<String>>,
    pub(crate) deferred_command: Option<(String, Option<PrefixArg>)>,
    pub(crate) pending_paste: Option<String>,
    size: (u16, u16),
    pub(crate) redraw_requested: bool,
    pub(crate) quit: bool,
    /// The start-up screen is shown until the first input.
    splash: bool,
    /// Text to copy to the system clipboard (OSC 52), set by kills.
    pub(crate) clipboard: Option<String>,
    /// Buffers listed in `*Buffer List*`, one per line after the header,
    /// and whether each was the current buffer.
    pub(crate) buffer_menu: Vec<(String, bool)>,
    /// Files whose change on disk was already reported.
    pub(crate) disk_warned: HashSet<PathBuf>,
    last_disk_check: Option<Instant>,
}

impl Editor {
    pub fn new(config: Config) -> Self {
        let mut ed = Self {
            buffers: vec![Buffer::new(SCRATCH)],
            buffer_order: vec![0],
            windows: vec![Window::default()],
            tree: Node::Leaf(0),
            selected: 0,
            minibuffer: None,
            kill_ring: KillRing::default(),
            config,
            global_map: keymaps::global(),
            minibuffer_map: keymaps::minibuffer(),
            mode_maps: keymaps::modes(),
            commands: commands::builtins(),
            pending_keys: Vec::new(),
            esc_pending: false,
            prefix: None,
            last_command: String::new(),
            this_command: String::new(),
            goal_column: None,
            insert_streak: 0,
            recenter_step: 0,
            message: None,
            key_reader: None,
            isearch: None,
            last_search: None,
            last_regex_search: None,
            query_replace: None,
            histories: HashMap::new(),
            deferred_command: None,
            pending_paste: None,
            size: (80, 24),
            redraw_requested: false,
            quit: false,
            splash: true,
            clipboard: None,
            buffer_menu: Vec::new(),
            disk_warned: HashSet::new(),
            last_disk_check: None,
        };
        ed.messages_buffer();
        ed
    }

    /// True while the start-up screen should be drawn instead of the empty
    /// `*scratch*` buffer.
    pub fn show_splash(&self) -> bool {
        let b = self.buffer();
        self.splash && self.windows.len() == 1 && b.name() == SCRATCH && b.len_chars() == 0
    }

    // ---- Read-only state for the front-end -------------------------------

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Index of the buffer shown in the selected window.
    pub(crate) fn cur(&self) -> usize {
        self.windows[self.selected].buffer
    }

    /// The buffer shown in the selected window.
    pub fn buffer(&self) -> &Buffer {
        &self.buffers[self.cur()]
    }

    /// The selected window.
    pub fn window(&self) -> Window {
        self.windows[self.selected]
    }

    pub fn window_count(&self) -> usize {
        self.windows.len()
    }

    /// Names of all buffers, in creation order.
    pub fn buffer_names(&self) -> impl Iterator<Item = &str> {
        self.buffers.iter().map(Buffer::name)
    }

    pub fn size(&self) -> (u16, u16) {
        self.size
    }

    pub fn should_quit(&self) -> bool {
        self.quit
    }

    /// True once after `C-l` asked for a full redraw.
    pub fn take_redraw_request(&mut self) -> bool {
        mem::take(&mut self.redraw_requested)
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        self.size = (width, height);
        self.ensure_point_visible();
    }

    /// Shows `text` in the echo area and logs it in `*Messages*`.
    pub fn message(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.log_message(&text);
        self.message = Some(text);
    }

    fn log_message(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let idx = self.messages_buffer();
        let b = &mut self.buffers[idx];
        b.set_read_only(false);
        let end = b.len_chars();
        // The buffer was just made writable.
        let _ = b.insert(end, &format!("{text}\n"));
        let lines = b.len_lines();
        if lines > MESSAGE_LOG_MAX + 1 {
            let cut = b.line_to_char(lines - 1 - MESSAGE_LOG_MAX);
            let _ = b.delete(0, cut);
        }
        b.set_read_only(true);
        b.set_modified(false);
    }

    /// Index of `*Messages*`, creating it if needed.
    pub(crate) fn messages_buffer(&mut self) -> usize {
        if let Some(idx) = self.buffers.iter().position(|b| b.name() == MESSAGES) {
            return idx;
        }
        let mut b = Buffer::new(MESSAGES);
        b.disable_undo();
        b.set_read_only(true);
        b.set_major_mode("messages-buffer-mode");
        self.add_buffer(b)
    }

    /// Text killed since the last call, for the system clipboard.
    pub fn take_clipboard(&mut self) -> Option<String> {
        self.clipboard.take()
    }

    pub(crate) fn copy_to_clipboard(&mut self) {
        if self.config.clipboard {
            self.clipboard = self.kill_ring.current().map(str::to_owned);
        }
    }

    pub fn current_message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    pub fn echo_line(&self) -> EchoLine {
        let tab = self.config.tab_width;
        if let Some(reader) = &self.key_reader {
            return EchoLine {
                cursor: Some(view::str_width(&reader.prompt, tab)),
                prompt: reader.prompt.clone(),
                text: String::new(),
            };
        }
        if let Some(mb) = &self.minibuffer {
            let b = &mb.buffer;
            let cursor =
                view::str_width(&mb.prompt, tab) + view::str_width(&b.slice(0, b.point()), tab);
            let mut text = b.text();
            for msg in [&mb.message, &self.message].into_iter().flatten() {
                text.push_str(&format!(" [{msg}]"));
            }
            return EchoLine {
                prompt: mb.prompt.clone(),
                text,
                cursor: Some(cursor),
            };
        }
        let text = if let Some(is) = &self.isearch {
            is.prompt()
        } else if let Some(qr) = &self.query_replace {
            self.message.clone().unwrap_or_else(|| qr.prompt())
        } else if self.esc_pending {
            "ESC-".into()
        } else if !self.pending_keys.is_empty() {
            format!("{}-", format_keys(&self.pending_keys))
        } else if let Some(p) = &self.prefix {
            p.describe()
        } else {
            self.message.clone().unwrap_or_default()
        };
        EchoLine {
            prompt: String::new(),
            text,
            cursor: None,
        }
    }

    /// The mode line of the selected window.
    pub fn mode_line(&self) -> String {
        self.mode_line_for(self.selected)
    }

    fn window_point(&self, id: usize) -> usize {
        let w = &self.windows[id];
        if id == self.selected {
            self.buffers[w.buffer].point()
        } else {
            w.point.min(self.buffers[w.buffer].len_chars())
        }
    }

    fn mode_line_for(&self, id: usize) -> String {
        let w = &self.windows[id];
        let b = &self.buffers[w.buffer];
        let eol = match b.line_ending() {
            LineEnding::Lf => ':',
            LineEnding::Crlf => '\\',
        };
        let flags = match (b.is_read_only(), b.is_modified()) {
            (false, false) => "--",
            (false, true) => "**",
            (true, false) => "%%",
            (true, true) => "%*",
        };
        let line = b.char_to_line(self.window_point(id)) + 1;
        let mode = modes::by_name(b.major_mode()).display;
        format!(
            " rustmacs {eol}{flags}  {:<16} {:<4} L{line:<6} ({mode})",
            b.name(),
            self.position_indicator(id)
        )
    }

    fn position_indicator(&self, id: usize) -> String {
        let w = &self.windows[id];
        let b = &self.buffers[w.buffer];
        let at_top = w.top_line == 0 && w.top_row == 0;
        let (_, _, at_bottom) = Geom::new(b, &self.config, self.window_rect(id)).last_visible(w);
        match (at_top, at_bottom) {
            (true, true) => "All".into(),
            (true, false) => "Top".into(),
            (false, true) => "Bot".into(),
            (false, false) => {
                let top = b.line_to_char(w.top_line);
                format!("{}%", top * 100 / b.len_chars().max(1))
            }
        }
    }

    // ---- Window layout ----------------------------------------------------

    /// The area above the echo area, shared by the windows.
    fn frame_area(&self) -> Rect {
        Rect {
            x: 0,
            y: 0,
            width: usize::from(self.size.0),
            height: usize::from(self.size.1).saturating_sub(1),
        }
    }

    /// Window areas in cyclic order, and the dividers between side-by-side windows.
    pub(crate) fn layout(&self) -> (Vec<(usize, Rect)>, Vec<Rect>) {
        let (mut windows, mut dividers) = (Vec::new(), Vec::new());
        self.tree
            .layout(self.frame_area(), &mut windows, &mut dividers);
        (windows, dividers)
    }

    pub(crate) fn window_rect(&self, id: usize) -> Rect {
        self.layout()
            .0
            .into_iter()
            .find(|(w, _)| *w == id)
            .map_or_else(|| self.frame_area(), |(_, r)| r)
    }

    /// Everything needed to draw the windows, in cyclic order.
    pub fn window_views(&self) -> Vec<WindowView<'_>> {
        self.layout()
            .0
            .into_iter()
            .map(|(id, rect)| {
                let window = self.windows[id];
                WindowView {
                    buffer: &self.buffers[window.buffer],
                    window,
                    point: self.window_point(id),
                    rect,
                    selected: id == self.selected,
                    mode_line: self.mode_line_for(id),
                    wrap: view::wrap_width(&self.config, rect.width.max(1)),
                }
            })
            .collect()
    }

    /// One-column dividers between side-by-side windows.
    pub fn dividers(&self) -> Vec<Rect> {
        self.layout().1
    }

    /// Window indices in cyclic order.
    pub(crate) fn window_order(&self) -> Vec<usize> {
        self.tree.leaves()
    }

    /// Makes window `id` the selected window, moving point ownership to it.
    pub(crate) fn select_window(&mut self, id: usize) {
        if id == self.selected || id >= self.windows.len() {
            return;
        }
        let old = self.cur();
        self.windows[self.selected].point = self.buffers[old].point();
        self.selected = id;
        let w = self.windows[id];
        self.buffers[w.buffer].set_point(w.point);
    }

    pub(crate) fn split_window(&mut self, dir: Split) -> CommandResult {
        let rect = self.window_rect(self.selected);
        let fits = match dir {
            Split::Below => rect.height >= 2 * MIN_HEIGHT,
            Split::Right => rect.width > 2 * MIN_WIDTH,
        };
        if !fits {
            return Err("Window too small for splitting".into());
        }
        let mut new = self.windows[self.selected];
        new.point = self.buffer().point();
        new.temporary = false;
        self.windows.push(new);
        let id = self.windows.len() - 1;
        self.tree.split(self.selected, id, dir);
        Ok(())
    }

    pub(crate) fn delete_window(&mut self, id: usize) -> CommandResult {
        if self.windows.len() == 1 {
            return Err("Attempt to delete minibuffer or sole ordinary window".into());
        }
        let corner = self.window_rect(id);
        let was_selected = id == self.selected;
        self.tree.remove(id);
        self.tree.renumber(id);
        self.windows.remove(id);
        if self.selected > id {
            self.selected -= 1;
        }
        if was_selected {
            // Select the window that took over the deleted window's space.
            let next = self
                .layout()
                .0
                .into_iter()
                .find(|(_, r)| r.contains(corner.x, corner.y))
                .map_or(0, |(w, _)| w);
            self.selected = next;
            let w = self.windows[next];
            self.buffers[w.buffer].set_point(w.point);
        }
        Ok(())
    }

    pub(crate) fn delete_other_windows(&mut self) {
        let mut w = self.windows[self.selected];
        w.temporary = false;
        self.windows = vec![w];
        self.tree = Node::Leaf(0);
        self.selected = 0;
    }

    /// Highlights for the selected window.
    pub fn highlights(&self) -> Highlights {
        let b = self.buffer();
        let region = if b.mark_active() { b.region() } else { None };
        let current_match = match (&self.isearch, &self.query_replace) {
            (Some(is), _) if !is.failing => is.current,
            (_, Some(qr)) => qr.current,
            _ => None,
        };
        let lazy = match (&self.isearch, &self.query_replace) {
            (Some(is), _) => is.searcher.clone(),
            (_, Some(qr)) => Some(qr.searcher.clone()),
            _ => None,
        };
        Highlights {
            region,
            current_match,
            lazy,
        }
    }

    // ---- Input ------------------------------------------------------------

    /// Processes one key press.
    pub fn handle_key(&mut self, key: Key) {
        self.splash = false;
        let mut key = key;
        if self.key_reader.is_none() {
            if self.esc_pending {
                self.esc_pending = false;
                key = key.with_meta();
            } else if key == Key::plain(KeyCode::Esc) {
                self.esc_pending = true;
                return;
            }
        }
        self.message = None;
        if self
            .last_disk_check
            .is_none_or(|t| t.elapsed() >= DISK_CHECK_INTERVAL)
        {
            self.check_disk();
        }
        self.dispatch(key);
        self.ensure_point_visible();
    }

    /// The terminal regained focus: look for files changed by other programs.
    pub fn focus_gained(&mut self) {
        self.check_disk();
        self.ensure_point_visible();
    }

    /// Inserts text pasted from the terminal (bracketed paste).
    pub fn paste(&mut self, text: &str) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        self.splash = false;
        self.message = None;
        if self.key_reader.is_some() || self.query_replace.is_some() {
            return;
        }
        if self.isearch.is_some() {
            isearch::add_text(self, &text);
        } else {
            self.pending_paste = Some(text);
            self.run_command("insert-pasted-text", None);
        }
        self.ensure_point_visible();
    }

    fn dispatch(&mut self, key: Key) {
        if let Some(reader) = self.key_reader.take() {
            (reader.handler)(self, key);
            return;
        }
        if self.isearch.is_some() && isearch::handle_key(self, key) {
            return;
        }
        if self.query_replace.is_some() && replace::handle_key(self, key) {
            return;
        }
        if let Some(mb) = &mut self.minibuffer {
            mb.message = None;
        }
        if self.pending_keys.is_empty() && self.accept_prefix_digit(key) {
            return;
        }
        if key == Key::ctrl('g') {
            self.pending_keys.clear();
            self.run_command("keyboard-quit", Some(key));
            return;
        }
        self.pending_keys.push(key);
        let keys = mem::take(&mut self.pending_keys);
        match self.lookup(&keys) {
            Found::Command(name) => self.run_command(&name, Some(key)),
            Found::Prefix => self.pending_keys = keys,
            Found::Undefined if keys.len() == 1 && key.printable_char().is_some() => {
                self.run_command("self-insert-command", Some(key));
            }
            Found::Undefined => {
                self.prefix = None;
                self.message(format!("{} is undefined", format_keys(&keys)));
            }
        }
    }

    /// Digits and `-` typed after `C-u` extend the prefix argument.
    fn accept_prefix_digit(&mut self, key: Key) -> bool {
        let Some(p) = &mut self.prefix else {
            return false;
        };
        match key.printable_char() {
            Some(c @ '0'..='9') => {
                let d = i64::from(c as u8 - b'0');
                p.digits = Some(p.digits.unwrap_or(0).saturating_mul(10).saturating_add(d));
                true
            }
            Some('-') if p.digits.is_none() => {
                p.negative = !p.negative;
                p.universal = 0;
                true
            }
            _ => false,
        }
    }

    fn lookup(&self, keys: &[Key]) -> Found {
        let minibuffer_map = self.minibuffer.as_ref().map(|_| &self.minibuffer_map);
        let mode_map = match self.minibuffer {
            Some(_) => None,
            None => self.mode_maps.get(self.buffer().major_mode()),
        };
        for map in [minibuffer_map, mode_map, Some(&self.global_map)]
            .into_iter()
            .flatten()
        {
            match map.lookup(keys) {
                Lookup::Command(c) => return Found::Command(c.to_owned()),
                Lookup::Prefix => return Found::Prefix,
                Lookup::Undefined => {}
            }
        }
        Found::Undefined
    }

    /// Runs a command by name, as if invoked from a key.
    pub fn run_command(&mut self, name: &str, key: Option<Key>) {
        let Some(func) = self.commands.get(name) else {
            self.prefix = None;
            self.message(format!("Unknown command: {name}"));
            return;
        };
        let prefix = self.prefix.take();
        self.this_command = name.to_owned();

        // Typing is merged into undo groups of up to 20 characters, like Emacs.
        if name == "self-insert-command" && self.last_command == name && self.insert_streak < 19 {
            self.insert_streak += 1;
        } else {
            self.insert_streak = 0;
            let cur = self.cur();
            self.buffers[cur].undo_boundary();
            if let Some(mb) = &mut self.minibuffer {
                mb.buffer.undo_boundary();
            }
        }

        let before = self.versions();
        let mut ctx = CommandContext {
            editor: self,
            prefix_arg: prefix.map(|p| p.value()),
            raw_prefix: prefix.is_some_and(|p| p.digits.is_none() && p.universal > 0),
            prefix,
            key,
        };
        if let Err(e) = func(&mut ctx) {
            self.message(e.0);
        }

        // Like transient-mark-mode, changing the buffer deactivates the mark.
        let after = self.versions();
        if before.0 == after.0 && before.1 != after.1 {
            let cur = self.cur();
            self.buffers[cur].deactivate_mark();
        }
        if let (Some(a), Some(b), Some(mb)) = (before.2, after.2, &mut self.minibuffer) {
            if a != b {
                mb.buffer.deactivate_mark();
            }
        }

        // Prefix-argument commands leave `last_command` alone.
        if self.prefix.is_none() {
            self.last_command = mem::take(&mut self.this_command);
        }
        if let Some((name, prefix)) = self.deferred_command.take() {
            self.prefix = prefix;
            self.run_command(&name, None);
        }
    }

    fn versions(&self) -> (usize, u64, Option<u64>) {
        (
            self.cur(),
            self.buffer().version(),
            self.minibuffer.as_ref().map(|m| m.buffer.version()),
        )
    }

    pub fn command_names(&self) -> impl Iterator<Item = &str> {
        self.commands.names()
    }

    pub fn global_keymap_mut(&mut self) -> &mut Keymap {
        &mut self.global_map
    }

    // ---- Helpers for commands --------------------------------------------

    /// The buffer commands edit: the minibuffer while it is active.
    pub(crate) fn buf(&self) -> &Buffer {
        match &self.minibuffer {
            Some(mb) => &mb.buffer,
            None => &self.buffers[self.cur()],
        }
    }

    pub(crate) fn buf_mut(&mut self) -> &mut Buffer {
        match &mut self.minibuffer {
            Some(mb) => &mut mb.buffer,
            None => {
                let cur = self.windows[self.selected].buffer;
                &mut self.buffers[cur]
            }
        }
    }

    pub(crate) fn main_buf_mut(&mut self) -> &mut Buffer {
        let cur = self.cur();
        &mut self.buffers[cur]
    }

    /// Opens a prompt in the minibuffer; `on_done` receives the input on RET.
    pub(crate) fn read_from_minibuffer(
        &mut self,
        prompt: impl Into<String>,
        initial: &str,
        completion: Completion,
        history: &'static str,
        on_done: impl FnOnce(&mut Editor, String) -> CommandResult + 'static,
    ) -> CommandResult {
        if self.minibuffer.is_some() {
            return Err("Command attempted to use minibuffer while in minibuffer".into());
        }
        self.minibuffer = Some(Minibuffer::new(
            prompt.into(),
            initial,
            completion,
            history,
            Box::new(on_done),
        ));
        Ok(())
    }

    /// Reads the next key and passes it to `handler`.
    pub(crate) fn read_key(
        &mut self,
        prompt: impl Into<String>,
        handler: impl FnOnce(&mut Editor, Key) + 'static,
    ) {
        self.key_reader = Some(KeyReader {
            prompt: prompt.into(),
            handler: Box::new(handler),
        });
    }

    /// Asks a y-or-n question. `C-g` cancels without calling `on_answer`.
    pub(crate) fn y_or_n(&mut self, prompt: String, on_answer: AnswerHandler) {
        let retry = prompt.clone();
        self.read_key(prompt, move |ed, key| {
            if key == Key::ctrl('g') {
                ed.message("Quit");
                return;
            }
            match key.code {
                KeyCode::Char('y' | 'Y' | ' ') => on_answer(ed, true),
                KeyCode::Char('n' | 'N') | KeyCode::Backspace => on_answer(ed, false),
                _ => ed.y_or_n(retry, on_answer),
            }
        });
    }

    pub(crate) fn add_history(&mut self, key: &'static str, input: &str) {
        if input.is_empty() {
            return;
        }
        let history = self.histories.entry(key).or_default();
        if history.last().map(String::as_str) != Some(input) {
            history.push(input.to_owned());
        }
    }

    // ---- Buffers and files ------------------------------------------------

    /// Opens `path` in a buffer and shows it. A missing file opens an empty buffer.
    pub fn open_file(&mut self, path: &Path) -> Result<(), String> {
        self.visit_file(path).map_err(|e| e.0)
    }

    pub(crate) fn visit_file(&mut self, path: &Path) -> CommandResult {
        if path.is_dir() {
            return Err(format!("{} is a directory", path.display()).into());
        }
        let path = std::path::absolute(path)
            .map_err(|e| CommandError::new(format!("{}: {e}", path.display())))?;
        if let Some(idx) = self.buffers.iter().position(|b| b.path() == Some(&path)) {
            self.show_buffer(idx);
            return Ok(());
        }
        let buffer = match Buffer::from_file(&path) {
            Ok(b) => {
                if b.is_lossy() {
                    self.message("File is not valid UTF-8; opened read-only");
                }
                b
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.message("(New file)");
                Buffer::new_file(&path)
            }
            Err(e) => return Err(format!("Cannot open {}: {e}", path.display()).into()),
        };
        let mut buffer = buffer;
        buffer.set_major_mode(modes::for_path(&path).name);
        let idx = self.add_buffer(buffer);
        self.show_buffer(idx);
        Ok(())
    }

    pub(crate) fn add_buffer(&mut self, mut buffer: Buffer) -> usize {
        let name = self.unique_name(buffer.name(), None);
        buffer.set_name(name);
        self.buffers.push(buffer);
        let idx = self.buffers.len() - 1;
        self.buffer_order.push(idx);
        idx
    }

    /// `base`, or `base<2>`, `base<3>`, ... if another buffer uses the name.
    pub(crate) fn unique_name(&self, base: &str, except: Option<usize>) -> String {
        let taken = |name: &str| {
            self.buffers
                .iter()
                .enumerate()
                .any(|(i, b)| Some(i) != except && b.name() == name)
        };
        if !taken(base) {
            return base.to_owned();
        }
        (2..)
            .map(|n| format!("{base}<{n}>"))
            .find(|name| !taken(name))
            .unwrap_or_else(|| base.to_owned())
    }

    /// Shows buffer `idx` in the selected window.
    pub(crate) fn show_buffer(&mut self, idx: usize) {
        self.buffer_order.retain(|&b| b != idx);
        self.buffer_order.insert(0, idx);
        let w = &mut self.windows[self.selected];
        if w.buffer != idx {
            *w = Window {
                temporary: w.temporary,
                ..Window::showing(idx, self.buffers[idx].point())
            };
        }
        self.check_disk_one(idx);
    }

    /// The buffer to switch to instead of `except`: the most recently shown
    /// one, preferring buffers not visible in any window.
    pub(crate) fn other_buffer(&self, except: usize) -> Option<usize> {
        let candidates = || {
            self.buffer_order
                .iter()
                .copied()
                .filter(move |&b| b != except && !self.buffers[b].name().starts_with(' '))
        };
        candidates()
            .find(|&b| self.windows.iter().all(|w| w.buffer != b))
            .or_else(|| candidates().next())
    }

    /// Kills buffer `idx` without asking. Windows showing it switch to
    /// another buffer; killing the last buffer creates a new `*scratch*`.
    pub(crate) fn kill_buffer_now(&mut self, idx: usize) {
        let replacement = self.other_buffer(idx).unwrap_or_else(|| {
            self.buffers.push(Buffer::new(SCRATCH));
            self.buffer_order.push(self.buffers.len() - 1);
            self.buffers.len() - 1
        });
        let point = self.buffers[replacement].point();
        for w in &mut self.windows {
            if w.buffer == idx {
                *w = Window::showing(replacement, point);
            }
        }
        if let Some(path) = self.buffers[idx].path() {
            self.disk_warned.remove(path);
        }
        self.buffers.remove(idx);
        for w in &mut self.windows {
            if w.buffer > idx {
                w.buffer -= 1;
            }
        }
        self.buffer_order.retain(|&b| b != idx);
        for b in &mut self.buffer_order {
            if *b > idx {
                *b -= 1;
            }
        }
    }

    pub(crate) fn buffer_index(&self, name: &str) -> Option<usize> {
        self.buffers.iter().position(|b| b.name() == name)
    }

    // ---- Changes on disk --------------------------------------------------

    /// Checks the buffers shown in windows for changes made by other programs.
    pub(crate) fn check_disk(&mut self) {
        self.last_disk_check = Some(Instant::now());
        let mut shown: Vec<usize> = self.windows.iter().map(|w| w.buffer).collect();
        shown.sort_unstable();
        shown.dedup();
        for idx in shown {
            self.check_disk_one(idx);
        }
    }

    /// An unmodified buffer whose file changed is reverted; a modified one
    /// gets a warning (once).
    pub(crate) fn check_disk_one(&mut self, idx: usize) {
        let b = &self.buffers[idx];
        if !b.changed_on_disk() {
            return;
        }
        let name = b.name().to_owned();
        if !b.is_modified() {
            match self.buffers[idx].revert() {
                Ok(()) => self.message(format!("Reverted {name} (changed on disk)")),
                Err(e) => self.message(format!("Cannot revert {name}: {e}")),
            }
        } else if let Some(path) = b.path().map(Path::to_path_buf) {
            if self.disk_warned.insert(path) {
                self.message(format!(
                    "{name} changed on disk; M-x revert-buffer reloads it"
                ));
            }
        }
    }

    pub fn buffer_count(&self) -> usize {
        self.buffers.len()
    }
}
