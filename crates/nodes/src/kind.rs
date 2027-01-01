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
    /// The dots on its left. Each setting has one too.
    pub takes: &'static [Takes],
    /// The dots on its right.
    pub gives: &'static [Gives],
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

/// Something the user sets on a node. A wire can set it too.
#[derive(Clone, Copy, Debug)]
pub struct Setting {
    /// Its name in files, its limits, and what it is at the start.
    pub field: Field,
    pub name: &'static str,
    /// Such as "px". Empty for none.
    pub unit: &'static str,
}

/// A slider between `least` and `most`.
pub const fn amount(key: &'static str, name: &'static str, [least, most]: [f64; 2], start: f64, unit: &'static str) -> Setting {
    Setting { field: Field { key, holds: Holds::Amount(least, most), start: Start::Amount(start) }, name, unit }
}

/// A number without limits.
pub const fn number(key: &'static str, name: &'static str, start: f64) -> Setting {
    amount(key, name, [f64::MIN, f64::MAX], start, "")
}

/// One of several. `start` is the key of one of them.
pub const fn choice(key: &'static str, name: &'static str, of: &'static [Choice], start: &'static str) -> Setting {
    Setting { field: Field { key, holds: Holds::Choice(of), start: Start::Words(start) }, name, unit: "" }
}

pub const fn tick(key: &'static str, name: &'static str, start: bool) -> Setting {
    Setting { field: Field { key, holds: Holds::YesNo, start: Start::YesNo(start) }, name, unit: "" }
}

pub const fn colour(key: &'static str, name: &'static str, start: [u8; 3]) -> Setting {
    Setting { field: Field { key, holds: Holds::Colour, start: Start::Colour(start) }, name, unit: "" }
}

pub const fn words(key: &'static str, name: &'static str) -> Setting {
    Setting { field: Field { key, holds: Holds::Words, start: Start::Words("") }, name, unit: "" }
}

impl Setting {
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
    pub fn setting(&self, key: &str) -> Option<&'static Setting> {
        self.settings.iter().find(|setting| setting.field.key == key)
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
    /// What came in by the dots on its left, in the order of the wires.
    pub inputs: Vec<(Dot, Arc<dyn Thing>)>,
}

impl Asked {
    /// All that came in by one dot.
    pub fn inputs(&self, key: &str) -> impl Iterator<Item = &dyn Thing> {
        self.inputs.iter().filter(move |(dot, _)| dot.key == key).map(|(_, thing)| &**thing)
    }
    /// What came in by a dot that holds one wire, or the first of several.
    pub fn input(&self, key: &str) -> Option<&dyn Thing> {
        self.inputs(key).next()
    }
    pub fn number(&self, key: &str) -> f64 {
        self.kind.value(&self.node, key).as_f64().unwrap_or_default()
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
}

impl Kinds {
    /// Those of a module, with the ones that every module has.
    pub fn new(own: &[&'static [Kind]], menu: &[MenuGroup]) -> Kinds {
        let mut kinds = BTreeMap::new();
        let all = own.iter().copied().flatten().chain(logic::KINDS);
        let twice = all.filter_map(|kind| kinds.insert(kind.key, kind)).map(|kind| kind.key).collect();
        Kinds { kinds, twice, menu: menu.iter().copied().chain([logic::MENU]).collect() }
    }
    pub fn get(&self, key: &str) -> Option<&'static Kind> {
        self.kinds.get(key).copied()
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
        for offer in self.menu.iter().flat_map(|group| group.offers) {
            let kind = self.get(offer.kind);
            let is_there = |[key, choice]: [&str; 2]| {
                let holds = kind.and_then(|kind| kind.setting(key)).map(|setting| setting.field.holds);
                matches!(holds, Some(Holds::Choice(of)) if of.iter().any(|one| one.key == choice))
            };
            if kind.is_none() || !offer.set.is_none_or(is_there) {
                found.push(format!("The menu offers {} {:?}, which there is not", offer.kind, offer.set));
            }
        }
        found
    }
}
