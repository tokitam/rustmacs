//! Terminal front-end: input translation, layout and the diff renderer.
//!
//! See `docs/architecture.md` section 4.9.

mod animation;
mod clipboard;
mod draw;
mod input;
mod screen;
mod terminal;

use std::io::{self, BufWriter, Write};
use std::time::{Duration, Instant};

use crossterm::event::{self, Event};
use crossterm::terminal::{
    BeginSynchronizedUpdate, Clear, ClearType, EndSynchronizedUpdate, SetTitle,
};
use crossterm::{cursor, queue};
use rustmacs_editor::Editor;

pub use animation::Animator;
pub use draw::{WAVE, draw};
pub use input::convert_key;
pub use screen::{Cell, Screen};

/// Time between frames of the mode-line animation.
const FRAME_MS: u128 = 120;

/// Runs the editor in the terminal until it asks to quit.
pub fn run(editor: &mut Editor) -> io::Result<()> {
    let _guard = terminal::Guard::enter()?;
    let mut out = BufWriter::with_capacity(1 << 16, io::stdout());
    let (w, h) = crossterm::terminal::size()?;
    editor.resize(w, h);
    let mut prev = Screen::invalid(w.into(), h.into());
    queue!(out, Clear(ClearType::All))?;
    let started = Instant::now();
    let mut animator = Animator::from_clock();
    let mut title = String::new();

    loop {
        if editor.take_redraw_request() {
            prev = Screen::invalid(prev.width(), prev.height());
            queue!(out, Clear(ClearType::All))?;
        }
        let current_title = format!("rustmacs — {}", editor.buffer().name());
        if current_title != title {
            queue!(out, SetTitle(&current_title))?;
            title = current_title;
        }
        let (w, h) = editor.size();
        let mut next = Screen::new(w.into(), h.into());
        let elapsed = started.elapsed().as_millis();
        let art = if editor.config().mode_line_animation {
            animator.frame((elapsed / FRAME_MS) as u64)
        } else {
            WAVE
        };
        let (cx, cy) = draw(editor, &mut next, art);
        queue!(out, BeginSynchronizedUpdate, cursor::Hide)?;
        next.write_diff(&prev, &mut out)?;
        queue!(
            out,
            cursor::MoveTo(cx, cy),
            cursor::Show,
            EndSynchronizedUpdate
        )?;
        if let Some(text) = editor.take_clipboard() {
            clipboard::write_osc52(&mut out, &text)?;
        }
        out.flush()?;
        prev = next;

        if editor.should_quit() {
            return Ok(());
        }
        // Wait for the next event (or the next animation frame), then drain
        // whatever else is queued (fast typing, key repeat) before drawing.
        // Only the changed mode-line cells are rewritten on animation frames.
        let has_event = if editor.config().mode_line_animation {
            let wait = FRAME_MS - elapsed % FRAME_MS;
            event::poll(Duration::from_millis(wait as u64))?
        } else {
            true
        };
        if has_event {
            handle_event(editor, event::read()?, &mut prev, &mut out)?;
            while !editor.should_quit() && event::poll(Duration::ZERO)? {
                handle_event(editor, event::read()?, &mut prev, &mut out)?;
            }
        }
    }
}

fn handle_event(
    editor: &mut Editor,
    event: Event,
    prev: &mut Screen,
    out: &mut impl Write,
) -> io::Result<()> {
    match event {
        Event::Key(k) => {
            if let Some(key) = convert_key(k) {
                editor.handle_key(key);
            }
        }
        Event::Paste(text) => editor.paste(&text),
        Event::FocusGained => editor.focus_gained(),
        Event::Resize(w, h) => {
            editor.resize(w, h);
            *prev = Screen::invalid(w.into(), h.into());
            queue!(out, Clear(ClearType::All))?;
        }
        _ => {}
    }
    Ok(())
}
