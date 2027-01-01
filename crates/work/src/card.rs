//! Pictures that Kiln draws on the graphics card itself, such as a canvas with its layers, and how the interface shows them.
//! The program gives the card of its window with [`give`]. Without one, as in a test, such a picture is made by the processor
//! and sent with [`crate::picture`].
use egui::{Context, Id, TextureId};
use kiln_gpu::{Card, Picture};
use std::sync::Arc;

/// The graphics card that the windows are drawn with.
pub trait Screen: Send + Sync {
    fn card(&self) -> &Card;
    /// Lets the interface show a picture. A sharp one keeps its pixels square when it is enlarged.
    fn add(&self, picture: &Picture, is_sharp: bool) -> TextureId;
    /// The interface does not show it any more.
    fn remove(&self, shown: TextureId);
}

/// The card of this interface.
#[derive(Clone)]
struct Given(Arc<dyn Screen>);

fn given(ctx: &Context) -> Option<Arc<dyn Screen>> {
    ctx.data(|data| data.get_temp::<Given>(Id::unique("graphics_card"))).map(|given| given.0)
}

/// Tells the interface which card it is drawn with.
pub fn give(ctx: &Context, screen: Arc<dyn Screen>) {
    ctx.data_mut(|data| data.insert_temp(Id::unique("graphics_card"), Given(screen)));
}

/// The card to draw pictures on. None when the interface is not drawn by one.
pub fn of(ctx: &Context) -> Option<Card> {
    given(ctx).map(|screen| screen.card().clone())
}

/// A picture on the card that the interface can show, for as long as this is kept.
pub struct OnScreen {
    screen: Arc<dyn Screen>,
    picture: Picture,
    is_sharp: bool,
    id: TextureId,
}

impl OnScreen {
    /// None when the interface is not drawn by a card.
    pub fn new(ctx: &Context, picture: &Picture, is_sharp: bool) -> Option<OnScreen> {
        let screen = given(ctx)?;
        let id = screen.add(picture, is_sharp);
        Some(OnScreen { screen, picture: picture.clone(), is_sharp, id })
    }

    /// Whether it shows this picture, in this way. What changed in the picture shows by itself.
    pub fn shows(&self, picture: &Picture, is_sharp: bool) -> bool {
        self.is_sharp == is_sharp && self.picture == *picture
    }

    pub fn id(&self) -> TextureId {
        self.id
    }
}

impl Drop for OnScreen {
    fn drop(&mut self) {
        self.screen.remove(self.id);
    }
}
