//! What Paint draws on its nodes: the picture that each makes, and a form for settings that are no single number.
use crate::correction_form::{self, Tones, tones_of};
use crate::module::Paint;
use crate::palette_form::has_colours;
use crate::panels::thumbs::small;
use crate::told_faces;
use egui::{Context, Rect, TextureHandle, TextureOptions, Ui, UiBuilder, Vec2, pos2};
use kiln_controls::Button;
use kiln_controls::colour::checker;
use kiln_layers::Pixels;
use kiln_look::colours::{BAR, CONTROL, DOCK, NO_TINT};
use kiln_look::sizes::gap;
use kiln_nodes::board::{Node, Place};
use kiln_nodes::follow::Passed;
use kiln_nodes::form::{Form, Thing, is};
use kiln_nodes::id::Id;
use kiln_nodes::kind::{Kind, Setting, Takes};
use kiln_nodes::wires::{Dot, From, Took};
use kiln_paint_nodes::forms::{PICTURE, Picture};
use kiln_paint_nodes::mask::{MASK, Mask};
use kiln_paint_nodes::palette::PALETTE;
use kiln_paint_nodes::told::{Compared, Facts, Info, Matches, Toned};
use kiln_paint_nodes::{PICTURE_DOT, correction_of, ink, kinds, saved};
use kiln_window::Requests;
use kiln_work::board::Settings;
use std::collections::{BTreeMap, HashMap};

/// The most pixels across or down that the picture of a node has. Smaller ones show their pixels.
const SIDE: u32 = 256;
/// The height of a picture that is not there yet.
const EMPTY: f32 = 44.0;
/// A picture is at most so many times as high as it is wide. A higher one is shown smaller.
const HIGHEST: f32 = 1.5;
/// The squares behind what is see-through.
const CHECK: f32 = 8.0;
/// How long the picture of a node is kept when nobody looks at it, in seconds.
const RESTS: f64 = 10.0;
/// How high a form is before it was drawn once.
const FORM: f32 = 160.0;
/// The only filter with a form: a button that looks at the picture.
const OFFSET: &str = "offset";
/// Its one setting has a line of its own, under the tones of the picture.
const THRESHOLD: &str = "threshold";

/// The picture of a node on the graphics card, or the two that it compares.
struct Shown {
    version: u64,
    pictures: Vec<TextureHandle>,
    last: f64,
}

/// A picture as it goes to the graphics card.
struct Small {
    size: [u32; 2],
    pixels: Vec<[u8; 4]>,
    /// It is smaller than the picture of the node.
    is_shrunk: bool,
}

/// What is kept of them between frames.
#[derive(Default)]
pub(crate) struct Faces {
    pictures: BTreeMap<Place, Shown>,
    /// How high what a node shows was the last time, also after it was let go: a node out of sight keeps its size.
    heights: BTreeMap<Place, f32>,
    /// Where the line between two pictures is, from 0 to 1.
    lines: BTreeMap<Place, f32>,
    /// The tones of what came into a node, with its version.
    tones: BTreeMap<Place, (u64, Box<Tones>)>,
    /// How high the form of each node was the last time, and of each kind, for a new node.
    forms: BTreeMap<Place, f32>,
    kinds: HashMap<&'static str, f32>,
}

impl Faces {
    /// Puts the pictures of a node on the graphics card when they changed, and gives the room that they take. None for something
    /// that is no picture.
    fn room(&mut self, ctx: &Context, place: Place, passed: &Passed, wide: f32, now: f64) -> Option<Vec2> {
        if self.pictures.get(&place).is_none_or(|shown| shown.version != passed.version) {
            self.pictures.remove(&place);
            let upload = |small: Small| {
                let options = if small.is_shrunk { TextureOptions::LINEAR } else { TextureOptions::NEAREST };
                let size = small.size.map(|side| side as usize);
                kiln_work::picture::upload(ctx, "paint_node", size, small.pixels.as_flattened(), options)
            };
            let pictures = pictures_of(&*passed.thing)?.into_iter().map(upload).collect();
            self.pictures.insert(place, Shown { version: passed.version, pictures, last: now });
        }
        let shown = self.pictures.get_mut(&place)?;
        shown.last = now;
        let shape = shown.pictures.first()?.aspect_ratio().recip();
        Some(Vec2::new(wide, (wide * shape).clamp(EMPTY, wide * HIGHEST)))
    }
    /// The node is as high as what it shows from the next frame on.
    fn keep_height(&mut self, ctx: &Context, place: Place, high: f32) {
        if self.heights.insert(place, high) != Some(high) {
            ctx.request_repaint();
        }
    }
    /// Lets go of what belongs to a drawing.
    pub fn forget(&mut self, document: Id) {
        self.pictures.retain(|place, _| place.document != document);
        self.heights.retain(|place, _| place.document != document);
        self.lines.retain(|place, _| place.document != document);
        self.tones.retain(|place, _| place.document != document);
        self.forms.retain(|place, _| place.document != document);
    }
}

/// What comes into the dot for the picture.
fn comes_in<'a>(node: &Node, kiln: &'a Requests) -> Option<(&'a Passed, &'a Picture)> {
    let Took::One(from) = node.takes.get(PICTURE_DOT)? else { return None };
    let passed = kiln.follow?.passed(from)?;
    Some((passed, is::<Picture>(&*passed.thing)?))
}

/// The kind of a node, when its module draws a form for it.
fn formed(node: &Node) -> Option<&'static Kind> {
    kinds()
        .get(&node.kind)
        .filter(|kind| [OFFSET, THRESHOLD].contains(&kind.key) || has_colours(kind) || kind.settings.iter().any(Setting::is_formed))
}

/// Whether a node has something to look at: the picture or mask that it gives, or what it says of the one that it takes.
fn is_seen(node: &Node) -> bool {
    kinds().get(&node.kind).is_some_and(|kind| {
        let is_joined = |takes: &Takes| node.takes.contains_key(takes.key);
        // Without a picture, at most a correction comes out of one that can take it.
        let is_whole = kind.takes.iter().all(|takes| is_joined(takes) || !(takes.needed || takes.key == PICTURE_DOT));
        let has_picture = |forms: &[Form]| forms.iter().any(|form| [PICTURE, MASK].contains(form));
        // The colours that a node gives are in its form.
        let is_drawn = match kind.gives.first() {
            Some(gives) => has_picture(&[gives.form]) || (gives.form != PALETTE && kind.takes.iter().any(|takes| has_picture(takes.forms))),
            None => kind.takes.iter().any(|takes| has_picture(takes.forms)),
        };
        is_whole && kind.takes.iter().any(is_joined) && is_drawn
    })
}

/// A picture that is at most `SIDE` large.
fn shrunk(pixels: &Pixels) -> Small {
    let (size, rgba) = small(pixels, SIDE);
    Small { size, pixels: rgba, is_shrunk: size != pixels.size() }
}

/// The pictures in what a node shows, or else in what it gives first. None for what is no picture.
fn pictures_of(thing: &dyn Thing) -> Option<Vec<Small>> {
    if let Some(Picture(pixels)) = is(thing) {
        return Some(vec![shrunk(pixels)]);
    } else if let Some(toned) = is::<Toned>(thing) {
        return Some(vec![shrunk(&toned.picture)]);
    } else if let Some(two) = is::<Compared>(thing) {
        return Some(vec![shrunk(&two.before), shrunk(&two.after)]);
    }
    let mask = is::<Mask>(thing)?;
    let long = mask.size()[0].max(mask.size()[1]).max(1);
    let size = mask.size().map(|side| if long > SIDE { (side * SIDE / long).max(1) } else { side });
    let pixels = mask.fitted(size).values().iter().map(|v| [*v, *v, *v, u8::MAX]).collect();
    Some(vec![Small { size, pixels, is_shrunk: size != mask.size() }])
}

/// Whether there is a way to draw this.
fn is_drawable(thing: &dyn Thing) -> bool {
    let is_picture = is::<Picture>(thing).is_some() || is::<Mask>(thing).is_some();
    let is_told = is::<Toned>(thing).is_some() || is::<Compared>(thing).is_some() || is::<Matches>(thing).is_some();
    is_picture || is_told || is::<Facts>(thing).is_some() || is::<Info>(thing).is_some()
}

impl Paint {
    pub fn node_height(&self, place: Place, node: &Node) -> f32 {
        if !is_seen(node) {
            return 0.0;
        }
        self.faces.heights.get(&place).copied().unwrap_or(EMPTY)
    }

    /// Draws what a node shows, or else what it gives first.
    pub fn show_node(&mut self, ui: &mut Ui, place: Place, node: &Node, at: Rect, kiln: &Requests) {
        let now = ui.input(|i| i.time);
        self.faces.pictures.retain(|_, shown| now - shown.last < RESTS);
        let first = kinds().get(&node.kind).and_then(|kind| kind.gives.first()).map_or(PICTURE_DOT, |gives| gives.key);
        let all = kiln.follow.map(|follow| [follow.shown(place), follow.passed(&From { place, dot: Dot::new(first) })]);
        let Some(passed) = all.into_iter().flatten().flatten().find(|passed| is_drawable(&*passed.thing)) else {
            self.faces.pictures.remove(&place);
            ui.painter().rect_filled(at, 0.0, BAR);
            return;
        };
        let mut words = ui.new_child(UiBuilder::new().max_rect(at).id_salt((place, "says")));
        words.spacing_mut().item_spacing = Vec2::splat(gap::S);
        if let Some(room) = self.faces.room(ui.ctx(), place, passed, at.width(), now) {
            let shown = Rect::from_min_size(at.min, room);
            self.draw_pictures(ui, place, shown);
            let Some(toned) = is::<Toned>(&*passed.thing) else {
                return self.faces.keep_height(ui.ctx(), place, room.y);
            };
            words.add_space(room.y + gap::S);
            told_faces::tones(&mut words, toned.shares);
        } else if let Some(info) = is::<Info>(&*passed.thing) {
            let dpi = kiln.boards().map_or(told_faces::SCREEN, |boards| told_faces::inches_of(boards, place));
            told_faces::lines(&mut words, &info.facts(dpi).0);
        } else if let Some(facts) = is::<Facts>(&*passed.thing) {
            told_faces::lines(&mut words, &facts.0);
        } else if let Some(matches) = is::<Matches>(&*passed.thing) {
            // Something that is not there yet was not compared.
            let is_there = |from: &&From| kiln.follow.is_some_and(|follow| follow.passed(from).is_some());
            let wires = node.takes.get(PICTURE_DOT).into_iter().flat_map(Took::wires).map(|(_, from)| from);
            let names: Vec<String> = wires.filter(is_there).map(|from| kiln.name(from.place).unwrap_or_default()).collect();
            told_faces::matches(&mut words, matches, &names);
        }
        self.faces.keep_height(ui.ctx(), place, words.min_rect().bottom() - at.top());
    }

    /// Draws the picture of a node in the middle of `at`, or both that it compares.
    fn draw_pictures(&mut self, ui: &mut Ui, place: Place, at: Rect) {
        let Some(shown) = self.faces.pictures.get(&place) else { return };
        let Some(first) = shown.pictures.first() else { return };
        let size = first.resolution_vec2();
        let fitted = Rect::from_center_size(at.center(), size * (at.size() / size).min_elem());
        checker(ui.painter(), fitted, CHECK, DOCK, CONTROL);
        if let [before, after] = &shown.pictures[..] {
            let part = self.faces.lines.entry(place).or_insert(0.5);
            let _ = told_faces::compared(ui, ui.scope_id().with("compared"), fitted, [before.id(), after.id()], part);
        } else {
            ui.painter().image(first.id(), fitted, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), NO_TINT);
        }
    }

    pub fn node_form_height(&self, place: Place, node: &Node) -> f32 {
        let high = |kind: &Kind| self.faces.forms.get(&place).or_else(|| self.faces.kinds.get(kind.key)).copied().unwrap_or(FORM);
        // One that has nothing in it now is still drawn, or nothing would ever come back.
        formed(node).map_or(0.0, |kind| high(kind).max(1.0))
    }

    /// Draws the form of a node, and gives what the user changed.
    pub fn node_form(&mut self, ui: &mut Ui, place: Place, node: &Node, kiln: &Requests) -> Settings {
        let Some(kind) = formed(node) else { return vec![] };
        ui.spacing_mut().item_spacing = Vec2::splat(gap::S);
        let top = ui.cursor().top();
        let came = comes_in(node, kiln);
        let changed = if has_colours(kind) {
            self.palette_form(ui, place, kind, node, kiln)
        } else if kind.key == OFFSET {
            let half = Button::new("Half").tip("Slide by half the picture, so its edges meet in the middle");
            let is_clicked = half.on_if(came.is_some()).why_off("Join a picture first").show(ui).clicked();
            let size = came.filter(|_| is_clicked).map(|(_, picture)| picture.0.size());
            size.map_or(vec![], |[w, h]| vec![("x", (w / 2).into()), ("y", (h / 2).into())])
        } else {
            match came {
                Some((passed, picture)) if self.faces.tones.get(&place).is_none_or(|(version, _)| *version != passed.version) => {
                    self.faces.tones.insert(place, (passed.version, Box::new(tones_of(&picture.0))));
                }
                Some(_) => {}
                None => _ = self.faces.tones.remove(&place),
            }
            let tones = self.faces.tones.get(&place).map(|(_, tones)| &**tones);
            correction_of(kind, node).map_or(vec![], |mut correction| {
                let is_changed = correction_form::show(ui, &mut correction, tones, self.kit.fills());
                let mut fields = saved::write(&correction);
                let drawn = kind.settings.iter().filter(|setting| is_changed && !setting.is_plain());
                let values = drawn.map(|setting| {
                    // What is left out is as at the start.
                    let value = fields.shift_remove(setting.field.key).or(setting.field.start.value()).unwrap_or_default();
                    (setting.field.key, value)
                });
                values.filter(|(key, value)| kind.value(node, key) != *value).collect()
            })
        };
        let high = ui.min_rect().bottom() - top;
        self.faces.kinds.insert(kind.key, high);
        if self.faces.forms.insert(place, high) != Some(high) {
            ui.ctx().request_repaint();
        }
        changed
    }

    /// What a new node is set to: a screentone has the colour that the user paints with.
    pub fn node_starts(&self, kind: &str) -> Settings {
        ink(kind).map(|key| (key, kiln_base::colour::rgb_hex(self.kit.fills()[0]).into())).into_iter().collect()
    }
}
