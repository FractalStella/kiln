//! The menu that puts something new on the board. After a wire was let go it offers only what the wire can go to, and joins it.
use super::comments::Typed;
use super::laid::{HEAD, scale_of};
use super::menus::next_colour;
use super::pull::End;
use super::view::{BACK, BoardView, Frame};
use super::{Desk, Thing, WIDTH, colour};
use crate::canvas::View;
use egui::{Painter, Pos2, Rect, Ui, pos2};
use kiln_controls::menu::{self, Found, Item};
use kiln_controls::section;
use kiln_look::Icon;
use kiln_look::colours::{NOTE, TEXT_MUTED};
use kiln_look::sizes::gap;
use kiln_nodes::board::{self, Board, Group, Node, Place, Whole};
use kiln_nodes::form::Form;
use kiln_nodes::id::Id;
use kiln_nodes::kind::{Kind, Offer};
use kiln_nodes::logic::REROUTE;
use kiln_nodes::steps::Change;
use kiln_nodes::wires::{Dot, From, To};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The size of a new empty group on screen.
const GROUP: [f32; 2] = [320.0, 220.0];

/// How wide the menu is.
const MENU: f32 = 240.0;

/// The menu, while it is open.
pub(super) struct Adding {
    screen: Pos2,
    /// Where the new thing goes, on the board.
    at: Pos2,
    /// The wire that was let go here.
    end: Option<End>,
}

impl Adding {
    pub fn at(screen: Pos2, view: &View) -> Adding {
        Adding { screen, at: view.to_picture(screen), end: None }
    }
    pub fn joined(self, end: End) -> Adding {
        Adding { end: Some(end), ..self }
    }
    /// Whether what its wire is joined to is still there.
    pub fn is_there(&self, boards: &BTreeMap<Id, Board>) -> bool {
        let has = |place: Place| boards.get(&place.document).is_some_and(|board| board.has(place.item));
        self.end.as_ref().is_none_or(|end| has(end.place()))
    }
}

/// A row of the menu.
enum Row {
    /// The heading it stands under, and which of the colours for groups it has.
    Kind(&'static str, u8, &'static Kind, &'static Offer),
    Comment,
    Group,
    /// One of the templates, by its place in the list.
    Template(usize),
}

impl BoardView {
    /// Opens the menu in the middle of what is in sight, for a button of the module.
    pub fn open_add(&mut self) {
        self.show_full_screen(None);
        self.asks_add = true;
    }

    /// The board that something new goes on: that of the wire, or of what is nearest.
    fn document_at(&self, desk: &Desk, frame: &Frame, adding: &Adding) -> Option<Id> {
        if let Some(end) = &adding.end {
            return Some(end.place().document);
        }
        if let Some(group) = frame.laid.group_at(adding.screen, |_| true) {
            return Some(group.document);
        }
        let far = |at: &Rect| at.distance_sq_to_pos(adding.screen);
        let near = frame.laid.shown.iter().min_by(|(a, x), (b, y)| far(x).total_cmp(&far(y)).then(a.cmp(b)));
        near.map(|(place, _)| place.document).or_else(|| desk.boards.keys().next().copied())
    }

    /// Draws the menu while it is open, and adds what is picked in it.
    pub(super) fn show_adding(&mut self, ui: &Ui, desk: &mut Desk, frame: &Frame) {
        if std::mem::take(&mut self.asks_add) {
            if frame.focus.is_some() {
                return self.tell(ui, format!("Leave focus first ({BACK})"), vec![]);
            }
            self.adding = Some(Adding::at(frame.area.center(), &frame.view));
        }
        let Some(adding) = self.adding.take() else { return };
        let Some(document) = self.document_at(desk, frame, &adding) else { return };
        let rows = self.rows(desk, document, adding.end.as_ref());
        let names: Vec<String> = rows.iter().map(|row| self.search_words(row)).collect();
        let title = if adding.end.is_some() { "Add and join" } else { "Add" };
        let card = menu::at_point(ui.ctx(), frame.id.with("add"), adding.screen, title, |ui| {
            ui.set_max_width(MENU);
            let mut heading = "";
            let found = menu::find(ui, "Search what to add", "", &names, |ui: &mut Ui, n: usize| {
                let under = match &rows[n] {
                    Row::Kind(name, ..) => name,
                    Row::Comment | Row::Group => "Board",
                    Row::Template(_) => "Templates",
                };
                if under != heading {
                    heading = under;
                    section::heading(ui, heading);
                }
                self.row(&rows[n]).show(ui)
            });
            if rows.is_empty() {
                ui.label(egui::RichText::new("Nothing takes this wire").color(TEXT_MUTED));
            }
            found
        });
        if let Some(Found::Row(n)) = card.inner {
            self.add(ui, desk, frame, document, &adding, &rows[n]);
        } else if !menu::leaves(ui.ctx(), card.response.rect) {
            self.adding = Some(adding);
        }
    }

    /// What can be added, in the order of the menu.
    fn rows(&self, desk: &mut Desk, document: Id, end: Option<&End>) -> Vec<Row> {
        let kinds = desk.boards[&document].kinds.clone();
        let whole = desk.whole();
        let form = if let Some(End::Out(from)) = end { whole.form(from) } else { None };
        let mut rows = vec![];
        for group in &kinds.menu {
            for offer in group.offers {
                let Some(kind) = kinds.get(offer.kind) else { continue };
                let fits = match (end, form) {
                    (None, _) => true,
                    (Some(End::Out(_)), Some(form)) => takes(kind, &form).next().is_some(),
                    (Some(End::Out(_)), None) => false,
                    (Some(End::In(to)), _) => gives(&whole, kind, to).next().is_some(),
                };
                if fits {
                    rows.push(Row::Kind(group.name, group.colour, kind, offer));
                }
            }
        }
        // One of another module would be full of nodes that this one does not know.
        let own = self.templates.iter().enumerate().filter(|(_, (_, template))| Arc::ptr_eq(&template.board().kinds, &kinds));
        let templates = own.filter(|(_, (_, template))| match (end, form) {
            (None, _) => true,
            (Some(End::Out(_)), form) => form.is_some_and(|form| !template.takes(&form).is_empty()),
            (Some(End::In(to)), _) => template.gives(|form| whole.fits(form, to)).is_some(),
        });
        rows.extend(templates.map(|(n, _)| Row::Template(n)));
        if end.is_none() {
            rows.extend([Row::Comment, Row::Group]);
        }
        rows
    }

    fn search_words(&self, row: &Row) -> String {
        match row {
            Row::Kind(_, _, kind, offer) => format!("{} {} {}", offer_name(kind, offer), offer.what, offer.also),
            Row::Comment => "Comment note text words".into(),
            Row::Group => "Group frame".into(),
            Row::Template(n) => self.templates[*n].1.name.clone(),
        }
    }

    fn row<'a>(&'a self, row: &'a Row) -> Item<'a> {
        match row {
            Row::Kind(_, tint, kind, offer) => {
                let item = Item::new(offer_name(kind, offer)).tip(offer.what);
                let tint = colour(*tint);
                match Icon::named(kind.icon) {
                    Some(icon) => item.thing(icon, tint),
                    None => item.drawn(move |p: &Painter, at: Rect| _ = p.circle_filled(at.center(), gap::S, tint)),
                }
            }
            Row::Comment => Item::new("Comment").thing(Icon::Note, NOTE).tip("Words on the board, for people"),
            Row::Group => Item::new("Group").icon(Icon::Group).tip("An empty frame to put things in"),
            Row::Template(n) => Item::new(self.templates[*n].1.name.as_str()).icon(Icon::Nodes).tip("A group of nodes that you kept"),
        }
    }

    /// How much larger than usual a new node is: as what it is joined to, or else as large as usual on screen.
    fn scale_for(&self, desk: &Desk, frame: &Frame, end: Option<&End>) -> f32 {
        let Some(place) = end.map(End::place) else { return 1.0 / frame.view.zoom };
        match desk.boards.get(&place.document).and_then(|board| board.nodes.get(&place.item.id())) {
            Some(node) if node.kind != REROUTE => scale_of(node),
            Some(_) => 1.0 / frame.view.zoom,
            None => desk.face.size(place).x * 0.5 / WIDTH,
        }
    }

    /// Adds what was picked, in the group that is there.
    fn add(&mut self, ui: &Ui, desk: &mut Desk, frame: &Frame, document: Id, adding: &Adding, row: &Row) {
        let group = frame.laid.group_at(adding.screen, |group| group.document == document && !group.is_closed).map(|group| group.id);
        let scale = self.scale_for(desk, frame, adding.end.as_ref()).clamp(0.05, 100.0);
        let on_left = matches!(adding.end, Some(End::In(_)));
        // The title is where the wire was let go.
        let corner = match &adding.end {
            Some(_) => adding.at - egui::vec2(if on_left { WIDTH } else { 0.0 }, HEAD * 0.5) * scale,
            None => adding.at,
        };
        let whole_place = |at: Pos2| [at.x.round() as i32, at.y.round() as i32];
        match row {
            Row::Comment => self.start_typing(Typed::New(document, whole_place(adding.at), group), String::new()),
            Row::Group => {
                let [left, top] = whole_place(adding.at);
                let [width, height] = GROUP.map(|side| (side / frame.view.zoom).round() as i32);
                let home = Some([left, top, width, height]);
                let new = Group { name: "Group".into(), colour: next_colour(&desk.boards[&document]), home, group, ..Group::default() };
                let (id, change) = desk.whole().group(document, &[], &[], new);
                self.picked = [Thing::Group(document, id)].into();
                self.did("Add a group", change);
                self.start_typing(Typed::Group(document, id), "Group".into());
            }
            Row::Kind(_, _, kind, offer) => {
                let mut node = Node { kind: kind.key.into(), at: whole_place(corner), group, ..Node::default() };
                if kind.key != REROUTE {
                    let width = (WIDTH * scale).round() as u32;
                    node.width = (width != WIDTH as u32).then_some(width.max(1));
                }
                if let Some([key, choice]) = offer.set {
                    node.settings.insert(key.into(), choice.into());
                }
                let (place, mut change) = desk.whole().add_node(document, node);
                if let Some(end) = &adding.end {
                    change.and(join(&mut desk.whole(), end, place, kind));
                }
                self.picked = [Thing::Item(place)].into();
                self.did(format!("Add {}", offer_name(kind, offer)), change);
            }
            Row::Template(n) => {
                let template = self.templates[*n].1.clone();
                let mut whole = desk.whole();
                let (new, mut change) = whole.put_template(document, &template, whole_place(pos2(corner.x, corner.y)), f64::from(scale));
                match &adding.end {
                    Some(End::Out(from)) => {
                        let dots = whole.form(from).map_or(vec![], |form| template.takes(&form));
                        change.and(whole.feed_template(from, &dots, &new));
                    }
                    Some(End::In(to)) => {
                        let gives = template.gives(|form| whole.fits(form, to));
                        if let Some((at, place)) = gives.and_then(|at| Some((at.clone(), *new.get(&at.node)?))) {
                            change.and(whole.join(From { place, dot: Dot::new(at.dot) }, to.clone()).unwrap_or_default());
                        }
                    }
                    None => {}
                }
                change.and(put_in(&mut whole, document, &new.values().copied().collect::<Vec<_>>(), group));
                self.picked = new.into_values().map(Thing::Item).collect();
                self.did(format!("Add {}", template.name), change);
            }
        }
        ui.ctx().request_repaint();
    }
}

/// What a row is called: the choice that it starts with, or its kind.
fn offer_name(kind: &'static Kind, offer: &Offer) -> &'static str {
    let choice = offer.set.and_then(|[key, choice]| match kind.setting(key)?.field.holds {
        kiln_nodes::fields::Holds::Choice(of) => of.iter().find(|one| one.key == choice),
        _ => None,
    });
    choice.map_or(kind.name, |choice| choice.name)
}

/// The dots of a kind that take this form: those on its left first, then its settings.
fn takes<'a>(kind: &'static Kind, form: &'a Form) -> impl Iterator<Item = &'static str> + 'a {
    let left = kind.takes.iter().filter(|takes| takes.forms.is_empty() || takes.forms.contains(form)).map(|takes| takes.key);
    let sets = kind.settings.iter().filter(|setting| form.sets.is_some() && setting.takes() == form.sets);
    left.chain(sets.map(|setting| setting.field.key))
}

/// The dots of a kind that give what goes in there. A reroute gives nothing before something comes into it.
fn gives<'a>(whole: &'a Whole, kind: &'static Kind, to: &'a To) -> impl Iterator<Item = &'static str> + 'a {
    kind.gives.iter().filter(move |gives| kind.key != REROUTE && whole.fits(&gives.form, to)).map(|gives| gives.key)
}

/// Joins a new node to the wire that was let go.
fn join(whole: &mut Whole, end: &End, place: Place, kind: &'static Kind) -> Change {
    let joined = match end {
        End::Out(from) => {
            let dot = whole.form(from).and_then(|form| takes(kind, &form).next());
            dot.map(|dot| whole.join(from.clone(), To { place, dot: Dot::new(dot) }))
        }
        End::In(to) => {
            let dot = gives(whole, kind, to).next();
            dot.map(|dot| whole.join(From { place, dot: Dot::new(dot) }, to.clone()))
        }
    };
    joined.and_then(Result::ok).unwrap_or_default()
}

/// Puts the outermost of what was just put down in the group that is there.
fn put_in(whole: &mut Whole, document: Id, places: &[Place], group: Option<Id>) -> Change {
    let (Some(into), Some(board)) = (group, whole.boards.get(&document)) else { return Change::default() };
    let items = places.iter().map(|place| place.item);
    let (free, held): (Vec<board::Item>, Vec<board::Item>) = items.partition(|item| board.group_of(*item).is_none());
    let outer = held.iter().filter_map(|item| board.round(board.group_of(*item)?).last().copied());
    let groups: std::collections::BTreeSet<Id> = outer.collect();
    whole.put_in(document, &free, &groups.into_iter().collect::<Vec<_>>(), Some(into)).unwrap_or_default()
}
