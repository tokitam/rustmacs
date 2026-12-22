//! Mode-line animations: one-line ASCII art in a fixed 11-column window.
//!
//! The animator plays a randomly chosen animation for a few loops, then
//! switches to a different one.

use std::time::{SystemTime, UNIX_EPOCH};

/// Width of the animation window in columns.
pub const WIDTH: usize = 11;

/// Loops each animation plays before the next one is chosen.
const LOOPS: u64 = 3;

pub struct Animation {
    pub name: &'static str,
    pub frames: Vec<String>,
}

/// A fish swimming right through the water, turning, and swimming back.
fn fish() -> Animation {
    let frame = |pos: usize, fish: &str| {
        format!("{}{fish}{}", "~".repeat(pos), "~".repeat(WIDTH - 3 - pos))
    };
    let right = (0..=WIDTH - 3).map(|p| frame(p, "><>"));
    let left = (0..=WIDTH - 3).rev().map(|p| frame(p, "<><"));
    Animation {
        name: "fish",
        frames: right.chain(left).collect(),
    }
}

/// A heartbeat spreading out from the middle, followed by a rest.
fn pulse() -> Animation {
    const BEAT: [&str; 12] = [
        "...........",
        ".....^.....",
        "....-^-....",
        "...-^v^-...",
        "..-^v^v^-..",
        ".-^v^-^v^-.",
        "-^v^-.-^v^-",
        "^v^-...-^v^",
        "v^-.....-^v",
        "^-.......-^",
        "-.........-",
        "...........",
    ];
    let rest = std::iter::repeat_n("...........", 3);
    Animation {
        name: "pulse",
        frames: BEAT.into_iter().chain(rest).map(str::to_owned).collect(),
    }
}

/// A scanner light sweeping back and forth with a fading trail.
fn scanner() -> Animation {
    const INNER: usize = WIDTH - 2;
    let frame = |head: usize, rightward: bool| {
        let mut cells = vec!['-'; INNER];
        cells[head] = 'O';
        let trail = |d: usize| {
            if rightward {
                head.checked_sub(d)
            } else {
                Some(head + d).filter(|&i| i < INNER)
            }
        };
        if let Some(i) = trail(1) {
            cells[i] = 'o';
        }
        if let Some(i) = trail(2) {
            cells[i] = '.';
        }
        format!("[{}]", cells.into_iter().collect::<String>())
    };
    let right = (0..INNER).map(|h| frame(h, true));
    let left = (1..INNER - 1).rev().map(|h| frame(h, false));
    Animation {
        name: "scanner",
        frames: right.chain(left).collect(),
    }
}

pub fn all() -> Vec<Animation> {
    vec![fish(), pulse(), scanner()]
}

/// Chooses animations at random and returns the frame for each tick.
pub struct Animator {
    animations: Vec<Animation>,
    current: usize,
    /// Tick at which the current animation started.
    start: u64,
    rng: u64,
}

impl Animator {
    pub fn new(seed: u64) -> Self {
        let mut a = Self {
            animations: all(),
            current: 0,
            start: 0,
            // xorshift must not start at zero.
            rng: seed | 1,
        };
        a.current = (a.next_random() % a.animations.len() as u64) as usize;
        a
    }

    /// Seeds from the clock so each session starts differently.
    pub fn from_clock() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        Self::new(nanos)
    }

    fn next_random(&mut self) -> u64 {
        // xorshift64
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng
    }

    pub fn current_name(&self) -> &'static str {
        self.animations[self.current].name
    }

    /// The frame to show at `tick` (ticks must not go backwards).
    pub fn frame(&mut self, tick: u64) -> &str {
        loop {
            let len = self.animations[self.current].frames.len() as u64 * LOOPS;
            if tick < self.start + len {
                break;
            }
            self.start += len;
            // Pick a different animation from the one that just played.
            let others = self.animations.len() as u64 - 1;
            let step = 1 + (self.next_random() % others) as usize;
            self.current = (self.current + step) % self.animations.len();
        }
        let frames = &self.animations[self.current].frames;
        &frames[((tick - self.start) % frames.len() as u64) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_frame_fills_the_window() {
        for a in all() {
            assert!(!a.frames.is_empty(), "{}", a.name);
            for f in &a.frames {
                assert_eq!(f.chars().count(), WIDTH, "{}: {f:?}", a.name);
            }
        }
    }

    #[test]
    fn fish_swims_there_and_back() {
        let f = fish().frames;
        assert_eq!(f[0], "><>~~~~~~~~");
        assert_eq!(f[8], "~~~~~~~~><>");
        assert_eq!(f[9], "~~~~~~~~<><");
        assert_eq!(f[17], "<><~~~~~~~~");
    }

    #[test]
    fn scanner_trail_follows_the_head() {
        let f = scanner().frames;
        assert_eq!(f[0], "[O--------]");
        assert_eq!(f[4], "[--.oO----]");
        assert_eq!(f[8], "[------.oO]");
        assert_eq!(f[9], "[-------Oo]");
        assert_eq!(f.last().unwrap(), "[-Oo.-----]");
    }

    #[test]
    fn switches_to_a_different_animation_after_its_loops() {
        let mut a = Animator::new(42);
        let mut tick = 0;
        let mut seen = Vec::new();
        for _ in 0..20 {
            let name = a.current_name();
            let len = a.animations[a.current].frames.len() as u64;
            // Plays the same animation for all of its loops.
            for t in tick..tick + len * LOOPS {
                a.frame(t);
                assert_eq!(a.current_name(), name);
            }
            tick += len * LOOPS;
            a.frame(tick);
            assert_ne!(a.current_name(), name);
            seen.push(name);
        }
        for name in ["fish", "pulse", "scanner"] {
            assert!(seen.contains(&name), "{name} never played");
        }
    }

    #[test]
    fn catches_up_after_a_long_pause() {
        let mut a = Animator::new(7);
        assert_eq!(a.frame(0).chars().count(), WIDTH);
        assert_eq!(a.frame(1_000_000).chars().count(), WIDTH);
    }
}
