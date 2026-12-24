//! Rig's panels on the shared dock host (crate::ui::dock::host). The layers and the inspector stand at the right, the
//! timeline below with Events and Preview as tabs beside it; the panels for the whole scene start hidden and come from
//! the Show menu.
use super::*;
use crate::ui::dock::PanelTab;
use crate::ui::dock::host::{self, Content, Host};
use crate::ui::dock::tree::{Axis, Drop, Node, Side, Tree};
use crate::ui::menu;
use theme::size;

const LAYERS: &str = "layers";
const BONES: &str = "bones";
const INSPECTOR: &str = "inspector";
const TIMELINE: &str = "timeline";
const LOOK: &str = "look";
const WIND: &str = "wind";
const CAMERAS: &str = "cameras";
pub(super) const DRIVE: &str = "drive";
const ASSETS: &str = "assets";
const EVENTS: &str = "events";
pub(super) const PREVIEW: &str = "preview";

/// Every panel: its tab and what it is for (the Show menu's tip).
const PANELS: [(&str, PanelTab<'static>, &str); 11] = [
    (LAYERS, tab("layers", "Layers", theme::GROUP_2), "The pictures of the rig, their groups and swap sets"),
    (BONES, tab("bone", "Bones", theme::GROUP_5), "The skeleton"),
    (INSPECTOR, tab("sliders", "Properties", theme::GROUP_5), "The settings of what is selected"),
    (TIMELINE, tab("key", "Timeline", theme::GROUP_6), "The clips and their keys"),
    (EVENTS, tab("volume", "Events", theme::GROUP_3), "The sounds the clip plays, at their frames"),
    (LOOK, tab("filter", "Look", theme::GROUP_7), "A look for the whole picture: manga, cel, pixel art, film. Exports include it"),
    (WIND, tab("wind", "Wind and gravity", theme::GROUP_4), "What pushes every bone that has physics on"),
    (CAMERAS, tab("camera", "Cameras", theme::GROUP_6), "What exports and the camera view show"),
    (DRIVE, tab("drive", "Drive controls", theme::GROUP_8), "Sliders and handles that move many layers, bones and meshes at once"),
    (ASSETS, tab("assets", "Assets", theme::GROUP_3), "Textures made in Paint, to add as layers, fills or backgrounds"),
    (PREVIEW, tab("play", "Preview", theme::GROUP_6), "Plays the clip on its own loop, without helpers, while you keep editing (P)"),
];
/// The panels about the whole scene: hidden until asked for, and put away by Simple.
const SCENE: [&str; 5] = [LOOK, WIND, CAMERAS, DRIVE, ASSETS];

const TABS: [(&str, PanelTab<'static>); PANELS.len()] = {
    let mut out = [(PANELS[0].0, PANELS[0].1); PANELS.len()];
    let mut n = 0;
    while n < PANELS.len() {
        out[n] = (PANELS[n].0, PANELS[n].1);
        n += 1;
    }
    out
};
/// The timeline: its bar, the ruler and a few tracks at least.
const ROW: size::DockSize = size::DockSize { default: 240.0, min: 170.0, max: 480.0 };
const HOST: Host<'static> = Host { module: "rig2d", panels: &TABS, column: size::DOCK_MEDIUM, row: ROW, fixed: 0.0 };
/// The layers get a little less of the right column than the inspector.
const LAYERS_SHARE: f32 = 0.42;
/// What a list with a row of buttons by it needs: the buttons and four rows.
const LEAST_LIST: f32 = size::FOOTER + size::ROW_TALL * 4.0;

const fn tab(glyph: &'static str, name: &'static str, colour: Color32) -> PanelTab<'static> {
    PanelTab { glyph, name, colour }
}

fn default_tree() -> Tree {
    let mut t = Tree::default();
    let kids = vec![(LAYERS_SHARE, Node::tabs(&[LAYERS, BONES])), (1.0 - LAYERS_SHARE, Node::tabs(&[INSPECTOR]))];
    t.set_edge(Side::Right, Node::Split { axis: Axis::Column, kids }, size::DOCK_SIDE.default);
    t.set_edge(Side::Bottom, Node::tabs(&[TIMELINE, EVENTS, PREVIEW]), ROW.default);
    t.hidden = SCENE.into_iter().map(String::from).collect();
    t
}

/// Where a hidden panel comes back when the place it had is gone: beside the inspector, Events and the preview beside
/// the timeline.
fn home(t: &Tree, panel: &str) -> Drop {
    match panel {
        EVENTS | PREVIEW if t.docked(TIMELINE) => Drop::Into(TIMELINE.to_string()),
        TIMELINE | EVENTS | PREVIEW => Drop::Edge(Side::Bottom),
        _ if panel != INSPECTOR && t.docked(INSPECTOR) => Drop::Into(INSPECTOR.to_string()),
        _ => Drop::Edge(Side::Right),
    }
}

/// A layout saved before there was an Events panel: it and the preview (hidden then, unless opened) join the timeline's
/// tabs, behind the one in front. True when the tree changed.
fn adopt_tabs(t: &mut Tree) -> bool {
    if t.knows(EVENTS) {
        return false;
    }
    if t.hidden.iter().any(|h| h == TIMELINE) {
        // They belong with it: put away as well, and in the Panels menu.
        t.hidden.push(EVENTS.to_string());
        return true;
    }
    t.hidden.retain(|h| h != PREVIEW);
    for p in [EVENTS, PREVIEW] {
        let to = home(t, p);
        t.adopt(p, to, ROW.default);
    }
    true
}

/// What the panels are asked to do at the next frame.
#[derive(Default)]
pub struct State {
    /// A panel to show in front.
    pub want: Option<&'static str>,
    /// A panel to show, or to put away when it shows (its key).
    pub flip: Option<&'static str>,
    /// Put the panels about the whole scene away (Simple was switched on).
    pub put_scene_away: bool,
    /// The drive controls showed at the last frame.
    drives_shown: bool,
}

impl Content for Rig2d {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        let pad = if panel == TIMELINE { size::GAP_S } else { size::INSET };
        egui::Frame::NONE.inner_margin(egui::Margin::same(pad as i8)).show(ui, |ui| match panel {
            LAYERS => self.layers_panel(ui),
            BONES => self.bones_panel(ui),
            TIMELINE => self.timeline(ui),
            EVENTS => self.events_panel(ui),
            ASSETS => self.assets_panel(ui),
            PREVIEW => self.preview_panel(ui),
            _ => {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match panel {
                    LOOK => fx_layers::look_panel(self, ui),
                    WIND => self.wind_panel(ui),
                    CAMERAS => self.camera_panel(ui),
                    DRIVE => self.drive_panel(ui),
                    _ => self.inspector(ui),
                });
            }
        });
    }
    fn least_body(&self, panel: &str) -> f32 {
        match panel {
            TIMELINE => ROW.min,
            LAYERS | BONES | ASSETS | EVENTS | PREVIEW => LEAST_LIST,
            _ => host::LEAST_BODY,
        }
    }
}

impl Rig2d {
    /// The panels around the canvas, which goes in what is left.
    pub(super) fn docks_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if std::mem::take(&mut self.panels.put_scene_away) {
            for p in SCENE {
                HOST.put_away(&ctx, default_tree, p);
            }
        }
        let mut tree = HOST.load(&ctx, default_tree);
        if adopt_tabs(&mut tree) {
            host::write(&ctx, HOST.module, &tree);
        }
        let mut want = self.panels.want.take();
        if let Some(p) = self.panels.flip.take() {
            // Beside the timeline it gives the tab back and stays; on its own it is put away.
            let tabbed = matches!(tree.group_mut(p), Some(Node::Tabs { tabs, .. }) if tabs.iter().any(|x| x == TIMELINE));
            if !HOST.on_screen(&ctx, p) {
                want = Some(p);
            } else if tabbed {
                HOST.front(&ctx, default_tree, TIMELINE);
            } else {
                HOST.put_away(&ctx, default_tree, p);
            }
        }
        if let Some(p) = want {
            HOST.bring(&ctx, default_tree, p, |t| home(t, p));
        }
        if !HOST.on_screen(&ctx, PREVIEW) {
            self.preview_free();
        }
        // Opening the drive controls shows their handles over the picture.
        let tree = HOST.load(&ctx, default_tree);
        let drives = tree.shown(DRIVE);
        if drives && !self.panels.drives_shown {
            self.dr.overlay = true;
        }
        self.panels.drives_shown = drives;
        HOST.show(ui, default_tree, false, self);
    }

    /// The Show menu's panels.
    pub(super) fn panel_rows(&self, ui: &mut egui::Ui) {
        let tip = |panel: &str| PANELS.iter().find(|p| p.0 == panel).map_or("", |p| p.2);
        menu::sub(ui, "docks", "Panels", |ui| {
            HOST.show_rows(ui, default_tree, home, tip);
            ui.separator();
            HOST.reset_row(ui, default_tree);
        });
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/rig/tabs/rig2d/docks/tests.rs"]
mod tests;
