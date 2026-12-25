//! Add a node: a picture list by purpose, with a search over every node type by plain name, purpose or Godot name. The
//! "All nodes" page is Godot's whole class tree.
use super::addons::CustomType;
use super::kinds::{self, Glyph, Group, Kind};
use super::*;
use crate::gdscript::docs;
use crate::theme::{kit, look, size, text};
use crate::ui::dialog::{Answer, Buttons, Dialog};
use crate::ui::tree_list::{Part, Row};
use eframe::egui::{Align2, FontId, Layout, pos2, vec2};

const WIDTH: f32 = 700.0;
const PAGES_W: f32 = 176.0;
/// The lists' height, less in a window too short for it.
const LIST_H: f32 = 420.0;
const LEAST_LIST_H: f32 = 160.0;
/// What the dialog and its margins need besides the lists.
const AROUND_LIST: f32 = 190.0;
/// A kind's picture, against the 16 of a row in the tree.
const PICTURE: f32 = 1.4;

/// The first page's own list: what most scenes start with, by kind name.
const COMMON: [&str; 14] = [
    "Cube",
    "Mesh",
    "Mover",
    "Collision",
    "Sun",
    "Camera",
    "Sprite",
    "Mover 2D",
    "Collision 2D",
    "Camera 2D",
    "Screen",
    "Text",
    "Button",
    "Group",
];

/// A node type of the engine: its class, the class it comes from, and whether it can be made.
type ClassRow = (String, String, bool);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Page {
    /// Added last, and what most scenes start with.
    #[default]
    Often,
    Purpose(Group),
    AddOns,
    All,
}

/// What stays between two uses of the dialog.
#[derive(Default)]
pub(crate) struct View {
    page: Page,
    /// The open branches of All nodes; None until the engine has listed its classes.
    open: Option<HashSet<String>>,
}

pub(super) fn create(parent: &str, kind: &Kind) -> Act {
    create_at(parent, kind, "")
}

/// Adds the part at `position` (as the engine writes it), or where new parts go when it is empty: one undo step.
pub(super) fn create_at(parent: &str, kind: &Kind, position: &str) -> Act {
    Act::Call("add_kind", json!([parent, kind.class, kinds::node_name(kind), kinds::preset_json(kind), position]), Rk::Mut)
}

fn create_class(parent: &str, class: &str) -> Act {
    match kinds::KINDS.iter().find(|k| k.class == class && !k.preset.is_empty()) {
        Some(k) => create(parent, k),
        None => Act::Call("add", json!([parent, class, class]), Rk::Mut),
    }
}

/// Before a class in a `pick`: a kind and a class can share a name and differ (the kind Slider is an HSlider).
const CLASS: &str = "class:";

/// Something that can be added. Its `pick` names it in the dialog and in the list of what was added last.
#[derive(Clone, Copy)]
enum Found<'a> {
    Kind(&'static Kind),
    Class(&'a ClassRow),
    Custom(&'a CustomType),
}

impl<'a> Found<'a> {
    /// What `pick` stands for; None when it is gone, like the node of an add-on that was switched off.
    fn of(pick: &str, tree: &'a [ClassRow], customs: &'a [CustomType]) -> Option<Self> {
        if let Some(class) = pick.strip_prefix(CLASS) {
            return tree.iter().find(|row| row.0 == class).map(Found::Class);
        }
        let kind = kinds::KINDS.iter().find(|kind| kind.name == pick).map(Found::Kind);
        kind.or_else(|| customs.iter().find(|custom| custom.script == pick).map(Found::Custom))
    }

    fn pick(self) -> String {
        match self {
            Found::Kind(kind) => kind.name.to_string(),
            Found::Class(row) => format!("{CLASS}{}", row.0),
            Found::Custom(custom) => custom.script.clone(),
        }
    }

    fn name(self) -> String {
        match self {
            Found::Kind(kind) => kind.name.to_string(),
            Found::Class(row) => kinds::pretty(&row.0),
            Found::Custom(custom) => custom.name.clone(),
        }
    }

    fn class(self) -> &'a str {
        match self {
            Found::Kind(kind) => kind.class,
            Found::Class(row) => &row.0,
            Found::Custom(custom) => &custom.base,
        }
    }

    fn glyph(self) -> Glyph {
        match self {
            Found::Kind(kind) => kind.glyph,
            _ => kinds::glyph_of(self.class()),
        }
    }

    fn line(self) -> String {
        match self {
            Found::Kind(kind) => kind.blurb.to_string(),
            Found::Class(row) => class_line(&row.0),
            Found::Custom(custom) => format!("From an add-on: {}", custom.script.trim_start_matches("res://")),
        }
    }

    fn can_be_made(self) -> bool {
        !matches!(self, Found::Class(row) if !row.2)
    }

    fn act(self, parent: &str) -> Act {
        match self {
            Found::Kind(kind) => create(parent, kind),
            Found::Class(row) => create_class(parent, &row.0),
            Found::Custom(c) => Act::Call("add_custom", json!([parent, c.base, c.script, c.name]), Rk::Mut),
        }
    }
}

/// The reference's one line about `class`, "" until the reference is read.
fn class_line(class: &str) -> String {
    docs::get().and_then(|docs| docs.class(class)).map(|doc| docs::tooltip(&doc.brief, class, false)).unwrap_or_default()
}

pub(super) fn first_open(tree: &[ClassRow]) -> HashSet<String> {
    std::iter::once("Node".to_string()).chain(tree.iter().filter(|e| e.1 == "Node" && !e.2).map(|e| e.0.clone())).collect()
}

pub(super) fn not_for_games(class: &str) -> bool {
    class.starts_with("Editor")
        || class.starts_with("ScriptEditor")
        || class.starts_with("GridMapEditor")
        || matches!(
            class,
            "MissingNode"
                | "InstancePlaceholder"
                | "FileSystemDock"
                | "ScriptCreateDialog"
                | "OpenXRBindingModifierEditor"
                | "OpenXRInteractionProfileEditorBase"
        )
}

/// How well `needle` (lower case, not empty) fits a node called `name` of `class`, described by `line`: 0 is best.
fn rank(needle: &str, name: &str, class: &str, line: &str) -> Option<u8> {
    let joined: String = needle.split_whitespace().collect();
    let (name, class) = (name.to_lowercase(), class.to_lowercase());
    if class == joined {
        Some(0)
    } else if name.starts_with(needle) || class.starts_with(&joined) {
        Some(1)
    } else if name.contains(needle) || class.contains(&joined) {
        Some(2)
    } else {
        line.to_lowercase().contains(needle).then_some(3)
    }
}

/// Everything that fits `query`, best first: Kiln's kinds, the add-ons' types, then the engine's other classes. Those
/// for the other kind of scene come after those for this one.
fn search<'a>(query: &str, tree: &'a [ClassRow], customs: &'a [CustomType], scene3: bool) -> Vec<Found<'a>> {
    let needle = query.trim().to_lowercase();
    let mut out: Vec<((u8, bool, usize), Found<'a>)> = vec![];
    for kind in kinds::KINDS {
        let group = kinds::GROUPS.iter().find(|entry| entry.0 == kind.group).map_or("", |entry| entry.1);
        if let Some(rank) = rank(&needle, kind.name, kind.class, &format!("{} {group}", kind.blurb)) {
            out.push(((rank, !kinds::fits(kind, scene3), 0), Found::Kind(kind)));
        }
    }
    for custom in customs {
        // Its base only counts as a word about it: the name of a class finds that class first.
        if let Some(rank) = rank(&needle, &custom.name, &custom.name, &custom.base) {
            out.push(((rank, false, 0), Found::Custom(custom)));
        }
    }
    for row in tree.iter().filter(|row| row.2 && !not_for_games(&row.0) && kinds::kind_of(&row.0).is_none()) {
        if let Some(rank) = rank(&needle, &row.0, &row.0, "") {
            out.push(((rank, false, row.0.len()), Found::Class(row)));
        }
    }
    out.sort_by_key(|entry| entry.0);
    out.into_iter().map(|entry| entry.1).collect()
}

/// A line of a page: a heading or something to add.
enum Line<'a> {
    Head(&'static str),
    Add(Found<'a>),
}

/// The dialog while it is open.
pub(super) struct Picker<'a> {
    /// The path of the node it adds under.
    pub parent: &'a str,
    pub query: &'a mut String,
    /// The `pick` of the chosen thing, "" for none.
    pub picked: &'a mut String,
    pub view: &'a mut View,
    pub tree: &'a [ClassRow],
    pub recent: &'a [String],
    pub customs: &'a [CustomType],
    pub scene3: bool,
}

impl<'a> Picker<'a> {
    /// What the main button does.
    pub fn add(&self) -> Option<Act> {
        self.found().filter(|found| found.can_be_made()).map(|found| found.act(self.parent))
    }

    fn found(&self) -> Option<Found<'a>> {
        Found::of(self.picked, self.tree, self.customs)
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Answer {
        docs::warm();
        let under = self.parent.rsplit('/').next().filter(|name| *name != ".").unwrap_or("the scene's root");
        Dialog::new(format!("Add a node under {under}")).id("add_node").width(WIDTH).main("Add node").show(ctx, |ui, buttons| {
            let search =
                ui.add(kit::TextEdit::search(self.query, "Search: sprite, light, Timer, RigidBody3D").desired_width(f32::INFINITY));
            if search.changed() {
                // The best match is chosen while typing, so Enter adds it.
                *self.picked = match self.query.trim() {
                    "" => String::new(),
                    query => search_first(query, self.tree, self.customs, self.scene3),
                };
            }
            let height = (ui.ctx().content_rect().height() - AROUND_LIST).clamp(LEAST_LIST_H, LIST_H);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(vec2(PAGES_W, height), Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_min_size(vec2(PAGES_W, height));
                    egui::ScrollArea::vertical().id_salt("add_node_pages").auto_shrink([false, false]).show(ui, |ui| self.pages(ui));
                });
                ui.vertical(|ui| {
                    // Each page and the search scroll on their own.
                    let salt = if self.searching() { "search".to_string() } else { format!("{:?}", self.view.page) };
                    egui::ScrollArea::vertical().id_salt(("add_node", salt)).max_height(height).auto_shrink([false, false]).show(
                        ui,
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            self.page(ui, buttons);
                        },
                    );
                });
            });
            match self.found() {
                None => buttons.off_when(true, "Choose a node first"),
                Some(found) => buttons.off_when(!found.can_be_made(), "This one only groups others. Choose a node under it"),
            }
        })
    }

    fn searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    fn pages(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut pages: Vec<(Page, &str, &str, Glyph)> =
            vec![(Page::Often, "Often used", "Added last, and what most scenes start with", Glyph::Scene)];
        pages.extend(kinds::GROUPS.iter().map(|(group, name, tip, glyph)| (Page::Purpose(*group), *name, *tip, *glyph)));
        if !self.customs.is_empty() {
            pages.push((Page::AddOns, "From add-ons", "Node types that this game's add-ons bring", Glyph::Script));
        } else if self.view.page == Page::AddOns {
            self.view.page = Page::Often;
        }
        pages.push((Page::All, "All nodes", "Every node type, in the tree of what comes from what", Glyph::Folder));
        for (page, name, tip, glyph) in pages {
            let on = !self.searching() && self.view.page == page;
            let id = egui::Id::unique(("add_node_page", name));
            let row = Row::new(id, name).height(size::ROW).selected(on).show(ui, |ui, part| {
                if let Part::Picture = part {
                    picture(ui, glyph, if on { theme::TEXT } else { theme::TEXT_SECONDARY });
                }
            });
            if row.row.on_hover_text(tip).clicked() {
                self.view.page = page;
                self.query.clear();
                self.picked.clear();
            }
        }
    }

    fn page(&mut self, ui: &mut egui::Ui, buttons: &mut Buttons) {
        let (tree, customs) = (self.tree, self.customs);
        let lines: Vec<Line<'a>> = if self.searching() {
            search(self.query, tree, customs, self.scene3).into_iter().map(Line::Add).collect()
        } else {
            match self.view.page {
                Page::Often => {
                    let recent: Vec<Line> = self.recent.iter().filter_map(|pick| Found::of(pick, tree, customs)).map(Line::Add).collect();
                    let common = COMMON.iter().filter_map(|name| kinds::KINDS.iter().find(|kind| kind.name == *name));
                    let common = common.filter(|kind| kinds::fits(kind, self.scene3)).map(|kind| Line::Add(Found::Kind(kind)));
                    let heads = if recent.is_empty() { (None, None) } else { (Some(Line::Head("Added last")), Some(Line::Head("Common"))) };
                    heads.0.into_iter().chain(recent).chain(heads.1).chain(common).collect()
                }
                Page::Purpose(group) => {
                    let (here, there): (Vec<&Kind>, Vec<&Kind>) =
                        kinds::of_group(group, self.scene3).into_iter().partition(|kind| kinds::fits(kind, self.scene3));
                    let other = (!there.is_empty()).then_some(Line::Head(if self.scene3 { "For 2D scenes" } else { "For 3D scenes" }));
                    let add = |kind| Line::Add(Found::Kind(kind));
                    here.into_iter().map(add).chain(other).chain(there.into_iter().map(add)).collect()
                }
                Page::AddOns => customs.iter().map(|custom| Line::Add(Found::Custom(custom))).collect(),
                Page::All => return self.class_tree(ui, buttons),
            }
        };
        if lines.is_empty() {
            crate::theme::empty_note(ui, "search", "No matching nodes", "Try another word, or look in All nodes.");
        }
        for (place, line) in lines.into_iter().enumerate() {
            match line {
                Line::Head(title) => theme::section(ui, title),
                Line::Add(found) => {
                    // By its place too: what was added last may be in the common ones as well.
                    let resp = ui.push_id(place, |ui| found_row(ui, found, *self.picked == found.pick())).inner;
                    if resp.clicked() || resp.double_clicked() {
                        *self.picked = found.pick();
                    }
                    if resp.double_clicked() {
                        buttons.pick(Answer::Main);
                    }
                }
            }
        }
    }

    /// Every class under Node, by its Godot name.
    fn class_tree(&mut self, ui: &mut egui::Ui, buttons: &mut Buttons) {
        if self.tree.is_empty() {
            crate::theme::empty_note(ui, "nodes", "No list yet", "The engine is still starting.");
            return;
        }
        let mut children: HashMap<&str, Vec<&'a ClassRow>> = HashMap::new();
        for row in self.tree.iter().filter(|row| !row.1.is_empty() && !not_for_games(&row.0)) {
            children.entry(row.1.as_str()).or_default().push(row);
        }
        for list in children.values_mut() {
            list.sort_by(|a, b| a.0.cmp(&b.0));
        }
        if let Some(root) = self.tree.iter().find(|row| row.0 == "Node") {
            self.class_branch(ui, root, 0, &children, buttons);
        }
    }

    fn class_branch(
        &mut self,
        ui: &mut egui::Ui,
        class: &'a ClassRow,
        depth: usize,
        children: &HashMap<&str, Vec<&'a ClassRow>>,
        buttons: &mut Buttons,
    ) {
        let (name, _, can_be_made) = class;
        let kids = children.get(name.as_str()).map(Vec::as_slice).unwrap_or_default();
        let tree = self.tree;
        let open = self.view.open.get_or_insert_with(|| first_open(tree)).contains(name);
        let row = Row::new(egui::Id::unique(("add_node_class", name)), name)
            .height(size::ROW)
            .depth(depth)
            .selected(self.picked.strip_prefix(CLASS) == Some(name.as_str()))
            .ink(if *can_be_made { theme::TEXT } else { theme::TEXT_MUTED })
            .fold((!kids.is_empty()).then_some(open), "Show or hide what comes from it")
            .show(ui, |ui, part| {
                if let Part::Picture = part {
                    picture(ui, kinds::glyph_of(name), if *can_be_made { kinds::thing_of(name).colour() } else { theme::TEXT_MUTED });
                }
            });
        let twice = row.row.double_clicked();
        if row.row.clicked() || twice {
            *self.picked = Found::Class(class).pick();
        }
        if twice && *can_be_made {
            buttons.pick(Answer::Main);
        }
        if row.row.hovered() {
            row.row.on_hover_text(class_line(name));
        }
        if let Some(branches) = self.view.open.as_mut().filter(|_| row.fold_clicked || (twice && !can_be_made))
            && !branches.remove(name)
        {
            branches.insert(name.clone());
        }
        if open {
            for kid in kids {
                self.class_branch(ui, kid, depth + 1, children, buttons);
            }
        }
    }
}

fn search_first(query: &str, tree: &[ClassRow], customs: &[CustomType], scene3: bool) -> String {
    search(query, tree, customs, scene3).first().map(|found| found.pick()).unwrap_or_default()
}

/// The picture of a node kind before a row's name.
pub(super) fn picture(ui: &mut egui::Ui, glyph: Glyph, ink: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size::ICON, size::ICON), egui::Sense::hover());
    super::kind_glyphs::paint(ui.painter(), rect.center(), glyph, ink);
    resp
}

/// One thing to add: its picture, its plain name with the Godot name small beside it, and one line about it.
fn found_row(ui: &mut egui::Ui, found: Found, picked: bool) -> egui::Response {
    let (name, class) = (found.name(), found.class());
    let area = vec2(ui.available_width(), size::ROW_TALL);
    let (rect, resp) = kit::hand_drawn_selected(ui, area, egui::Sense::click(), &format!("{name}, {class}"), picked);
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let p = ui.painter();
    look::row(p, rect, look::State::of(&resp, picked));
    let well = pos2(rect.left() + size::INSET + size::ROW_TALL / 2.0, rect.center().y);
    let (glyph, ink) = (found.glyph(), kinds::thing_of(class).colour());
    theme::scaled(p, well, PICTURE, || super::kind_glyphs::paint(p, well, glyph, ink));

    let left = rect.left() + size::INSET + size::ROW_TALL + size::GAP_M;
    let room = rect.right() - size::INSET - left;
    let (body, small) = (FontId::proportional(text::BODY), FontId::proportional(text::SMALL));
    let line = found.line();
    // Two lines of text share the row; a name without a line stands in its middle.
    let (name_y, line_y) = if line.is_empty() {
        (rect.center().y, rect.center().y)
    } else {
        (rect.top() + rect.height() * 0.3, rect.top() + rect.height() * 0.72)
    };
    let shown = theme::text_fit(p, pos2(left, name_y), Align2::LEFT_CENTER, &name, body, theme::TEXT, room, false);
    if class != name {
        let at = pos2(shown.right() + size::GAP_M, name_y);
        theme::text_fit(p, at, Align2::LEFT_CENTER, class, small.clone(), theme::TEXT_MUTED, rect.right() - size::INSET - at.x, false);
    }
    theme::text_fit(p, pos2(left, line_y), Align2::LEFT_CENTER, &line, small, theme::TEXT_SECONDARY, room, false);
    if !resp.hovered() {
        return resp;
    }
    let from = kinds::ancestry(class).join(" › ");
    resp.on_hover_text([line, from].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\n"))
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/assets/add_part/tests.rs"]
mod tests;
