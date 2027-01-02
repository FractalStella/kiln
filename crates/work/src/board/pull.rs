//! A wire in the hand: pulled out of a dot, or taken off the one it went to.
use super::add::Adding;
use super::laid::{LaidDot, Owner};
use super::view::{BoardView, Frame};
use super::{Desk, Thing, colour, wire};
use egui::{Align2, Color32, FontId, Key, Modifiers, Pos2, Rect, Ui, vec2};
use kiln_look::colours::{ACCENT, BAR, TEXT, TEXT_MUTED, WARNING};
use kiln_look::sizes::{BORDER, ROUND, gap, text};
use kiln_nodes::board::Place;
use kiln_nodes::form::Form;
use kiln_nodes::wires::{Dot, From, Refused, To, Wire};
use kiln_undo::Step;
use std::collections::{BTreeMap, BTreeSet};

/// How near the pointer has to be to a dot, on screen.
const NEAR: f32 = 18.0;
/// How wide a wire in the hand is.
const WIDTH: f32 = 2.5;

/// What the user reads when a wire would go round in a circle and a canvas can show what it brings all the same.
const GUIDE: &str = "Only to look at, as it would go round in a circle. In no export";

/// The end of a wire that stays where it is.
#[derive(Clone, Debug)]
pub(super) enum End {
    /// It comes from here, and looks for a place to go.
    Out(From),
    In(To),
}

impl End {
    pub fn place(&self) -> Place {
        match self {
            End::Out(from) => from.place,
            End::In(to) => to.place,
        }
    }
    fn dot(&self) -> &Dot {
        match self {
            End::Out(from) => &from.dot,
            End::In(to) => &to.dot,
        }
    }
    fn is_out(&self) -> bool {
        matches!(self, End::Out(_))
    }
    /// The wire between this end and a dot on the other side.
    fn wire(&self, place: Place, dot: Dot) -> Wire {
        match self {
            End::Out(from) => Wire { from: from.clone(), to: To { place, dot }, is_guide: false },
            End::In(to) => Wire { from: From { place, dot }, to: to.clone(), is_guide: false },
        }
    }
}

/// What the loose end is over.
enum Over {
    Nothing,
    /// The thing that the wire comes from.
    Own,
    Dot {
        at: Pos2,
        wire: Box<Wire>,
        /// It would feed itself, so it is only to look at there.
        is_guide: bool,
        /// Why it cannot go there.
        refused: Option<Box<Refused>>,
    },
}

pub(super) struct Pull {
    end: End,
    /// What a wire brings, when it is known.
    form: Option<Form>,
    /// The wire that was taken off its dot. It is gone when it is let go over nothing.
    pub taken: Option<Wire>,
    /// What would feed itself through this wire.
    circle: BTreeSet<Place>,
    /// Which dots fit, as far as they were asked for.
    fits: BTreeMap<(Place, Dot), bool>,
    over: Over,
}

impl Pull {
    /// Begins at a dot. A wire that goes in there is taken along by that end.
    pub fn begin(desk: &mut Desk, frame: &Frame, dot: &LaidDot) -> Pull {
        let wires = &frame.laid.wires;
        let taken = frame.laid.wire_into(dot.place, &dot.dot).filter(|_| !dot.out).cloned();
        let end = match &taken {
            Some(wire) => End::Out(wire.from.clone()),
            None if dot.out => End::Out(From { place: dot.place, dot: dot.dot.clone() }),
            None => End::In(To { place: dot.place, dot: dot.dot.clone() }),
        };
        let form = if let End::Out(from) = &end { desk.whole().form(from) } else { None };
        // All that comes before the one end, or after the other.
        let (mut circle, mut open) = (BTreeSet::new(), vec![end.place()]);
        while let Some(place) = open.pop() {
            if !circle.insert(place) {
                continue;
            }
            open.extend(wires.iter().filter_map(|wire| match end.is_out() {
                true => (wire.to.place == place).then_some(wire.from.place),
                false => (wire.from.place == place).then_some(wire.to.place),
            }));
        }
        Pull { end, form, taken, circle, fits: BTreeMap::new(), over: Over::Nothing }
    }
    pub fn place(&self) -> Place {
        self.end.place()
    }
    /// Whether the wire can go to this dot. None for one on the same side, which is not asked.
    pub fn fits(&mut self, desk: &mut Desk, dot: &LaidDot) -> Option<bool> {
        if dot.out == self.end.is_out() {
            return None;
        }
        let (end, form, is_loop) = (&self.end, self.form, self.circle.contains(&dot.place));
        let fits = self.fits.entry((dot.place, dot.dot.clone())).or_insert_with(|| {
            let (whole, wire) = (desk.whole(), end.wire(dot.place, dot.dot.clone()));
            form.or_else(|| whole.form(&wire.from))
                .is_some_and(|form| whole.fits(&form, &wire.to) && (!is_loop || whole.takes_guide(&form, &wire.from, &wire.to)))
        });
        Some(*fits)
    }
}

impl BoardView {
    /// Finds the dot that the loose end would go to.
    pub(super) fn aim_pull(&mut self, ui: &Ui, desk: &mut Desk, frame: &Frame) {
        let Some(mut pull) = self.pull.take() else { return };
        pull.over = Over::Nothing;
        if let Some(at) = ui.input(|i| i.pointer.latest_pos()).filter(|at| frame.area.contains(*at)) {
            pull.over = over(&mut pull, desk, frame, at);
        }
        self.pull = Some(pull);
    }

    /// The wire in the hand, and why it cannot go where it is.
    pub(super) fn draw_pull(&self, ui: &Ui, frame: &Frame) {
        let Some(pull) = &self.pull else { return };
        let Some(pointer) = ui.input(|i| i.pointer.latest_pos()) else { return };
        let Some(start) = frame.laid.dot(pull.end.place(), pull.end.dot(), pull.end.is_out()) else { return };
        let ink = pull.form.map_or(ACCENT, |form| colour(form.colour));
        let (end, ink, words) = match &pull.over {
            Over::Dot { at, refused: None, is_guide, .. } => (*at, ink, is_guide.then(|| (GUIDE.to_string(), TEXT_MUTED))),
            Over::Dot { refused: Some(why), .. } => (pointer, WARNING, Some((why.to_string(), WARNING))),
            _ => (pointer, ink, None),
        };
        let (a, b) = if pull.end.is_out() { (start, end) } else { (end, start) };
        ui.painter().add(wire::shape(a, b, WIDTH, ink));
        if let Some((words, round)) = words {
            label(ui, frame.area, pointer, &words, round);
        }
    }

    /// Joins the wire where it is let go. Over nothing, one that was pulled out asks what to add there, and one that was
    /// taken off its dot is gone. Esc puts it back.
    pub(super) fn pull_wire(&mut self, ui: &Ui, desk: &mut Desk, frame: &Frame) {
        if self.pull.is_none() {
            return;
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.pull = None;
            return;
        }
        if ui.input(|i| i.pointer.primary_down()) {
            return;
        }
        let Some(pull) = self.pull.take() else { return };
        let pointer = ui.input(|i| i.pointer.latest_pos()).filter(|at| frame.area.contains(*at));
        match (pull.over, pull.taken) {
            (Over::Dot { refused: Some(why), .. }, _) => self.refuse(ui, &why),
            (Over::Dot { wire, .. }, taken) if taken.as_ref().is_some_and(|taken| is_same(taken, &wire)) => {}
            (Over::Dot { wire, .. }, taken) => match desk.whole().join(wire.from, wire.to) {
                Ok(mut change) => match taken.map(|old| desk.whole().take_out(&old.to)) {
                    None => self.did("Join wire", change),
                    Some(Ok(cut)) => {
                        change.and(cut);
                        self.did("Move wire", change);
                    }
                    Some(Err(why)) => {
                        change.undo(&mut desk.whole());
                        self.refuse(ui, &why);
                    }
                },
                Err(why) => self.refuse(ui, &why),
            },
            (Over::Nothing, Some(wire)) => {
                let cut = desk.whole().take_out(&wire.to);
                self.did_cut(ui, cut);
            }
            (Over::Nothing, None) => {
                if let Some(at) = pointer {
                    self.adding = Some(Adding::at(at, &frame.view).joined(pull.end));
                }
            }
            (Over::Own, _) => {}
        }
    }
}

/// Whether both join the same dots.
fn is_same(a: &Wire, b: &Wire) -> bool {
    (&a.from, &a.to) == (&b.from, &b.to)
}

/// What the loose end is over: the nearest dot, or the first that fits of the thing there.
fn over(pull: &mut Pull, desk: &mut Desk, frame: &Frame, at: Pos2) -> Over {
    let laid = &frame.laid;
    let is_out = pull.end.is_out();
    let own = pull.end.place();
    let goes_to = |dot: &LaidDot, pull: &Pull, desk: &mut Desk| {
        let wire = pull.end.wire(dot.place, dot.dot.clone());
        // The place where it was is always right.
        let (is_back, whole) = (pull.taken.as_ref().is_some_and(|taken| is_same(taken, &wire)), desk.whole());
        let refused = if is_back { None } else { whole.refuses(&wire.from, &wire.to) };
        let is_guide = !is_back && refused.is_none() && whole.would_loop(&wire.from, &wire.to);
        Over::Dot { at: dot.at, wire: Box::new(wire), is_guide, refused: refused.map(Box::new) }
    };
    let near = laid.dots.iter().filter(|dot| dot.out != is_out && dot.place != own && dot.at.distance(at) < NEAR);
    if let Some(dot) = near.min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at))) {
        return goes_to(dot, pull, desk);
    }
    let owner = match laid.thing_at(at) {
        Some(Thing::Item(place)) if place == own => return Over::Own,
        Some(Thing::Item(place)) => Owner::Item(place),
        Some(Thing::Group(document, id)) => Owner::Box((document, id)),
        None => return Over::Nothing,
    };
    let dots = || laid.dots_of(owner).filter(|dot| dot.out != is_out);
    let was_there = dots().find(|dot| pull.taken.as_ref().is_some_and(|wire| wire.to.place == dot.place && wire.to.dot == dot.dot));
    let free = || dots().filter(|dot| !dot.wired);
    let found = was_there.or_else(|| free().find(|dot| pull.fits(desk, dot) == Some(true)));
    // None fits: the first one says why.
    match found.or_else(|| free().next()).or_else(|| dots().next()) {
        Some(dot) => goes_to(dot, pull, desk),
        // Nothing to join there at all.
        None => {
            let wire = pull.end.wire(own, Dot::new(""));
            let refused = pull.form.map(|form| Refused::DoesNotFit { brings: form.name, fits: vec![] });
            Over::Dot { at, wire: Box::new(wire), is_guide: false, refused: Some(Box::new(refused.unwrap_or(Refused::NothingComes))) }
        }
    }
}

/// Words beside the pointer.
fn label(ui: &Ui, area: Rect, pointer: Pos2, words: &str, round: Color32) {
    const WIDEST: f32 = 260.0;
    let p = ui.painter();
    let words = p.layout(words.into(), FontId::proportional(text::BODY), TEXT, WIDEST);
    let size = words.size() + vec2(2.0 * gap::M, 2.0 * gap::S);
    let least = pointer + vec2(gap::XL, gap::XL);
    let at = Align2::LEFT_TOP.anchor_size(least.min(area.max - size), size);
    p.rect(at, ROUND, BAR, egui::Stroke::new(BORDER, round), egui::StrokeKind::Inside);
    p.galley(at.min + vec2(gap::M, gap::S), words, TEXT);
}

/// The colour of what goes through a dot, or a quiet one when it is not known.
pub(super) fn ink(desk: &mut Desk, frame: &Frame, dot: &LaidDot) -> Color32 {
    let from = if dot.out {
        Some(From { place: dot.place, dot: dot.dot.clone() })
    } else {
        frame.laid.wire_into(dot.place, &dot.dot).map(|wire| wire.from.clone())
    };
    let whole = desk.whole();
    let form = from.and_then(|from| whole.form(&from)).or_else(|| {
        let board = whole.boards.get(&dot.place.document)?;
        board.kinds.get(&whole.node(dot.place)?.kind)?.takes(&dot.dot.key)?.forms.first().copied()
    });
    form.map_or(TEXT_MUTED, |form| colour(form.colour))
}
