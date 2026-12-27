//! The way of a document between its card on the home page and its sheet of
//! paper: the picture leaves the card, grows and turns into the paper.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    Bounds, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Styled as _,
    StyledImage as _, Window, canvas, div, img, point, px, size,
};

use crate::look;

const TIME: Duration = Duration::from_millis(420);
/// A slow frame must not skip a part of the way.
const LONGEST_FRAME: Duration = Duration::from_millis(34);

/// Where things were drawn last.
#[derive(Default)]
pub struct Places {
    /// The pictures of the cards by document.
    pub cards: HashMap<String, Bounds<Pixels>>,
    /// The part of the window behind the paper.
    pub desk: Option<Bounds<Pixels>>,
}

/// Remembers where the element around it is.
pub fn mark<F: FnOnce(&mut Places, Bounds<Pixels>) + 'static>(
    places: &Rc<RefCell<Places>>,
    note: F,
) -> impl IntoElement + use<F> {
    let places = places.clone();
    canvas(
        move |bounds, _, _| {
            if let Ok(mut places) = places.try_borrow_mut() {
                note(&mut places, bounds);
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

pub struct Flight {
    pub id: String,
    /// To the paper, or back to the card.
    pub opening: bool,
    pub picture: Option<PathBuf>,
    /// The document that is offered first on the home page meanwhile.
    pub featured: String,
    /// From 0 to 1.
    passed: f32,
    drawn: Option<Instant>,
}

impl Flight {
    pub fn new(id: String, opening: bool, picture: Option<PathBuf>, featured: String) -> Self {
        Self {
            id,
            opening,
            picture,
            featured,
            passed: 0.,
            drawn: None,
        }
    }

    /// Moves on by one frame. Returns whether it is still under way.
    pub fn step(&mut self, window: &Window) -> bool {
        let now = Instant::now();
        // The time starts with the first frame, after the document is loaded.
        if let Some(drawn) = self.drawn.replace(now) {
            let frame = (now - drawn).min(LONGEST_FRAME);
            self.passed += frame.as_secs_f32() / TIME.as_secs_f32();
        }
        window.request_animation_frame();
        self.passed < 1.
    }

    /// From 0 to 1 between two moments of the way.
    fn between(&self, start: f32, end: f32) -> f32 {
        ((self.passed - start) / (end - start)).clamp(0., 1.)
    }

    /// How visible the page is that is left.
    pub fn leaving(&self) -> f32 {
        1. - self.between(0., 0.35)
    }

    /// How visible the page is that is entered.
    pub fn arriving(&self) -> f32 {
        self.between(0.15, 0.65)
    }

    /// The flying sheet, for a paper of `width` that starts `top` below the
    /// tools.
    pub fn render(
        &self,
        places: &Places,
        width: Pixels,
        top: Pixels,
    ) -> Option<impl IntoElement + use<>> {
        let card = *places.cards.get(&self.id)?;
        let desk = places.desk?;
        // On a card without a cover there is a sheet already.
        let card = match self.picture {
            Some(_) => card,
            None => {
                let side = card.size.width * 0.14;
                Bounds::new(
                    card.origin + point(side, px(20.)),
                    size(card.size.width - side * 2., card.size.height - px(20.)),
                )
            }
        };
        let width = width.min(desk.size.width);
        let left = desk.origin.x + (desk.size.width - width) / 2.;
        let paper = Bounds::new(
            point(left, desk.origin.y + top),
            size(width, desk.size.height - top),
        );
        let eased = 1. - (1. - self.passed.min(1.)).powi(3);
        let (near_paper, picture, visible) = match self.opening {
            true => (
                eased,
                1. - self.between(0.1, 0.6),
                1. - self.between(0.72, 1.),
            ),
            false => (
                1. - eased,
                self.between(0.3, 0.8),
                1. - self.between(0.9, 1.),
            ),
        };
        let mix = |from: Pixels, to: Pixels| from + (to - from) * near_paper;
        let corner = mix(px(11.), px(0.));
        let image = self.picture.clone().map(|path| {
            img(path)
                .absolute()
                .inset_0()
                .size_full()
                .rounded(corner)
                .object_fit(gpui::ObjectFit::Cover)
                .opacity(picture)
        });
        Some(
            div()
                .id("flight")
                .absolute()
                .left(mix(card.origin.x, paper.origin.x))
                .top(mix(card.origin.y, paper.origin.y))
                .w(mix(card.size.width, paper.size.width))
                .h(mix(card.size.height, paper.size.height))
                .overflow_hidden()
                .rounded(corner)
                .bg(look::page())
                .shadow_lg()
                .opacity(visible)
                .children(image),
        )
    }
}
