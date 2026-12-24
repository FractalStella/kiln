//! Marks: a note on a drawn character, for going through a font. They are not part of the exported font.
use crate::theme;
use eframe::egui::Color32;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    Redraw,
    Checked,
}

impl Mark {
    pub const ALL: [Mark; 2] = [Mark::Redraw, Mark::Checked];

    pub fn name(self) -> &'static str {
        match self {
            Mark::Redraw => "To redraw",
            Mark::Checked => "Checked",
        }
    }

    pub fn ink(self) -> Color32 {
        match self {
            // A label, not an error, so a group colour.
            Mark::Redraw => theme::GROUP_1,
            Mark::Checked => theme::SUCCESS,
        }
    }
}
