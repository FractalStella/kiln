//! The Decal and Text tools: a click puts a picture or words on the model or on the flat picture, as a layer of its own
//! (`gfx/picture/layers/decal.rs`). While that layer is the current one it can be moved, sized, turned and changed.
use super::super::{Modelling, docks, scene};
use super::{Does, Lays, Texturing, panels::map_row};
use crate::{
    gfx::{
        gfx3d::cast::{Look, Tri},
        lettering::fonts,
        picture::{
            coat::{Coat, Inks},
            layers::{Anchor, DECAL_EM, Decal, DecalShows, FOLDER_HIDDEN, Spot, Stamp, Words},
            maps::Map,
            ops::Img,
            warp::mesh_render,
        },
    },
    modules::model::doc::Id,
    theme::{
        self,
        kit::{self, VecRow},
    },
    ui::{
        canvas2d::{handle_box, resize_cursor},
        files,
        font_picker::FontPicker,
    },
};
use eframe::egui::{self, Event, PointerButton, Pos2, Rect, Stroke as Line, vec2};
use glam::{Mat4, Vec2, Vec3};
use std::{path::Path, sync::Arc};

/// The keys of the file windows: the picture of the next decal, and another one for the current decal.
const OPENS: &str = "modelling_decal";
const CHANGES: &str = "modelling_decal_change";
/// How tall a new decal is, and the letters of new words, of the height of the view or the sheet.
const DECAL_PART: f32 = 0.3;
const LETTER_PART: f32 = 0.1;
/// The least and most height it can be given: in texels, and in metres.
const TEXELS: std::ops::RangeInclusive<f32> = 4.0..=16384.0;
const METRES: std::ops::RangeInclusive<f32> = 0.001..=1000.0;
/// How many times wider or narrower than its picture it can be made.
const WIDEST: f32 = 50.0;
/// The longest side a decal's picture keeps, and is drawn with, in pixels.
const MOST: u32 = 2048;
/// How large the turning knob is, how far from a handle a press still counts, and how far the knob is from the side, in
/// points.
const KNOB_SIZE: f32 = 6.0;
const NEAR: f32 = 10.0;
const KNOB: f32 = 28.0;
/// How much of its size one point of a drag of its fields is.
const SIZE_DRAG: f64 = 0.01;
/// Turning with Shift goes in steps of this, in degrees.
const STEP: f32 = 15.0;
const GONE: &str = "What it was put on is gone: take Move the decal, then click where it goes";
/// How far a surface leans from upright, as the height of its normal, before "up" on it is away from the viewer.
const LEVEL: f32 = 0.95;

/// What the two tools put down next, as the Brush panel shows it, and the change that goes on.
pub(super) struct Placing {
    pub(super) words: Words,
    pub(super) fonts: FontPicker,
    pub(super) picture: Option<Stamp>,
    held: Option<Held>,
    /// The layer whose handles a click beside them put away.
    away: Option<u32>,
    /// The sheet and the layer that a picture is being chosen for.
    asked: Option<(Id, u32)>,
    /// The picture that words were made into last, as of a change of the fonts.
    written: Option<(Words, u64, Option<Arc<Img>>)>,
}
impl Default for Placing {
    fn default() -> Placing {
        let words = Words { words: "Text".into(), font: fonts::DEFAULT.into(), bold: false, italic: false, ink: [0; 3] };
        Placing { words, fonts: FontPicker::default(), picture: None, held: None, away: None, asked: None, written: None }
    }
}

/// A change of the current decal that is not a step yet: the layer already shows it.
struct Held {
    sheet: Id,
    layer: u32,
    was: Arc<Decal>,
    drag: Option<Drag>,
    /// Paint went on its mask, and does again when this ends.
    on_mask: bool,
}
/// What the mouse does with it.
#[derive(Clone)]
struct Drag {
    grip: Grip,
    /// Where on its plane it began.
    from: Vec2,
    /// From the mouse to its middle then, in points.
    offset: egui::Vec2,
    start: Decal,
    /// Begun by a key: it follows the mouse without a button.
    by_key: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Grip {
    Move,
    Size,
    /// By a side, across or up.
    Wide,
    High,
    Turn,
}

/// The place of a spot after a drag of `grip` from `from` to `to`, all on its plane.
fn dragged(spot: Spot, grip: Grip, from: Vec2, to: Vec2, is_even: bool) -> Spot {
    let (was, now) = (from - spot.middle, to - spot.middle);
    let least = f32::EPSILON;
    // How much farther the mouse is from the middle than it was, along its own sides.
    let along = Vec2::from_angle(-spot.turn.to_radians());
    let grown = along.rotate(now).abs() / along.rotate(was).abs().max(Vec2::splat(least));
    let wide = |v: f32| v.clamp(1.0 / WIDEST, WIDEST);
    match grip {
        Grip::Move => Spot { middle: spot.middle + to - from, ..spot },
        Grip::Size => Spot { height: spot.height * now.length() / was.length().max(least), ..spot },
        Grip::Wide => Spot { wide: wide(spot.wide * grown.x), ..spot },
        Grip::High => Spot { height: spot.height * grown.y, wide: wide(spot.wide / grown.y.max(least)), ..spot },
        Grip::Turn => {
            let turn = spot.turn + was.angle_to(now).to_degrees();
            Spot { turn: (if is_even { (turn / STEP).round() * STEP } else { turn } + 180.0).rem_euclid(360.0) - 180.0, ..spot }
        }
    }
}

/// The spot after its width and height grew this many times.
fn grown(spot: Spot, by: Vec2) -> Spot {
    Spot { height: spot.height * by.y, wide: (spot.wide * by.x / by.y).clamp(1.0 / WIDEST, WIDEST), ..spot }
}

/// The plane a decal lies on, in the space of its object: its middle, right and up before it is turned, and the way the
/// surface looks. `world` puts it in the world, stretched as the object is.
#[derive(Clone, Copy)]
struct Plane {
    at: Vec3,
    right: Vec3,
    up: Vec3,
    normal: Vec3,
    world: Mat4,
}
impl Plane {
    fn new(on: &Anchor, world: Mat4) -> Plane {
        let (at, normal, up) = (Vec3::from(on.at), Vec3::from(on.normal), Vec3::from(on.up));
        // On a floor "up" is away from the viewer.
        let above = if normal.dot(up).abs() < LEVEL { up } else { up.cross(Vec3::X).normalize_or(Vec3::NEG_Z) };
        let right = above.cross(normal).normalize_or(Vec3::X);
        Plane { at, right, up: normal.cross(right), normal, world }
    }
    /// A way on it, in the space of the object. Down is positive on the plane, as on a picture.
    fn way(&self, p: Vec2) -> Vec3 {
        self.right * p.x - self.up * p.y
    }
    /// What is drawn on it shows mirrored.
    fn is_mirrored(&self) -> bool {
        self.world.determinant() < 0.0
    }
    fn place(&self, p: Vec2) -> Vec3 {
        self.world.transform_point3(self.at + self.way(p))
    }
    fn hit(&self, (from, way): (Vec3, Vec3)) -> Option<Vec2> {
        let back = self.world.inverse();
        let (from, way) = (back.transform_point3(from), back.transform_vector3(way));
        let far = (self.at - from).dot(self.normal) / way.dot(self.normal);
        let p = from + way * far - self.at;
        far.is_finite().then(|| Vec2::new(p.dot(self.right), -p.dot(self.up)))
    }
    /// How large a metre of the object along the two sides of a spot is in the world.
    fn scale(&self, spot: &Spot) -> Vec2 {
        let long = |way: Vec2| self.world.transform_vector3(self.way(spot.turned(way))).length().max(f32::EPSILON);
        Vec2::new(long(Vec2::X), long(Vec2::Y))
    }
}

impl Placing {
    /// Another scene is open.
    pub(super) fn forget(&mut self) {
        (self.held, self.away, self.asked) = (None, None, None);
    }
}
impl Texturing {
    /// What the Brush panel shows for the two tools: what the next click puts down.
    pub(super) fn placing_rows(&mut self, ui: &mut egui::Ui) {
        if self.does == Does::Decal {
            theme::section(ui, "Next decal");
            let name = self.placing.picture.as_ref().map(|stamp| stamp.name.as_str());
            picture_row(ui, name, OPENS, "The one that the next click puts down");
            docks::note(ui, "Click the model or the flat picture to put it there");
        } else {
            theme::section(ui, "Next text");
            let Placing { words, fonts, .. } = &mut self.placing;
            words_rows(ui, "modelling_text_font", words, fonts);
            docks::note(ui, "Click the model or the flat picture to put the words there");
        }
    }
}
/// True when it opened the file window.
fn picture_row(ui: &mut egui::Ui, name: Option<&str>, opens: &'static str, help: &str) -> bool {
    let mut is_asked = false;
    kit::prop_row(ui, "Picture", help, |ui| {
        let tip = name.map_or("Open the picture".into(), |name| format!("{name}: choose another"));
        if ui.add(kit::Button::new(name.unwrap_or("Open a picture…")).truncate()).on_hover_text(tip).clicked() {
            files::pick(opens, || files::Dialog::new().add_filter("Pictures", &crate::imgfmt::EXTS));
            is_asked = true;
        }
    });
    is_asked
}
fn words_rows(ui: &mut egui::Ui, id: &'static str, words: &mut Words, fonts: &mut FontPicker) {
    let field = kit::TextEdit::multiline(&mut words.words).desired_rows(2).hint_text("Your words").desired_width(ui.available_width());
    theme::named(ui.add(field), "Words");
    kit::prop_row(ui, "Font", "", |ui| {
        if let Some(font) = fonts.show(ui, id, &words.font, None) {
            words.font = font;
        }
    });
    kit::prop_row(ui, "Style", "", |ui| {
        theme::icon_toggle(ui, &mut words.bold, "bold", "Bold");
        theme::icon_toggle(ui, &mut words.italic, "italic", "Italic");
    });
}
/// A row for each map that a layer made from settings can lay a grey on; `why` tells how to turn one on.
pub(super) fn grey_rows(ui: &mut egui::Ui, greys: &mut [Option<u8>; 3], why: &str) {
    for (map, grey) in Map::ALL.into_iter().zip(greys) {
        let mut lays = Lays { on: grey.is_some(), value: grey.map_or(0.5, |g| f32::from(g) / 255.0) };
        if map_row(ui, map, &mut lays, Some(why)) {
            *grey = lays.grey();
        }
    }
}

impl Modelling {
    /// Takes the picture that was chosen for the next decal or for the current one.
    pub(in super::super) fn take_decal(&mut self) {
        for (key, is_next) in [(OPENS, true), (CHANGES, false)] {
            let Some(path) = files::take(key) else { continue };
            let Some(stamp) = read(&path) else {
                self.refused = Some("Kiln cannot read that file as a picture");
                continue;
            };
            self.give_up();
            if is_next {
                self.texture.placing.picture = Some(stamp);
                self.texture.does = Does::Decal;
                continue;
            }
            let asked = self.texture.placing.asked.take();
            let Some((.., was)) = self.decal().filter(|(sheet, layer, _)| asked == Some((*sheet, *layer))) else {
                self.refused = Some("That decal is not the current layer any more: pick it, then choose the picture again");
                continue;
            };
            if let Some(why) = self.why_not_decal(false) {
                self.refused = Some(why);
                continue;
            }
            self.change_decal(Decal { shows: DecalShows::Picture(stamp), ..(*was).clone() });
            self.end_decal();
        }
    }
    /// The current layer when it is a decal: its sheet, its number and its settings, with those of a change that goes on.
    fn decal(&self) -> Option<(Id, u32, Arc<Decal>)> {
        let sheet = self.sheet().filter(|_| self.is_texturing())?;
        let stack = &self.view.paintings.get(sheet)?.stack;
        Some((sheet, stack.list[stack.active].uid, stack.decal()?.clone()))
    }
    fn why_not_decal(&self, moves: bool) -> Option<&'static str> {
        self.view.paintings.get(self.sheet()?)?.stack.why_not_decal(moves)
    }
    /// The decal that can be moved in one of the views, with its layer.
    fn handled(&self, is_flat: bool) -> Option<(u32, Arc<Decal>)> {
        let (_, layer, decal) = self.decal().filter(|_| matches!(self.texture.does, Does::Text | Does::Decal))?;
        (decal.on.is_none() == is_flat && self.why_not_decal(true).is_none()).then_some((layer, decal))
    }
    /// Its handles show, not put away by a click beside them.
    fn shows_handles(&self, is_flat: bool) -> bool {
        self.handled(is_flat).is_some_and(|(layer, _)| self.texture.placing.away != Some(layer))
    }
    pub(in super::super) fn has_decal_handles(&self) -> bool {
        self.shows_handles(true) || self.shows_handles(false)
    }
    pub(super) fn is_dragging_decal(&self) -> bool {
        self.texture.placing.held.as_ref().is_some_and(|h| h.drag.is_some())
    }
    /// What tells a change that goes on from none, for the unsaved check.
    pub(in super::super) fn decal_mark(&self) -> u64 {
        let now = self.texture.placing.held.as_ref().and_then(|h| Some((h, self.decal()?.2)));
        now.filter(|(h, now)| *now != h.was).map_or(0, |(_, now)| now.mark())
    }

    /// The picture a decal shows; None for words that show nothing.
    fn decal_picture(&mut self, decal: &Decal) -> Option<Arc<Img>> {
        let words = match &decal.shows {
            DecalShows::Picture(stamp) => return Some(stamp.image.clone()),
            DecalShows::Words(words) => words,
        };
        let turn = fonts::turn();
        if let Some((.., image)) = self.texture.placing.written.as_ref().filter(|(of, as_of, _)| of == words && *as_of == turn) {
            return image.clone();
        }
        let image = words.picture().map(Arc::new);
        self.texture.placing.written = Some((words.clone(), turn, image.clone()));
        image
    }
    /// Its width and height, and how it lies when its height is that of the letters: words keep their size of letters
    /// when a line is added.
    fn decal_spot(&mut self, decal: &Decal) -> (Spot, f32) {
        let image = self.decal_picture(decal);
        let (w, h) = image.map_or((1.0, 1.0), |i| (i.w as f32, i.h.max(1) as f32));
        let high = if matches!(decal.shows, DecalShows::Words(_)) { h / DECAL_EM } else { 1.0 };
        (Spot { height: decal.spot.height * high, ..decal.spot }, w / h)
    }
    fn plane(&self, on: &Anchor) -> Option<Plane> {
        let doc = self.work.doc();
        doc.object(on.object)?;
        Some(Plane::new(on, doc.world(on.object)))
    }
    /// Draws the current layer of a sheet anew as `decal` says, as part of an open stroke. False when it has no place.
    fn draw_decal(&mut self, sheet: Id, decal: &Decal) -> bool {
        let inks = Inks { colour: decal.colour, greys: decal.greys, erase: false };
        let image = self.decal_picture(decal);
        let (spot, shape) = self.decal_spot(decal);
        let Some(on) = &decal.on else {
            let size = self.sheet_size();
            let mut coat = Coat::new((size.x as i32, size.y as i32));
            if let Some(image) = image {
                stamp(&mut coat, &image, spot.corners(shape));
            }
            let Some(painting) = self.view.paintings.get_mut(sheet) else { return false };
            coat.lay_alone(None, painting, &inks);
            return true;
        };
        // Its own object alone, and all of it: what is hidden now must not be missing when it shows again.
        let surface = self.surface_of(sheet, scene::Whose::One(on.object));
        let (Some(plane), Some(surface)) = (self.plane(on), surface) else { return false };
        // As fine as the sheet is around there, and no finer.
        let real = spot.size(shape);
        let wide = real * plane.scale(&spot);
        let (middle, reach) = (plane.place(spot.middle), wide.length() / 2.0);
        let is_near = |t: &Tri| {
            let (low, high) = (t.at[0].min(t.at[1]).min(t.at[2]), t.at[0].max(t.at[1]).max(t.at[2]));
            middle.distance(middle.clamp(low, high)) <= reach
        };
        let paper = wide * surface.sheet.density(is_near);
        let paper = paper * (MOST as f32 / paper.max_element().max(1.0)).min(1.0);
        let paper = paper.max(Vec2::ONE).ceil();
        let mut coat = Coat::new((paper.x as i32, paper.y as i32));
        if let Some(image) = image {
            let [x, y] = if spot.is_flipped { [paper.x, 0.0] } else { [0.0, paper.x] };
            stamp(&mut coat, &image, [(x, 0.0), (y, 0.0), (x, paper.y), (y, paper.y)].map(Vec2::from));
        }
        let way = |x: f32, y: f32| plane.way(spot.turned(Vec2::new(x, y)));
        let from = Mat4::from_cols(
            way(1.0, 0.0).extend(0.0),
            way(0.0, -1.0).extend(0.0),
            plane.normal.extend(0.0),
            (plane.at + plane.way(spot.middle)).extend(1.0),
        );
        // It reaches as far in and out as it is large, so not through to the other side of the model.
        let deep = real.max_element() / 2.0;
        // Looked at in the space of the object.
        let back = plane.world.inverse();
        let other_side = on.mirror.then(|| Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)) * back);
        let looks: Vec<Look> = std::iter::once(back)
            .chain(other_side)
            .map(|turned| Look::flat(&surface.sheet, from, real / 2.0, deep, coat.size(), turned))
            .collect();
        let Some(painting) = self.view.paintings.get_mut(sheet) else { return false };
        coat.lay_alone(Some((&looks, &surface.sheet)), painting, &inks);
        true
    }
    /// Shows the current decal as `now`; `end_decal` makes it a step.
    fn change_decal(&mut self, now: Decal) {
        let Some((sheet, layer, was)) = self.decal() else { return };
        let on_mask = self.is_on_mask(sheet);
        if !self.draw_decal(sheet, &now) {
            self.refused = Some(GONE);
            return;
        }
        if let Some(painting) = self.view.paintings.get_mut(sheet) {
            // With its pixels, so that a file saved meanwhile has both.
            painting.stack.list[painting.stack.active].decal = Some(Arc::new(now));
        }
        let held = &mut self.texture.placing.held;
        if held.as_ref().is_none_or(|h| h.layer != layer) {
            *held = Some(Held { sheet, layer, was, drag: None, on_mask });
        }
    }
    fn is_on_mask(&self, sheet: Id) -> bool {
        self.view.paintings.get(sheet).is_some_and(|p| p.stack.editing_mask())
    }
    /// Makes one step of the change that goes on.
    pub(in super::super) fn end_decal(&mut self) {
        let is_changed = |h: &Held| self.decal().is_some_and(|(_, layer, now)| layer == h.layer && now != h.was);
        if !self.texture.placing.held.as_ref().is_some_and(is_changed) {
            return self.drop_decal();
        }
        let Some(Held { sheet, on_mask, .. }) = self.texture.placing.held.take() else { return };
        let Some(painting) = self.view.paintings.get_mut(sheet) else { return };
        painting.end_stroke();
        painting.stack.track(true);
        painting.stack.edit_mask(&mut painting.live, on_mask);
        self.note_painted(sheet, "Change a decal");
    }
    /// Typing and a drag in the properties are one step each, taken when they end: also when another panel took their
    /// place, and before a press changes something else.
    pub(in super::super) fn settle_decal(&mut self, ctx: &egui::Context) {
        let (is_down, is_pressed) = ctx.input(|i| (i.pointer.any_down(), i.pointer.any_pressed()));
        let is_busy = !is_pressed && (is_down || ctx.text_edit_focused());
        if !is_busy && !self.is_dragging_decal() {
            self.end_decal();
        }
    }
    /// Gives up the change that goes on.
    fn drop_decal(&mut self) {
        let Some(Held { sheet, layer, was, on_mask, .. }) = self.texture.placing.held.take() else { return };
        let Some(painting) = self.view.paintings.get_mut(sheet) else { return };
        painting.cancel_stroke();
        if let Some(layer) = painting.stack.list.iter_mut().find(|l| l.uid == layer) {
            layer.decal = Some(was);
        }
        painting.stack.edit_mask(&mut painting.live, on_mask);
    }

    /// The mouse and keys for the two tools.
    pub(super) fn place_input(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: Rect, is_flat: bool) {
        let ctx = ui.ctx();
        let is_free = !ctx.input(|i| i.key_down(egui::Key::Space));
        for event in ctx.input(|i| i.events.clone()) {
            match event {
                Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers, .. }
                    if is_free && rect.contains(pos) && resp.contains_pointer() =>
                {
                    let was_dragging = self.is_dragging_decal();
                    self.give_up();
                    self.refused = None;
                    if was_dragging {
                        // The click only ends what a key began.
                    } else if modifiers.alt {
                        self.press(pos, rect, is_flat, true);
                    } else {
                        self.press_decal(pos, rect, is_flat);
                    }
                }
                Event::PointerButton { button: PointerButton::Secondary, pressed: true, .. } if self.is_dragging_decal() => {
                    self.drop_decal();
                }
                Event::PointerMoved(pos) => self.drag_decal(pos, rect, is_flat, ctx.input(|i| i.modifiers.shift)),
                Event::PointerButton { button: PointerButton::Primary, pressed: false, .. } => self.let_go(),
                _ => {}
            }
        }
        // A button that was let go where the window does not see it.
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.let_go();
        }
        if self.is_dragging_decal() {
            if theme::esc(ctx) {
                self.drop_decal();
            } else if !theme::keys_taken(ctx) && theme::enter_pressed(ui) {
                self.end_decal();
            }
        }
        // Shown in this frame, not in the next.
        self.view.paintings.follow(self.work.doc());
    }
    /// A click takes hold of the current decal, or puts its handles away when it is beside them, or puts down another.
    fn press_decal(&mut self, pos: Pos2, rect: Rect, is_flat: bool) {
        let grip = self.grip_at(pos, rect, is_flat);
        let is_away = !self.shows_handles(is_flat);
        let is_in_view = |(corners, _): ([Pos2; 4], Pos2)| Rect::from_points(&corners).intersects(rect);
        match grip {
            Some(grip) if !is_away => self.take_hold(grip, pos, rect, is_flat, false),
            Some(_) => self.texture.placing.away = None,
            None if !is_away && self.on_screen(rect, is_flat).is_some_and(is_in_view) => {
                self.texture.placing.away = self.handled(is_flat).map(|(layer, _)| layer);
            }
            None => self.put_down(pos, rect, is_flat),
        }
    }
    fn let_go(&mut self) {
        let is_let_go = |h: &Held| h.drag.as_ref().is_some_and(|d| !d.by_key);
        if self.texture.placing.held.as_ref().is_some_and(is_let_go) {
            self.end_decal();
        }
    }
    /// Lets the current decal follow the mouse, by a key.
    pub(super) fn grab_decal(&mut self, grip: Grip) {
        let Some((.., decal)) = self.decal().filter(|_| matches!(self.texture.does, Does::Text | Does::Decal)) else {
            self.refused = Some("Pick the layer of a decal or of words first, with the tool for it");
            return;
        };
        if let Some(why) = self.why_not_decal(true) {
            self.refused = Some(why);
            return;
        }
        // A decal whose object is gone can still go on another.
        if grip != Grip::Move && decal.on.as_ref().is_some_and(|on| self.plane(on).is_none()) {
            self.refused = Some(GONE);
            return;
        }
        let is_flat = decal.on.is_none();
        let rect = if is_flat { self.texture.flat_rect } else { self.view.rect };
        let at = self.texture.mouse.filter(|p| rect.contains(*p)).unwrap_or(rect.center());
        self.texture.placing.away = None;
        self.take_hold(grip, at, rect, is_flat, true);
    }
    fn take_hold(&mut self, grip: Grip, pos: Pos2, rect: Rect, is_flat: bool, by_key: bool) {
        let Some((sheet, layer, was)) = self.decal() else { return };
        let corners = self.on_screen(rect, is_flat).map(|(corners, _)| corners);
        let offset = corners.map_or(egui::Vec2::ZERO, |c| c[0] + (c[3] - c[0]) / 2.0 - pos);
        let from = self.on_plane(&was, pos, rect).unwrap_or(Vec2::ZERO);
        self.refused = None;
        let drag = Some(Drag { grip, from, offset, start: (*was).clone(), by_key });
        self.texture.placing.held = Some(Held { sheet, layer, was, drag, on_mask: self.is_on_mask(sheet) });
    }
    fn drag_decal(&mut self, pos: Pos2, rect: Rect, is_flat: bool, is_even: bool) {
        let Some(held) = &self.texture.placing.held else { return };
        let Some(Drag { grip, from, offset, start, .. }) = held.drag.clone() else { return };
        if start.on.is_none() != is_flat {
            return;
        }
        let (sheet, mut now) = (held.sheet, start.clone());
        if grip == Grip::Move
            && let Some(on) = &start.on
        {
            // Along the surface, whichever way that goes. Beside the model it stays where it was last.
            let Ok(anchor) = self.anchor_at(sheet, pos + offset, on.mirror, Some(on)) else { return };
            // As large as it was, also on an object of another scale.
            if let (Some(was), Some(new)) = (self.plane(on), self.plane(&anchor)) {
                now.spot = grown(start.spot, was.scale(&start.spot) / new.scale(&start.spot));
                now.spot.is_flipped ^= was.is_mirrored() != new.is_mirrored();
            }
            now.on = Some(anchor);
        } else {
            let Some(to) = self.on_plane(&start, pos, rect) else { return };
            now.spot = within(dragged(start.spot, grip, from, to, is_even), now.on.is_some());
        }
        self.change_decal(now);
    }
    /// Where the mouse is on the plane of a decal.
    fn on_plane(&self, decal: &Decal, pos: Pos2, rect: Rect) -> Option<Vec2> {
        match &decal.on {
            None => Some(self.on_paper(pos, rect, true).into()),
            Some(on) => self.plane(on)?.hit(self.view.eye().ray(self.view.place(pos))),
        }
    }
    /// The place on the model under the mouse, or why there is none. What lay at `was` keeps its way up.
    fn anchor_at(&mut self, sheet: Id, pos: Pos2, mirror: bool, was: Option<&Anchor>) -> Result<Anchor, &'static str> {
        let surface = self.surface(sheet).ok_or(super::ELSEWHERE)?;
        let (from, way) = self.view.eye().ray(self.view.place(pos));
        let hit = surface.solid().raycast(from, way, f32::INFINITY).ok_or(super::ELSEWHERE)?;
        let object = *surface.objects.get(hit.face as usize).ok_or(super::ELSEWHERE)?;
        if hit.normal.dot(way) > 0.0 {
            return Err("That is the back of a face, which takes no paint: turn it with Flip in Edit mode");
        }
        let doc = self.work.doc();
        let (world, back) = (doc.world(object), doc.world(object).inverse());
        // Ways off a surface go back by the transpose, so that they stay square to it on a stretched object.
        let normal = world.transpose().transform_vector3(hit.normal).normalize_or(Vec3::Y);
        let up = match was.filter(|was| doc.object(was.object).is_some()) {
            Some(was) if was.object == object => Vec3::from(was.up),
            Some(was) => back.transform_vector3(doc.world(was.object).transform_vector3(was.up.into())),
            None => back.transform_vector3(Vec3::Y),
        };
        let at = back.transform_point3(from + way * hit.t);
        Ok(Anchor { object, at: at.into(), normal: normal.into(), up: up.normalize_or(Vec3::Y).into(), mirror })
    }
    /// Puts a new decal or words down, as a layer over the current one.
    fn put_down(&mut self, pos: Pos2, rect: Rect, is_flat: bool) {
        self.view.paintings.follow(self.work.doc());
        let Some(sheet) = self.sheet() else {
            return self.refused = Some(super::NO_SHEET);
        };
        let inks = self.texture.inks();
        if !inks.colour && inks.greys.iter().all(Option::is_none) {
            return self.refused = Some("Tick what it lays down: Colour, Rough, Metal or Bumps");
        }
        let is_text = self.texture.does == Does::Text;
        let (name, shows) = if is_text {
            let words = Words { ink: self.texture.colour, ..self.texture.placing.words.clone() };
            (words.words.lines().next().unwrap_or("Text").trim().to_owned(), DecalShows::Words(words))
        } else {
            let Some(stamp) = &self.texture.placing.picture else {
                return self.refused = Some("Open a picture first, in the Brush panel");
            };
            (stamp.name.clone(), DecalShows::Picture(stamp.clone()))
        };
        let part = if is_text { LETTER_PART } else { DECAL_PART };
        let plain = Spot { middle: Vec2::ZERO, height: 1.0, wide: 1.0, turn: 0.0, is_flipped: false };
        let (on, spot) = if is_flat {
            (None, Spot { middle: self.on_paper(pos, rect, true).into(), height: self.sheet_size().y * part, ..plain })
        } else {
            if self.shown_surface(sheet).is_none() {
                return;
            }
            let anchor = match self.anchor_at(sheet, pos, self.texture.mirror, None) {
                Ok(anchor) => anchor,
                Err(why) => return self.refused = Some(why),
            };
            let Some(plane) = self.plane(&anchor) else { return };
            // How much of the world the view is high there. A stretched object does not stretch the picture.
            let high = self.view.cam.pixel_scale(plane.place(Vec2::ZERO), 1.0);
            let spot = grown(plain, high * part / plane.scale(&plain));
            (Some(anchor), Spot { is_flipped: plane.is_mirrored(), ..spot })
        };
        let spot = within(spot, on.is_some());
        let decal = Decal { shows, on, spot, colour: inks.colour, greys: inks.greys };
        if self.decal_picture(&decal).is_none() {
            return self.refused = Some("Type the words first, in the Brush panel");
        }
        let Some(painting) = self.view.paintings.get_mut(sheet) else { return };
        // The new layer goes beside the current one, where it would not show.
        if painting.stack.hidden_by_folder(painting.stack.active) {
            return self.refused = Some(FOLDER_HIDDEN);
        }
        painting.stack.add(&mut painting.live, None, Some(name));
        let active = painting.stack.active;
        painting.stack.list[active].decal = Some(Arc::new(decal.clone()));
        painting.stack.track(true);
        self.texture.placing.away = None;
        self.draw_decal(sheet, &decal);
        if let Some(painting) = self.view.paintings.get_mut(sheet) {
            painting.end_stroke();
            painting.touch();
        }
        self.note_painted(sheet, if is_text { "Text" } else { "Decal" });
    }

    /// The settings of the current decal, in the properties.
    pub(in super::super) fn decal_part(&mut self, ui: &mut egui::Ui) {
        let Some((sheet, layer, was)) = self.decal() else { return };
        let mut now = (*was).clone();
        let (spot, shape) = self.decal_spot(&was);
        let plane = was.on.as_ref().and_then(|on| self.plane(on));
        let real = spot.size(shape) * plane.map_or(Vec2::ONE, |plane| plane.scale(&spot));
        let mut size = real.to_array();
        let title = if matches!(now.shows, DecalShows::Words(_)) { "Text" } else { "Decal" };
        let (why, why_place) = (self.why_not_decal(false), self.why_not_decal(true));
        let fonts = &mut self.texture.placing.fonts;
        let mut is_asked = false;
        let place_rows = |ui: &mut egui::Ui| {
            let (range, unit, digits) = if was.on.is_some() { (METRES, "m", 3) } else { (TEXELS, "px", 0) };
            // One that is smaller or larger already stays so.
            let range = range.start().min(real.min_element())..=range.end().max(real.max_element());
            let row = VecRow::new("Size", &mut size).unit(unit).range(range).max_decimals(digits);
            row.speed(f64::from(real.max_element()) * SIZE_DRAG).help("Its width and height").show(ui);
            kit::slider_row(ui, "Turn", "", false, theme::slider(&mut now.spot.turn, -180.0..=180.0).max_decimals(0).suffix("°"));
        };
        let what_rows = |ui: &mut egui::Ui| {
            match &mut now.shows {
                DecalShows::Picture(stamp) => is_asked = picture_row(ui, Some(&stamp.name), CHANGES, "What this layer shows"),
                DecalShows::Words(words) => {
                    words_rows(ui, "modelling_decal_font", words, fonts);
                    kit::prop_row(ui, "Text colour", "", |ui| {
                        let [r, g, b] = words.ink;
                        let mut ink = [r, g, b, u8::MAX];
                        crate::ui::colour::button(ui, &mut ink);
                        words.ink = [ink[0], ink[1], ink[2]];
                    });
                }
            }
            theme::enabled_group(ui, why_place.is_none(), why_place.unwrap_or_default(), place_rows);
            kit::prop_row(ui, "Lays colour", "Its own colours", |ui| {
                theme::named(ui.add(kit::Checkbox::without_text(&mut now.colour)), "Lays colour");
            });
            grey_rows(ui, &mut now.greys, "Tick it to lay it down too");
        };
        kit::Fold::new(title).id_salt("modelling_decal_part").default_open(true).show(ui, |ui| {
            theme::enabled_group(ui, why.is_none(), why.unwrap_or_default(), what_rows);
        });
        if is_asked {
            self.texture.placing.asked = Some((sheet, layer));
        }
        let size = Vec2::from(size);
        if size != real && real.min_element() > 0.0 {
            now.spot = grown(now.spot, size / real);
        }
        if now != *was {
            self.change_decal(now);
        }
    }

    /// What the bottom line says while a decal follows the mouse.
    pub(in super::super) fn decal_words(&self) -> Option<String> {
        let drag = self.texture.placing.held.as_ref()?.drag.as_ref()?;
        let keeps = if drag.by_key { "Click or Enter keeps it" } else { "Let go to keep it" };
        let steps = if drag.grip == Grip::Turn { "   Shift turns in steps" } else { "" };
        Some(format!("{keeps}   Esc puts it back{steps}"))
    }
    /// Its corners on the screen, row by row, and the knob that turns it. None while it is behind the eye.
    fn on_screen(&mut self, rect: Rect, is_flat: bool) -> Option<([Pos2; 4], Pos2)> {
        let (_, decal) = self.handled(is_flat)?;
        let (spot, shape) = self.decal_spot(&decal);
        let plane = match &decal.on {
            Some(on) => Some(self.plane(on)?),
            None => None,
        };
        let shown = |p: Vec2| match &plane {
            None => Some(self.to_screen(p, rect, true)),
            Some(plane) => self.view.eye().place_of(plane.place(p)).map(|at| rect.min + vec2(at.x, at.y)),
        };
        let [a, b, c, d] = spot.corners(shape).map(shown);
        let corners = [a?, b?, c?, d?];
        let top = corners[0] + (corners[1] - corners[0]) / 2.0;
        let up = top - (corners[2] + (corners[3] - corners[2]) / 2.0);
        Some((corners, top + up.normalized() * KNOB))
    }
    fn grip_at(&mut self, pos: Pos2, rect: Rect, is_flat: bool) -> Option<Grip> {
        let (corners, knob) = self.on_screen(rect, is_flat)?;
        Some(if knob.distance(pos) <= NEAR {
            Grip::Turn
        } else if corners.iter().any(|c| c.distance(pos) <= NEAR) {
            Grip::Size
        } else if let Some((_, grip)) = sides(corners).find(|(c, _)| c.distance(pos) <= NEAR) {
            grip
        } else {
            let [a, b, c, d] = corners.map(|p| Vec2::new(p.x, p.y));
            let p = Vec2::new(pos.x, pos.y);
            return (super::holds([a, b, c], p) || super::holds([b, d, c], p)).then_some(Grip::Move);
        })
    }
    /// Its box and handles, over the picture that is drawn already. True when the mouse is on them.
    pub(in super::super) fn show_handles(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: Rect, is_flat: bool) -> bool {
        let mouse = ui.input(|i| i.pointer.hover_pos());
        self.texture.mouse = mouse.or(self.texture.mouse);
        let Some((corners, knob)) = self.on_screen(rect, is_flat).filter(|_| self.shows_handles(is_flat)) else { return false };
        let p = ui.painter_at(rect);
        let line = Line::new(1.0, theme::ACCENT);
        let [a, b, c, d] = corners;
        for (from, to) in [(a, b), (b, d), (d, c), (c, a), (a + (b - a) / 2.0, knob)] {
            p.line_segment([from, to], line);
        }
        for at in corners.into_iter().chain(sides(corners).map(|(at, _)| at)) {
            handle_box(&p, at);
        }
        p.circle(knob, KNOB_SIZE, theme::TEXT, line);
        let Some(pos) = mouse.filter(|_| resp.contains_pointer()) else { return false };
        let held = self.texture.placing.held.as_ref().and_then(|h| h.drag.as_ref()).map(|d| d.grip);
        let cursor = match held.or_else(|| self.grip_at(pos, rect, is_flat)) {
            Some(Grip::Move) => egui::CursorIcon::Move,
            Some(grip @ (Grip::Size | Grip::Wide | Grip::High)) => {
                let (across, up) = ((b - a).normalized(), (c - a).normalized());
                let way = match grip {
                    Grip::Wide => across,
                    Grip::High => up,
                    _ => {
                        let from_middle = pos - (a + (d - a) / 2.0);
                        across * from_middle.dot(across).signum() + up * from_middle.dot(up).signum()
                    }
                };
                resize_cursor(way.angle())
            }
            Some(Grip::Turn) => egui::CursorIcon::Grab,
            None => return false,
        };
        ui.ctx().set_cursor_icon(cursor);
        true
    }
}
/// Keeps a spot to the sizes that a decal can have.
fn within(spot: Spot, on_model: bool) -> Spot {
    let range = if on_model { METRES } else { TEXELS };
    Spot { height: spot.height.clamp(*range.start(), *range.end()), ..spot }
}
/// Draws a picture on a coat, with its corners there.
fn stamp(coat: &mut Coat, image: &Img, corners: [Vec2; 4]) {
    let paper = &mut coat.over;
    let (made, x, y) = mesh_render(image, &corners.map(|c| (c.x, c.y)), 2, true, (paper.w, paper.h));
    for (k, c) in made.d.chunks_exact(4).enumerate().filter(|(_, c)| c[3] > 0) {
        let k = k as i32;
        paper.put(x + k % made.w, y + k / made.w, [c[0], c[1], c[2], c[3]]);
    }
}
/// The middles of its sides, with what a drag of each does. They leave room to take hold of a corner, and of what is between.
fn sides([a, b, c, d]: [Pos2; 4]) -> impl Iterator<Item = (Pos2, Grip)> {
    let (wide, high) = (a.distance(b), a.distance(c));
    let has_room = |along: f32, across: f32| along > 5.0 * NEAR && across > 3.0 * NEAR;
    [(a, b, Grip::High), (c, d, Grip::High), (a, c, Grip::Wide), (b, d, Grip::Wide)]
        .into_iter()
        .filter(move |(.., grip)| if *grip == Grip::High { has_room(wide, high) } else { has_room(high, wide) })
        .map(|(a, b, grip)| (a + (b - a) / 2.0, grip))
}
fn read(path: &Path) -> Option<Stamp> {
    let image = crate::imgfmt::open(path).ok()?;
    // It is drawn again for every place of the mouse, and no sheet shows more of it.
    let is_large = image.width().max(image.height()) > MOST;
    let image = if is_large { image.thumbnail(MOST, MOST) } else { image }.to_rgba8();
    let (w, h) = (image.width() as i32, image.height() as i32);
    if w == 0 || h == 0 {
        return None;
    }
    let name = path.file_stem().map_or("Picture".into(), |s| s.to_string_lossy().into_owned());
    Stamp::new(name, Img { w, h, d: image.into_raw() })
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/model/screen/texture/decals/tests.rs"]
mod tests;
