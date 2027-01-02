//! What Paint draws on its nodes: the picture that each makes, and a form for settings that are no single number.
use crate::correction_form::{self, Tones, tones_of};
use crate::module::Paint;
use crate::panels::thumbs::small;
use egui::{Rect, TextureHandle, TextureOptions, Ui, Vec2, pos2};
use kiln_controls::Button;
use kiln_controls::colour::checker;
use kiln_look::colours::{BAR, CONTROL, DOCK, NO_TINT};
use kiln_look::sizes::gap;
use kiln_nodes::board::{Node, Place};
use kiln_nodes::follow::Passed;
use kiln_nodes::form::is;
use kiln_nodes::id::Id;
use kiln_nodes::kind::Kind;
use kiln_nodes::wires::{Dot, From, Took};
use kiln_paint_nodes::forms::Picture;
use kiln_paint_nodes::{PICTURE_DOT, correction_of, ink, kinds, saved};
use kiln_window::Requests;
use kiln_work::board::{Settings, WIDTH};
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

/// The picture of a node on the graphics card.
struct Shown {
    version: u64,
    picture: TextureHandle,
    last: f64,
}

/// What is kept of them between frames.
#[derive(Default)]
pub(crate) struct Faces {
    pictures: BTreeMap<Place, Shown>,
    /// How many times as high as wide each picture was the last time, also after it was let go: a node out of sight keeps its size.
    shapes: BTreeMap<Place, f32>,
    /// The tones of what came into a node, with its version.
    tones: BTreeMap<Place, (u64, Box<Tones>)>,
    /// How high the form of each kind was the last time.
    forms: HashMap<&'static str, f32>,
}

impl Faces {
    /// Lets go of what belongs to a drawing.
    pub fn forget(&mut self, document: Id) {
        self.pictures.retain(|place, _| place.document != document);
        self.shapes.retain(|place, _| place.document != document);
        self.tones.retain(|place, _| place.document != document);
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
        .filter(|kind| [OFFSET, THRESHOLD].contains(&kind.key) || kind.settings.iter().any(|setting| !setting.is_plain()))
}

impl Paint {
    pub fn node_height(&self, place: Place, node: &Node) -> f32 {
        // Nothing comes out of one without a picture, at most a correction.
        if !node.takes.contains_key(PICTURE_DOT) || kinds().get(&node.kind).is_none_or(|kind| kind.gives(PICTURE_DOT).is_none()) {
            return 0.0;
        }
        let wide = WIDTH - 2.0 * gap::M;
        self.faces.shapes.get(&place).map_or(EMPTY, |shape| (wide * shape).clamp(EMPTY, wide * HIGHEST))
    }

    pub fn show_node(&mut self, ui: &mut Ui, place: Place, at: Rect, kiln: &Requests) {
        let (ctx, now) = (ui.ctx().clone(), ui.input(|i| i.time));
        self.faces.pictures.retain(|_, shown| now - shown.last < RESTS);
        let passed = kiln.follow.and_then(|follow| follow.passed(&From { place, dot: Dot::new(PICTURE_DOT) }));
        let Some((passed, picture)) = passed.and_then(|passed| Some((passed, is::<Picture>(&*passed.thing)?))) else {
            self.faces.pictures.remove(&place);
            ui.painter().rect_filled(at, 0.0, BAR);
            return;
        };
        if self.faces.pictures.get(&place).is_none_or(|shown| shown.version != passed.version) {
            let (size, rgba) = small(&picture.0, SIDE);
            let options = if size == picture.0.size() { TextureOptions::NEAREST } else { TextureOptions::LINEAR };
            let size = size.map(|side| side as usize);
            let picture = kiln_work::picture::upload(&ctx, "paint_node", size, rgba.as_flattened(), options);
            self.faces.shapes.insert(place, picture.aspect_ratio().recip());
            self.faces.pictures.insert(place, Shown { version: passed.version, picture, last: now });
            // The node is as high as its picture from the next frame on.
            ctx.request_repaint();
        }
        let Some(shown) = self.faces.pictures.get_mut(&place) else { return };
        shown.last = now;
        let size = shown.picture.resolution_vec2();
        let fitted = Rect::from_center_size(at.center(), size * (at.size() / size).min_elem());
        checker(ui.painter(), fitted, CHECK, DOCK, CONTROL);
        ui.painter().image(shown.picture.id(), fitted, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), NO_TINT);
    }

    pub fn node_form_height(&self, node: &Node) -> f32 {
        formed(node).map_or(0.0, |kind| self.faces.forms.get(kind.key).copied().unwrap_or(FORM))
    }

    /// Draws the form of a node, and gives what the user changed.
    pub fn node_form(&mut self, ui: &mut Ui, place: Place, node: &Node, kiln: &Requests) -> Settings {
        let Some(kind) = formed(node) else { return vec![] };
        ui.spacing_mut().item_spacing = Vec2::splat(gap::S);
        let top = ui.cursor().top();
        let came = comes_in(node, kiln);
        let changed = if kind.key == OFFSET {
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
        if self.faces.forms.insert(kind.key, high) != Some(high) {
            ui.ctx().request_repaint();
        }
        changed
    }

    /// What a new node is set to: a screentone has the colour that the user paints with.
    pub fn node_starts(&self, kind: &str) -> Settings {
        ink(kind).map(|key| (key, kiln_base::colour::rgb_hex(self.kit.fills()[0]).into())).into_iter().collect()
    }
}
