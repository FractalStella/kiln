//! The menus of a right click on something, and what they and the keys do with what is picked.
use super::comments::Typed;
use super::view::{BACK, BoardView};
use super::{Desk, Thing, colour};
use egui::{Response, Ui};
use kiln_controls::menu::{self, Item};
use kiln_look::Icon;
use kiln_look::colours::{GROUP_NAMES, GROUPS};
use kiln_look::sizes::gap;
use kiln_nodes::board::{self, Group, Place, Shown};
use kiln_nodes::id::Id;
use kiln_nodes::steps::Change;
use std::collections::BTreeSet;

/// Why some things cannot be in one group.
const ONE_MODULE: &str = "Things of different modules cannot share a group";

impl BoardView {
    /// The menu of a right click on a thing.
    pub(super) fn show_menu(&mut self, desk: &mut Desk, thing: Thing, hit: &Response) {
        menu::right_click(hit, |ui| {
            match thing {
                Thing::Group(document, id) => self.group_menu(ui, desk, document, id),
                Thing::Item(place) => match place.item {
                    board::Item::Canvas(_) => self.canvas_menu(ui, desk, place),
                    board::Item::Node(_) => self.node_menu(ui, desk, place),
                    board::Item::Comment(_) => {
                        if Item::new("Change the words").icon(Icon::Rename).keys("F2").show(ui).clicked() {
                            self.rename(desk, thing);
                        }
                        self.duplicate_item(ui, desk);
                    }
                },
            }
            if !matches!(thing, Thing::Group(..)) {
                self.group_item(ui, desk);
            }
            if Item::new("Zoom to selection").icon(Icon::Fit).show(ui).clicked() {
                self.show_picked();
            }
            ui.separator();
            if Item::new("Delete").icon(Icon::Delete).keys("Del").removes().show(ui).clicked() {
                self.delete_picked(ui, desk);
            }
        });
    }

    fn duplicate_item(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if Item::new("Duplicate").icon(Icon::Duplicate).keys("Ctrl+D").show(ui).clicked() {
            self.duplicate_picked(desk);
        }
    }

    fn group_item(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let documents: BTreeSet<Id> = self.picked.iter().map(|thing| thing.document()).collect();
        let item = Item::new("Group").icon(Icon::Group).keys("Ctrl+G").tip("A frame around what is selected");
        if item.on_if(documents.len() == 1).why_off(ONE_MODULE).show(ui).clicked() {
            self.group_picked(ui, desk);
        }
    }

    fn canvas_menu(&mut self, ui: &mut Ui, desk: &mut Desk, place: Place) {
        if Item::new("Rename").icon(Icon::Rename).keys("F2").show(ui).clicked() {
            self.rename(desk, Thing::Item(place));
        }
        self.room_items(ui, place);
    }

    /// Gives a canvas more room, or none to everything else.
    pub(super) fn room_items(&mut self, ui: &mut Ui, place: Place) {
        if Item::new("Full screen").icon(Icon::FullScreen).show(ui).clicked() {
            self.show_full_screen(Some(place));
        }
        let is_on = self.focus() == Some(place);
        let item = Item::new("Focus").icon(if is_on { Icon::Check } else { Icon::Focus }).keys(if is_on { BACK } else { "" });
        if item.tip("Locks everything but this canvas").show(ui).clicked() {
            self.focus_on((!is_on).then_some(place));
        }
    }

    fn node_menu(&mut self, ui: &mut Ui, desk: &mut Desk, place: Place) {
        self.duplicate_item(ui, desk);
        let board = &desk.boards[&place.document];
        let Some(node) = board.nodes.get(&place.item.id()) else { return };
        if desk.face.height(place) > 0.0 {
            let folded = node.folded;
            let name = if folded { "Show the picture" } else { "Hide the picture" };
            if Item::new(name).icon(if folded { Icon::Expand } else { Icon::Collapse }).show(ui).clicked() {
                let change = desk.whole().edit_node(place, |node| node.folded = !folded);
                self.did(name, change);
            }
        }
        self.shown_menu(ui, desk, place);
    }

    /// Which settings of a node its group shows while it is closed.
    fn shown_menu(&mut self, ui: &mut Ui, desk: &mut Desk, place: Place) {
        let (document, id) = (place.document, place.item.id());
        let board = &desk.boards[&document];
        let Some(node) = board.nodes.get(&id) else { return };
        let Some(kind) = board.kinds.get(&node.kind).filter(|kind| !kind.settings.is_empty()) else { return };
        let item = Item::new("Show in the closed group").icon(Icon::Sliders);
        let Some((group, own)) = node.group.and_then(|group| Some((group, board.groups.get(&group)?))) else {
            item.on_if(false).why_off("It is in no group").show(ui);
            return;
        };
        let mut change = Change::default();
        let shown: Vec<bool> = kind
            .settings
            .iter()
            .map(|setting| own.shown.iter().any(|shown| shown.node == id && shown.setting == setting.field.key))
            .collect();
        item.sub(ui, |ui| {
            for (setting, mut is_shown) in kind.settings.iter().zip(shown) {
                if Item::tick(&mut is_shown, setting.name).show(ui).changed() {
                    let key = setting.field.key;
                    change = desk.whole().edit_group(document, group, |group| {
                        group.shown.retain(|shown| shown.node != id || shown.setting != key);
                        if is_shown {
                            group.shown.push(Shown { node: id, setting: key.into(), other: Default::default() });
                        }
                    });
                }
            }
        });
        if !change.is_empty() {
            self.did("Change what the group shows", change);
        }
    }

    fn group_menu(&mut self, ui: &mut Ui, desk: &mut Desk, document: Id, id: Id) {
        let Some(own) = desk.boards.get(&document).and_then(|board| board.groups.get(&id)) else { return };
        let now = usize::from(own.colour) % GROUPS.len();
        let is_closed = self.closed.contains(&(document, id));
        let label = if is_closed { "Open" } else { "Close" };
        if Item::new(label).icon(if is_closed { Icon::Expand } else { Icon::Collapse }).show(ui).clicked() {
            if is_closed {
                self.closed.remove(&(document, id));
            } else {
                self.closed.insert((document, id));
            }
        }
        if Item::new("Rename").icon(Icon::Rename).keys("F2").show(ui).clicked() {
            self.rename(desk, Thing::Group(document, id));
        }
        let mut change = Change::default();
        let dot = |n: usize| move |p: &egui::Painter, at: egui::Rect| _ = p.circle_filled(at.center(), gap::S, GROUPS[n]);
        Item::new("Colour").drawn(dot(now)).sub(ui, |ui| {
            for (n, name) in GROUP_NAMES.iter().enumerate() {
                let item = Item::new(*name);
                let item = if n == now { item.thing(Icon::Check, GROUPS[n]) } else { item.drawn(dot(n)) };
                if item.show(ui).clicked() {
                    change = desk.whole().edit_group(document, id, |group| group.colour = n as u8);
                }
            }
        });
        if !change.is_empty() {
            self.did("Colour group", change);
        }
        let selects = Item::new("Select what is in it").icon(Icon::Select);
        if selects.on_if(!is_closed).why_off("Open the group first").show(ui).clicked() {
            let items = desk.boards[&document].all_in(id);
            self.picked = items.into_iter().map(|item| Thing::Item(Place { document, item })).collect();
        }
        let template = desk.whole().template(document, id);
        let saves = Item::new("Save as template").icon(Icon::Save).tip("Its nodes are then in the Add menu of every project");
        if saves.on_if(template.is_some()).why_off("There is no node in it").show(ui).clicked()
            && let Some(template) = template
        {
            self.keep_template(template);
        }
        self.duplicate_item(ui, desk);
        self.group_item(ui, desk);
        if Item::new("Ungroup").icon(Icon::Ungroup).keys("Ctrl+Shift+G").tip("What is in it stays").show(ui).clicked() {
            self.ungroup_picked(desk);
        }
    }

    /// Opens the field for the name of a thing, or for the words of a comment. A node has none of its own.
    fn rename(&mut self, desk: &Desk, thing: Thing) {
        let Some(board) = desk.boards.get(&thing.document()) else { return };
        let typed = match thing {
            Thing::Group(document, id) => board.groups.get(&id).map(|group| (Typed::Group(document, id), &group.name)),
            Thing::Item(place) => match place.item {
                board::Item::Canvas(id) => board.canvases.get(&id).map(|canvas| (Typed::Canvas(place), &canvas.name)),
                board::Item::Comment(id) => board.comments.get(&id).map(|comment| (Typed::Comment(place), &comment.text)),
                board::Item::Node(_) => None,
            },
        };
        if let Some((what, words)) = typed {
            self.start_typing(what, words.clone());
        }
    }
    /// The same for the one thing that is picked.
    pub(super) fn rename_picked(&mut self, desk: &Desk) {
        if let (Some(thing), 1) = (self.picked.first().copied(), self.picked.len()) {
            self.rename(desk, thing);
        }
    }

    /// Makes a group of what is picked, and asks for its name.
    pub(super) fn group_picked(&mut self, ui: &Ui, desk: &mut Desk) {
        let documents: BTreeSet<Id> = self.picked.iter().map(|thing| thing.document()).collect();
        let mut documents = documents.into_iter();
        let Some(document) = documents.next() else { return };
        if documents.next().is_some() {
            return self.tell(ui, ONE_MODULE.into(), vec![]);
        }
        let board = &desk.boards[&document];
        let groups: Vec<Id> =
            self.picked.iter().filter_map(|thing| if let Thing::Group(_, id) = thing { Some(*id) } else { None }).collect();
        // A picked group brings all that is in it.
        let is_outer = |id: &Id| !board.round(*id).iter().skip(1).any(|round| groups.contains(round));
        let outer: Vec<Id> = groups.iter().filter(|id| is_outer(id)).copied().collect();
        let is_free =
            |item: &board::Item| board.group_of(*item).is_none_or(|own| !board.round(own).iter().any(|round| groups.contains(round)));
        let items = self.picked.iter().filter_map(|thing| if let Thing::Item(place) = thing { Some(place.item) } else { None });
        let items: Vec<board::Item> = items.filter(is_free).collect();
        let new = Group { name: "Group".into(), colour: next_colour(board), ..Group::default() };
        let (id, change) = desk.whole().group(document, &items, &outer, new);
        self.picked = [Thing::Group(document, id)].into();
        self.did("Make group", change);
        self.start_typing(Typed::Group(document, id), "Group".into());
    }

    pub(super) fn ungroup_picked(&mut self, desk: &mut Desk) {
        let (mut change, mut inside) = (Change::default(), BTreeSet::new());
        for thing in &self.picked {
            let Thing::Group(document, id) = *thing else { continue };
            let Some(board) = desk.boards.get(&document) else { continue };
            inside.extend(board.items_in(id).map(|item| Thing::Item(Place { document, item })));
            change.and(desk.whole().ungroup(document, &[id]));
        }
        if !change.is_empty() {
            self.picked = inside;
            self.did("Ungroup", change);
        }
    }
}

/// The colour that the fewest groups of a board have.
pub(super) fn next_colour(board: &board::Board) -> u8 {
    let used = |n: &u8| board.groups.values().filter(|group| colour(group.colour) == colour(*n)).count();
    (0..GROUPS.len() as u8).min_by_key(used).unwrap_or(0)
}
