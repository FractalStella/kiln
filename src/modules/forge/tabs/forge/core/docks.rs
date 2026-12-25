//! Forge's docks on the shared dock host (crate::ui::dock::host): one column at the right, the scene over the picked
//! node's properties, and the assets and the other tools below the view. "Classic" keeps the scene at the left. Every tab is its own panel, so any of them can be moved, folded, floated or opened in a window
//! of its own. The layout is kept Kiln-wide, like every module's, not in the game.
use super::*;
use crate::theme::size;
use crate::ui::dock::PanelTab;
use crate::ui::dock::host::{self, Content, Host};
use crate::ui::dock::tree::{Axis, Drop, Node, Side, Tree};
use crate::ui::dock::workspace::{self, Workspace};

pub(super) const MODULE: &str = "forge";
pub(super) const PARTS: &str = "parts";
const HISTORY: &str = "history";
pub(super) const TRAITS: &str = "traits";
pub(super) const LINKS: &str = "links";
const GROUPS: &str = "groups";
const FILES: &str = "files";
const DEBUGGER: &str = "debugger";
const ANIMATE: &str = "animate";
const TILES: &str = "tiles";
const AUDIO: &str = "audio";
const FRAMES: &str = "frames";
const OUTPUT: &str = "output";
const CHANGES: &str = "changes";

const fn tab(glyph: &'static str, name: &'static str) -> PanelTab<'static> {
    PanelTab { glyph, name, colour: theme::TOOL }
}

const PANELS: [(&str, PanelTab<'static>); 13] = [
    (PARTS, tab("nodes", "Scene")),
    (HISTORY, tab("history", "History")),
    (TRAITS, tab("sliders", "Properties")),
    (LINKS, tab("linked", "Links")),
    (GROUPS, tab("tag", "Groups")),
    (FILES, tab("folder", "Assets")),
    (OUTPUT, tab("terminal", "Output")),
    (DEBUGGER, tab("bug", "Debugger")),
    (ANIMATE, tab("animate", "Animation")),
    (AUDIO, tab("music", "Audio")),
    (CHANGES, tab("git", "Changes")),
    (TILES, tab("grid", "Tiles")),
    (FRAMES, tab("onion", "Frames")),
];

const SCENE: [&str; 2] = [PARTS, HISTORY];
const DETAILS: [&str; 3] = [TRAITS, LINKS, GROUPS];
const TOOLS: [&str; 8] = [FILES, OUTPUT, DEBUGGER, ANIMATE, AUDIO, CHANGES, TILES, FRAMES];

/// The panels in front before the docks are first drawn: the default layout's.
pub(super) const FIRST_FRONTS: [&str; 3] = [PARTS, TRAITS, FILES];

/// The least a dock's list keeps in view, in rows, under its own row of controls.
const LEAST_ROWS: f32 = 4.0;

/// The dock a bottom tool is a page of.
fn panel_of(tool: Bottom) -> &'static str {
    match tool {
        Bottom::Library => FILES,
        Bottom::Anim | Bottom::States => ANIMATE,
        Bottom::Frames => FRAMES,
        Bottom::Tiles => TILES,
        Bottom::Audio => AUDIO,
        Bottom::Output | Bottom::Problems => OUTPUT,
        Bottom::Debug | Bottom::Profiler => DEBUGGER,
        Bottom::Git => CHANGES,
    }
}

const OUTPUT_PAGES: [(Bottom, &str, &str); 2] =
    [(Bottom::Output, "Messages", "Engine and game output"), (Bottom::Problems, "Problems", "Script errors and warnings")];

const DEBUG_PAGES: [(Bottom, &str, &str); 2] = [
    (Bottom::Debug, "Stops", "Breakpoints, call stack, variables, the running game"),
    (Bottom::Profiler, "Speed", "Frame time, draw calls, memory and watches while the game runs"),
];

fn default_tree() -> Tree {
    let mut t = Tree::default();
    let column = Node::split(Axis::Column, vec![Node::tabs(&SCENE), Node::tabs(&DETAILS)]);
    t.set_edge(Side::Right, column, size::DOCK_SIDE.default);
    t.set_edge(Side::Bottom, Node::tabs(&TOOLS), size::DOCK_MEDIUM.default);
    t
}

/// The familiar layout: the scene at the left of the view, the properties at its right.
fn classic_tree() -> Tree {
    let mut t = Tree::default();
    t.set_edge(Side::Left, Node::tabs(&SCENE), size::DOCK_MEDIUM.default);
    t.set_edge(Side::Right, Node::tabs(&DETAILS), size::DOCK_SIDE.default);
    t.set_edge(Side::Bottom, Node::tabs(&TOOLS), size::DOCK_MEDIUM.default);
    t
}

fn presets() -> Vec<Workspace> {
    vec![Workspace { name: "Default".into(), layout: default_tree() }, Workspace { name: "Classic".into(), layout: classic_tree() }]
}

/// Goes up when the default layout changes so much that everyone should get the new one once.
const LAYOUT_VERSION: u32 = 2;
const OLD_LAYOUT: &str = "Before the new layout";

/// Gives a layout kept by an older Kiln the new default once. The old one stays among the workspaces.
fn adopt_new_layout(ctx: &egui::Context) {
    let id = egui::Id::unique("forge_layout_version");
    if ctx.data_mut(|d| d.get_persisted::<u32>(id)) == Some(LAYOUT_VERSION) {
        return;
    }
    ctx.data_mut(|d| d.insert_persisted(id, LAYOUT_VERSION));
    let old = host::read(ctx, MODULE, Tree::default);
    if old == Tree::default() {
        return;
    }
    let mut store = workspace::store(ctx, MODULE);
    store.save_as(OLD_LAYOUT, &old);
    store.current = None;
    workspace::keep(ctx, MODULE, &store);
    host::write(ctx, MODULE, &default_tree());
}

const HOST: Host<'static> = Host { module: MODULE, panels: &PANELS, column: size::DOCK_MEDIUM, row: size::DOCK_MEDIUM, fixed: 0.0 };

/// Shows a hidden `panel` again: beside its family, or at the edge it starts at.
fn bring_back(t: &mut Tree, panel: &str) {
    let in_scene = SCENE.contains(&panel);
    // The scene goes over the properties, not under them.
    if in_scene
        && !SCENE.iter().any(|p| t.shown(p))
        && let Some(below) = DETAILS.iter().find(|p| t.docked(p))
    {
        t.move_panel(panel, Drop::beside(below, Side::Top), size::DOCK_SIDE.default);
        return;
    }
    let (family, home, width): (&[&str], Side, f32) = if TOOLS.contains(&panel) {
        (&TOOLS, Side::Bottom, size::DOCK_MEDIUM.default)
    } else {
        (if in_scene { &SCENE[..] } else { &DETAILS[..] }, Side::Right, size::DOCK_SIDE.default)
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
            HISTORY => engine.history_body(ui, acts),
            TRAITS => engine.traits_body(ui, NodePage::Properties, acts),
            LINKS => engine.traits_body(ui, NodePage::Links, acts),
            GROUPS => engine.traits_body(ui, NodePage::Groups, acts),
            _ => engine.tool_body(ui, engine.page_of(panel), acts),
        }
    }

    /// Tiles and Frames are there only for the node they are about, or once they were asked for by name.
    fn shows(&self, panel: &str) -> bool {
        let class = match panel {
            TILES => "TileMapLayer",
            FRAMES => "AnimatedSprite2D",
            _ => return true,
        };
        self.engine.panel_open(panel) || super::kinds::is_a(&self.engine.sel_class(), class)
    }

    fn least_body(&self, _panel: &str) -> f32 {
        size::HEADER + size::ROW * LEAST_ROWS
    }
}

impl Engine {
    /// Forge's docks around the scene view; the view goes in what is left. `hidden` hides them all.
    pub(super) fn docks_ui(&mut self, ui: &mut egui::Ui, hidden: bool, acts: &mut Vec<Act>) {
        let ctx = ui.ctx().clone();
        adopt_new_layout(&ctx);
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
    fn tall_timeline(&self, ctx: &egui::Context) {
        let mut tree = HOST.load(ctx, default_tree);
        if tree.lend(Side::Bottom, self.xf.x.anim_view.then_some(HOST.row.max)) {
            host::write(ctx, MODULE, &tree);
        }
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

    fn page_of(&self, panel: &str) -> Bottom {
        match panel {
            // An animation tree has states instead of keys.
            ANIMATE if self.sel_class() == "AnimationTree" => Bottom::States,
            ANIMATE => Bottom::Anim,
            OUTPUT => self.xf.x.dock_pages[0],
            DEBUGGER => self.xf.x.dock_pages[1],
            FRAMES => Bottom::Frames,
            TILES => Bottom::Tiles,
            AUDIO => Bottom::Audio,
            CHANGES => Bottom::Git,
            _ => Bottom::Library,
        }
    }

    /// Turns the dock `tool` belongs to, open or not, to its page.
    pub(super) fn set_page(&mut self, tool: Bottom) {
        match panel_of(tool) {
            OUTPUT => self.xf.x.dock_pages[0] = tool,
            DEBUGGER => self.xf.x.dock_pages[1] = tool,
            _ => {}
        }
    }

    /// The pages of the Output dock.
    pub(super) fn output_pages(&mut self, ui: &mut egui::Ui) {
        theme::segmented(ui, &mut self.xf.x.dock_pages[0], &OUTPUT_PAGES);
    }

    /// The pages of the Debugger dock.
    pub(super) fn debugger_pages(&mut self, ui: &mut egui::Ui) {
        theme::segmented(ui, &mut self.xf.x.dock_pages[1], &DEBUG_PAGES);
    }

    /// What was done, newest first: a click undoes back to there.
    fn history_body(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let rows = self.history_rows();
        if rows.is_empty() {
            theme::empty_note(ui, "history", "Nothing to undo yet", "What you do in the scene and to its files is listed here.");
            return;
        }
        egui::ScrollArea::vertical().id_salt("forge_history").auto_shrink([false, false]).show(ui, |ui| {
            crate::ui::usage::as_one("History row", || {
                for (index, (_, name)) in rows.iter().enumerate() {
                    if theme::kit::selectable_label(ui, false, name).on_hover_text("Undo this and everything after it").clicked() {
                        acts.extend((0..=index).map(|_| Act::UndoAny));
                    }
                }
            });
        });
    }

    pub(super) fn error_count(&self) -> usize {
        let checked: usize = self.project_diags.iter().filter(|(_, d)| !d.warn).count();
        let logged: usize = self
            .host
            .as_ref()
            .and_then(|host| host.log.lock().ok().map(|log| log.iter().filter(|line| line.contains("SCRIPT ERROR")).count()))
            .unwrap_or(0);
        checked + logged
    }

    /// View › Windows (user, 2026-12-21), Unity-like: every panel by name, a tick on the ones in front, then the saved
    /// layouts in a submenu.
    pub(super) fn windows_menu(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let tree = HOST.load(&ctx, default_tree);
        crate::ui::menu::sub(ui, "docks", "Windows", |ui| {
            for (panel, tab) in PANELS.iter().filter(|(panel, _)| !TOOLS.contains(panel)) {
                let shown = self.asked(panel).unwrap_or_else(|| tree.shown(panel));
                if crate::ui::menu::tick(ui, shown, tab.name).clicked() {
                    self.xf.x.dock_asks.push(if shown { Ask::Hide(*panel) } else { Ask::Show(*panel) });
                    ui.close();
                }
            }
            ui.separator();
            for (_, title, tool) in super::stage_cmds::BOTTOM_PANELS {
                let shown = self.tool_open(tool);
                if crate::ui::menu::tick(ui, shown, title).clicked() {
                    if shown {
                        self.hide_tool(tool);
                    } else {
                        self.open_tool(tool);
                    }
                    ui.close();
                }
            }
            ui.separator();
            // One level down, so the list of panels stays short enough to scan.
            crate::ui::menu::sub(ui, "grid", "Saved layouts", |ui| {
                if let Some(layout) = workspace::menu(ui, MODULE, &presets(), &tree) {
                    host::write(&ctx, MODULE, &layout);
                }
            });
        });
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/docks/tests.rs"]
mod tests;
