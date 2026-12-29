//! The way of the ball over time: its keys, and the timeline and the graph that change them.
use egui::{Color32, Pos2, Ui, pos2};
use kiln_controls::menu::{self, Item};
use kiln_controls::{Button, message, tip};
use kiln_look::Icon;
use kiln_look::colours::{GROUP_1, GROUP_4, TEXT_MUTED};
use kiln_look::sizes::{ROW, gap};
use kiln_panels::bar::Strip;
use kiln_work::Timeline;
use kiln_work::time::{self, Act, Clip, Dot, Graph, Key, Line, Moved, On, PlayKeys, Row, Setup, Shape, in_line};
use std::collections::BTreeSet;

/// Why nothing can be changed.
const LOCKED: &str = "The timeline is locked";
const NAMES: [&str; 2] = ["Across", "Down"];
const INKS: [Color32; 2] = [GROUP_1, GROUP_4];

/// A key: a value at a time, and the seconds and value to its two handles.
#[derive(Clone, PartialEq, Debug)]
struct Point {
    id: u32,
    time: f32,
    value: f32,
    before: [f32; 2],
    after: [f32; 2],
    /// The value stays until the next key.
    holds: bool,
}

/// Where the ball is, over time.
#[derive(Clone, PartialEq, Debug)]
pub struct Keys {
    pub length: f32,
    fps: f32,
    looped: bool,
    /// Those of each of `NAMES`, in the order of time.
    ways: [Vec<Point>; 2],
}

impl Keys {
    pub fn start() -> Self {
        let mut id = 0;
        let mut way = |points: &[(f32, f32)]| {
            let point = |(time, value): &(f32, f32)| {
                id += 1;
                Point { id, time: *time, value: *value, before: [-0.2, 0.0], after: [0.2, 0.0], holds: false }
            };
            points.iter().map(point).collect::<Vec<_>>()
        };
        let ways =
            [way(&[(0.0, 40.0), (1.0, 280.0), (2.0, 40.0)]), way(&[(0.0, 150.0), (0.5, 30.0), (1.0, 150.0), (1.5, 30.0), (2.0, 150.0)])];
        Keys { length: 2.0, fps: 24.0, looped: true, ways }
    }
    /// Where the ball is at a time.
    pub fn ball(&self, time: f32) -> Pos2 {
        let [x, y] = [0, 1].map(|way| value_at(&self.ways[way], time).unwrap_or(0.0));
        pos2(x, y)
    }
    fn points(&mut self) -> impl Iterator<Item = &mut Point> {
        self.ways.iter_mut().flatten()
    }
}

/// The value of a way at a time, bent by the slopes of the handles.
fn value_at(points: &[Point], time: f32) -> Option<f32> {
    let n = points.iter().position(|p| p.time > time).unwrap_or(points.len());
    let (Some(a), Some(b)) = (n.checked_sub(1).map(|n| &points[n]), points.get(n)) else {
        return points.get(n.min(points.len().checked_sub(1)?)).map(|p| p.value);
    };
    if a.holds {
        return Some(a.value);
    }
    let long = (b.time - a.time).max(1e-6);
    let t = (time - a.time) / long;
    let slope = |[seconds, value]: [f32; 2]| if seconds.abs() < 1e-4 { 0.0 } else { value / seconds * long };
    let (t2, t3) = (t * t, t * t * t);
    let ends = (2.0 * t3 - 3.0 * t2 + 1.0) * a.value + (3.0 * t2 - 2.0 * t3) * b.value;
    Some(ends + (t3 - 2.0 * t2 + t) * slope(a.after) + (t3 - t2) * slope(b.before))
}

/// How the ball is looked at.
pub struct Clock {
    pub time: f32,
    playing: bool,
    timeline: Timeline,
    graph: Graph<u32>,
    chosen: BTreeSet<u32>,
    folded: bool,
    shows_graph: bool,
    locked: bool,
}

impl Default for Clock {
    fn default() -> Self {
        Clock {
            time: 0.4,
            playing: false,
            timeline: Timeline::new(),
            graph: Graph::new(),
            chosen: BTreeSet::new(),
            folded: false,
            shows_graph: true,
            locked: false,
        }
    }
}

impl Clock {
    /// Goes on while it plays.
    pub fn run(&mut self, ui: &Ui, keys: &Keys) {
        self.time = self.time.min(keys.length);
        if self.playing {
            self.time += ui.input(|i| i.stable_dt.min(0.1));
            if self.time >= keys.length {
                self.playing = keys.looped;
                self.time = if keys.looped { self.time % keys.length } else { keys.length };
            }
            ui.ctx().request_repaint();
        }
    }

    /// The bar, the timeline and the graph. The name of the change, when there was one.
    pub fn show(&mut self, ui: &mut Ui, keys: &mut Keys) -> Option<&'static str> {
        let before = keys.clone();
        let mut name = self.bar(ui, keys);
        let mut acts = vec![];
        let rows = self.rows();
        let clock = &*self;
        let lanes: Vec<Key<u32>> =
            keys.ways.iter().enumerate().flat_map(|(way, points)| points.iter().map(move |p| clock.key(way, p))).collect();
        // The lanes keep three rows, the graph gets the rest.
        let room = ui.available_height() - 5.0 * ROW;
        let foot = if self.shows_graph { room.max(60.0) } else { 0.0 };
        let locked = self.locked.then_some(LOCKED);
        let setup = Setup { length: keys.length, fps: keys.fps, time: self.time, pinned: 1, foot, locked };
        let out = self.timeline.show(ui, "Timeline of the ball", &setup, &rows, &lanes);
        if self.shows_graph {
            let lines: Vec<Line<u32>> = keys.ways.iter().enumerate().map(|(way, points)| self.line(way, points)).collect();
            let (resp, more) = self.graph.show(ui, "Graph of the ball", &mut self.timeline, &out, self.time, &lines);
            drop(lines);
            self.menu(&resp, keys);
            for act in &more {
                if let Act::Move { time, .. } = act {
                    self.graph.moved(*time);
                }
            }
            acts.extend(more);
        }
        self.menu(&out.resp, keys);
        for act in out.acts {
            if let Act::Move { time, .. } = act {
                self.timeline.moved(time);
            }
            acts.push(act);
        }
        for act in acts {
            name = self.act(act, keys).or(name);
        }
        (*keys != before).then_some(name.unwrap_or("Change keys"))
    }

    /// A key on its lane, or on that of the ball while the lanes are folded.
    fn key(&self, way: usize, p: &Point) -> Key<u32> {
        let on = if self.chosen.contains(&p.id) { On::All } else { On::No };
        let (shape, note) = if p.holds { (Shape::Square, "Holds") } else { (Shape::Diamond, "") };
        Key { row: if self.folded { 0 } else { way + 1 }, time: p.time, id: p.id, shape, on, note: note.into() }
    }

    fn rows(&self) -> Vec<Row> {
        let mut rows = vec![Row { name: "Ball".into(), open: Some(!self.folded), ..Default::default() }];
        if !self.folded {
            rows.extend(NAMES.map(|name| Row { name: name.into(), indent: 1, ..Default::default() }));
        }
        rows
    }

    fn line<'a>(&self, way: usize, points: &'a [Point]) -> Line<'a, u32> {
        let dot = |p: &Point| {
            let curves = !p.holds;
            let handles = [curves.then_some(p.before), curves.then_some(p.after)];
            Dot { id: p.id, time: p.time, value: p.value, selected: self.chosen.contains(&p.id), before: handles[0], after: handles[1] }
        };
        Line {
            name: NAMES[way].into(),
            colour: INKS[way],
            value: Box::new(move |time| value_at(points, time)),
            keys: points.iter().map(dot).collect(),
        }
    }

    /// What stands above the timeline. The name of the change, when there was one.
    fn bar(&mut self, ui: &mut Ui, keys: &mut Keys) -> Option<&'static str> {
        let mut name = None;
        Strip::top("clock").padded().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = gap::S;
                let mut times: Vec<f32> = keys.ways.iter().flatten().map(|p| p.time).collect();
                times.sort_by(f32::total_cmp);
                let names = PlayKeys::default();
                let locked = self.locked.then_some(LOCKED);
                let mut moved: Moved = time::play_buttons(ui, &mut self.time, self.playing, (keys.length, keys.fps), Some(&times), &names);
                let clip = Clip { length: &mut keys.length, fps: &mut keys.fps, looped: &mut keys.looped };
                let short = ui.max_rect().width() < 500.0;
                moved =
                    moved.and(tip::group_on_if(ui, !self.locked, LOCKED, |ui| time::clip_fields(ui, &mut self.time, clip, locked, short)));
                self.playing ^= moved.play;
                name = moved.clip.then_some("Change the clip");
                let keyed = keys.points().any(|p| (p.time - self.time).abs() < 1e-3);
                let set = if keyed { "Delete the keys" } else { "Set a key" };
                if tip::group_on_if(ui, !self.locked, LOCKED, |ui| time::key_button(ui, keyed, set)).clicked() {
                    name = Some(self.flip_keys(keys, keyed));
                }
                Button::icon(Icon::Curve, "Show the graph").switches(&mut self.shows_graph).show(ui);
                Button::icon(Icon::Lock, "Lock the timeline").switches(&mut self.locked).show(ui);
                if Button::icon(Icon::Fit, "Fit the values").on_if(self.shows_graph).why_off("The graph is hidden").show(ui).clicked() {
                    self.graph.fit();
                }
                time::zoom_slider(ui, &mut self.timeline.view);
            })
        });
        name
    }

    /// Sets a key for both ways at the playhead, or takes away those that are there.
    fn flip_keys(&mut self, keys: &mut Keys, keyed: bool) -> &'static str {
        let mut id = keys.points().map(|p| p.id).max().unwrap_or(0);
        for way in &mut keys.ways {
            if keyed {
                way.retain(|p| (p.time - self.time).abs() >= 1e-3);
            } else if let Some(value) = value_at(way, self.time) {
                id += 1;
                way.push(Point { id, time: self.time, value, before: [-0.1, 0.0], after: [0.1, 0.0], holds: false });
                way.sort_by(|a, b| a.time.total_cmp(&b.time));
            }
        }
        if keyed { "Delete keys" } else { "Set a key" }
    }

    /// The menu of a right click on a key.
    fn menu(&mut self, resp: &egui::Response, keys: &mut Keys) {
        let chosen = &mut self.chosen;
        menu::right_click(resp, |ui| {
            if chosen.is_empty() {
                message::note(ui, TEXT_MUTED, "Click a key first");
                return;
            }
            let mut holds = keys.points().any(|p| chosen.contains(&p.id) && p.holds);
            if Item::tick(&mut holds, "Holds its value").show(ui).changed() {
                keys.points().filter(|p| chosen.contains(&p.id)).for_each(|p| p.holds = holds);
            }
            if Item::new("Delete keys").icon(Icon::Delete).show(ui).clicked() {
                keys.ways.iter_mut().for_each(|way| way.retain(|p| !chosen.contains(&p.id)));
                chosen.clear();
            }
        });
    }

    fn choose(&mut self, id: u32, add: bool) {
        if !add {
            self.chosen = [id].into();
        } else if !self.chosen.remove(&id) {
            self.chosen.insert(id);
        }
    }

    /// Does what the user did. The name of the change, when it is one.
    fn act(&mut self, act: Act<u32>, keys: &mut Keys) -> Option<&'static str> {
        match act {
            Act::Time(time) => (self.time, self.playing) = (time, false),
            Act::Click { key, add } => self.choose(key, add),
            Act::Grab { key, .. } | Act::Menu(key) if self.chosen.contains(&key) => {}
            Act::Grab { key, add } => self.choose(key, add),
            Act::Menu(key) => self.choose(key, false),
            Act::Move { time, value } => {
                let length = keys.length;
                for p in keys.points().filter(|p| self.chosen.contains(&p.id)) {
                    (p.time, p.value) = ((p.time + time).clamp(0.0, length), p.value + value);
                }
                keys.ways.iter_mut().for_each(|way| way.sort_by(|a, b| a.time.total_cmp(&b.time)));
                return Some("Move keys");
            }
            Act::Handle { key, after, to, alone } => {
                for p in keys.points().filter(|p| p.id == key) {
                    let (this, other) = if after { (&mut p.after, &mut p.before) } else { (&mut p.before, &mut p.after) };
                    *this = to;
                    if !alone {
                        *other = in_line(to, *other);
                    }
                }
                return Some("Move a handle");
            }
            Act::Box { keys: covered, add } => {
                if !add {
                    self.chosen.clear();
                }
                self.chosen.extend(covered);
            }
            Act::Empty { add } => {
                if !add {
                    self.chosen.clear();
                }
            }
            Act::Row { row, .. } => {
                let ways = if row == 0 { &keys.ways[..] } else { &keys.ways[row - 1..row] };
                self.chosen = ways.iter().flatten().map(|p| p.id).collect();
            }
            Act::Fold(_) => self.folded = !self.folded,
            Act::Length(length) => {
                keys.length = length;
                return Some("Change the clip");
            }
            Act::Drop | Act::LengthDone | Act::Locked => {}
        }
        None
    }
}
