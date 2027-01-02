//! The kinds of nodes: what each takes, gives and can be set to. A module describes its own here and gives them to the base
//! as [`Kinds`]; the logic nodes and the reroute are in every module's.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use kiln_base::colour::rgb_hex;
use serde_json::Value;

use crate::board::Node;
use crate::fields::{Choice, Field, Holds, Start, read_colour};
use crate::form::{Form, Plain, Sets, Thing};
use crate::logic;
use crate::templates::Ready;
use crate::wires::Dot;

/// A kind of node.
#[derive(Debug)]
pub struct Kind {
    /// Its name in files. Never changes.
    pub key: &'static str,
    pub name: &'static str,
    /// The name of an icon of `kiln_look`, such as "Layers".
    pub icon: &'static str,
    /// What it does, for its tip.
    pub tip: &'static str,
    /// What it asks for while it has nothing to work on.
    pub wants: &'static str,
    /// Kinds with the same family do alike, such as all filters: the user can turn one into another where it stands. They take
    /// and give the same. Empty for a kind that stays what it is.
    pub family: &'static str,
    /// The dots on its left. Each setting has one too.
    pub takes: &'static [Takes],
    /// The dots on its right.
    pub gives: &'static [Gives],
    /// Where its dots depend on the node. None when it always has all of them, by their own names.
    pub gives_by: Option<GivesBy>,
    pub settings: &'static [Setting],
    pub run: Run,
}

/// Works a node out, on a thread beside the window: what it gives by each of its dots, in the order of `Kind::gives`. The
/// error is read by the user.
pub type Run = fn(&Asked) -> Result<Vec<Option<Arc<dyn Thing>>>, String>;

/// A dot on the left of a node.
#[derive(Clone, Copy, Debug)]
pub struct Takes {
    pub key: &'static str,
    pub name: &'static str,
    /// What fits. With none, everything does.
    pub forms: &'static [Form],
    /// Any number of wires, in their order. The others hold one.
    pub many: bool,
    /// The node waits until something comes in here.
    pub needed: bool,
}

/// A dot on the right of a node.
#[derive(Clone, Copy, Debug)]
pub struct Gives {
    pub key: &'static str,
    pub name: &'static str,
    pub form: Form,
}

/// How the dots on the right of a node depend on it.
#[derive(Clone, Copy, Debug)]
pub struct GivesBy {
    /// How many it has, the first ones, when wires leave from no more than this many of them.
    pub first: fn(&Node, usize) -> usize,
    /// What the one at this place is called. None for its own name.
    pub called: fn(&Node, usize) -> Option<Called>,
}

impl GivesBy {
    /// Only their number depends on the node.
    pub const fn count(first: fn(&Node, usize) -> usize) -> GivesBy {
        GivesBy { first, called: |_, _| None }
    }
}

/// What a dot on the right of a node is called.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Called {
    pub name: String,
    /// The colour that it stands for, which is shown beside its name.
    pub colour: Option<[u8; 3]>,
    /// Nothing comes out of it any more. It is there for its wires.
    pub is_gone: bool,
}

impl Called {
    /// One with only a name.
    pub fn new(name: impl Into<String>) -> Called {
        Called { name: name.into(), ..Called::default() }
    }
}

/// Something the user sets on a node. A wire can set it too.
#[derive(Clone, Copy, Debug)]
pub struct Setting {
    /// Its name in files, its limits, and what it is at the start.
    pub field: Field,
    pub name: &'static str,
    /// Such as "px". Empty for none.
    pub unit: &'static str,
    /// What its name does not say. Empty for none.
    pub tip: &'static str,
    /// Its slider has more room for small values than for large ones.
    pub is_spread: bool,
    /// It is there only while another setting, by its key, is this choice. What the user set stays meanwhile.
    pub only: Option<[&'static str; 2]>,
    /// It can't be used while this other setting, by its key, is on (see [`Kind::is_on`]), and why.
    pub off_while: Option<[&'static str; 2]>,
    /// A whole number that picks one of the wires of this dot, which holds many. They count from 1, and the user picks by what
    /// they come from.
    pub among: Option<&'static str>,
    /// A whole number that picks one of these names, which depend on the node. They count from 1.
    pub named: Option<fn(&Node) -> Vec<String>>,
    /// While it is on (see [`Kind::is_on`]), the node does not wait for this dot, which it otherwise needs.
    pub in_place_of: Option<&'static str>,
    /// Once a canvas takes what the node gives, this keeps it: then the canvas changes only when the user changes the node.
    pub keeps: Option<Keeps>,
    /// The node fills it in with this by itself, from what it shows, each time it was worked out. What it gives does not depend on
    /// it, only by which dot.
    pub learns: Option<Keeps>,
}

/// Makes what a setting holds of what the node gives or shows. None when it is something else.
pub type Keeps = fn(&dyn Thing) -> Option<Value>;

/// A setting with nothing more to it than a field and a name. Such a field can also be one that the module draws.
pub const fn setting(field: Field, name: &'static str) -> Setting {
    Setting {
        field,
        name,
        unit: "",
        tip: "",
        is_spread: false,
        only: None,
        off_while: None,
        among: None,
        named: None,
        in_place_of: None,
        keeps: None,
        learns: None,
    }
}

/// A slider between `least` and `most`.
pub const fn amount(key: &'static str, name: &'static str, [least, most]: [f64; 2], start: f64, unit: &'static str) -> Setting {
    Setting { unit, ..setting(Field { key, holds: Holds::Amount(least, most), start: Start::Amount(start) }, name) }
}

/// A slider for whole numbers.
pub const fn whole(key: &'static str, name: &'static str, [least, most]: [i64; 2], start: i64, unit: &'static str) -> Setting {
    Setting { unit, ..setting(Field { key, holds: Holds::Whole(least, most), start: Start::Whole(start) }, name) }
}

/// A number without limits.
pub const fn number(key: &'static str, name: &'static str, start: f64) -> Setting {
    amount(key, name, [f64::MIN, f64::MAX], start, "")
}

/// One of several. `start` is the key of one of them.
pub const fn choice(key: &'static str, name: &'static str, of: &'static [Choice], start: &'static str) -> Setting {
    setting(Field { key, holds: Holds::Choice(of), start: Start::Words(start) }, name)
}

pub const fn tick(key: &'static str, name: &'static str, start: bool) -> Setting {
    setting(Field { key, holds: Holds::YesNo, start: Start::YesNo(start) }, name)
}

pub const fn colour(key: &'static str, name: &'static str, start: [u8; 3]) -> Setting {
    setting(Field { key, holds: Holds::Colour, start: Start::Colour(start) }, name)
}

pub const fn words(key: &'static str, name: &'static str) -> Setting {
    setting(Field { key, holds: Holds::Words, start: Start::Words("") }, name)
}

impl Setting {
    pub const fn tip(self, tip: &'static str) -> Setting {
        Setting { tip, ..self }
    }
    pub const fn spread(self) -> Setting {
        Setting { is_spread: true, ..self }
    }
    pub const fn only(self, key: &'static str, choice: &'static str) -> Setting {
        Setting { only: Some([key, choice]), ..self }
    }
    pub const fn off_while(self, key: &'static str, why: &'static str) -> Setting {
        Setting { off_while: Some([key, why]), ..self }
    }
    pub const fn among(self, dot: &'static str) -> Setting {
        Setting { among: Some(dot), ..self }
    }
    pub const fn named(self, names: fn(&Node) -> Vec<String>) -> Setting {
        Setting { named: Some(names), ..self }
    }
    pub const fn in_place_of(self, dot: &'static str) -> Setting {
        Setting { in_place_of: Some(dot), ..self }
    }
    pub const fn keeps(self, keeps: Keeps) -> Setting {
        Setting { keeps: Some(keeps), ..self }
    }
    pub const fn learns(self, learns: Keeps) -> Setting {
        Setting { learns: Some(learns), ..self }
    }
    /// Whether the base has a control for it.
    pub fn is_plain(&self) -> bool {
        self.takes().is_some() || matches!(self.field.holds, Holds::Words)
    }
    /// Whether the module draws it, in a form of its own. One that the node fills in by itself is not drawn.
    pub fn is_formed(&self) -> bool {
        !self.is_plain() && self.learns.is_none()
    }
    /// What a wire has to bring to set it. None when no wire can.
    pub fn takes(&self) -> Option<Sets> {
        match self.field.holds {
            Holds::Amount(..) | Holds::Whole(..) | Holds::Choice(_) => Some(Sets::Number),
            Holds::YesNo => Some(Sets::YesNo),
            Holds::Colour => Some(Sets::Colour),
            _ => None,
        }
    }
    /// What it becomes when a wire brings `plain`, kept between its limits. None when it takes no such thing.
    pub fn from_wire(&self, plain: Plain) -> Option<Value> {
        match (self.field.holds, plain) {
            (Holds::Amount(least, most), Plain::Number(number)) => Some(number.max(least).min(most).into()),
            (Holds::Whole(least, most), Plain::Number(number)) => Some((number.round() as i64).max(least).min(most).into()),
            // Choices count from 1, as people do.
            (Holds::Choice(of), Plain::Number(number)) => {
                let place = (number.round() as usize).clamp(1, of.len().max(1)) - 1;
                of.get(place).map(|choice| choice.key.into())
            }
            (Holds::YesNo, Plain::YesNo(yes)) => Some(yes.into()),
            (Holds::Colour, Plain::Colour(colour)) => Some(rgb_hex(colour).into()),
            _ => None,
        }
    }
}

impl Kind {
    /// The dot on its left with this key.
    pub fn takes(&self, key: &str) -> Option<&'static Takes> {
        self.takes.iter().find(|takes| takes.key == key)
    }
    /// The dot on its right with this key.
    pub fn gives(&self, key: &str) -> Option<&'static Gives> {
        self.gives.iter().find(|gives| gives.key == key)
    }
    /// The dots on the right that this node has. One that a wire leaves from stays: `is_wired` says which.
    pub fn gives_of(&self, node: &Node, is_wired: impl Fn(&str) -> bool) -> &'static [Gives] {
        let wired = self.gives.iter().rposition(|gives| is_wired(gives.key)).map_or(0, |last| last + 1);
        let first = self.gives_by.map_or(self.gives.len(), |by| (by.first)(node, wired));
        &self.gives[..first.max(wired).min(self.gives.len())]
    }
    /// What the dot on the right with this key is called on this node. None when there is no such dot.
    pub fn called(&self, node: &Node, key: &str) -> Option<Called> {
        let place = self.gives.iter().position(|gives| gives.key == key)?;
        let own = || Called::new(self.gives[place].name);
        Some(self.gives_by.and_then(|by| (by.called)(node, place)).unwrap_or_else(own))
    }
    pub fn setting(&self, key: &str) -> Option<&'static Setting> {
        self.settings.iter().find(|setting| setting.field.key == key)
    }
    /// The settings that `node` has now, as some are there only with a choice of another. One that a wire sets is always there.
    pub fn settings_of(&self, node: &Node) -> impl Iterator<Item = &'static Setting> {
        let is_there = |setting: &&Setting| {
            setting.only.is_none_or(|[key, choice]| self.value(node, key) == choice || node.takes.contains_key(setting.field.key))
        };
        self.settings.iter().filter(is_there)
    }
    /// Whether a setting of `node` is ticked, or is a list with anything in it.
    pub fn is_on(&self, node: &Node, key: &str) -> bool {
        let value = self.value(node, key);
        value == true || value.as_array().is_some_and(|list| !list.is_empty())
    }
    /// Whether `node` waits until something comes in by this dot.
    pub fn needs(&self, node: &Node, takes: &Takes) -> bool {
        let is_instead = |setting: &Setting| setting.in_place_of == Some(takes.key) && self.is_on(node, setting.field.key);
        takes.needed && !self.settings.iter().any(is_instead)
    }
    /// What `node` has for a setting: what the user set, or what it is at the start.
    pub fn value(&self, node: &Node, key: &str) -> Value {
        let start = || self.setting(key).and_then(|setting| setting.field.start.value()).unwrap_or_default();
        node.settings.get(key).cloned().unwrap_or_else(start)
    }
}

/// What a node is asked to work out.
#[derive(Clone, Debug)]
pub struct Asked {
    pub kind: &'static Kind,
    /// Its settings, with those that wires set already in it.
    pub node: Node,
    /// What came in by its dots, also those of its settings, in the order of the wires.
    pub inputs: Vec<(Dot, Arc<dyn Thing>)>,
    /// The keys of the dots on its right that wires leave from.
    pub taken: Vec<String>,
    /// What the node showed the last time, so that it need not begin anew.
    pub last: Option<Arc<dyn Thing>>,
}

impl Asked {
    /// A node that nothing follows, asked for the first time.
    pub fn new(kind: &'static Kind, node: Node, inputs: Vec<(Dot, Arc<dyn Thing>)>) -> Asked {
        Asked { kind, node, inputs, taken: vec![], last: None }
    }
    /// All that came in by one dot.
    pub fn inputs(&self, key: &str) -> impl Iterator<Item = &dyn Thing> {
        self.inputs.iter().filter(move |(dot, _)| dot.key == key).map(|(_, thing)| &**thing)
    }
    /// What came in by a dot that holds one wire, or the first of several.
    pub fn input(&self, key: &str) -> Option<&dyn Thing> {
        self.inputs(key).next()
    }
    /// What a setting is, for one that is none of those below.
    pub fn value(&self, key: &str) -> Value {
        self.kind.value(&self.node, key)
    }
    pub fn number(&self, key: &str) -> f64 {
        self.kind.value(&self.node, key).as_f64().unwrap_or_default()
    }
    /// A whole number that is not below 0.
    pub fn whole(&self, key: &str) -> usize {
        self.number(key).max(0.0) as usize
    }
    pub fn is_ticked(&self, key: &str) -> bool {
        self.kind.value(&self.node, key) == true
    }
    /// The key of what is chosen.
    pub fn choice(&self, key: &str) -> String {
        self.words(key)
    }
    pub fn colour(&self, key: &str) -> [u8; 3] {
        read_colour(&self.words(key)).unwrap_or_default()
    }
    pub fn words(&self, key: &str) -> String {
        self.kind.value(&self.node, key).as_str().unwrap_or_default().into()
    }
}

/// A part of the menu that adds a node.
#[derive(Clone, Copy, Debug)]
pub struct MenuGroup {
    pub name: &'static str,
    /// Which of the colours for groups its nodes have.
    pub colour: u8,
    pub offers: &'static [Offer],
}

/// A row of that menu. One kind can have several, such as one for each filter.
#[derive(Clone, Copy, Debug)]
pub struct Offer {
    /// The key of the kind.
    pub kind: &'static str,
    /// The choice that the new node starts with, which then names the row: the key of the setting, and that of the choice.
    pub set: Option<[&'static str; 2]>,
    /// What it does, in a few words.
    pub what: &'static str,
    /// What other programs call it, for the search.
    pub also: &'static str,
}

/// All the kinds of nodes that the documents of one module can have.
#[derive(Debug)]
pub struct Kinds {
    kinds: BTreeMap<&'static str, &'static Kind>,
    /// Keys that two kinds have, which is a mistake.
    twice: Vec<&'static str>,
    /// The menu that adds them, those of every module last.
    pub menu: Vec<MenuGroup>,
    /// The templates that come with the module. They are made of these kinds, so only once somebody asks.
    ready: Option<fn() -> &'static [Ready]>,
}

impl Kinds {
    /// Those of a module, with the ones that every module has.
    pub fn new(own: &[&'static [Kind]], menu: &[MenuGroup]) -> Kinds {
        let mut kinds = BTreeMap::new();
        let all = own.iter().copied().flatten().chain(logic::KINDS);
        let twice = all.filter_map(|kind| kinds.insert(kind.key, kind)).map(|kind| kind.key).collect();
        Kinds { kinds, twice, menu: menu.iter().copied().chain([logic::MENU]).collect(), ready: None }
    }
    /// Gives them the templates that come with the module.
    pub fn with_templates(self, ready: fn() -> &'static [Ready]) -> Kinds {
        Kinds { ready: Some(ready), ..self }
    }
    /// The templates that come with the module, in the order of the menu.
    pub fn templates(&self) -> &'static [Ready] {
        self.ready.map_or(&[], |ready| ready())
    }
    pub fn get(&self, key: &str) -> Option<&'static Kind> {
        self.kinds.get(key).copied()
    }
    /// The kinds that one can be turned into, in the order of the menu, and itself. Empty for a kind without a family.
    pub fn family(&self, kind: &Kind) -> Vec<&'static Kind> {
        let offers = self.menu.iter().flat_map(|group| group.offers).filter(|offer| offer.set.is_none());
        let all = offers.filter_map(|offer| self.get(offer.kind));
        all.filter(|other| !kind.family.is_empty() && other.family == kind.family).collect()
    }
    /// Which of the colours for groups a kind has: that of its part of the menu. None for one that the menu does not offer.
    pub fn colour(&self, key: &str) -> Option<u8> {
        self.menu.iter().find(|group| group.offers.iter().any(|offer| offer.kind == key)).map(|group| group.colour)
    }
    pub fn all(&self) -> impl Iterator<Item = &'static Kind> {
        self.kinds.values().copied()
    }
    /// What is wrong in how the kinds are described. Every module tests that there is nothing.
    pub fn mistakes(&self) -> Vec<String> {
        let mut found: Vec<_> = self.twice.iter().map(|key| format!("Two kinds are called {key}")).collect();
        for kind in self.all() {
            let mut seen = BTreeSet::new();
            // A wire names the dot it goes to, be it one on the left or that of a setting.
            let left = kind.takes.iter().map(|takes| takes.key).chain(kind.settings.iter().map(|setting| setting.field.key));
            found.extend(left.filter(|key| !seen.insert(*key)).map(|key| format!("{}: two dots are called {key}", kind.key)));
            let mut seen = BTreeSet::new();
            let twice = kind.gives.iter().filter(|gives| !seen.insert(gives.key));
            found.extend(twice.map(|gives| format!("{}: gives {} twice", kind.key, gives.key)));
            for setting in kind.settings {
                let start = setting.field.start.value();
                let why = start.map_or(Err("has no start".into()), |mut start| setting.field.check(&mut start, kind.key, &mut vec![]));
                found.extend(why.err().map(|why| format!("{}: at the start, {why}", kind.key)));
            }
        }
        let holds = |kind: &Kind, key: &str, choice: &str| {
            let holds = kind.setting(key).map(|setting| setting.field.holds);
            matches!(holds, Some(Holds::Choice(of)) if of.iter().any(|one| one.key == choice))
        };
        for kind in self.all() {
            let lost = kind.settings.iter().filter(|setting| setting.only.is_some_and(|[key, choice]| !holds(kind, key, choice)));
            found.extend(lost.map(|setting| format!("{}: {} is never there", kind.key, setting.field.key)));
            let is_tick = |key: &str| kind.setting(key).is_some_and(|setting| matches!(setting.field.holds, Holds::YesNo | Holds::List(_)));
            let lost = kind.settings.iter().filter(|setting| setting.off_while.is_some_and(|[key, _]| !is_tick(key)));
            found.extend(lost.map(|setting| format!("{}: {} is off by something that is never on", kind.key, setting.field.key)));
            let is_many = |dot: &str| kind.takes(dot).is_some_and(|takes| takes.many);
            let lost = kind.settings.iter().filter(|setting| setting.among.is_some_and(|dot| !is_many(dot)));
            found.extend(lost.map(|setting| format!("{}: {} picks among no wires", kind.key, setting.field.key)));
            let is_whole = |setting: &Setting| matches!(setting.field.holds, Holds::Whole(1, _));
            let lost = kind.settings.iter().filter(|setting| (setting.among.is_some() || setting.named.is_some()) && !is_whole(setting));
            found.extend(lost.map(|setting| format!("{}: {} does not count from 1", kind.key, setting.field.key)));
            let is_dot = |dot: &str| kind.takes(dot).is_some_and(|takes| takes.needed);
            let lost = kind.settings.iter().filter(|setting| setting.in_place_of.is_some_and(|dot| !is_dot(dot)));
            found.extend(lost.map(|setting| format!("{}: {} is there in place of nothing needed", kind.key, setting.field.key)));
            let dots = |kind: &Kind| {
                let takes = kind.takes.iter().map(|takes| (takes.key, takes.forms, takes.many));
                (takes.collect::<Vec<_>>(), kind.gives.iter().map(|gives| (gives.key, gives.form)).collect::<Vec<_>>())
            };
            let family = self.family(kind);
            if !kind.family.is_empty() && !family.iter().any(|own| own.key == kind.key) {
                found.push(format!("{}: the menu does not offer it, so nothing can be turned into it", kind.key));
            }
            let others = family.iter().filter(|other| dots(other) != dots(kind));
            found.extend(others.map(|other| format!("{}: {} is of its family and has other dots", kind.key, other.key)));
        }
        for offer in self.menu.iter().flat_map(|group| group.offers) {
            let kind = self.get(offer.kind);
            let is_there = |[key, choice]: [&str; 2]| kind.is_some_and(|kind| holds(kind, key, choice));
            if kind.is_none() || !offer.set.is_none_or(is_there) {
                found.push(format!("The menu offers {} {:?}, which there is not", offer.kind, offer.set));
            }
        }
        found
    }
}
