//! Code's panels on the shared dock host (crate::ui::dock::host). Files, the outline, the problems, the output and the
//! rest are each a panel of the dock tree, so any of them can be dragged out, floated, split off or tabbed elsewhere.
use super::{Code, Row, prefs};
use crate::modules::Tab;
use crate::theme::{self, GROUP_1, GROUP_4, GROUP_6, SUCCESS, WARNING, size};
use crate::ui::dock::PanelTab;
use crate::ui::dock::host::{self, Content, Host};
use crate::ui::dock::tree::{Drop, Node, Side, Tree};
use eframe::egui;

pub(super) const MODULE: &str = "code";

pub(super) const FILES: &str = "files";
pub(super) const OUTLINE: &str = "outline";
pub(super) const PROBLEMS: &str = "problems";
pub(super) const OUTPUT: &str = "output";
pub(super) const TERMINAL: &str = "terminal";
pub(super) const TESTS: &str = "tests";
pub(super) const DEBUG: &str = "debug";
pub(super) const SEARCH: &str = "search";
pub(super) const TASKS: &str = "tasks";
pub(super) const SNIPPETS: &str = "snippets";
pub(super) const SIZES: &str = "sizes";

/// Every panel: its tab, the side it starts on and comes back to, and what it is for (the Show menu's tip).
pub(super) const PANELS: [(&str, PanelTab<'static>, Side, &str); 11] = [
    (FILES, tab("open", "Files", GROUP_1), Side::Left, "The files of the open folder"),
    (OUTLINE, tab("rows", "Outline", GROUP_6), Side::Right, "The functions and variables of the open file"),
    (PROBLEMS, tab("warning", "Problems", WARNING), Side::Bottom, "The errors and warnings of the open files and the last build"),
    (OUTPUT, tab("menu", "Output", GROUP_6), Side::Bottom, "What a build or a program prints"),
    (TERMINAL, tab("text", "Terminal", GROUP_4), Side::Bottom, "A command line in the open folder"),
    (TESTS, tab("check", "Tests", SUCCESS), Side::Bottom, "Run the project's tests and see which fail"),
    (DEBUG, tab("step_over", "Debug", GROUP_6), Side::Bottom, "The breakpoints, and the values while a program is paused"),
    (SEARCH, tab("search", "Search", WARNING), Side::Bottom, "Find and replace in every file of the folder"),
    (TASKS, tab("play", "Tasks", GROUP_6), Side::Bottom, "Commands you run often"),
    (SNIPPETS, tab("duplicate", "Snippets", GROUP_6), Side::Bottom, "Pieces of code a short word turns into"),
    (SIZES, tab("measure", "Sizes", GROUP_6), Side::Bottom, "How long each script is"),
];

/// The panels no layout shows until they are asked for in the Show menu or the command palette.
const START_HIDDEN: [&str; 3] = [TASKS, SNIPPETS, SIZES];

/// The bottom row: tall enough for a few lines of output or the debugger's three lists.
const ROW: size::DockSize = size::DockSize { default: 180.0, min: size::DOCK_BOTTOM.min, max: 420.0 };

/// The rows a panel with fixed controls above its list needs to be usable: the controls and three rows.
const LEAST_WITH_CONTROLS: f32 = size::CONTROL + size::GAP_S + size::ROW * 3.0;

const fn tab(glyph: &'static str, name: &'static str, colour: egui::Color32) -> PanelTab<'static> {
    PanelTab { glyph, name, colour }
}

fn home(panel: &str) -> Side {
    PANELS.iter().find(|p| p.0 == panel).map_or(Side::Bottom, |p| p.2)
}

fn edge_size(side: Side) -> f32 {
    match side {
        Side::Left => size::DOCK_NARROW.default,
        Side::Right => size::DOCK_SIDE.default,
        Side::Top | Side::Bottom => ROW.default,
    }
}

/// Files on the left, the outline on the right and the rest as tabs along the bottom.
pub(super) fn default_tree() -> Tree {
    let mut t = Tree::default();
    for side in [Side::Left, Side::Right, Side::Bottom] {
        let names: Vec<&str> = PANELS.iter().filter(|p| p.2 == side && !START_HIDDEN.contains(&p.0)).map(|p| p.0).collect();
        t.set_edge(side, Node::tabs(&names), edge_size(side));
    }
    t.hidden = START_HIDDEN.map(String::from).to_vec();
    t
}

/// Shows a hidden `panel`: as a tab beside a shown panel of the same side, or on that side when none is.
pub(super) fn bring_back(t: &mut Tree, panel: &str) {
    if t.shown(panel) {
        return;
    }
    let side = home(panel);
    let beside = PANELS.iter().find(|p| p.2 == side && p.0 != panel && t.shown(p.0));
    let to = beside.map_or(Drop::Edge(side), |p| Drop::Into(p.0.to_string()));
    t.move_panel(panel, to, edge_size(side));
}

fn host<'a>(panels: &'a [(&'a str, PanelTab<'a>)]) -> Host<'a> {
    Host { module: MODULE, panels, column: size::DOCK_NARROW, row: ROW, fixed: 0.0 }
}

fn tabs() -> [(&'static str, PanelTab<'static>); PANELS.len()] {
    PANELS.map(|p| (p.0, p.1))
}

pub(super) fn tree(ctx: &egui::Context) -> Tree {
    host(&tabs()).load(ctx, default_tree)
}

pub(super) fn is_shown(ctx: &egui::Context, panel: &str) -> bool {
    tree(ctx).shown(panel)
}

/// Whether `panel` is the front tab of its group.
pub(super) fn is_front(ctx: &egui::Context, panel: &str) -> bool {
    matches!(tree(ctx).group_mut(panel), Some(Node::Tabs { tabs, active, folded: false }) if tabs.get(*active).is_some_and(|t| t == panel))
}

/// Brings `panel` to the front, back in its place first when it was hidden.
fn front(ctx: &egui::Context, panel: &str) {
    let mut t = tree(ctx);
    bring_back(&mut t, panel);
    host::write(ctx, MODULE, &t);
    host(&tabs()).front(ctx, default_tree, panel);
}

/// Shows or hides `panel`.
pub(super) fn toggle(ctx: &egui::Context, panel: &str) {
    if is_shown(ctx, panel) {
        let mut t = tree(ctx);
        t.hide(panel);
        host::write(ctx, MODULE, &t);
    } else {
        front(ctx, panel);
    }
}

/// What the docks draw: each panel's body.
struct Bodies<'c> {
    code: &'c mut Code,
    /// This frame's problems: finding them reads the whole output, so it happens once.
    problems: Vec<Row>,
}

impl Content for Bodies<'_> {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        let (code, problems) = (&mut *self.code, &self.problems);
        // Every panel starts the same distance from its edges, so their rows line up.
        egui::Frame::NONE.inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, |ui| match panel {
            FILES => code.tree_panel(ui, problems),
            OUTLINE => code.outline_ui(ui),
            PROBLEMS => code.problems_ui(ui, problems),
            OUTPUT => code.output_ui(ui),
            TERMINAL => code.terminal_ui(ui),
            TESTS => code.tests_ui(ui),
            DEBUG => code.debug_ui(ui),
            SEARCH => code.folder_search_ui(ui),
            _ => code.tools_ui(ui, panel),
        });
    }
    fn least_body(&self, panel: &str) -> f32 {
        match panel {
            FILES | SEARCH | DEBUG => LEAST_WITH_CONTROLS,
            _ => host::LEAST_BODY,
        }
    }
}

impl Code {
    /// Shows `panel` and brings it to the front at the next frame.
    pub(super) fn show_panel(&mut self, panel: &'static str) {
        self.want_panel = Some(panel);
    }

    /// The panels around the work area; the editor goes in what is left.
    pub(super) fn docks_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if let Some(p) = self.want_panel.take() {
            front(&ctx, p);
        }
        let problems = self.problems();
        let title = match problems.len() {
            0 => "Problems".to_string(),
            n => format!("Problems {n}"),
        };
        let mut named: [(&str, PanelTab<'_>); PANELS.len()] = tabs();
        if let Some(t) = named.iter_mut().find(|p| p.0 == PROBLEMS) {
            t.1.name = &title;
        }
        host(&named).show(ui, default_tree, false, &mut Bodies { code: self, problems });
    }

    /// The bar's Show menu: every panel, on when it shows, then what else can stand beside the code.
    pub(super) fn show_menu(&mut self, ui: &mut egui::Ui) {
        theme::menu_text(ui, "docks", "Show", |ui| {
            let ctx = ui.ctx().clone();
            for (id, t, _, tip) in PANELS {
                if theme::icon_text_button(ui, t.glyph, t.name, is_shown(&ctx, id), tip).clicked() {
                    toggle(&ctx, id);
                }
            }
            ui.separator();
            if self.shader_here() {
                let tip = "The shader drawn beside the code as you type. The game has to be open in Forge";
                if theme::icon_text_button(ui, "eye", "Shader preview", self.godot.preview_open, tip).clicked() {
                    self.godot.preview_open = !self.godot.preview_open;
                }
            }
            for (id, glyph, name, on, tip) in [
                ("code_reference", "help", "Reference", self.godot.reference.open, "The pages about Ember and Godot classes (Shift+F1)"),
                ("code_blame", "git", "Who changed each line", self.checks.blame_on, "The last commit that changed the line you are on"),
            ] {
                if theme::icon_text_button(ui, glyph, name, on, tip).clicked() {
                    self.run_command(id);
                    ui.close();
                }
            }
            ui.separator();
            if theme::btn(ui, "Reset the panels").on_hover_text("Puts every panel back where it started").clicked() {
                host::write(&ctx, MODULE, &default_tree());
                ui.close();
            }
        });
    }

    /// Code's entries of the shell's File menu.
    pub(super) fn file_entries(&mut self, ui: &mut egui::Ui) {
        for (id, glyph, label) in prefs::FILE_ENTRIES {
            // Nothing to save before a folder is open.
            if *id == "code_save_all" && self.root.is_none() {
                continue;
            }
            if theme::menu_item_icon(ui, glyph, theme::TEXT_MUTED, label).clicked() {
                self.run_command(id);
                ui.close();
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/code/tabs/code/docks/tests.rs"]
mod tests;
