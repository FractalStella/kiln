//! Works out again what changed, and everything after it. Nodes run one after the other on a thread beside the window. What
//! was there stays until the new result is ready, and a result that is the same as before stops there.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use kiln_system::background::{self, Job};
use serde_json::{Map, Value};

use crate::board::{Item, Node, Place, Whole};
use crate::form::Thing;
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
    /// The node that is being worked out. One at a time, so that the rest of the computer stays free.
    running: Option<Running>,
    job: Option<Job<Answer>>,
    last_version: u64,
}

/// What a node gives by each of its dots.
type Answer = Result<Vec<Option<Arc<dyn Thing>>>, String>;

/// What something gave the last time.
struct Known {
    question: Question,
    /// By the dot it goes out of.
    gives: BTreeMap<Dot, Passed>,
    failed: Option<String>,
}

/// All that an answer depends on. The same question has the same answer.
#[derive(Clone, PartialEq)]
struct Question {
    /// None for a canvas, which has a version instead.
    node: Option<Settings>,
    version: u64,
    inputs: Vec<(Dot, u64)>,
}

/// What a node is set to. Where it stands does not change what it gives.
#[derive(Clone, PartialEq)]
struct Settings {
    kind: String,
    settings: Map<String, Value>,
    text: String,
    colours: Vec<[u8; 3]>,
}

struct Running {
    place: Place,
    kind: &'static Kind,
    question: Question,
}

/// What is known during one refresh.
struct Round {
    states: BTreeMap<Place, State>,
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

    /// Works out what `wanted` needs, and only that: what is on the screen, or what an export asks for. Gives the state of
    /// each thing that was looked at. `wake` is called when a node is done, to draw the window again.
    pub fn refresh(&mut self, whole: &Whole, wanted: &[Place], wake: impl FnMut() + Send + 'static) -> BTreeMap<Place, State> {
        self.take_answer();
        let mut round = Round { states: BTreeMap::new(), open: BTreeSet::new() };
        let mut wake = Some(wake);
        for place in wanted {
            self.look(whole, *place, &mut round, &mut wake);
        }
        round.states
    }

    /// Lets go of what is no longer on any board.
    pub fn forget_gone(&mut self, whole: &Whole) {
        self.known.retain(|place, _| whole.boards.get(&place.document).is_some_and(|board| board.has(place.item)));
    }

    /// Brings one thing up to date, after everything that it uses.
    fn look(&mut self, whole: &Whole, place: Place, round: &mut Round, wake: &mut Option<impl FnMut() + Send + 'static>) -> State {
        if let Some(state) = round.states.get(&place) {
            return state.clone();
        }
        if !round.open.insert(place) {
            return State::Failed("It feeds itself".into());
        }
        let wires = whole.wires_into(place);
        let sources: BTreeSet<Place> = wires.iter().map(|wire| wire.from.place).collect();
        let mut is_late = false;
        for source in sources {
            is_late |= self.look(whole, source, round, wake) == State::Working;
        }
        // With half of what it uses still on its way, it would be worked out twice.
        let state = if is_late {
            State::Working
        } else {
            match place.item {
                Item::Canvas(_) => self.look_at_canvas(whole, place, &wires),
                Item::Node(_) => self.look_at_node(whole, place, &wires, wake),
            }
        };
        round.states.insert(place, state.clone());
        state
    }

    /// What comes in by each wire that brings something now.
    fn inputs(&self, wires: &[Wire]) -> Vec<(Dot, Passed)> {
        wires.iter().filter_map(|wire| Some((wire.to.dot.clone(), self.passed(&wire.from)?.clone()))).collect()
    }

    /// Asks a canvas again for what it gives, when it or what it receives changed.
    fn look_at_canvas(&mut self, whole: &Whole, place: Place, wires: &[Wire]) -> State {
        let Some(content) = whole.contents.get(place) else { return State::Waits };
        let inputs = self.inputs(wires);
        let versions = inputs.iter().map(|(dot, passed)| (dot.clone(), passed.version)).collect();
        let question = Question { node: None, version: content.version(), inputs: versions };
        if self.known.get(&place).is_none_or(|known| known.question != question) {
            let received: Vec<_> = inputs.into_iter().map(|(dot, passed)| (dot, passed.thing)).collect();
            let gives = content.gives().into_iter().filter_map(|given| {
                let thing = content.shows(&given.dot, &received)?;
                Some((given.dot, thing))
            });
            self.keep(place, question, gives.collect(), None);
        }
        State::Ready
    }

    /// Starts working a node out, when something that it uses changed and no other node is being worked out.
    fn look_at_node(&mut self, whole: &Whole, place: Place, wires: &[Wire], wake: &mut Option<impl FnMut() + Send + 'static>) -> State {
        let Some(node) = whole.node(place) else { return State::Waits };
        let Some(kind) = whole.boards[&place.document].kinds.get(&node.kind) else {
            return State::Failed("This Kiln does not know this kind of node".into());
        };
        let inputs = self.inputs(wires);
        if kind.takes.iter().any(|takes| takes.needed && !inputs.iter().any(|(dot, _)| dot.key == takes.key)) {
            // What it gave came from a wire that is cut.
            self.known.remove(&place);
            return State::Waits;
        }
        let question = Question {
            node: Some(Settings {
                kind: node.kind.clone(),
                settings: node.settings.clone(),
                text: node.text.clone(),
                colours: node.colours.clone(),
            }),
            version: 0,
            inputs: inputs.iter().map(|(dot, passed)| (dot.clone(), passed.version)).collect(),
        };
        if let Some(known) = self.known.get(&place).filter(|known| known.question == question) {
            return known.failed.clone().map_or(State::Ready, State::Failed);
        }
        if self.running.is_none()
            && let Some(wake) = wake.take()
        {
            let asked = ask(kind, node, inputs);
            self.running = Some(Running { place, kind, question });
            self.job = Some(background::start(wake, move || (kind.run)(&asked)));
        }
        State::Working
    }

    /// Takes the answer of the node that was worked out, when it is there. It is used also when the question changed since:
    /// while a slider is dragged, the picture then follows it.
    fn take_answer(&mut self) {
        let Some(answer) = background::take(&mut self.job) else { return };
        let Some(Running { place, kind, question }) = self.running.take() else { return };
        let (things, failed) = match answer.unwrap_or_else(|| Err("Kiln made a mistake while working this out".into())) {
            Ok(things) => (things, None),
            Err(why) => (vec![], Some(why)),
        };
        let gives = kind.gives.iter().zip(things).filter_map(|(gives, thing)| Some((Dot::new(gives.key), thing?)));
        self.keep(place, question, gives.collect(), failed);
    }

    /// Remembers what something gives. What is the same as before keeps its version, so nothing after it changes.
    fn keep(&mut self, place: Place, question: Question, things: Vec<(Dot, Arc<dyn Thing>)>, failed: Option<String>) {
        let mut had = self.known.remove(&place).map(|known| known.gives).unwrap_or_default();
        let mut gives = BTreeMap::new();
        for (dot, thing) in things {
            let same = had.remove(&dot).filter(|had| Arc::ptr_eq(&had.thing, &thing) || thing.is_same(&*had.thing));
            let passed = same.unwrap_or_else(|| {
                self.last_version += 1;
                Passed { version: self.last_version, thing }
            });
            gives.insert(dot, passed);
        }
        self.known.insert(place, Known { question, gives, failed });
    }
}

/// Puts together what a node is asked, with the settings that wires set.
fn ask(kind: &'static Kind, node: &Node, inputs: Vec<(Dot, Passed)>) -> Asked {
    let mut node = node.clone();
    let mut by_dots = vec![];
    for (dot, passed) in inputs {
        match kind.setting(&dot.key) {
            Some(setting) => {
                if let Some(value) = passed.thing.plain().and_then(|plain| setting.from_wire(plain)) {
                    node.settings.insert(dot.key, value);
                }
            }
            None => by_dots.push((dot, passed.thing)),
        }
    }
    Asked { kind, node, inputs: by_dots }
}
