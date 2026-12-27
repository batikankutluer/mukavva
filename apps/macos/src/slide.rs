//! A part of the window that slides open and shut.

use std::time::{Duration, Instant};

use gpui::Window;

const TIME: Duration = Duration::from_millis(220);

pub struct Slide {
    /// How much of the part is on screen, from 0 to 1.
    pub shown: f32,
    /// When it began to move, and how much was on screen then.
    moved: Option<(Instant, f32)>,
}

impl Slide {
    pub fn new(open: bool) -> Self {
        Self {
            shown: f32::from(u8::from(open)),
            moved: None,
        }
    }

    /// Lets it move from where it is now.
    pub fn start(&mut self) {
        self.moved = Some((Instant::now(), self.shown));
    }

    /// Moves it on by one frame.
    pub fn step(&mut self, open: bool, window: &Window) {
        let target = f32::from(u8::from(open));
        let passed = self
            .moved
            .map(|(start, from)| (start.elapsed().as_secs_f32() / TIME.as_secs_f32(), from))
            .filter(|(passed, _)| *passed < 1.);
        let Some((passed, from)) = passed else {
            self.moved = None;
            self.shown = target;
            return;
        };
        let eased = 1. - (1. - passed).powi(3);
        self.shown = from + (target - from) * eased;
        window.request_animation_frame();
    }
}
