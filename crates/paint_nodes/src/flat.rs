//! Flat colours: the rough strokes of one picture fill the shapes that the lines of another draw. The work is done by
//! `kiln_filters::flats`; here is what the strokes say, and which dot each colour has.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::Arc;

use kiln_base::colour::rgb_hex;
use kiln_filters::flats::{BACKGROUND, Lines, NONE};
use kiln_layers::{Pixel, Pixels};
use kiln_nodes::board::Node;
use kiln_nodes::fields::{Field, Holds, Start, read_colour};
use kiln_nodes::form::{Thing, is};
use kiln_nodes::kind::{Asked, Called, Gives, GivesBy, Kind, Takes, setting, tick};
use serde_json::{Value, json};

use crate::combine::second;
use crate::forms::{PICTURE, Picture};
use crate::{GIVES_PICTURE, Made, TAKES_PICTURE, picture_in, rows_of};

type Colour = [u8; 3];

/// The keys of the dots that a colour can have to itself.
const DOTS: [&str; 32] = [
    "colour_1",
    "colour_2",
    "colour_3",
    "colour_4",
    "colour_5",
    "colour_6",
    "colour_7",
    "colour_8",
    "colour_9",
    "colour_10",
    "colour_11",
    "colour_12",
    "colour_13",
    "colour_14",
    "colour_15",
    "colour_16",
    "colour_17",
    "colour_18",
    "colour_19",
    "colour_20",
    "colour_21",
    "colour_22",
    "colour_23",
    "colour_24",
    "colour_25",
    "colour_26",
    "colour_27",
    "colour_28",
    "colour_29",
    "colour_30",
    "colour_31",
    "colour_32",
];
/// The whole picture, then a dot for each of its colours.
const GIVES: [Gives; DOTS.len() + 1] = {
    let mut all = [GIVES_PICTURE; DOTS.len() + 1];
    let mut n = 0;
    while n < DOTS.len() {
        all[n + 1] = Gives { key: DOTS[n], name: "Colour", form: PICTURE };
        n += 1;
    }
    all
};

const HINTS: &str = "hints";
const WHITE_EMPTY: &str = "white_empty";
/// The setting for the colours that the dots stand for. The node fills it in, so that a wire stays on its colour.
const INKS: &str = "inks";
const INK: &[Field] = &[
    Field { key: "colour", holds: Holds::Colour, start: Start::Needed },
    Field { key: "gone", holds: Holds::YesNo, start: Start::YesNo(false) },
];

pub(crate) const KINDS: &[Kind] = &[Kind {
    key: "flat_colours",
    name: "Flat colours",
    icon: "Bucket",
    tip: "Fills line art from a few rough strokes of colour; the first 32 colours get a wire each",
    wants: "Join line art, and strokes of colour",
    family: "",
    takes: &[Takes { name: "Lines", ..TAKES_PICTURE }, Takes { key: HINTS, name: "Colour hints", ..TAKES_PICTURE }],
    gives: &GIVES,
    gives_by: Some(GivesBy { first: |node, wired| wired.max(inks(node).len() + 1), called }),
    settings: &[
        tick(WHITE_EMPTY, "White stays empty", true),
        setting(Field { key: INKS, holds: Holds::List(&Holds::Item(INK)), start: Start::Empty }, "Colours")
            .learns(|thing| is::<Filled>(thing).map(Filled::inks)),
    ],
    run,
}];

/// Paint thinner than this is the soft rim of a stroke.
const SOLID: u8 = 200;
/// A colour is one of the strokes' from so many pixels on.
const PIXELS: usize = 12;
/// What is closer to another colour than this, the channels added up, counts as that one.
const NEAR: u16 = 40;
/// With no more than this part of the hints clear, their most common colour is the paper.
const CLEAR: f32 = 0.01;
/// How many pixels of a colour's strokes are kept to know them again.
const MARKS: usize = 256;

fn is_near(a: &Colour, b: &Colour) -> bool {
    (0..3).map(|k| u16::from(a[k].abs_diff(b[k]))).sum::<u16>() < NEAR
}

/// The colours that the dots of a node stand for, and whether each is gone from the strokes.
fn inks(node: &Node) -> Vec<(Colour, bool)> {
    // They were checked when they were set.
    let read = |ink: &Value| Some((read_colour(ink["colour"].as_str()?)?, ink["gone"] == true));
    node.settings.get(INKS).and_then(Value::as_array).into_iter().flatten().filter_map(read).collect()
}

/// A dot is called by its colour.
fn called(node: &Node, dot: usize) -> Option<Called> {
    let (colour, is_gone) = *inks(node).get(dot.checked_sub(1)?)?;
    let name = if is_gone { format!("{}, no longer scribbled", rgb_hex(colour)) } else { rgb_hex(colour) };
    Some(Called { name, colour: Some(colour), is_gone })
}

/// What a node worked out, kept until the next time: reading lines is slow, and the strokes tell what became of each colour.
struct Filled {
    /// The picture with the lines, and what was read of it.
    lines: Pixels,
    read: Arc<Lines>,
    /// The colours that the dots stand for.
    table: Vec<Colour>,
    /// The colours in the strokes, the most scribbled first.
    found: Vec<Colour>,
    marks: Marks,
}

impl Thing for Filled {}

impl Filled {
    fn inks(&self) -> Value {
        let ink = |colour| {
            if self.found.contains(colour) {
                json!({ "colour": rgb_hex(*colour) })
            } else {
                json!({ "colour": rgb_hex(*colour), "gone": true })
            }
        };
        self.table.iter().map(ink).collect()
    }
}

/// The strokes in the hints: a number for each pixel (`BACKGROUND`, `NONE`, or the place of its colour from 1).
struct Strokes {
    size: [usize; 2],
    numbers: Vec<u8>,
}

impl Strokes {
    /// Reads the hints, stretched to a picture of this size, and gives the colours of the strokes too, the most scribbled first.
    fn read(hints: &Pixels, size: [usize; 2], is_white_empty: bool) -> (Strokes, Vec<Colour>) {
        let ([w, h], [from_w, from_h]) = (size, hints.size().map(|side| side as usize));
        let rows = hints.read(hints.area());
        let solid = |n: usize| {
            let [r, g, b, there] = rows[n / w * from_h / h * from_w + n % w * from_w / w];
            (there >= SOLID).then_some([r, g, b])
        };
        let all: Vec<Option<Colour>> = (0..w * h).map(solid).collect();
        let mut counts: HashMap<Colour, usize> = HashMap::new();
        all.iter().flatten().for_each(|colour| *counts.entry(*colour).or_default() += 1);
        let mut counts: Vec<(Colour, usize)> = counts.into_iter().filter(|(_, count)| *count >= PIXELS).collect();
        counts.sort_by_key(|(colour, count)| (Reverse(*count), *colour));
        let clear = all.iter().filter(|colour| colour.is_none()).count();
        let paper = counts.first().map(|(colour, _)| *colour).filter(|_| clear as f32 <= all.len() as f32 * CLEAR);
        let is_paper = |colour: &Colour| paper.is_some_and(|paper| is_near(&paper, colour));
        let is_empty = |colour: &Colour| is_white_empty && is_near(colour, &[u8::MAX; 3]);
        let mut found: Vec<Colour> = vec![];
        for (colour, _) in counts {
            let is_new = !is_empty(&colour) && !is_paper(&colour) && !found.iter().any(|other| is_near(other, &colour));
            if is_new && found.len() + 1 < usize::from(NONE) {
                found.push(colour);
            }
        }
        let number = |colour: &Option<Colour>| match colour {
            Some(colour) if !is_paper(colour) => {
                let place = || found.iter().position(|other| is_near(other, colour)).map_or(NONE, |n| n as u8 + 1);
                if is_empty(colour) { BACKGROUND } else { place() }
            }
            _ => NONE,
        };
        (Strokes { size, numbers: all.iter().map(number).collect() }, found)
    }
}

/// Where the strokes of each dot were when its colour was last there: some of their pixels.
#[derive(Clone, Default)]
struct Marks {
    size: [usize; 2],
    at: Vec<Vec<u32>>,
}

impl Marks {
    /// The colour that most of the marks of each dot have now.
    fn now(&self, strokes: &Strokes, found: &[Colour]) -> Vec<Option<Colour>> {
        if self.size != strokes.size {
            return vec![];
        }
        let most = |marks: &Vec<u32>| {
            let mut counts = vec![0; found.len()];
            let places = marks.iter().filter_map(|at| usize::from(*strokes.numbers.get(*at as usize)?).checked_sub(1));
            places.filter(|n| *n < found.len()).for_each(|n| counts[n] += 1);
            counts.iter().position(|count| count * 2 > marks.len()).map(|n| found[n])
        };
        self.at.iter().map(most).collect()
    }

    /// The marks of the colours in `table`. One that is not there keeps those it had, so it is known when it comes back in
    /// another colour.
    fn read(&self, table: &[Colour], strokes: &Strokes, found: &[Colour]) -> Marks {
        let place = |number: &u8| usize::from(*number).checked_sub(1).filter(|n| *n < found.len());
        let mut counts = vec![0_usize; found.len()];
        strokes.numbers.iter().filter_map(place).for_each(|n| counts[n] += 1);
        let mut seen = vec![0_usize; found.len()];
        let mut marks: Vec<Vec<u32>> = vec![vec![]; found.len()];
        for (at, n) in strokes.numbers.iter().enumerate().filter_map(|(at, number)| Some((at, place(number)?))) {
            if seen[n].is_multiple_of(counts[n].div_ceil(MARKS)) {
                marks[n].push(at as u32);
            }
            seen[n] += 1;
        }
        let had = |n: usize| self.at.get(n).filter(|_| self.size == strokes.size).cloned().unwrap_or_default();
        let of = |(n, colour)| found.iter().position(|other| other == colour).map_or_else(|| had(n), |n| marks[n].clone());
        Marks { size: strokes.size, at: table.iter().enumerate().map(of).collect() }
    }
}

/// `old` with each colour that was changed in place: the marks of its strokes have another one `now`.
fn changed(old: &[Colour], now: &[Option<Colour>], found: &[Colour], is_wired: impl Fn(usize) -> bool) -> Vec<Colour> {
    let all = 0..old.len();
    let other = |n: usize| now.get(n).copied().flatten().filter(|colour| *colour != old[n]);
    // While a colour is still there it is only painted over in part, unless another dot has become it.
    let is_taken = |n: usize| all.clone().any(|m| m != n && other(m) == Some(old[n]));
    let goes: Vec<Option<Colour>> = all.clone().map(|n| other(n).filter(|_| !found.contains(&old[n]) || is_taken(n))).collect();
    // Two that are one colour now: a dot with a wire has it, then the one that had it before.
    let first = |colour: Colour| {
        let has = all.clone().filter(|m| goes[*m].unwrap_or(old[*m]) == colour);
        has.max_by_key(|m| (is_wired(*m), goes[*m].is_none(), Reverse(*m)))
    };
    let own = |n: usize| Some(goes[n].unwrap_or(old[n])).filter(|colour| first(*colour) == Some(n));
    let mut table: Vec<Option<Colour>> = all.clone().map(own).collect();
    // The others wait with a colour nobody has, their own if they can, so no two dots are ever the same one.
    for n in all.filter(|n| table[*n].is_none()).collect::<Vec<_>>() {
        let free = std::iter::once(&old[n]).chain(old);
        table[n] = free.copied().find(|colour| !table.contains(&Some(*colour)));
    }
    table.into_iter().zip(old).map(|(colour, old)| colour.unwrap_or(*old)).collect()
}

/// Which colour each dot stands for, so that a wire stays on its colour: `old` as it was, `had` the colours of the last answer,
/// `found` those of this one and `now` what the strokes of each dot have become ([`Marks::now`]).
fn dots_for(old: &[Colour], had: &[Colour], found: &[Colour], now: &[Option<Colour>], is_wired: impl Fn(usize) -> bool) -> Vec<Colour> {
    let mut table = changed(old, now, found, &is_wired);
    let mut new: Vec<Colour> = found.iter().filter(|colour| !table.contains(colour)).copied().collect();
    // A colour that moved a little is the same one.
    new.retain(|colour| match table.iter_mut().find(|own| !found.contains(own) && is_near(own, colour)) {
        Some(own) => {
            *own = *colour;
            false
        }
        None => true,
    });
    // One colour gone and one come at once is that colour changed.
    let gone: Vec<usize> = (0..table.len()).filter(|n| had.contains(&table[*n]) && !found.contains(&table[*n])).collect();
    if let ([n], [colour]) = (&gone[..], &new[..]) {
        table[*n] = *colour;
        new.clear();
    }
    for colour in new {
        match (0..table.len()).find(|n| !found.contains(&table[*n]) && !is_wired(*n)) {
            Some(n) => table[n] = colour,
            None if table.len() < DOTS.len() => table.push(colour),
            None => {}
        }
    }
    while table.last().is_some_and(|colour| !found.contains(colour) && !is_wired(table.len() - 1)) {
        table.pop();
    }
    table
}

/// Gives the flat colours that go under the lines, and each of them by itself.
fn run(asked: &Asked) -> Made {
    let (Some(lines), Some(hints)) = (picture_in(asked), second(asked, HINTS)) else { return Ok(vec![None]) };
    let last = asked.last.as_deref().and_then(is::<Filled>);
    let read = match last.filter(|last| last.lines == *lines) {
        Some(last) => last.read.clone(),
        None => Arc::new(Lines::read(&rows_of(lines), &|| false).ok_or("There is nothing in the picture with the lines")?),
    };
    let size = lines.size();
    let (strokes, found) = Strokes::read(hints, size.map(|side| side as usize), asked.is_ticked(WHITE_EMPTY));
    let numbers = read.colour(&strokes.numbers, &|| false).unwrap_or_default();
    let solid = |[r, g, b]: Colour| [r, g, b, u8::MAX];
    let colour = |number: &u8| usize::from(*number).checked_sub(1).and_then(|n| found.get(n)).map_or([0; 4], |colour| solid(*colour));
    let rows: Vec<Pixel> = numbers.iter().map(colour).collect();
    let flat = Pixels::from_rows(size, &rows).ok_or("It made a picture of another size")?;

    let old: Vec<Colour> = inks(&asked.node).into_iter().map(|(colour, _)| colour).collect();
    let is_wired = |n: usize| asked.taken.iter().any(|key| key == DOTS[n]);
    let none = Marks::default();
    let (had, marks) = last.map_or((&[][..], &none), |last| (&last.found[..], &last.marks));
    let table = dots_for(&old, had, &found, &marks.now(&strokes, &found), is_wired);
    let marks = marks.read(&table, &strokes, &found);
    let only = |colour: &Colour| {
        let own = solid(*colour);
        Some(Arc::new(Picture(flat.map(|pixel| if pixel == own { own } else { [0; 4] }))) as Arc<dyn Thing>)
    };
    let parts: Vec<_> = (0..DOTS.len()).map(|n| table.get(n).and_then(only)).collect();
    let filled = Filled { lines: lines.clone(), read, table, found, marks };
    let shown: Arc<dyn Thing> = Arc::new(filled);
    Ok([Some(Arc::new(Picture(flat)) as Arc<dyn Thing>)].into_iter().chain(parts).chain([Some(shown)]).collect())
}
