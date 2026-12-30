//! How close together things stand. The user picks it apart from the size of the interface.
use crate::sizes::{CONTROL, gap};
use egui::{Context, Id, Style, Vec2, vec2};
use serde::{Deserialize, Serialize};

/// The three densities.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    /// Tighter rows, so more fits on the screen.
    Compact,
    #[default]
    Comfortable,
    /// More room between things.
    Large,
}

impl Density {
    pub const ALL: [Density; 3] = [Density::Compact, Density::Comfortable, Density::Large];

    /// The density in use.
    pub fn of(ctx: &Context) -> Density {
        ctx.data(|data| data.get_temp(Id::NULL)).unwrap_or_default()
    }

    /// Uses this density from now on.
    pub fn apply(self, ctx: &Context) {
        ctx.data_mut(|data| data.insert_temp(Id::NULL, self));
        ctx.all_styles_mut(|style| self.set(style));
    }

    /// The room between two things, inside a button, and the height of a control.
    fn sizes(self) -> (Vec2, Vec2, f32) {
        match self {
            Density::Compact => (vec2(6.0, 3.0), vec2(6.0, 2.0), CONTROL - 2.0),
            Density::Comfortable => (vec2(gap::M, gap::S), vec2(gap::M, 3.0), CONTROL),
            Density::Large => (vec2(10.0, 6.0), vec2(10.0, 5.0), CONTROL + 4.0),
        }
    }

    /// Writes its sizes in a style.
    pub(crate) fn set(self, style: &mut Style) {
        let (between, inside, height) = self.sizes();
        style.spacing.item_spacing = between;
        style.spacing.button_padding = inside;
        style.spacing.interact_size = vec2(32.0, height);
    }
}
