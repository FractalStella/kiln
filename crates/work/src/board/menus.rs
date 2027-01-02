//! The menus of a right click on something, and what they and the keys do with what is picked.
use super::actions::keys;
use super::add::{new_node, scale_beside};
use super::comments::Typed;
use super::stands::{Stands, things_of};
use super::view::BoardView;
use super::{Desk, Templating, Thing, WIDTH, colour};
use egui::{Response, Ui};
use kiln_controls::menu::{self, Item};
use kiln_look::Icon;
use kiln_look::colours::{GROUP_NAMES, GROUPS};
use kiln_look::sizes::gap;
use kiln_nodes::board::{self, Adds, Group, Place, Shown};
use kiln_nodes::id::Id;
use kiln_nodes::kind::Setting;
use kiln_nodes::steps::Change;
use kiln_nodes::wires::{Dot, From, To};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Why some things cannot be in one group.
const PARTS: &str = "Select all of each drawing, or things of one drawing only";
/// Why a module has no group round it, and cannot lose its own.
pub(super) const MODULE: &str = "This is the group of a module";
/// Why a drawing and something beside its module have no group.
const MODULES: &str = "What is in a module stays there, so select only things of one module";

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
                        if Item::new("Change the words").icon(Icon::Rename).keys(keys(ui.ctx(), "rename")).show(ui).clicked() {
                            self.rename(desk, thing);
                        }
                        self.duplicate_item(ui, desk);
                    }
                    board::Item::Document(_) => {}
                },
            }
            if !matches!(thing, Thing::Group(..)) {
                self.group_item(ui, desk);
            }
            if Item::new("Zoom to selection").icon(Icon::Fit).keys(keys(ui.ctx(), "show_picked")).show(ui).clicked() {
                self.show_picked();
            }
            ui.separator();
            if Item::new("Delete").icon(Icon::Delete).keys(keys(ui.ctx(), "delete")).removes().show(ui).clicked() {
                self.delete_picked(ui, desk);
            }
        });
    }

    fn duplicate_item(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if Item::new("Duplicate").icon(Icon::Duplicate).keys(keys(ui.ctx(), "duplicate")).show(ui).clicked() {
            self.duplicate_picked(desk);
        }
    }

    fn group_item(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let why = self.to_group(desk).err();
        let item = Item::new("Group").icon(Icon::Group).keys(keys(ui.ctx(), "group")).tip("A frame around what is selected");
        if item.on_if(why.is_none()).why_off(why.unwrap_or_default()).show(ui).clicked() {
            self.group_picked(ui, desk);
        }
    }

    fn canvas_menu(&mut self, ui: &mut Ui, desk: &mut Desk, place: Place) {
        if Item::new("Rename").icon(Icon::Rename).keys(keys(ui.ctx(), "rename")).show(ui).clicked() {
            self.rename(desk, Thing::Item(place));
        }
        self.room_items(ui, place);
        let adds = desk.face.get(place).map_or(vec![], |content| content.adds());
        for adds in &adds {
            let icon = desk.boards[&place.document].kinds.get(adds.kind).and_then(|kind| Icon::named(kind.icon)).unwrap_or(Icon::Nodes);
            let item = Item::new(adds.name).icon(icon).tip(adds.tip);
            if item.on_if(adds.why_off.is_none()).why_off(adds.why_off.unwrap_or_default()).show(ui).clicked() {
                self.add_to_canvas(desk, place, adds);
            }
        }
    }

    /// Adds a node to the left of a canvas, joined to it.
    fn add_to_canvas(&mut self, desk: &mut Desk, place: Place, adds: &Adds) {
        /// How far from the canvas it stands, as a part of its width.
        const ASIDE: f32 = 0.25;
        let scale = scale_beside(desk, place);
        let board = &desk.boards[&place.document];
        let (Some(canvas), Some(kind)) = (board.canvases.get(&place.item.id()), board.kinds.get(adds.kind)) else { return };
        let at = [canvas.at[0].saturating_sub((WIDTH * scale * (1.0 + ASIDE)).round() as i32), canvas.at[1]];
        let node = new_node(kind, at, canvas.group, scale);
        let mut whole = desk.whole();
        let (new, mut change) = whole.add_node(place.document, node);
        if let Some(gives) = kind.gives.first() {
            let from = From { place: new, dot: Dot::new(gives.key) };
            change.and(whole.join(from, To { place, dot: adds.into.clone() }).unwrap_or_default());
        }
        self.picked = [Thing::Item(new)].into();
        self.did(format!("Add {}", kind.name), change);
    }

    /// Gives a canvas more room, or none to everything else.
    pub(super) fn room_items(&mut self, ui: &mut Ui, place: Place) {
        if Item::new("Full screen").icon(Icon::FullScreen).keys(keys(ui.ctx(), "full_screen")).show(ui).clicked() {
            self.show_full_screen(Some(place));
        }
        let is_on = self.focus() == Some(place);
        let item = Item::new("Focus")
            .icon(if is_on { Icon::Check } else { Icon::Focus })
            .keys(keys(ui.ctx(), if is_on { "back" } else { "focus" }));
        if item.tip("Locks everything but this canvas").show(ui).clicked() {
            self.focus_on((!is_on).then_some(place));
        }
    }

    fn node_menu(&mut self, ui: &mut Ui, desk: &mut Desk, place: Place) {
        self.duplicate_item(ui, desk);
        let board = &desk.boards[&place.document];
        let Some(node) = board.nodes.get(&place.item.id()) else { return };
        if desk.face.height(place, node) > 0.0 {
            let folded = node.folded;
            let name = if folded { "Show the picture" } else { "Hide the picture" };
            if Item::new(name).icon(if folded { Icon::Expand } else { Icon::Collapse }).show(ui).clicked() {
                let change = desk.whole().edit_node(place, |node| node.folded = !folded);
                self.did(name, change);
            }
        }
        self.shown_menu(ui, desk, place);
        self.delete_template_item(ui, desk, place.document);
    }

    /// The user's own templates for the nodes of a document, to delete one. Nothing when there are none.
    fn delete_template_item(&mut self, ui: &mut Ui, desk: &Desk, document: Id) {
        let Some(board) = desk.boards.get(&document) else { return };
        let own: Vec<_> = self.templates.iter().filter(|(_, template)| Arc::ptr_eq(&template.board().kinds, &board.kinds)).collect();
        if own.is_empty() {
            return;
        }
        let mut wanted = None;
        Item::new("Delete a template").icon(Icon::Delete).sub(ui, |ui| {
            for (file, template) in own {
                if Item::new(template.name.as_str()).icon(Icon::Nodes).removes().show(ui).clicked() {
                    wanted = Some(Templating::Delete(file.clone()));
                }
            }
        });
        if let Some(wanted) = wanted {
            self.template(wanted);
        }
    }

    /// Which settings of a node its group shows while it is closed.
    fn shown_menu(&mut self, ui: &mut Ui, desk: &mut Desk, place: Place) {
        let (document, id) = (place.document, place.item.id());
        let board = &desk.boards[&document];
        let Some(node) = board.nodes.get(&id) else { return };
        let Some(kind) = board.kinds.get(&node.kind) else { return };
        let settings: Vec<&Setting> = kind.settings_of(node).filter(|setting| setting.is_plain()).collect();
        if settings.is_empty() {
            return;
        }
        let item = Item::new("Show in the closed group").icon(Icon::Sliders);
        let Some((group, own)) = node.group.and_then(|group| Some((group, board.groups.get(&group)?))) else {
            item.on_if(false).why_off("It is in no group").show(ui);
            return;
        };
        let mut change = Change::default();
        let shown: Vec<bool> =
            settings.iter().map(|setting| own.shown.iter().any(|shown| shown.node == id && shown.setting == setting.field.key)).collect();
        item.sub(ui, |ui| {
            for (setting, mut is_shown) in settings.iter().zip(shown) {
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
        let (now, is_module) = (usize::from(own.colour) % GROUPS.len(), own.module.is_some());
        let is_closed = self.closed.contains(&(document, id));
        let label = if is_closed { "Open" } else { "Close" };
        if Item::new(label).icon(if is_closed { Icon::Expand } else { Icon::Collapse }).show(ui).clicked() {
            if is_closed {
                self.closed.remove(&(document, id));
            } else {
                self.closed.insert((document, id));
            }
        }
        if Item::new("Rename").icon(Icon::Rename).keys(keys(ui.ctx(), "rename")).show(ui).clicked() {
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
            let items = Stands::new(desk.boards).all_in(desk.boards, (document, id));
            self.picked = items.into_iter().flat_map(|place| things_of(desk.boards, place)).collect();
        }
        let template = desk.whole().template(document, id);
        let saves = Item::new("Save as template").icon(Icon::Save).tip("Its nodes are then in the Add menu of every project");
        if saves.on_if(template.is_some()).why_off("There is no node in it").show(ui).clicked()
            && let Some(template) = template
        {
            self.template(Templating::Keep(Box::new(template)));
        }
        self.delete_template_item(ui, desk, document);
        self.duplicate_item(ui, desk);
        self.group_item(ui, desk);
        let item = Item::new("Ungroup").icon(Icon::Ungroup).keys(keys(ui.ctx(), "ungroup")).tip("What is in it stays");
        if item.on_if(!is_module).why_off(MODULE).show(ui).clicked() {
            self.ungroup_picked(desk);
        }
    }

    /// Opens the field for the name of a thing, or for the words of a comment. A node has none of its own.
    fn rename(&mut self, desk: &Desk, thing: Thing) {
        let Some(board) = desk.boards.get(&thing.document()) else { return };
        let typed = match thing {
            Thing::Group(document, id) => board.groups.get(&id).map(|group| (Typed::Group(document, id), group.name.clone())),
            Thing::Item(place) => match place.item {
                board::Item::Canvas(_) => Some((Typed::Canvas(place), board.name(place.item))),
                board::Item::Comment(id) => board.comments.get(&id).map(|comment| (Typed::Comment(place), comment.text.clone())),
                board::Item::Node(_) | board::Item::Document(_) => None,
            },
        };
        if let Some((what, words)) = typed {
            self.start_typing(what, words);
        }
    }
    /// The same for the one thing that is picked.
    pub(super) fn rename_picked(&mut self, desk: &Desk) {
        if let (Some(thing), 1) = (self.picked.first().copied(), self.picked.len()) {
            self.rename(desk, thing);
        } else if let Some((id, board)) = self.picked_document.and_then(|id| Some((id, desk.boards.get(&id)?))) {
            self.start_typing(Typed::Document(id), board.name.clone());
        }
    }

    /// The board on which what is picked can be one group, with the items and the groups of it. Things of one document are
    /// grouped there; of several, each goes as a whole. Else why not.
    fn to_group(&self, desk: &Desk) -> Result<(Id, Vec<board::Item>, Vec<Id>), &'static str> {
        let boards = &*desk.boards;
        let group = |thing: &Thing| if let Thing::Group(document, id) = *thing { Some((document, id)) } else { None };
        let is_module = |(document, id): (Id, Id)| boards.get(&document).is_some_and(|board| board.groups[&id].module.is_some());
        if self.picked.iter().filter_map(group).any(is_module) {
            return Err(MODULE);
        }
        let stands = Stands::new(boards);
        let mut items: BTreeSet<Place> =
            self.picked.iter().filter_map(|thing| if let Thing::Item(place) = thing { Some(*place) } else { None }).collect();
        let mut groups: BTreeSet<(Id, Id)> = self.picked.iter().filter_map(group).collect();
        let documents: BTreeSet<Id> = self.picked.iter().map(|thing| thing.document()).collect();
        if documents.len() > 1 {
            let whole = stands.whole(boards, &self.picked_items(desk));
            let is_whole = |id: Id| whole.iter().any(|place| place.item.id() == id);
            items.retain(|place| !is_whole(place.document));
            groups.retain(|(document, _)| !is_whole(*document));
            // One that stands in a picked group comes along with it.
            let is_free = |place: &Place| !stands.round_item(boards, *place).iter().any(|round| groups.contains(round));
            items.extend(whole.into_iter().filter(is_free));
        }
        let board_ids: BTreeSet<Id> =
            items.iter().map(|place| place.document).chain(groups.iter().map(|(document, _)| *document)).collect();
        let (Some(document), 1) = (board_ids.first().copied(), board_ids.len()) else { return Err(PARTS) };
        // A picked group brings all that is in it.
        let outer = |(document, id): &(Id, Id)| {
            let round = stands.round(boards, *document, Some(*id));
            !round.iter().skip(1).any(|round| groups.contains(round))
        };
        let outer: Vec<Id> = groups.iter().filter(|key| outer(key)).map(|(_, id)| *id).collect();
        let board = &boards[&document];
        let inside = groups.iter().flat_map(|(_, id)| board.all_in(*id)).chain(items.iter().map(|place| place.item)).collect::<Vec<_>>();
        let modules: BTreeSet<Option<Id>> = inside.iter().map(|item| board.module_round(board.group_of(*item))).collect();
        if modules.len() > 1 && inside.iter().any(|item| matches!(item, board::Item::Document(_))) {
            return Err(MODULES);
        }
        let is_free = |place: &&Place| !stands.round_item(boards, **place).iter().any(|round| groups.contains(round));
        Ok((document, items.iter().filter(is_free).map(|place| place.item).collect(), outer))
    }

    /// Makes a group of what is picked, and asks for its name.
    pub(super) fn group_picked(&mut self, ui: &Ui, desk: &mut Desk) {
        if self.picked.is_empty() {
            return;
        }
        let (document, items, groups) = match self.to_group(desk) {
            Ok(all) => all,
            Err(why) => return self.tell(ui, why.into(), vec![]),
        };
        let new = Group { name: "Group".into(), colour: next_colour(&desk.boards[&document]), ..Group::default() };
        match desk.whole().group(document, &items, &groups, new) {
            Ok((id, change)) => {
                self.picked = [Thing::Group(document, id)].into();
                self.did("Make group", change);
                self.start_typing(Typed::Group(document, id), "Group".into());
            }
            Err(why) => self.refuse(ui, &why),
        }
    }

    pub(super) fn ungroup_picked(&mut self, desk: &mut Desk) {
        let (mut change, mut inside) = (Change::default(), BTreeSet::new());
        for thing in &self.picked {
            let Thing::Group(document, id) = *thing else { continue };
            let Some(board) = desk.boards.get(&document) else { continue };
            if board.groups.get(&id).is_none_or(|group| group.module.is_some()) {
                continue;
            }
            inside.extend(board.items_in(id).flat_map(|item| things_of(desk.boards, Place { document, item })));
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
