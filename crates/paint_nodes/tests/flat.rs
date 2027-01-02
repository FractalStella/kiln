//! Flat colours: what rough strokes fill, and that a wire stays on its colour however the strokes change.

mod common;

use std::sync::Arc;

use common::{CLEAR, WHITE, given};
use kiln_layers::{Pixel, Pixels};
use kiln_nodes::board::Node;
use kiln_nodes::form::{Thing, is};
use kiln_nodes::kind::{Asked, Called, Kind};
use kiln_paint_nodes::forms::Picture;
use kiln_paint_nodes::kinds;

const SIDE: usize = 160;
type Colour = [u8; 3];
const RED: Colour = [200, 40, 40];
const BLUE: Colour = [20, 40, 240];
const GREEN: Colour = [20, 200, 40];
const PINK: Colour = [255, 0, 200];
const GOLD: Colour = [250, 200, 0];
const PAPER: Colour = [255; 3];

fn drawn(pixel: impl Fn(usize, usize) -> Pixel) -> Pixels {
    let rows: Vec<Pixel> = (0..SIDE * SIDE).map(|n| pixel(n % SIDE, n / SIDE)).collect();
    Pixels::from_rows([SIDE as u32; 2], &rows).unwrap()
}

/// A box from 40 to 120 with lines of four pixels.
fn lines() -> Pixels {
    let is_edge = |v: usize| (40..44).contains(&v) || (116..120).contains(&v);
    let is_in = |v: usize| (40..120).contains(&v);
    drawn(|x, y| if (is_edge(x) && is_in(y)) || (is_edge(y) && is_in(x)) { [0, 0, 0, 255] } else { WHITE })
}

/// A stroke across the middle of the box, on something else.
fn stroke(colour: Pixel, beside: Pixel) -> Pixels {
    drawn(|x, y| if (60..100).contains(&x) && (76..84).contains(&y) { colour } else { beside })
}

/// Strokes side by side on nothing.
fn strokes(colours: &[Colour]) -> Pixels {
    drawn(|x, y| match colours.get(x / 40) {
        Some([r, g, b]) if (10..30).contains(&(x % 40)) && (76..84).contains(&y) => [*r, *g, *b, 255],
        _ => CLEAR,
    })
}

/// A node that is asked again and again, as on a board.
struct Flats {
    kind: &'static Kind,
    node: Node,
    /// The dots that wires leave from.
    taken: Vec<String>,
    last: Option<Arc<dyn Thing>>,
}

impl Flats {
    fn new() -> Flats {
        let kind = kinds().get("flat_colours").unwrap();
        Flats { kind, node: Node { kind: kind.key.into(), ..Node::default() }, taken: vec![], last: None }
    }
    fn ask(&mut self, hints: Pixels) -> Vec<Option<Arc<dyn Thing>>> {
        let inputs = vec![given("picture", lines()), given("hints", hints)];
        let asked = Asked { taken: self.taken.clone(), last: self.last.clone(), ..Asked::new(self.kind, self.node.clone(), inputs) };
        let mut made = (self.kind.run)(&asked).unwrap();
        self.last = made.pop().unwrap();
        let inks = self.kind.setting("inks").unwrap().learns.unwrap();
        self.node.settings.insert("inks".into(), inks(&**self.last.as_ref().unwrap()).unwrap());
        made
    }
    /// What its dots are called, but for the one with all of it.
    fn dots(&self) -> Vec<Called> {
        let gives = self.kind.gives_of(&self.node, |key| self.taken.iter().any(|taken| taken == key));
        gives[1..].iter().map(|gives| self.kind.called(&self.node, gives.key).unwrap()).collect()
    }
    fn colours(&self) -> Vec<Colour> {
        self.dots().into_iter().filter_map(|dot| dot.colour).collect()
    }
    fn wire(&mut self, dots: &[usize]) {
        self.taken = dots.iter().map(|n| self.kind.gives[*n].key.into()).collect();
    }
}

fn picture(made: &Option<Arc<dyn Thing>>) -> &Pixels {
    &made.as_deref().and_then(is::<Picture>).expect("a picture").0
}

#[test]
fn a_stroke_fills_its_shape_on_clear_and_on_white_hints() {
    for paper in [CLEAR, WHITE] {
        let mut flats = Flats::new();
        let made = flats.ask(stroke([200, 40, 40, 255], paper));
        for made in &made[..2] {
            assert_eq!(picture(made).get([80, 60]), [200, 40, 40, 255], "in the box");
            assert_eq!(picture(made).get([10, 10]), CLEAR, "beside it");
        }
        assert!(made[2].is_none());
        assert_eq!(flats.dots(), [Called { name: "#c82828".into(), colour: Some(RED), is_gone: false }]);
    }
}

#[test]
fn white_strokes_keep_a_place_empty_or_fill_it() {
    let mut flats = Flats::new();
    let made = flats.ask(stroke(WHITE, CLEAR));
    assert_eq!((picture(&made[0]).get([80, 60]), flats.colours()), (CLEAR, vec![]));
    flats.node.settings.insert("white_empty".into(), false.into());
    let made = flats.ask(stroke(WHITE, CLEAR));
    assert_eq!((picture(&made[0]).get([80, 60]), flats.colours()), (WHITE, vec![PAPER]));
}

#[test]
fn each_colour_has_a_picture_of_its_own() {
    let mut flats = Flats::new();
    let made = flats.ask(strokes(&[RED, BLUE, GREEN]));
    let colours = flats.colours();
    assert_eq!(colours.len(), 3);
    for (made, [r, g, b]) in made[1..].iter().zip(colours) {
        let own = picture(made);
        assert!(own.read(own.area()).iter().all(|pixel| [CLEAR, [r, g, b, 255]].contains(pixel)));
    }
}

/// The colour of each dot after all of these strokes, each dot with a wire from the first time on.
#[track_caller]
fn check(rounds: &[[Colour; 3]], why: &str) {
    let mut flats = Flats::new();
    flats.ask(strokes(&rounds[0]));
    let first = flats.colours();
    flats.wire(&[1, 2, 3]);
    for round in &rounds[1..] {
        flats.ask(strokes(round));
    }
    let now = flats.colours();
    assert_eq!(now.len(), 3, "{why}: no dot more");
    let last = rounds.last().unwrap();
    for (was, right) in rounds[0].iter().zip(last) {
        let dot = first.iter().position(|colour| colour == was).unwrap();
        assert_eq!(now[dot], *right, "{why}");
    }
}

#[test]
fn a_changed_colour_is_known_by_where_its_strokes_are() {
    let first = [RED, BLUE, GREEN];
    check(&[first, [BLUE, RED, GREEN], first], "there and back");
    check(&[first, [PINK, GOLD, GREEN]], "two at once");
    check(&[first, [BLUE, GREEN, RED]], "swapped among themselves");
    check(&[first, [PAPER, BLUE, GREEN], [PINK, BLUE, GREEN]], "by way of white");
    check(&[first, [BLUE, BLUE, GREEN], [PINK, BLUE, GREEN]], "by way of another");
}

#[test]
fn a_dot_with_a_wire_waits_for_its_colour_and_one_without_goes() {
    let mut flats = Flats::new();
    flats.ask(strokes(&[RED, BLUE]));
    let red = flats.colours().iter().position(|colour| *colour == RED).unwrap() + 1;
    flats.wire(&[red]);
    let made = flats.ask(strokes(&[PAPER, BLUE]));
    let dot = flats.dots()[red - 1].clone();
    assert_eq!((dot.name.as_str(), dot.is_gone), ("#c82828", true));
    let empty = picture(&made[red]);
    assert!(empty.read(empty.area()).iter().all(|pixel| *pixel == CLEAR));
    flats.ask(strokes(&[RED, BLUE]));
    assert!(!flats.dots()[red - 1].is_gone, "it comes back to the same dot");
    flats.wire(&[]);
    flats.ask(strokes(&[PAPER, BLUE]));
    assert_eq!(flats.colours().last(), Some(&BLUE));
}

/// Two people can add colours at once, so a file can have more of them than there are dots.
#[test]
fn more_colours_than_dots_are_left_out() {
    let mut flats = Flats::new();
    let many: serde_json::Value = (0..40).map(|n| serde_json::json!({ "colour": format!("#{:02x}0000", n * 6) })).collect();
    flats.node.settings.insert("inks".into(), many);
    flats.wire(&[1, 32]);
    flats.ask(strokes(&[GREEN, BLUE]));
    assert!(flats.colours().len() <= 32);
}

#[test]
fn a_recoloured_stroke_keeps_its_dot_without_a_wire_too() {
    let mut flats = Flats::new();
    flats.ask(strokes(&[RED, BLUE]));
    let was = flats.colours();
    flats.ask(strokes(&[GREEN, BLUE]));
    let right: Vec<Colour> = was.into_iter().map(|colour| if colour == RED { GREEN } else { colour }).collect();
    assert_eq!(flats.colours(), right);
}
