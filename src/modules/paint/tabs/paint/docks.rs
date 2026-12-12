//! Paint's docks (QA-0125) on the shared dock system (`ui::docks`): Tool properties next to the canvas, then Colour,
//! Brushes and Layers on the window's edge, as in the usual paint programs. Each one's settings menu holds its own
//! settings; the Docks panel in the top bar shows and hides them.
use super::*;
use crate::ui::docks::{Part, Place, Spec};

/// The key Paint's dock layout is kept under.
pub(super) const DOCKS_KEY: &str = "paint";

pub(super) const DOCKS: [Spec; 4] = [
    Spec { id: "props", name: "Tool properties", icon: "gear", place: Place::RightInner, start_height: 320.0, has_settings: false },
    Spec { id: "colour", name: "Colour", icon: "paint", place: Place::RightEdge, start_height: 300.0, has_settings: true },
    Spec { id: "brushes", name: "Brushes", icon: "brush", place: Place::RightEdge, start_height: 220.0, has_settings: false },
    Spec { id: "layers", name: "Layers", icon: "layers", place: Place::RightEdge, start_height: 220.0, has_settings: true },
];

/// The size of the layer previews in the Layers dock.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub(super) enum LayerRows {
    Small,
    #[default]
    Medium,
    Large,
}

impl LayerRows {
    /// A preview's side in points.
    pub(super) fn side(self) -> f32 {
        match self {
            LayerRows::Small => 24.0,
            LayerRows::Medium => 36.0,
            LayerRows::Large => 56.0,
        }
    }
}

impl Paint {
    /// Draws dock `k` of `DOCKS`: its body or its settings.
    pub(super) fn dock_part(&mut self, ui: &mut egui::Ui, k: usize, part: Part, doc: &mut Doc) {
        match (DOCKS[k].id, part) {
            ("props", Part::Body) => self.tool_panel(ui, Some(doc)),
            ("colour", Part::Body) => self.colour_panel(ui),
            ("colour", Part::Settings) => self.colour_settings(ui),
            ("brushes", Part::Body) => self.brush_panel(ui),
            ("layers", Part::Body) => self.layer_panel(ui, doc),
            ("layers", Part::Settings) => self.layer_settings(ui),
            _ => {}
        }
    }
}
