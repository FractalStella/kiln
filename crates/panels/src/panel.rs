//! What a module says about its panels, and what it draws in them.
use crate::room::CARD;
use egui::{Color32, Ui, Vec2, vec2};
use kiln_look::Icon;
use kiln_look::colours::TEXT_SECONDARY;
use kiln_look::sizes::HEADER;

/// One panel of a module.
#[derive(Clone, Copy, Debug)]
pub struct Panel {
    pub id: &'static str,
    pub name: &'static str,
    /// Shows in the strip of icons and where a tab has no room for its name.
    pub icon: Icon,
    pub colour: Color32,
    pub(crate) tip: &'static str,
    pub(crate) least: f32,
    pub(crate) tight: Option<f32>,
    pub(crate) card: Vec2,
}

impl Panel {
    /// A panel; `id` is its name in saved layouts.
    pub const fn new(id: &'static str, name: &'static str, icon: Icon) -> Self {
        Panel { id, name, icon, colour: TEXT_SECONDARY, tip: "", least: HEADER * 2.0, tight: None, card: CARD }
    }

    /// The colour of its icon, when it stands for a kind of thing.
    pub const fn colour(mut self, colour: Color32) -> Self {
        self.colour = colour;
        self
    }

    /// What it is for, in tooltips.
    pub const fn tip(mut self, tip: &'static str) -> Self {
        self.tip = tip;
        self
    }

    /// The least height its content works in. It is never drawn lower: a seam stops there, and in a column that is too
    /// short other panels fold.
    pub const fn least(mut self, height: f32) -> Self {
        self.least = height;
        self
    }

    /// A little less than [`Panel::least`], for content that can give way (a picture that gets smaller) before another
    /// panel has to fold.
    pub const fn tight(mut self, height: f32) -> Self {
        self.tight = Some(height);
        self
    }

    /// Its size as a card and when it begins to float. It does not follow what is in it: that scrolls, as in a dock.
    pub const fn card(mut self, width: f32, height: f32) -> Self {
        self.card = vec2(width, height);
        self
    }
}

/// What a module draws in its panels and between them. `panel` is the id of one.
pub trait Content {
    /// The work, in the room the panels leave.
    fn work(&mut self, ui: &mut Ui);
    /// What is in a panel.
    fn panel(&mut self, ui: &mut Ui, panel: &str);
    /// Rows of its own at the top of a panel's menu.
    fn menu(&mut self, _ui: &mut Ui, _panel: &str) {}
    /// A number after the name of a panel (changes, problems); nothing for zero.
    fn count(&self, _panel: &str) -> usize {
        0
    }
    /// Whether a panel has something to show now. The tab of one that has not is left out, and keeps its place.
    fn shows(&self, _panel: &str) -> bool {
        true
    }
}
