//! Forge's docks on the shared dock host (crate::ui::dock::host): Parts at the left, Traits and Links at the right, the
//! tools along the bottom. Every tab is its own panel, so any of them can be moved, folded, floated or opened in a window
//! of its own. The layout is kept Kiln-wide, like every module's, not in the game.
use super::*;
use crate::theme::size;
use crate::ui::dock::PanelTab;
use crate::ui::dock::host::{self, Content, Host};
use crate::ui::dock::tree::{Node, Side, Tree};
use crate::ui::dock::workspace::{self, Workspace};

pub(super) const MODULE: &str = "forge";
pub(super) const PARTS: &str = "parts";
pub(super) const TRAITS: &str = "traits";
pub(super) const LINKS: &str = "links";
const FILES: &str = "files";
const ANIMATE: &str = "animate";
const TILES: &str = "tiles";
const AUDIO: &str = "audio";
const OUTPUT: &str = "output";
const CHANGES: &str = "changes";

const fn tab(glyph: &'static str, name: &'static str, colour: egui::Color32) -> PanelTab<'static> {
    PanelTab { glyph, name, colour }
}

const PANELS: [(&str, PanelTab<'static>); 9] = [
    (PARTS, tab("nodes", "Parts", theme::GROUP_6)),
    (TRAITS, tab("setup", "Traits", theme::GROUP_3)),
    (LINKS, tab("linked", "Links", theme::GROUP_4)),
    (FILES, tab("folder", "Files", theme::WARNING)),
    (ANIMATE, tab("animate", "Animate", theme::GROUP_4)),
    (TILES, tab("grid", "Tiles", theme::GROUP_7)),
    (AUDIO, tab("music", "Audio", theme::INFO)),
    (OUTPUT, tab("rows_compact", "Output", theme::GROUP_6)),
    (CHANGES, tab("git", "Changes", theme::GROUP_2)),
];

const DETAILS: [&str; 2] = [TRAITS, LINKS];
const TOOLS: [&str; 6] = [FILES, ANIMATE, TILES, AUDIO, OUTPUT, CHANGES];

/// The panels in front before the docks are first drawn: the default layout's.
pub(super) const FIRST_FRONTS: [&str; 3] = [PARTS, TRAITS, FILES];

/// The least a dock's list keeps in view, in rows, under its own row of controls.
const LEAST_ROWS: f32 = 4.0;

/// The dock a bottom tool is a page of.
fn panel_of(tool: Bottom) -> &'static str {
    match tool {
        Bottom::Library => FILES,
        Bottom::Anim | Bottom::States | Bottom::Frames => ANIMATE,
        Bottom::Tiles => TILES,
        Bottom::Audio => AUDIO,
        Bottom::Output | Bottom::Problems | Bottom::Debug | Bottom::Profiler => OUTPUT,
        Bottom::Git => CHANGES,
    }
}

const OUTPUT_PAGES: [(Bottom, &str, &str); 4] = [
    (Bottom::Output, "Messages", "Engine and game output"),
    (Bottom::Problems, "Problems", "Script errors and warnings"),
    (Bottom::Debug, "Debugger", "Breakpoints, call stack, variables, the running game"),
    (Bottom::Profiler, "Speed", "Frame time, draw calls, memory and watches while the game runs"),
];

fn default_tree() -> Tree {
    let mut t = Tree::default();
    t.set_edge(Side::Left, Node::tabs(&[PARTS]), size::DOCK_MEDIUM.default);
    t.set_edge(Side::Right, Node::tabs(&DETAILS), size::DOCK_SIDE.default);
    t.set_edge(Side::Bottom, Node::tabs(&TOOLS), size::DOCK_MEDIUM.default);
    t
}

fn presets() -> Vec<Workspace> {
    vec![Workspace { name: "Default".into(), layout: default_tree() }]
}

const HOST: Host<'static> = Host { module: MODULE, panels: &PANELS, column: size::DOCK_MEDIUM, row: size::DOCK_MEDIUM, fixed: 0.0 };

/// Shows a hidden `panel` again: beside its family, or at the edge it starts at.
fn bring_back(t: &mut Tree, panel: &str) {
    let (family, home, width): (&[&str], Side, f32) = if TOOLS.contains(&panel) {
        (&TOOLS, Side::Bottom, size::DOCK_MEDIUM.default)
    } else if DETAILS.contains(&panel) {
        (&DETAILS, Side::Right, size::DOCK_SIDE.default)
    } else {
        (&[], Side::Left, size::DOCK_MEDIUM.default)
    };
    t.bring_back(panel, family, home, width);
}

/// Folds the dock `panel` is open in front of; false when it is folded, behind another tab or not in a dock.
fn fold(t: &mut Tree, panel: &str) -> bool {
    match t.group_mut(panel) {
        Some(Node::Tabs { tabs, active, folded }) if !*folded && tabs.get(*active).is_some_and(|tab| tab == panel) => {
            *folded = true;
            true
        }
        _ => false,
    }
}

/// A panel to show or hide at the next frame: most places that ask have no egui context.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ask {
    Show(&'static str),
    Hide(&'static str),
    /// Folds the dock when the panel is open in front of it, else shows the panel.
    Toggle(&'static str),
}

struct Bodies<'e, 'a> {
    engine: &'e mut Engine,
    acts: &'a mut Vec<Act>,
}

impl Content for Bodies<'_, '_> {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        let (engine, acts) = (&mut *self.engine, &mut *self.acts);
        match panel {
            PARTS => engine.parts_body(ui, acts),
            TRAITS => engine.traits_body(ui, false, acts),
            LINKS => engine.traits_body(ui, true, acts),
            _ => engine.tool_body(ui, engine.page_of(panel), acts),
        }
    }

    fn count(&self, panel: &str) -> usize {
        if panel == OUTPUT { self.engine.error_count() } else { 0 }
    }

    fn least_body(&self, _panel: &str) -> f32 {
        size::HEADER + size::ROW * LEAST_ROWS
    }
}

impl Engine {
    /// Forge's docks around the scene view; the view goes in what is left. `hidden` hides them all.
    pub(super) fn docks_ui(&mut self, ui: &mut egui::Ui, hidden: bool, acts: &mut Vec<Act>) {
        let ctx = ui.ctx().clone();
        if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique("open_states"))).is_some() {
            self.open_tool(Bottom::States);
        }
        self.tall_timeline(&ctx);
        for ask in std::mem::take(&mut self.xf.x.dock_asks) {
            let mut tree = HOST.load(&ctx, default_tree);
            match ask {
                Ask::Toggle(panel) if fold(&mut tree, panel) => host::write(&ctx, MODULE, &tree),
                Ask::Show(panel) | Ask::Toggle(panel) => {
                    bring_back(&mut tree, panel);
                    host::write(&ctx, MODULE, &tree);
                    HOST.front(&ctx, default_tree, panel);
                }
                Ask::Hide(panel) => {
                    tree.hide(panel);
                    host::write(&ctx, MODULE, &tree);
                }
            }
        }
        if self.tool_open(Bottom::Anim) {
            self.anim_sync(acts);
        }
        // The docks' own sizes, so a panel looks the same docked and floating; the scene view keeps the module's.
        let style = ui.style().clone();
        theme::chrome_scale(ui.style_mut());
        HOST.show(ui, default_tree, hidden, &mut Bodies { engine: self, acts });
        ui.set_style(style);
        self.xf.x.dock_fronts = HOST.load(&ctx, default_tree).fronts();
    }

    /// The Animation workspace has a tall bottom row for the timeline; leaving it gives the row its height back.
    fn tall_timeline(&mut self, ctx: &egui::Context) {
        if self.xf.x.anim_view == self.xf.x.anim_row_was.is_some() {
            return;
        }
        let mut tree = HOST.load(ctx, default_tree);
        let row = &mut tree.sizes[Side::Bottom as usize];
        self.xf.x.anim_row_was = match self.xf.x.anim_row_was.take() {
            Some(was) => {
                *row = was;
                None
            }
            None => Some(std::mem::replace(row, HOST.row.max)),
        };
        host::write(ctx, MODULE, &tree);
    }

    /// Opens `tool` in front of its dock, wherever that is.
    pub(super) fn open_tool(&mut self, tool: Bottom) {
        self.set_page(tool);
        self.xf.x.dock_asks.push(Ask::Show(panel_of(tool)));
    }

    /// Whether `tool` is the page in front of its dock.
    pub(super) fn tool_open(&self, tool: Bottom) -> bool {
        let panel = panel_of(tool);
        self.page_of(panel) == tool && self.panel_open(panel)
    }

    fn panel_open(&self, panel: &str) -> bool {
        self.asked(panel).unwrap_or_else(|| self.xf.x.dock_fronts.iter().any(|p| p == panel))
    }

    /// Whether the last waiting ask about `panel` shows it.
    fn asked(&self, panel: &str) -> Option<bool> {
        self.xf.x.dock_asks.iter().rev().find_map(|ask| match ask {
            Ask::Show(p) if *p == panel => Some(true),
            Ask::Hide(p) if *p == panel => Some(false),
            _ => None,
        })
    }

    /// Opens `tool`, or folds its dock when it is open already.
    pub(super) fn toggle_tool(&mut self, tool: Bottom) {
        self.xf.x.dock_asks.push(Ask::Toggle(panel_of(tool)));
    }

    fn hide_tool(&mut self, tool: Bottom) {
        self.xf.x.dock_asks.push(Ask::Hide(panel_of(tool)));
    }

    /// The page of the Animate dock: the timeline, states or sprite frames.
    pub(super) fn anim_page(&self) -> Bottom {
        self.xf.x.dock_pages[0]
    }

    fn page_of(&self, panel: &str) -> Bottom {
        match panel {
            ANIMATE => self.xf.x.dock_pages[0],
            OUTPUT => self.xf.x.dock_pages[1],
            TILES => Bottom::Tiles,
            AUDIO => Bottom::Audio,
            CHANGES => Bottom::Git,
            _ => Bottom::Library,
        }
    }

    /// Turns the dock `tool` belongs to, open or not, to its page.
    pub(super) fn set_page(&mut self, tool: Bottom) {
        match panel_of(tool) {
            ANIMATE => self.xf.x.dock_pages[0] = tool,
            OUTPUT => self.xf.x.dock_pages[1] = tool,
            _ => {}
        }
    }

    /// The pages of the Output dock.
    pub(super) fn output_pages(&mut self, ui: &mut egui::Ui) {
        theme::segmented(ui, &mut self.xf.x.dock_pages[1], &OUTPUT_PAGES);
    }

    fn error_count(&self) -> usize {
        let checked: usize = self.project_diags.iter().filter(|(_, d)| !d.warn).count();
        let logged: usize = self
            .host
            .as_ref()
            .and_then(|host| host.log.lock().ok().map(|log| log.iter().filter(|line| line.contains("SCRIPT ERROR")).count()))
            .unwrap_or(0);
        checked + logged
    }

    /// Editor › Windows (user, 2026-12-21), Unity-like: every panel by name, a tick on the ones in front, then the saved
    /// layouts.
    pub(super) fn windows_menu(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let tree = HOST.load(&ctx, default_tree);
        crate::theme::kit::menu_button(ui, "Windows", |ui| {
            for (panel, tab) in PANELS.iter().filter(|(panel, _)| !TOOLS.contains(panel)) {
                let shown = self.asked(panel).unwrap_or_else(|| tree.shown(panel));
                if crate::theme::kit::selectable_label(ui, shown, tab.name).clicked() {
                    self.xf.x.dock_asks.push(if shown { Ask::Hide(*panel) } else { Ask::Show(*panel) });
                    ui.close();
                }
            }
            ui.separator();
            for (_, title, tool) in super::stage_cmds::BOTTOM_PANELS {
                let shown = self.tool_open(tool);
                if crate::theme::kit::selectable_label(ui, shown, title).clicked() {
                    if shown {
                        self.hide_tool(tool);
                    } else {
                        self.open_tool(tool);
                    }
                    ui.close();
                }
            }
            ui.separator();
            if let Some(layout) = workspace::menu(ui, MODULE, &presets(), &tree) {
                host::write(&ctx, MODULE, &layout);
            }
        });
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/docks/tests.rs"]
mod tests;
