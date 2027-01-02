//! Works out again what changed, and everything after it. Nodes and canvases give what they do one after the other on a thread
//! beside the window. What was there stays until the new result is ready, and a result that is the same as before stops there.

use std::collections::{BTreeMap, BTreeSet};
use std::mem;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use kiln_system::background::{self, Job};
use serde_json::{Map, Value};

use crate::board::{Answer, Item, Node, Place, Whole, Work};
use crate::form::Thing;
use crate::id::Id;
use crate::kind::{Asked, Kind};
use crate::wires::{Dot, From, Wire};

/// What goes through a wire now.
#[derive(Clone, Debug)]
pub struct Passed {
    /// Two with the same version are the same.
    pub version: u64,
    pub thing: Arc<dyn Thing>,
}

/// How far a node or a canvas is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// What it gives is as new as what it uses.
    Ready,
    /// It is being worked out, or something before it is. What it gives is from before.
    Working,
    /// Something has to be joined to it first.
    Waits,
    /// It could not be worked out, and why.
    Failed(String),
}

/// What all nodes and canvases give, kept up to date by calling [`Follow::refresh`] in every frame.
#[derive(Default)]
pub struct Follow {
    known: BTreeMap<Place, Known>,
    /// See [`Follow::take_set`].
    set: Vec<Id>,
    /// What is being worked out. One at a time, so that the rest of the computer stays free.
    running: Option<Running>,
    job: Option<Job<Answer>>,
    /// What had its turn. They wait until everything after them had one too: while a slider is dragged, the picture
    /// at the end then follows it, and not only the node with the slider.
    had_turn: BTreeSet<Place>,
    /// The nodes that each canvas takes something from.
    taken: BTreeMap<Place, BTreeSet<Place>>,
}

/// The last version that something got. One for the whole program, as a canvas remembers what it was given for longer than a
/// project is open.
static LAST_VERSION: AtomicU64 = AtomicU64::new(0);

/// What a canvas that gets nothing by a wire has instead of a version.
const NOTHING: u64 = 0;

/// What something gave the last time.
struct Known {
    question: Question,
    /// The dots that the answer is for.
    asked: BTreeSet<Dot>,
    /// By the dot it goes out of.
    gives: BTreeMap<Dot, Passed>,
    /// What it shows, where that is nothing that it gives.
    shows: Option<Passed>,
    failed: Option<String>,
}

/// All that an answer depends on. The same question has the same answer.
#[derive(Clone, PartialEq)]
struct Question {
    /// None for a canvas, which has a version instead.
    node: Option<Settings>,
    version: u64,
    /// What comes into a node. A canvas is given that first, which makes another version of it.
    inputs: Vec<(Dot, u64)>,
    /// The dots on its right that wires leave from, for a node that learns something by itself: what it keeps can depend on them.
    taken: Vec<String>,
}

/// What a node is set to. Where it stands does not change what it gives.
#[derive(Clone, PartialEq)]
struct Settings {
    kind: String,
    settings: Map<String, Value>,
    text: String,
}

struct Running {
    place: Place,
    /// The dots that the answer is for, in its order.
    dots: Vec<Dot>,
    question: Question,
}

/// What is known while everything is looked at once.
#[derive(Default)]
struct Round {
    /// The dots that something is asked for.
    needed: BTreeMap<Place, BTreeSet<Dot>>,
    states: BTreeMap<Place, State>,
    /// What gives nothing new before it is worked out.
    late: BTreeSet<Place>,
    /// What is being looked at, so that a loop in a damaged file ends.
    open: BTreeSet<Place>,
}

impl Follow {
    /// Nothing worked out yet.
    pub fn new() -> Follow {
        Follow::default()
    }

    /// What goes out of a dot now. None when nothing did yet.
    pub fn passed(&self, from: &From) -> Option<&Passed> {
        self.known.get(&from.place)?.gives.get(&from.dot)
    }

    /// What a node shows that it gives by none of its dots, such as how much of a picture each colour takes.
    pub fn shown(&self, node: Place) -> Option<&Passed> {
        self.known.get(&node)?.shows.as_ref()
    }

    /// Whether a canvas takes something from a node, also through a reroute.
    pub fn is_taken(&self, node: Place) -> bool {
        self.taken.values().any(|taken| taken.contains(&node))
    }

    /// Works out what `wanted` needs, and only that: what is on the screen, or what an export asks for. Gives the state of
    /// each thing that was looked at. `wake` is called when something is done, to draw the window again.
    pub fn refresh(&mut self, whole: &mut Whole, wanted: &[Place], wake: impl FnMut() + Send + 'static) -> BTreeMap<Place, State> {
        self.take_answer();
        let mut wake = Some(wake);
        let states = self.round(whole, wanted, &mut wake);
        if self.running.is_some() || self.had_turn.is_empty() {
            return states;
        }
        // Everyone had a turn, so the first ones can go again.
        self.had_turn.clear();
        self.round(whole, wanted, &mut wake)
    }

    /// Looks at everything that is wanted once.
    fn round(&mut self, whole: &mut Whole, wanted: &[Place], wake: &mut Option<impl FnMut() + Send + 'static>) -> BTreeMap<Place, State> {
        let mut round = Round { needed: whole.needed(wanted), ..Round::default() };
        for place in wanted {
            self.look(whole, *place, &mut round, wake);
        }
        // What is only to look at goes no further, so it is brought last, and only where someone looks.
        for place in wanted {
            let guides: Vec<Wire> = whole.wires_into(*place).into_iter().filter(|wire| wire.is_guide).collect();
            for wire in &guides {
                self.look(whole, wire.from.place, &mut round, wake);
            }
            self.bring(whole, *place, &guides, &round);
        }
        round.states
    }

    /// The documents with nodes that were set since the last call, as a canvas takes what they give. It was no step of the user's, so
    /// whoever saves them has to be told.
    pub fn take_set(&mut self) -> Vec<Id> {
        mem::take(&mut self.set)
    }

    /// Lets go of what is no longer on any board.
    pub fn forget_gone(&mut self, whole: &Whole) {
        let is_there = |place: &Place| whole.boards.get(&place.document).is_some_and(|board| board.has(place.item));
        self.known.retain(|place, _| is_there(place));
        self.taken.retain(|place, _| is_there(place));
    }

    /// Brings one thing up to date, after everything that it uses.
    fn look(&mut self, whole: &mut Whole, place: Place, round: &mut Round, wake: &mut Option<impl FnMut() + Send + 'static>) -> State {
        if let Some(state) = round.states.get(&place) {
            return state.clone();
        }
        if !round.open.insert(place) {
            return State::Failed("It feeds itself".into());
        }
        let wires: Vec<Wire> = whole.wires_into(place).into_iter().filter(|wire| !wire.is_guide).collect();
        let sources: BTreeSet<Place> = wires.iter().map(|wire| wire.from.place).collect();
        let (mut is_working, mut is_late) = (false, false);
        for source in sources {
            is_working |= self.look(whole, source, round, wake) == State::Working;
            is_late |= round.late.contains(&source);
        }
        // With half of what it uses still on its way, it would be worked out twice.
        let mut state = if is_late {
            State::Working
        } else {
            match place.item {
                Item::Canvas(_) => {
                    self.taken.insert(place, wires.iter().filter_map(|wire| Some(whole.source(&wire.from)?.place)).collect());
                    self.bring(whole, place, &wires, round);
                    self.look_at_canvas(whole, place, round, wake)
                }
                Item::Node(_) => {
                    self.learn(whole, place);
                    self.look_at_node(whole, place, &wires, wake)
                }
                Item::Comment(_) | Item::Document(_) => State::Ready,
            }
        };
        if is_late || (state == State::Working && !self.had_turn.contains(&place)) {
            round.late.insert(place);
        }
        if is_working && state == State::Ready {
            state = State::Working;
        }
        round.states.insert(place, state.clone());
        state
    }

    /// What comes in by each wire that brings something now.
    fn inputs(&self, wires: &[Wire]) -> Vec<(Dot, Passed)> {
        wires.iter().filter_map(|wire| Some((wire.to.dot.clone(), self.passed(&wire.from)?.clone()))).collect()
    }

    /// Gives a canvas what its wires bring, where that is something else than it has.
    fn bring(&mut self, whole: &mut Whole, place: Place, wires: &[Wire], round: &Round) {
        let Some(content) = whole.contents.get(place).filter(|content| content.is_open()) else { return };
        let new: Vec<_> = wires
            .iter()
            .filter_map(|wire| {
                let passed = self.passed(&wire.from);
                if passed.is_none() && round.states.get(&wire.from.place) == Some(&State::Working) {
                    return None;
                }
                let version = passed.map_or(NOTHING, |passed| passed.version);
                (content.has(&wire.to.dot) != Some(version)).then_some((&wire.to.dot, passed))
            })
            .collect();
        if new.is_empty() {
            return;
        }
        let keep = new.iter().filter_map(|(dot, passed)| {
            let wire = wires.iter().find(|wire| wire.to.dot == **dot && !wire.is_guide)?;
            let waits = round.states.get(&wire.from.place) == Some(&State::Waits);
            let thing = passed.map(|passed| passed.thing.clone()).or_else(|| content.begins(dot).filter(|_| waits))?;
            keeps(whole, whole.source(&wire.from)?.place, &*thing)
        });
        let keep: Vec<_> = keep.collect();
        if let Some(content) = whole.contents.get_mut(place) {
            new.into_iter().for_each(|(dot, passed)| content.receive(dot, passed));
        }
        self.set(whole, keep);
    }

    /// Fills in the settings that a node has from what it shows, also after a step of undo took them back.
    fn learn(&mut self, whole: &mut Whole, place: Place) {
        let Some(node) = whole.node(place) else { return };
        let (Some(kind), Some(shown)) = (whole.boards[&place.document].kinds.get(&node.kind), self.shown(place)) else { return };
        let all = kind.settings.iter().filter_map(|setting| Some((place, setting.field.key, setting.learns?(&*shown.thing)?)));
        let all = all.collect();
        self.set(whole, all);
    }

    /// Sets nodes to what came of them, such as what a canvas takes from one.
    fn set(&mut self, whole: &mut Whole, all: Vec<(Place, &'static str, Value)>) {
        for (place, key, value) in all {
            // A later step of undo turns the whole node, and it then keeps what it gives again.
            if whole.set(place, key, value).is_ok_and(|change| !change.is_empty()) {
                self.set.push(place.document);
            }
        }
    }

    /// Asks a canvas again for what it gives, when it changed.
    fn look_at_canvas(&mut self, whole: &Whole, place: Place, round: &Round, wake: &mut Option<impl FnMut() + Send + 'static>) -> State {
        let Some(content) =
            whole.contents.get(place).filter(|_| whole.boards.get(&place.document).is_some_and(|board| board.has(place.item)))
        else {
            // What it gave went with it.
            self.known.remove(&place);
            return State::Waits;
        };
        if !content.is_open() {
            return State::Working;
        }
        let needed = round.needed.get(&place).cloned().unwrap_or_default();
        let question = Question { node: None, version: content.version(), inputs: vec![], taken: vec![] };
        if let Some(known) = self.known.get(&place).filter(|known| known.question == question && known.asked.is_superset(&needed)) {
            return known.failed.clone().map_or(State::Ready, State::Failed);
        }
        if needed.is_empty() {
            return State::Ready;
        }
        let dots: Vec<Dot> = needed.into_iter().collect();
        self.start(place, question, dots.clone(), wake, || content.shows(&dots))
    }

    /// Works something out on the thread, when that is free and it is its turn.
    fn start(
        &mut self,
        place: Place,
        question: Question,
        dots: Vec<Dot>,
        wake: &mut Option<impl FnMut() + Send + 'static>,
        work: impl FnOnce() -> Work,
    ) -> State {
        if self.running.is_none()
            && !self.had_turn.contains(&place)
            && let Some(wake) = wake.take()
        {
            self.running = Some(Running { place, dots, question });
            self.job = Some(background::start(wake, work()));
        }
        State::Working
    }

    /// Starts working a node out, when something that it uses changed and no other node is being worked out.
    fn look_at_node(&mut self, whole: &Whole, place: Place, wires: &[Wire], wake: &mut Option<impl FnMut() + Send + 'static>) -> State {
        let Some(node) = whole.node(place) else { return State::Waits };
        let Some(kind) = whole.boards[&place.document].kinds.get(&node.kind) else {
            return State::Failed("This Kiln does not know this kind of node".into());
        };
        let inputs = self.inputs(wires);
        if kind.takes.iter().any(|takes| kind.needs(node, takes) && !inputs.iter().any(|(dot, _)| dot.key == takes.key)) {
            // What it gave came from a wire that is cut.
            self.known.remove(&place);
            return State::Waits;
        }
        let taken = || -> Vec<String> {
            let wires = whole.wires().into_iter().filter(|wire| wire.from.place == place);
            wires.map(|wire| wire.from.dot.key).collect()
        };
        let learns = kind.settings.iter().any(|setting| setting.learns.is_some());
        let mut settings = node.settings.clone();
        // What the node fills in comes of the answer.
        kind.settings.iter().filter(|setting| setting.learns.is_some()).for_each(|setting| _ = settings.shift_remove(setting.field.key));
        let question = Question {
            node: Some(Settings { kind: node.kind.clone(), settings, text: node.text.clone() }),
            version: 0,
            inputs: inputs.iter().map(|(dot, passed)| (dot.clone(), passed.version)).collect(),
            taken: if learns { taken() } else { vec![] },
        };
        if let Some(known) = self.known.get(&place).filter(|known| known.question == question) {
            return known.failed.clone().map_or(State::Ready, State::Failed);
        }
        let dots = kind.gives.iter().map(|gives| Dot::new(gives.key)).collect();
        let last = self.shown(place).map(|passed| passed.thing.clone());
        self.start(place, question, dots, wake, || {
            let asked = Asked { taken: taken(), last, ..ask(kind, node, inputs) };
            Box::new(move || (kind.run)(&asked))
        })
    }

    /// Takes the answer of what was worked out, when it is there. It is used also when the question changed since:
    /// while a slider is dragged, the picture then follows it.
    fn take_answer(&mut self) {
        let Some(answer) = background::take(&mut self.job) else { return };
        let Some(Running { place, dots, question }) = self.running.take() else { return };
        self.had_turn.insert(place);
        let (mut things, failed) = match answer.unwrap_or_else(|| Err("Kiln made a mistake while working this out".into())) {
            Ok(things) => (things, None),
            Err(why) => (vec![], Some(why)),
        };
        let shows = if things.len() > dots.len() { things.pop().flatten() } else { None };
        let asked = dots.iter().cloned().collect();
        let gives = dots.into_iter().zip(things).filter_map(|(dot, thing)| Some((dot, thing?)));
        self.keep(place, question, asked, gives.collect(), shows, failed);
    }

    /// Remembers what something gives. What is the same as before keeps its version, so nothing after it changes.
    fn keep(
        &mut self,
        place: Place,
        question: Question,
        asked: BTreeSet<Dot>,
        things: Vec<(Dot, Arc<dyn Thing>)>,
        shows: Option<Arc<dyn Thing>>,
        failed: Option<String>,
    ) {
        let (mut had, had_shown) = self.known.remove(&place).map(|known| (known.gives, known.shows)).unwrap_or_default();
        let passed = |thing: Arc<dyn Thing>, had: Option<Passed>| {
            let same = had.filter(|had| Arc::ptr_eq(&had.thing, &thing) || thing.is_same(&*had.thing));
            same.unwrap_or_else(|| Passed { version: LAST_VERSION.fetch_add(1, Ordering::Relaxed) + 1, thing })
        };
        let mut gives = BTreeMap::new();
        for (dot, thing) in things {
            let passed = passed(thing, had.remove(&dot));
            gives.insert(dot, passed);
        }
        self.known.insert(place, Known { question, asked, gives, shows: shows.map(|thing| passed(thing, had_shown)), failed });
    }
}

impl Whole<'_> {
    /// What has to be worked out so that `wanted` can be shown, each with the dots that something uses.
    pub fn needed(&self, wanted: &[Place]) -> BTreeMap<Place, BTreeSet<Dot>> {
        let mut needed: BTreeMap<Place, BTreeSet<Dot>> = wanted.iter().map(|place| (*place, BTreeSet::new())).collect();
        let (mut seen, mut open) = (BTreeSet::new(), wanted.to_vec());
        // What is only to look at is used only where someone looks.
        let guides = wanted.iter().flat_map(|place| self.wires_into(*place)).filter(|wire| wire.is_guide);
        for wire in guides.collect::<Vec<_>>() {
            open.push(wire.from.place);
            needed.entry(wire.from.place).or_default().insert(wire.from.dot);
        }
        while let Some(place) = open.pop() {
            if !seen.insert(place) {
                continue;
            }
            for wire in self.wires_into(place).into_iter().filter(|wire| !wire.is_guide) {
                open.push(wire.from.place);
                needed.entry(wire.from.place).or_default().insert(wire.from.dot);
            }
        }
        needed
    }
}

/// What a node is set to, so that it keeps what a canvas takes from it. None when it keeps something already, or never does.
fn keeps(whole: &Whole, place: Place, thing: &dyn Thing) -> Option<(Place, &'static str, Value)> {
    let node = whole.node(place)?;
    let kind = whole.boards[&place.document].kinds.get(&node.kind)?;
    let (setting, keeps) = kind.settings.iter().find_map(|setting| Some((setting, setting.keeps?)))?;
    let key = setting.field.key;
    (!kind.is_on(node, key)).then(|| keeps(thing)).flatten().map(|value| (place, key, value))
}

/// Puts together what a node is asked, with the settings that wires set. What those bring comes in by the dots of the settings too,
/// for a node that wants more of it than a setting holds.
fn ask(kind: &'static Kind, node: &Node, inputs: Vec<(Dot, Passed)>) -> Asked {
    let mut node = node.clone();
    for (dot, passed) in &inputs {
        let value = kind.setting(&dot.key).and_then(|setting| setting.from_wire(passed.thing.plain()?));
        value.map(|value| node.settings.insert(dot.key.clone(), value));
    }
    Asked::new(kind, node, inputs.into_iter().map(|(dot, passed)| (dot, passed.thing)).collect())
}
