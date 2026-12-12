//! Docks: a module's side panels (colour, layers, tool settings...) that the user shows, hides, re-orders, moves
//! between columns or floats (docs/design.md, "Panels are docks"). Each dock has a header with its icon, its name and
//! a settings menu, as in the usual paint programs: the module's own settings for that dock first, then moving and
//! hiding it. `docks_menu` is the panel that lists every dock with a show / hide switch. The layout is kept between
//! runs in egui's persisted memory, under the module's key.

use crate::theme;
use eframe::egui;
use serde::{Deserialize, Serialize};

/// Where a dock sits. The window has two columns on each side: one on the window's edge, one next to the canvas.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Place {
    LeftEdge,
    LeftInner,
    RightInner,
    RightEdge,
    Float,
}

impl Place {
    /// The docked columns, in the order they are added: outer columns first, so they touch the window's edge.
    pub const COLUMNS: [Place; 4] = [Place::LeftEdge, Place::RightEdge, Place::LeftInner, Place::RightInner];
    /// Every place, in the order the "Move to" menu lists them (left to right across the window, then floating).
    pub const ALL: [Place; 5] = [Place::LeftEdge, Place::LeftInner, Place::RightInner, Place::RightEdge, Place::Float];

    /// The place's name in the "Move to" menu.
    pub fn label(self) -> &'static str {
        match self {
            Place::LeftEdge => "Left edge",
            Place::LeftInner => "Left, by the canvas",
            Place::RightInner => "Right, by the canvas",
            Place::RightEdge => "Right edge",
            Place::Float => "Floating",
        }
    }

    fn is_left(self) -> bool {
        matches!(self, Place::LeftEdge | Place::LeftInner)
    }
}

/// One dock a module offers: a stable id (kept in the saved layout), its name and icon, where it starts, and the
/// height it starts at when another dock sits under it.
pub struct Spec {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    pub place: Place,
    pub start_height: f32,
    /// The module draws settings of its own at the top of this dock's settings menu.
    pub has_settings: bool,
}

/// One dock in the saved layout.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub place: Place,
    pub shown: bool,
}

/// Every dock of a module, in order from top to bottom within each place.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Layout {
    pub docks: Vec<Entry>,
}

/// A change asked for from a dock's settings menu or the docks panel.
#[derive(Clone, PartialEq, Debug)]
pub enum Change {
    Up(String),
    Down(String),
    MoveTo(String, Place),
    Show(String, bool),
    Reset,
}

impl Layout {
    /// Every dock where its spec puts it, all shown.
    pub fn starting(specs: &[Spec]) -> Self {
        Self { docks: specs.iter().map(|s| Entry { id: s.id.into(), place: s.place, shown: true }).collect() }
    }

    /// Keeps the layout in step with the specs: docks a newer Kiln added come in where their spec puts them, docks it
    /// removed go.
    pub fn fit(&mut self, specs: &[Spec]) {
        self.docks.retain(|e| specs.iter().any(|s| s.id == e.id));
        let mut seen = std::collections::HashSet::new();
        self.docks.retain(|e| seen.insert(e.id.clone()));
        for s in specs {
            if !self.docks.iter().any(|e| e.id == s.id) {
                self.docks.push(Entry { id: s.id.into(), place: s.place, shown: true });
            }
        }
    }

    /// The shown docks in one place, top to bottom.
    pub fn shown_in(&self, place: Place) -> Vec<&Entry> {
        self.docks.iter().filter(|e| e.shown && e.place == place).collect()
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.docks.iter().find(|e| e.id == id)
    }

    /// The shown docks in the same place as `id`, and where `id` is among them.
    fn neighbours(&self, id: &str) -> Option<(Vec<usize>, usize)> {
        let place = self.entry(id)?.place;
        let same: Vec<usize> = (0..self.docks.len()).filter(|&k| self.docks[k].shown && self.docks[k].place == place).collect();
        let at = same.iter().position(|&k| self.docks[k].id == id)?;
        Some((same, at))
    }

    /// Whether `id` can move up (`up`) or down within its place.
    pub fn can_step(&self, id: &str, up: bool) -> bool {
        self.neighbours(id).is_some_and(|(same, at)| if up { at > 0 } else { at + 1 < same.len() })
    }

    pub fn apply(&mut self, change: Change, specs: &[Spec]) {
        match change {
            Change::Up(id) => {
                if let Some((same, at)) = self.neighbours(&id).filter(|(_, at)| *at > 0) {
                    self.docks.swap(same[at], same[at - 1]);
                }
            }
            Change::Down(id) => {
                if let Some((same, at)) = self.neighbours(&id).filter(|(same, at)| at + 1 < same.len()) {
                    self.docks.swap(same[at], same[at + 1]);
                }
            }
            Change::MoveTo(id, place) => {
                if let Some(k) = self.docks.iter().position(|e| e.id == id) {
                    let mut e = self.docks.remove(k);
                    e.place = place;
                    e.shown = true;
                    // It lands at the bottom of its new place.
                    self.docks.push(e);
                }
            }
            Change::Show(id, shown) => {
                if let Some(e) = self.docks.iter_mut().find(|e| e.id == id) {
                    e.shown = shown;
                }
            }
            Change::Reset => *self = Self::starting(specs),
        }
    }
}

/// What the module is asked to draw for a dock.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    /// The dock's content.
    Body,
    /// The module's own settings for this dock, at the top of its settings menu (only for specs with `has_settings`).
    Settings,
}

fn layout_id(key: &str) -> egui::Id {
    egui::Id::unique(("kiln_docks", key))
}

/// The module's saved layout, fitted to its specs.
pub fn load(ctx: &egui::Context, key: &str, specs: &[Spec]) -> Layout {
    let stored: Option<Layout> = ctx.data_mut(|m| m.get_persisted(layout_id(key)));
    let mut layout = stored.unwrap_or_else(|| Layout::starting(specs));
    layout.fit(specs);
    layout
}

fn store(ctx: &egui::Context, key: &str, layout: &Layout) {
    let layout = layout.clone();
    ctx.data_mut(|m| m.insert_persisted(layout_id(key), layout));
}

/// Applies a change to the module's saved layout.
pub fn change(ctx: &egui::Context, key: &str, specs: &[Spec], change: Change) {
    let mut layout = load(ctx, key, specs);
    layout.apply(change, specs);
    store(ctx, key, &layout);
}

/// A column's width range and starting width, and a floating dock's starting width.
const COLUMN_START: f32 = 230.0;
const COLUMN_MIN: f32 = 200.0;
const COLUMN_MAX: f32 = 340.0;
/// A dock stacked above another can be dragged between these heights.
const STACKED_MIN: f32 = 120.0;
const STACKED_MAX: f32 = 640.0;
/// The header row: the icon, the name and the settings menu button.
const HEADER_H: f32 = 24.0;

/// Draws every shown dock: the docked columns (call it after the panels that must sit outside them, such as a tool
/// column, and before the central panel) and the floating ones. `content` draws a dock's body or its settings.
pub fn show(ui: &mut egui::Ui, key: &str, specs: &[Spec], mut content: impl FnMut(&mut egui::Ui, usize, Part)) {
    let ctx = ui.ctx().clone();
    let layout = load(&ctx, key, specs);
    let mut asked = None;
    for place in Place::COLUMNS {
        let shown = layout.shown_in(place);
        if shown.is_empty() {
            continue;
        }
        let panel_id = egui::Id::unique(("kiln_dock_column", key, place as u8));
        let panel = if place.is_left() { egui::Panel::left(panel_id) } else { egui::Panel::right(panel_id) };
        panel.default_size(COLUMN_START).size_range(COLUMN_MIN..=COLUMN_MAX).frame(egui::Frame::NONE).show(ui, |ui| {
            for (n, entry) in shown.iter().enumerate() {
                let Some(k) = specs.iter().position(|s| s.id == entry.id) else { continue };
                let spec = &specs[k];
                let mut body = |ui: &mut egui::Ui| {
                    if let Some(c) = dock_contents(ui, &layout, spec, k, &mut content) {
                        asked = Some(c);
                    }
                };
                // The last dock of a column takes the rest of its height; the ones above it are dragged to size.
                if n + 1 == shown.len() {
                    egui::CentralPanel::default().frame(theme::dock()).show(ui, |ui| body(ui));
                } else {
                    egui::Panel::top(egui::Id::unique(("kiln_dock", key, spec.id)))
                        .resizable(true)
                        .default_size(spec.start_height)
                        .size_range(STACKED_MIN..=STACKED_MAX)
                        .frame(theme::dock())
                        .show(ui, |ui| body(ui));
                }
            }
        });
    }
    for entry in layout.shown_in(Place::Float) {
        let Some(k) = specs.iter().position(|s| s.id == entry.id) else { continue };
        let spec = &specs[k];
        egui::Window::new(spec.name)
            .id(egui::Id::unique(("kiln_dock_float", key, spec.id)))
            .title_bar(false)
            .collapsible(false)
            .resizable(true)
            .constrain(true)
            .default_size([COLUMN_START, spec.start_height])
            .frame(theme::card())
            .show(&ctx, |ui| {
                if let Some(c) = dock_contents(ui, &layout, spec, k, &mut content) {
                    asked = Some(c);
                }
            });
    }
    if let Some(c) = asked {
        let mut layout = layout;
        layout.apply(c, specs);
        store(&ctx, key, &layout);
    }
}

/// One dock: its header (icon, name, settings menu), then its body in a panel that never resizes it.
fn dock_contents(
    ui: &mut egui::Ui,
    layout: &Layout,
    spec: &Spec,
    k: usize,
    content: &mut impl FnMut(&mut egui::Ui, usize, Part),
) -> Option<Change> {
    let mut asked = None;
    ui.horizontal(|ui| {
        ui.set_min_height(HEADER_H);
        ui.spacing_mut().item_spacing.x = theme::SPACE_S;
        let (spot, _) = ui.allocate_exact_size(egui::vec2(HEADER_H, HEADER_H), egui::Sense::hover());
        theme::glyph(ui.painter(), spec.icon, spot.center(), theme::glyph_tint(spec.icon));
        ui.add(
            egui::Label::new(
                egui::RichText::new(spec.name).font(egui::FontId::new(theme::text::BODY, theme::semibold())).color(theme::TEXT_SECONDARY),
            )
            .truncate(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            theme::icon_menu(ui, "menu", &format!("{} dock settings", spec.name), |ui| {
                if spec.has_settings {
                    content(ui, k, Part::Settings);
                    ui.separator();
                }
                asked = settings_menu(ui, layout, spec);
            });
        });
    });
    theme::fixed_panel(ui, |ui| content(ui, k, Part::Body));
    asked
}

/// The part of a dock's settings menu every dock has: move it up or down, to another place, or hide it.
fn settings_menu(ui: &mut egui::Ui, layout: &Layout, spec: &Spec) -> Option<Change> {
    let id = spec.id.to_string();
    let mut asked = None;
    let here = layout.entry(spec.id).map(|e| e.place);
    let stacked = here != Some(Place::Float);
    if ui.add_enabled_ui(stacked && layout.can_step(spec.id, true), |ui| theme::menu_item(ui, "Move up")).inner.clicked() {
        asked = Some(Change::Up(id.clone()));
        ui.close();
    }
    if ui.add_enabled_ui(stacked && layout.can_step(spec.id, false), |ui| theme::menu_item(ui, "Move down")).inner.clicked() {
        asked = Some(Change::Down(id.clone()));
        ui.close();
    }
    ui.menu_button("Move to", |ui| {
        for place in Place::ALL {
            if ui.add_enabled_ui(here != Some(place), |ui| theme::menu_item(ui, place.label())).inner.clicked() {
                asked = Some(Change::MoveTo(id.clone(), place));
                ui.close();
            }
        }
    });
    ui.separator();
    if theme::menu_item(ui, &format!("Hide {}", spec.name.to_lowercase())).clicked() {
        asked = Some(Change::Show(id, false));
        ui.close();
    }
    asked
}

/// The docks panel: a button that lists every dock of the module with its icon and a show / hide switch, and puts
/// the docks back where they started.
pub fn docks_menu(ui: &mut egui::Ui, key: &str, specs: &[Spec]) {
    let ctx = ui.ctx().clone();
    let layout = load(&ctx, key, specs);
    let mut asked = None;
    let r = theme::icon_text_button(ui, "overlays", "Docks", false, "Show or hide the docks around the canvas");
    egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(COLUMN_MIN);
        for spec in specs {
            let mut shown = layout.entry(spec.id).is_some_and(|e| e.shown);
            ui.horizontal(|ui| {
                ui.set_min_height(HEADER_H);
                let (spot, _) = ui.allocate_exact_size(egui::vec2(HEADER_H, HEADER_H), egui::Sense::hover());
                theme::glyph(ui.painter(), spec.icon, spot.center(), theme::glyph_tint(spec.icon));
                ui.label(egui::RichText::new(spec.name).color(theme::TEXT));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let tip = if shown {
                        format!("Hide the {} dock", spec.name.to_lowercase())
                    } else {
                        format!("Show the {} dock", spec.name.to_lowercase())
                    };
                    if theme::icon_toggle(ui, &mut shown, "eye", &tip).changed() {
                        asked = Some(Change::Show(spec.id.into(), shown));
                    }
                });
            });
        }
        ui.separator();
        if theme::menu_item(ui, "Reset dock layout").on_hover_text("Put every dock back where it started, shown").clicked() {
            asked = Some(Change::Reset);
            ui.close();
        }
    });
    if let Some(c) = asked {
        let mut layout = layout;
        layout.apply(c, specs);
        store(&ctx, key, &layout);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui/docks/tests.rs"]
mod tests;
