//! The picture of a canvas for the interface: mixed on the graphics card, or by the processor when that cannot do it.

use egui::{Context, TextureHandle, TextureId, TextureOptions};
use kiln_layers::{Area, Change, Layers, Made, Shown};
use kiln_work::card::{self, OnScreen};
use kiln_work::picture;

/// What is kept of one canvas that is on screen.
#[derive(Default)]
pub struct View {
    /// What the interface shows of it: smooth, and sharp. Two windows can need both in one frame.
    card: Option<(Shown, [Option<OnScreen>; 2])>,
    made: Made,
    /// What the processor mixed last, of which layers, with which copy of those that shake, and whether it is sharp.
    sent: Option<(Layers, Option<u8>, bool, TextureHandle)>,
}

impl View {
    /// The picture of these layers. `wave` is the copy of the layers that shake (`kiln_layers::wiggle`). A sharp picture keeps
    /// its pixels square when it is enlarged. When nothing changed it costs nothing.
    pub fn show(&mut self, ctx: &Context, layers: &Layers, wave: Option<u8>, is_sharp: bool) -> TextureId {
        match self.on_card(ctx, layers, wave, is_sharp) {
            Some(shown) => {
                self.sent = None;
                shown
            }
            None => self.by_processor(ctx, layers, wave, is_sharp),
        }
    }

    /// Lets go of its memory, for a canvas that is not looked at.
    pub fn rest(&mut self) {
        *self = View::default();
    }

    /// None when there is no card, or the canvas is too large for it.
    fn on_card(&mut self, ctx: &Context, layers: &Layers, wave: Option<u8>, is_sharp: bool) -> Option<TextureId> {
        if self.card.is_none() {
            self.card = Some((Shown::new(&card::of(ctx)?), [None, None]));
        }
        let (shown, on_screen) = self.card.as_mut()?;
        let Some(picture) = shown.show(layers, wave) else {
            *on_screen = [None, None];
            return None;
        };
        let on_screen = &mut on_screen[usize::from(is_sharp)];
        if !on_screen.as_ref().is_some_and(|now| now.shows(picture, is_sharp)) {
            *on_screen = OnScreen::new(ctx, picture, is_sharp);
        }
        on_screen.as_ref().map(OnScreen::id)
    }

    /// Slow on a large canvas: all of it is mixed and sent again after every change.
    fn by_processor(&mut self, ctx: &Context, layers: &Layers, wave: Option<u8>, is_sharp: bool) -> TextureId {
        let is_still = |(last, was, was_sharp, _): &&(Layers, Option<u8>, bool, TextureHandle)| {
            *was_sharp == is_sharp && (*was == wave || !layers.moves()) && layers.change_since(last) == Change::Nothing
        };
        if let Some((.., texture)) = self.sent.as_ref().filter(is_still) {
            return texture.id();
        }
        let mixed = layers.picture(&mut self.made, wave).read(Area::whole(layers.size()));
        let options = if is_sharp { TextureOptions::NEAREST } else { TextureOptions::LINEAR };
        let texture = picture::upload(ctx, "canvas", layers.size().map(|side| side as usize), mixed.as_flattened(), options);
        let id = texture.id();
        self.sent = Some((layers.clone(), wave, is_sharp, texture));
        id
    }
}
