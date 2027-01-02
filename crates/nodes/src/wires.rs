//! Wires: where each goes, joining and cutting them, and every reason not to. A wire brings content from one place to
//! another and never changes it. It is kept once, where it goes in.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::board::{Item, New, Place, Whole};
use crate::form::Form;
use crate::id::Id;
use crate::logic::REROUTE;
use crate::steps::{Brought, Change, Part};

/// The dot of a canvas that gives all of it. Files leave it out.
pub const WHOLE: &str = "whole";

/// A dot of a canvas or a node.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Dot {
    /// Which dot, or which type of dot: `layer`, for example. On the left of a node it can be the key of a setting.
    pub key: String,
    /// Which one of several with this key: the layer, or the wire into a dot that holds many. None for a wire that is still
    /// to come there.
    pub of: Option<Id>,
}

/// Where a wire comes from.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct From {
    pub place: Place,
    pub dot: Dot,
}

/// Where a wire goes.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct To {
    pub place: Place,
    pub dot: Dot,
}

/// A wire.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Wire {
    pub to: To,
    pub from: From,
    /// What it brings goes no further, so it feeds nothing.
    pub is_guide: bool,
}

/// The wires into one dot of a node.
#[derive(Clone, Debug, PartialEq)]
pub enum Took {
    One(From),
    /// In their order, each with an id of its own.
    Many(Vec<(Id, From)>),
}

/// Why something cannot be done. Shown to the user as it is.
#[derive(Clone, Debug, PartialEq)]
pub enum Refused {
    /// The wire would feed what it comes from.
    Loop,
    /// The dot takes other things: what the wire brings, and what fits.
    DoesNotFit {
        brings: &'static str,
        fits: Vec<&'static str>,
    },
    /// Nothing comes out there yet.
    NothingComes,
    /// One of the two ends is gone.
    Gone,
    /// A canvas says why itself.
    Canvas(String),
    /// These use what would be deleted, and what they are called.
    InUse {
        users: Vec<Place>,
        names: Vec<String>,
    },
    GroupInItself,
    /// The group of a module stands in no other group.
    ModuleGroup,
    /// What belongs to one module would go in the group of another.
    OtherModule,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Refused::Loop => write!(f, "This would feed itself: cut a wire of the loop first"),
            Refused::DoesNotFit { brings, fits } if fits.is_empty() => write!(f, "No {brings} goes in here"),
            Refused::DoesNotFit { brings, fits } => write!(f, "This dot takes {}, and the wire brings {brings}", fits.join(" or ")),
            Refused::NothingComes => write!(f, "Nothing comes out here yet: join something to it first"),
            Refused::Gone => write!(f, "What this wire joins is gone"),
            Refused::Canvas(why) => write!(f, "{why}"),
            Refused::InUse { names, .. } => write!(f, "Used by {}: cut the wire there first", names.join(", ")),
            Refused::GroupInItself => write!(f, "A group can't be inside itself"),
            Refused::ModuleGroup => write!(f, "The group of a module can't be inside another group"),
            Refused::OtherModule => write!(f, "This belongs to another module, and stays in the group of that module"),
        }
    }
}

impl Dot {
    /// The only dot with this key.
    pub fn new(key: impl Into<String>) -> Dot {
        Dot { key: key.into(), of: None }
    }
    /// The dot of one of several things, such as a layer.
    pub fn of(key: impl Into<String>, id: Id) -> Dot {
        Dot { key: key.into(), of: Some(id) }
    }
}

impl Took {
    /// The wires, each with its id when there can be several.
    pub fn wires(&self) -> impl Iterator<Item = (Option<Id>, &From)> {
        let (one, many) = match self {
            Took::One(from) => (Some(from), &[][..]),
            Took::Many(wires) => (None, &wires[..]),
        };
        one.into_iter().map(|from| (None, from)).chain(many.iter().map(|(id, from)| (Some(*id), from)))
    }
    /// The same wires, each from where `job` says. Those for which it says None are left out, and so is a dot without any.
    pub(crate) fn each(&self, job: impl Fn(&From) -> Option<From>) -> Option<Took> {
        match self {
            Took::One(from) => job(from).map(Took::One),
            Took::Many(wires) => {
                let wires: Vec<_> = wires.iter().filter_map(|(id, from)| Some((*id, job(from)?))).collect();
                (!wires.is_empty()).then_some(Took::Many(wires))
            }
        }
    }
}

/// Whether what goes out of `start` comes back in at `end`, through any number of wires.
/// Guides feed nothing.
fn leads(wires: &[Wire], start: Place, end: Place) -> bool {
    let (mut seen, mut open) = (BTreeSet::new(), vec![start]);
    while let Some(at) = open.pop() {
        if at == end {
            return true;
        }
        if seen.insert(at) {
            open.extend(wires.iter().filter(|wire| wire.from.place == at && !wire.is_guide).map(|wire| wire.to.place));
        }
    }
    false
}

/// The wires that are in a loop.
pub(crate) fn in_loops(wires: &[Wire]) -> impl Iterator<Item = &Wire> {
    wires.iter().filter(|wire| !wire.is_guide && leads(wires, wire.to.place, wire.from.place))
}

impl Whole<'_> {
    /// The wires that go into something, in order.
    pub fn wires_into(&self, place: Place) -> Vec<Wire> {
        match place.item {
            Item::Canvas(_) => {
                let Some(content) = self.contents.get(place) else { return vec![] };
                let wire = |(dot, from)| Wire { is_guide: content.is_guide(&dot), to: To { place, dot }, from };
                content.receives().into_iter().map(wire).collect()
            }
            Item::Node(_) => {
                let takes = self.node(place).into_iter().flat_map(|node| &node.takes);
                let wires = takes.flat_map(|(key, took)| took.wires().map(move |(of, from)| (Dot { key: key.clone(), of }, from.clone())));
                wires.map(|(dot, from)| Wire { to: To { place, dot }, from, is_guide: false }).collect()
            }
            Item::Comment(_) | Item::Document(_) => vec![],
        }
    }

    /// Every wire there is.
    pub fn wires(&self) -> Vec<Wire> {
        let places = self.boards.iter().flat_map(|(document, board)| {
            let canvases = board.canvases.keys().map(|id| Place::canvas(*document, *id));
            canvases.chain(board.nodes.keys().map(|id| Place::node(*document, *id)))
        });
        places.flat_map(|place| self.wires_into(place)).collect()
    }

    /// What goes out of a dot. None when nothing does, or when its node is of a kind that is not known.
    pub fn form(&self, from: &From) -> Option<Form> {
        let from = self.source(from)?;
        let Item::Node(_) = from.place.item else {
            return self.contents.get(from.place)?.gives().into_iter().find(|given| given.dot == from.dot).map(|given| given.form);
        };
        let node = self.node(from.place)?;
        Some(self.boards[&from.place.document].kinds.get(&node.kind)?.gives(&from.dot.key)?.form)
    }

    /// Where what goes out of a dot is made: for a reroute that is what leads into it, and so on. None when nothing does.
    pub fn source<'a>(&'a self, from: &'a From) -> Option<&'a From> {
        // A damaged file can have them in a circle.
        let (mut from, mut seen) = (from, vec![]);
        while let Some(node) = self.node(from.place).filter(|node| node.kind == REROUTE) {
            if seen.contains(&from.place) {
                return None;
            }
            seen.push(from.place);
            from = node.takes.values().flat_map(Took::wires).next()?.1;
        }
        Some(from)
    }

    /// Whether this dot is there for this Kiln. One of a newer Kiln is not.
    pub(crate) fn knows(&self, to: &To) -> bool {
        let Item::Node(_) = to.place.item else { return true };
        let kind = self.node(to.place).and_then(|node| self.boards[&to.place.document].kinds.get(&node.kind));
        kind.is_some_and(|kind| kind.takes(&to.dot.key).is_some() || kind.setting(&to.dot.key).is_some())
    }

    /// Why this wire cannot be. None when it can. Joining it can still replace the one that is there.
    pub fn refuses(&self, from: &From, to: &To) -> Option<Refused> {
        let is_there = |place: Place| self.boards.get(&place.document).is_some_and(|board| board.has(place.item));
        if !is_there(from.place) || !is_there(to.place) {
            return Some(Refused::Gone);
        }
        let (form, is_loop) = (self.form(from), self.would_loop(from, to));
        if is_loop && !form.is_some_and(|form| self.takes_guide(&form, from, to)) {
            return Some(Refused::Loop);
        }
        let Some(form) = form else { return Some(Refused::NothingComes) };
        self.does_not_fit(&form, to, &mut vec![])
    }

    /// Whether something would feed itself through this wire. Joining it then makes a guide, or is refused.
    pub fn would_loop(&self, from: &From, to: &To) -> bool {
        let is_guide = self.contents.get(to.place).is_some_and(|content| content.is_guide(&to.dot));
        !is_guide && leads(&self.wires(), to.place, from.place)
    }

    /// Whether this can come into a dot only to be looked at, when it would feed itself otherwise. Nothing looks at itself.
    pub fn takes_guide(&self, form: &Form, from: &From, to: &To) -> bool {
        from.place != to.place
            && self.contents.get(to.place).is_some_and(|content| content.is_guide(&to.dot) || content.takes_guide(&to.dot, form))
    }

    /// Why the wires of a canvas cannot be as they are, when it was changed without them: something feeds itself through it, or
    /// uses a dot of it that is gone.
    pub fn wrong_at(&self, canvas: Place) -> Option<Refused> {
        let wires = self.wires();
        let of_it = |wire: &&Wire| wire.to.place == canvas && !wire.is_guide;
        if wires.iter().filter(of_it).any(|wire| leads(&wires, canvas, wire.from.place)) {
            return Some(Refused::Loop);
        }
        let gives: BTreeSet<Dot> = self.contents.get(canvas)?.gives().into_iter().map(|given| given.dot).collect();
        let lost = wires.iter().filter(|wire| wire.from.place == canvas && !gives.contains(&wire.from.dot));
        let users: BTreeSet<Place> = lost.map(|wire| wire.to.place).collect();
        let names = users.iter().map(|place| self.name(*place)).collect();
        (!users.is_empty()).then(|| Refused::InUse { users: users.into_iter().collect(), names })
    }

    /// The same for all canvases.
    pub fn wrong(&self) -> Option<Refused> {
        let canvases = self.boards.iter().flat_map(|(id, board)| board.canvases.keys().map(|canvas| Place::canvas(*id, *canvas)));
        canvases.into_iter().find_map(|canvas| self.wrong_at(canvas))
    }

    /// Whether a dot takes this form, whatever brings it.
    pub fn fits(&self, form: &Form, to: &To) -> bool {
        self.does_not_fit(form, to, &mut vec![]).is_none()
    }

    /// Why a dot does not take this form. Through a reroute, everything after it has to take it too.
    pub(crate) fn does_not_fit(&self, form: &Form, to: &To, seen: &mut Vec<Place>) -> Option<Refused> {
        let Item::Node(_) = to.place.item else {
            let Some(content) = self.contents.get(to.place) else { return Some(Refused::Gone) };
            return content.refuses(&to.dot, form).map(Refused::Canvas);
        };
        let Some(node) = self.node(to.place) else { return Some(Refused::Gone) };
        let does_not = |fits| Some(Refused::DoesNotFit { brings: form.name, fits });
        let Some(kind) = self.boards[&to.place.document].kinds.get(&node.kind) else { return does_not(vec![]) };
        if kind.key == REROUTE && !seen.contains(&to.place) {
            seen.push(to.place);
            let after = self.wires().into_iter().filter(|wire| wire.from.place == to.place);
            return after.into_iter().find_map(|wire| self.does_not_fit(form, &wire.to, seen));
        }
        if let Some(takes) = kind.takes(&to.dot.key) {
            let fits = takes.forms.is_empty() || takes.forms.contains(form);
            return if fits { None } else { does_not(takes.forms.iter().map(|form| form.name).collect()) };
        }
        let sets = kind.setting(&to.dot.key).and_then(|setting| setting.takes());
        if sets.is_some() && form.sets == sets { None } else { does_not(vec![]) }
    }

    /// Puts a wire between two dots, or says why not. It takes the place of the wire that is there, where only one fits.
    /// Into a dot that holds many, `to.dot.of` says which one to replace; with None the wire is added at the end.
    pub fn join(&mut self, from: From, to: To) -> Result<Change, Refused> {
        if let Some(why) = self.refuses(&from, &to) {
            return Err(why);
        }
        let mut change = Change::default();
        let Item::Node(_) = to.place.item else {
            let form = self.form(&from).ok_or(Refused::NothingComes)?;
            let (name, is_guide) = (self.name(from.place), self.would_loop(&from, &to));
            let content = self.contents.get_mut(to.place).ok_or(Refused::Gone)?;
            let now = content.receives().into_iter().find(|(dot, _)| *dot == to.dot).map(|(_, now)| now);
            if let Some(now) = now {
                // The wire can be there already.
                if now != from {
                    self.turn(Part::Follow(to.place, to.dot, [now, from], false), &mut change);
                }
            } else {
                // Done already: undoing it takes away what the wire brought.
                let dot = content.take(&to.dot, &New { from: &from, form, name: &name, is_guide });
                change.parts.push(Part::Brought(to.place, dot, Brought::There));
            }
            return Ok(change);
        };
        let kind = self.node(to.place).and_then(|node| self.boards[&to.place.document].kinds.get(&node.kind));
        let is_many = kind.and_then(|kind| kind.takes(&to.dot.key)).is_some_and(|takes| takes.many);
        Ok(self.edit_node(to.place, |node| {
            if !is_many {
                node.takes.insert(to.dot.key, Took::One(from));
                return;
            }
            let took = node.takes.entry(to.dot.key).or_insert(Took::Many(vec![]));
            let Took::Many(wires) = took else { return };
            // The same wire twice would count what it brings twice.
            wires.retain(|(id, own)| *own != from || Some(*id) == to.dot.of);
            match wires.iter_mut().find(|(id, _)| Some(*id) == to.dot.of) {
                Some((_, own)) => *own = from,
                None => wires.push((Id::random(), from)),
            }
        }))
    }

    /// Takes a wire away, and with it what it brought. Refused when something uses that: a layer can have a dot of its own.
    pub fn take_out(&mut self, to: &To) -> Result<Change, Refused> {
        let was_used = self.wrong_at(to.place).is_some();
        let mut change = self.cut(to);
        if let Some(why) = self.wrong_at(to.place).filter(|_| !was_used) {
            kiln_undo::Step::undo(&mut change, self);
            return Err(why);
        }
        Ok(change)
    }

    /// Takes a wire away whatever uses what it brought.
    pub fn cut(&mut self, to: &To) -> Change {
        let Item::Node(_) = to.place.item else {
            let mut change = Change::default();
            if self.wires_into(to.place).iter().any(|wire| wire.to == *to) {
                self.turn(Part::Brought(to.place, to.dot.clone(), Brought::There), &mut change);
            }
            return change;
        };
        self.edit_node(to.place, |node| cut_in(&mut node.takes, &to.dot))
    }

    /// Puts a node in the middle of a wire, at the first of its dots that fit. When it has none, nothing changes and the
    /// reason is given.
    pub fn insert(&mut self, node: Place, wire: &Wire) -> Result<Change, Refused> {
        let kind = self.node(node).and_then(|own| self.boards[&node.document].kinds.get(&own.kind)).ok_or(Refused::Gone)?;
        let brings = self.form(&wire.from).ok_or(Refused::NothingComes)?.name;
        let mut why = Refused::DoesNotFit { brings, fits: vec![] };
        let mut change = Change::default();
        let mut is_joined = false;
        for takes in kind.takes {
            match self.join(wire.from.clone(), To { place: node, dot: Dot::new(takes.key) }) {
                Ok(joined) => {
                    change.and(joined);
                    is_joined = true;
                    break;
                }
                Err(refused) => why = refused,
            }
        }
        if !is_joined {
            return Err(why);
        }
        for gives in kind.gives {
            match self.join(From { place: node, dot: Dot::new(gives.key) }, wire.to.clone()) {
                Ok(joined) => {
                    change.and(joined);
                    return Ok(change);
                }
                Err(refused) => why = refused,
            }
        }
        kiln_undo::Step::undo(&mut change, self);
        Err(why)
    }
}

/// Takes one wire out of the wires of a node.
fn cut_in(takes: &mut BTreeMap<String, Took>, dot: &Dot) {
    let is_empty = match takes.get_mut(&dot.key) {
        Some(Took::Many(wires)) => {
            wires.retain(|(id, _)| Some(*id) != dot.of);
            wires.is_empty()
        }
        Some(Took::One(_)) => true,
        None => false,
    };
    if is_empty {
        takes.remove(&dot.key);
    }
}
