//! A part of the window that slides open and shut.

use std::time::{Duration, Instant};

use gpui::Window;

const TIME: Duration = Duration::from_millis(220);
const LONGEST_FRAME: Duration = Duration::from_millis(34);

pub struct Slide {
    /// How much of the part is on screen, from 0 to 1.
    pub shown: f32,
    /// On its way to where it should be.
    moved: Option<Move>,
    time: Duration,
}

struct Move {
    from: f32,
    /// From 0 to 1.
    passed: f32,
    drawn: Option<Instant>,
}

impl Slide {
    pub fn new(open: bool) -> Self {
        Self {
            shown: f32::from(u8::from(open)),
            moved: None,
            time: TIME,
        }
    }

    /// For a longer way.
    pub fn lasting(mut self, time: Duration) -> Self {
        self.time = time;
        self
    }

    /// Lets it move from where it is now.
    pub fn start(&mut self) {
        self.moved = Some(Move {
            from: self.shown,
            passed: 0.,
            drawn: None,
        });
    }

    /// Moves it on by one frame.
    pub fn step(&mut self, open: bool, window: &Window) {
        let target = f32::from(u8::from(open));
        if let Some(way) = &mut self.moved {
            let now = Instant::now();
            // A slow frame must not skip a part of the way.
            let frame = way
                .drawn
                .replace(now)
                .map_or(Duration::ZERO, |drawn| (now - drawn).min(LONGEST_FRAME));
            way.passed += frame.as_secs_f32() / self.time.as_secs_f32();
        }
        let Some(way) = self.moved.as_ref().filter(|way| way.passed < 1.) else {
            self.moved = None;
            self.shown = target;
            return;
        };
        let eased = 1. - (1. - way.passed).powi(3);
        self.shown = way.from + (target - way.from) * eased;
        window.request_animation_frame();
    }
}
