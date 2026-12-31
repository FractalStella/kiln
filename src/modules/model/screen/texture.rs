//! The Texture area: painting on the model and on its flat picture at once. A stroke is drawn over the view with a brush
//! of Kiln's library and laid on the sheet from there (`gfx::picture::coat`), so it runs on across the seams.
use super::{
    Area, Modelling, keys,
    paintings::{Paintings, Shows},
    scene,
    scene::Look as Shading,
};
use crate::{
    gfx::{
        brush::{engine, kiln, model::Brush, samples::Previews, settings::key},
        gfx3d::cast::{Look, Sheet, Texel, Tri},
        picture::{
            coat::{Coat, Inks},
            layers::{Edit, Fill},
            maps::Map,
            ops::constrain,
            panel::Thumbs,
            soft::{Group, Outline, Paints, Source, Stroke, smooth_shape},
        },
    },
    modules::model::doc::{Id, work::Mode},
    platform::tablet,
    theme,
    ui::canvas2d::checker,
    util::color::BlendSpace,
};
use eframe::egui::{self, Color32, Event, PointerButton, Pos2, Rect, Sense, StrokeKind, pos2, vec2};
use glam::{Mat4, Vec2, Vec3};
use rayon::prelude::*;
use std::{
    ops::RangeInclusive,
    sync::{Arc, OnceLock},
};

mod fill;
mod gradient;
mod open;
mod panels;
mod placed;
mod sheets;
mod strip;

/// The flat picture is one large, as the UV map is.
const WHOLE: egui::Vec2 = vec2(1.0, 1.0);
/// The air around the flat picture, in points.
const AIR: f32 = 24.0;
/// How wide a brush can be, in points of the view.
const WIDTHS: RangeInclusive<f32> = 1.0..=1000.0;
/// What the keys for a smaller and a bigger brush make of its width.
const WIDER: f32 = 1.15;
/// The checker behind a see-through sheet, in points.
const CHECKER: f32 = 8.0;
/// How far around a click the texel under it is looked for, in pixels: on a coarse sheet one covers many.
const REACHES: [f32; 4] = [1.0, 4.0, 16.0, 64.0];
/// In how many repeats of the sheet a click on the flat picture looks, each way: a broken file can have millions.
const REPEATS: usize = 100;
/// How far from what Clone stamp copies the nearest pixel that shows it can be, in texels: a coarse view skips many.
const COPIED_NEAR: f32 = 64.0;
const NO_SHEET: &str = "Make a sheet to paint on first: New sheet, under Sheets";
const ELSEWHERE: &str = "That surface is not on this sheet: pick its sheet under Sheets";

/// What the mouse does in the Texture area.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) enum Does {
    #[default]
    Paint,
    Spray,
    Erase,
    Smudge,
    Soften,
    Clone,
    Line,
    Rect,
    Ellipse,
    Text,
    Decal,
    Gradient,
    Fill,
    Pick,
}
impl Does {
    /// The groups of the strip, each tool with the name of its action in `keys` and what its tip says besides.
    const GROUPS: [&'static [(Does, &'static str, &'static str)]; 4] = [
        &[
            (Does::Paint, "paint_brush", "Paints on the model and on its flat picture"),
            (Does::Spray, "paint_spray", "Soft paint that builds up"),
            (Does::Erase, "paint_erase", "Takes away what is on this layer"),
            (Does::Fill, "paint_fill", "Fills all of an object that lies on this sheet"),
            (Does::Smudge, "paint_smudge", "Drags the paint along"),
            (Does::Clone, "paint_clone", "Copies from where you Alt+click: every stroke begins there again"),
            (Does::Soften, "paint_soften", "Blurs the paint under it"),
        ],
        &[
            (Does::Line, "paint_line", "Drag from one end to the other, with Shift in steps of 45°"),
            (Does::Rect, "paint_rect", "Drag from corner to corner, with Shift for a square"),
            (Does::Ellipse, "paint_ellipse", "Drag from corner to corner, with Shift for a circle"),
        ],
        &[
            (Does::Text, "paint_text", "Click where the words go"),
            (Does::Decal, "paint_decal", "Click where the picture goes"),
            (Does::Gradient, "paint_gradient", "Drag from the first colour to the second"),
        ],
        &[(Does::Pick, "paint_pick", "Takes the colour you click. With a brush, Alt+click does it too")],
    ];
    pub(super) fn all() -> impl Iterator<Item = &'static (Does, &'static str, &'static str)> {
        Self::GROUPS.into_iter().flatten()
    }
    /// Which of the brushes it holds.
    fn brush(self) -> Option<usize> {
        match self {
            Does::Paint | Does::Line => Some(0),
            Does::Spray => Some(1),
            Does::Erase => Some(2),
            Does::Smudge => Some(3),
            Does::Soften => Some(4),
            Does::Clone => Some(5),
            Does::Rect | Does::Ellipse | Does::Text | Does::Decal | Does::Gradient | Does::Fill | Does::Pick => None,
        }
    }
    /// The outline of a tool that is dragged from one end to the other.
    fn outline(self) -> Option<Outline> {
        match self {
            Does::Line => Some(Outline::Line),
            Does::Rect => Some(Outline::Rect),
            Does::Ellipse => Some(Outline::Ellipse),
            _ => None,
        }
    }
    /// Whether a brush of the library is one for this tool. One that looks at every layer needs Paint, and so does one
    /// that lays a pattern of single pixels.
    fn takes(self, brush: &Brush) -> bool {
        let paints = Paints::of(brush);
        let moves = engine::carries_no_paint(brush) || paints == Paints::Filter;
        !Stroke::wants_flat(brush)
            && match self {
                Does::Smudge | Does::Soften => moves,
                Does::Clone => paints.copies(),
                _ => paints == Paints::Colour && !moves,
            }
    }
}

/// What a stroke lays on one of the maps beside the colour.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Lays {
    pub(super) on: bool,
    /// 0 to 1. For bumps the middle is the surface itself.
    pub(super) value: f32,
}

impl Lays {
    fn grey(self) -> Option<u8> {
        self.on.then_some((self.value.clamp(0.0, 1.0) * 255.0).round() as u8)
    }
}

pub(super) struct Texturing {
    pub(super) does: Does,
    /// The brush, the airbrush, the eraser, and those that smudge, soften and copy.
    brushes: [Brush; 6],
    /// How wide the line around a shape is, in points of the view.
    outline: f32,
    blend: gradient::Kind,
    placing: placed::Placing,
    is_filled: bool,
    /// What Clone stamp copies: a sheet and the place on it, in texels.
    copies: Option<(Id, Vec2)>,
    colour: [u8; 3],
    second: [u8; 3],
    lays_colour: bool,
    /// In `Map::ALL`'s order.
    lays: [Lays; 3],
    pub(super) mirror: bool,
    /// The maps that show.
    pub(super) shows: Shows,
    /// The one material that takes paint. It can be gone, or on another sheet: `Modelling::only` says which one it is.
    only: Option<Id>,
    /// The sheet that is painted on. It can be gone: `Modelling::sheet` says which one it is.
    sheet: Option<Id>,
    /// Across and down, for the next sheet.
    side: u32,
    going: Option<Going>,
    /// What the pen presses with.
    force: Option<f32>,
    /// The surface that is on the sheet, with all that it was made from.
    surface: Option<(u64, Arc<Surface>)>,
    /// The flat picture as it is shown: its number, and as of which change.
    flat: Option<(u32, u32, egui::TextureHandle)>,
    pub(super) shows_lines: bool,
    /// The lines of the map as they are drawn, with the surface, the paper and the window they are for.
    lines: Option<((u64, Rect, Rect), Arc<egui::Mesh>)>,
    thumbs: Thumbs,
    samples: Previews,
    /// The brushes to pick from, as of a revision of the library.
    library: Option<(u64, Vec<Brush>)>,
    /// The layer whose name is typed.
    renaming: Option<u32>,
    /// A drag changes a fill layer now: its step comes when it is let go.
    refilled: Option<fill::Refilled>,
    /// The layer that is dragged in the list.
    held: Option<u32>,
    /// A drag changes a layer now: its step comes when it is let go.
    mixes: bool,
    /// How the view was shaded before, to go back to.
    before: Option<Shading>,
}
impl Default for Texturing {
    fn default() -> Texturing {
        let own = |id: &str| kiln::find(id).cloned().unwrap_or_else(kiln::default_brush);
        let mut texturing = Texturing {
            does: Does::default(),
            brushes: [kiln::default_brush(), own(kiln::SPRAY), kiln::default_brush(), own(kiln::SMUDGE), own(kiln::BLUR), own(kiln::CLONE)],
            outline: 6.0,
            blend: gradient::Kind::default(),
            placing: placed::Placing::default(),
            is_filled: true,
            copies: None,
            colour: [31, 111, 115],
            second: [238, 222, 180],
            lays_colour: true,
            lays: [Lays { on: false, value: 0.5 }, Lays { on: false, value: 1.0 }, Lays { on: false, value: 0.75 }],
            mirror: false,
            shows: Shows::default(),
            only: None,
            sheet: None,
            side: 2048,
            going: None,
            force: None,
            surface: None,
            flat: None,
            shows_lines: true,
            lines: None,
            thumbs: Thumbs::default(),
            samples: Previews::default(),
            library: None,
            renaming: None,
            refilled: None,
            held: None,
            mixes: false,
            before: None,
        };
        for brush in &mut texturing.brushes {
            brush.vals.set(key::SIZE, 40.0);
        }
        texturing
    }
}

/// What is on a sheet: its triangles with the object each is of, and everything else that can stand in front.
pub(super) struct Surface {
    sheet: Sheet,
    objects: Vec<Id>,
    others: Vec<[Vec3; 3]>,
    /// The edges of its faces on the sheet, for the flat picture.
    lines: Vec<[Vec2; 2]>,
    /// Which texels its triangles take, for a stroke over the flat picture that keeps to them.
    takes: OnceLock<Arc<Vec<bool>>>,
}

/// Where a stroke goes on.
enum Over {
    /// The 3D view, seen from one side or with symmetry from both.
    Model { surface: Arc<Surface>, looks: Vec<Look> },
    /// The flat picture itself.
    Flat,
}
/// A stroke that is not ended yet.
struct Going {
    sheet: Id,
    /// One for all sides of the model, or one for each when the brush works on the paint that is there.
    parts: Vec<Part>,
    /// What a gradient is drawn on, without parts.
    gradient: Option<gradient::Drag>,
    /// A decal or words that wait to be kept, also without parts.
    placed: Option<placed::Placed>,
    /// Whether the brush works on the paint that is there (`Stroke::works_on_paint`).
    works: bool,
    over: Over,
    inks: Inks,
    /// The name of its step.
    name: &'static str,
}
struct Part {
    coat: Coat,
    line: Drawn,
}
/// What the mouse draws.
enum Drawn {
    Stroke(Stroke),
    /// From where the button went down; drawn anew for every place of the mouse.
    Outline {
        of: Outline,
        from: (f32, f32),
        to: (f32, f32),
        brush: Brush,
        keeps_alpha: bool,
    },
}
impl Going {
    fn lay(&mut self, paintings: &mut Paintings) {
        let Some(painting) = paintings.get_mut(self.sheet) else { return };
        if let Some(gradient) = &self.gradient {
            return gradient.lay(&self.inks, painting);
        }
        if let Some(placed) = &mut self.placed {
            return placed.lay(&self.over, painting, &self.inks);
        }
        match &self.over {
            Over::Model { surface, looks } if self.works => {
                let mut sides: Vec<_> = self.parts.iter_mut().map(|part| &mut part.coat).zip(looks).collect();
                Coat::lay_sides(&mut sides, &surface.sheet, painting);
            }
            Over::Model { surface, looks } => {
                self.parts.iter_mut().for_each(|part| part.coat.lay(looks, &surface.sheet, painting, &self.inks));
            }
            Over::Flat => self.parts.iter_mut().for_each(|part| part.coat.lay_flat(painting, &self.inks)),
        }
    }
    fn strokes(&mut self) -> impl Iterator<Item = (&mut Stroke, &mut Coat)> {
        self.parts.iter_mut().filter_map(|part| match &mut part.line {
            Drawn::Stroke(stroke) => Some((stroke, &mut part.coat)),
            Drawn::Outline { .. } => None,
        })
    }
}

impl Part {
    /// Draws a line or shape again, from its beginning to where the mouse is.
    fn draw_outline(&mut self, colour: [u8; 3], second: [u8; 3], is_filled: bool) {
        let Drawn::Outline { of, from, to, brush, keeps_alpha } = &self.line else { return };
        let (over, width) = (&mut self.coat.over, brush.vals.num(key::SIZE));
        over.revert();
        over.begin();
        if *of == Outline::Line {
            let mut stroke = Stroke::new(brush, *from, colour, second, false, *keeps_alpha, &Group::new());
            stroke.dab(over, *from, 1.0, None);
            stroke.follow(over, *to, 1.0, None, false);
            Stroke::show_together(std::iter::once(&mut stroke), over, None);
            stroke.finish(over, None);
        } else {
            smooth_shape(over, *of, *from, *to, width, is_filled, false, Some(colour), None, BlendSpace::Gamma);
        }
    }
}
/// The pixel that shows what is nearest to `place`, a place on a sheet of `size`, which repeats.
fn nearest(places: &[Vec2], place: Vec2, size: Vec2) -> Option<usize> {
    let far = |k: usize| {
        let way = places[k] - place;
        (way - (way / size).round() * size).length_squared()
    };
    let near = (0..places.len()).into_par_iter().filter(|k| places[*k].is_finite()).map(|k| (far(k), k));
    near.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|(far, _)| *far <= COPIED_NEAR * COPIED_NEAR).map(|(_, k)| k)
}

impl Texturing {
    /// Begins what the tool draws over `coat`: `blend` is how paint mixes, `keeps` whether alpha is locked.
    fn begin(&self, mut coat: Coat, brush: &Brush, at: (f32, f32), (blend, keeps): (BlendSpace, bool), source: Option<&Source>) -> Part {
        if let Some(of) = self.does.outline() {
            let line = Drawn::Outline { of, from: at, to: at, brush: brush.clone(), keeps_alpha: keeps };
            return Part { coat, line };
        }
        // Laid as paint and taken away later, but for a brush that works on the paint itself.
        let erases = self.does == Does::Erase && Stroke::works_on_paint(brush);
        let mut stroke = Stroke::new(brush, at, self.colour, self.second, erases, keeps, &Group::new());
        stroke.blend_in(blend);
        stroke.lean(tablet::tilt().unwrap_or_default());
        stroke.barrel(tablet::barrel());
        if let Some(source) = source {
            stroke.copy_from(source.clone());
        }
        stroke.dab(&mut coat.over, at, self.force.unwrap_or(1.0), None);
        Part { coat, line: Drawn::Stroke(stroke) }
    }
    fn brush(&self) -> Option<&Brush> {
        self.does.brush().map(|k| &self.brushes[k])
    }
    fn width(&self) -> f32 {
        match self.does {
            Does::Rect | Does::Ellipse => self.outline,
            _ => self.brush().map_or(0.0, |b| b.vals.num(key::SIZE)),
        }
    }
    fn set_width(&mut self, width: f32) {
        let width = width.clamp(*WIDTHS.start(), *WIDTHS.end());
        match self.does.brush() {
            Some(k) => _ = self.brushes[k].vals.set(key::SIZE, width),
            None if self.does.outline().is_some() => self.outline = width,
            None => {}
        }
    }
    /// Whether the tool works on the paint that is there, and so leaves the maps beside the colour alone.
    fn works_on_paint(&self) -> bool {
        self.brush().is_some_and(Stroke::works_on_paint)
    }
    fn inks(&self) -> Inks {
        Inks { colour: self.lays_colour, greys: self.lays.map(Lays::grey), erase: self.does == Does::Erase }
    }
    /// Another scene is open.
    pub(super) fn forget(&mut self) {
        (self.sheet, self.going, self.surface, self.flat, self.renaming) = (None, None, None, None, None);
        self.copies = None;
        (self.only, self.held, self.refilled, self.mixes) = (None, None, None, false);
        self.thumbs.clear();
    }
}

/// Whether a triangle of the flat picture has a place in it.
fn holds([a, b, c]: [Vec2; 3], p: Vec2) -> bool {
    let side = |a: Vec2, b: Vec2| (b - a).perp_dot(p - a);
    let sides = [side(a, b), side(b, c), side(c, a)];
    sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
}

/// `holds`, also where the triangle lies in another repeat of the sheet.
fn repeats(uv: [Vec2; 3], p: Vec2) -> bool {
    let (low, high) = (uv[0].min(uv[1]).min(uv[2]) - p, uv[0].max(uv[1]).max(uv[2]) - p);
    let (low, high) = (low.ceil().as_ivec2(), high.floor().as_ivec2());
    (low.y..=high.y).take(REPEATS).any(|y| (low.x..=high.x).take(REPEATS).any(|x| holds(uv, p + Vec2::new(x as f32, y as f32))))
}

impl Modelling {
    /// The sheet that is painted on: the one picked, else that of the selected object, else the first.
    pub(super) fn sheet(&self) -> Option<Id> {
        let doc = self.work.doc();
        let picked = self.texture.sheet.filter(|id| doc.sheet(*id).is_some());
        let active = || {
            let body = doc.body(doc.mesh_of(self.work.selection().active()?)?)?;
            body.slots.iter().find_map(|m| doc.sheet_of(*m)).map(|s| s.id)
        };
        picked.or_else(active).or_else(|| doc.sheets().first().map(|s| s.id))
    }
    /// Opens the Texture area, or leaves it.
    pub(super) fn texture_on(&mut self, is_on: bool) {
        if is_on {
            if self.mode() == Mode::Edit {
                self.set_mode(Mode::Object);
            }
            // Without its material a surface shows no paint.
            if matches!(self.view.look, Shading::Wire | Shading::Solid) {
                self.texture.before = Some(std::mem::replace(&mut self.view.look, Shading::Material));
            }
        } else if let Some(look) = self.texture.before.take() {
            self.view.look = look;
        }
    }
    /// Does an action of `keys::TEXTURE`. False for those that every area has.
    pub(super) fn run_texture(&mut self, id: &str) -> bool {
        if let Some((does, ..)) = Does::all().find(|(_, name, _)| *name == id) {
            self.texture.does = *does;
            return true;
        }
        let t = &mut self.texture;
        match id {
            "swap_colours" => std::mem::swap(&mut t.colour, &mut t.second),
            "brush_smaller" => t.set_width(t.width() / WIDER),
            "brush_bigger" => t.set_width(t.width() * WIDER),
            "paint_mirror" => t.mirror ^= true,
            "new_sheet" => self.new_sheet(),
            "fill_layer" => {
                let solid = |[r, g, b]: [u8; 3]| [r, g, b, u8::MAX];
                // A pattern picked later has the second colour between its marks.
                let fill = Fill { paper: solid(t.second), ..Fill::solid(solid(t.colour)) };
                let greys = t.inks().greys;
                self.change_layers("New fill layer", |p| p.add_fill(fill, greys));
            }
            "open_in_paint" => self.open_in_paint(),
            "add_layer" => self.change_layers("New layer", |p| p.stack.add(&mut p.live, None, None)),
            "rasterize_layer" => self.rasterize_layer(),
            _ => return false,
        }
        true
    }

    /// The surface that lies on a sheet, as it shows now.
    fn surface(&mut self, sheet: Id) -> Option<Arc<Surface>> {
        self.view.finish(self.work.state());
        let only = self.only(sheet);
        let (state, results) = (self.work.state(), &self.view.results);
        let size = state.doc.sheet(sheet)?.size.map(|n| n as i32);
        let made_of = scene::painted_key(state, results, sheet, only);
        if let Some((_, surface)) = self.texture.surface.as_ref().filter(|(was, _)| *was == made_of) {
            return Some(surface.clone());
        }
        let scene::Painted { on, others, lines } = scene::painted(state, results, sheet, only);
        let (objects, tris): (Vec<Id>, Vec<Tri>) = on.into_iter().unzip();
        let surface = Arc::new(Surface { sheet: Sheet::new(tris, (size[0], size[1])), objects, others, lines, takes: OnceLock::new() });
        self.texture.surface = Some((made_of, surface.clone()));
        Some(surface)
    }
    fn look(&self, surface: &Surface) -> Look {
        self.look_turned(surface, Mat4::IDENTITY)
    }
    fn look_turned(&self, surface: &Surface, turned: Mat4) -> Look {
        let size = self.view.px();
        Look::new(&surface.sheet, &surface.others, &self.view.cam, (size.0 as i32, size.1 as i32), turned)
    }
    /// As `surface`, to paint on in the view: None, with the reason in `refused`, when no object shows the sheet.
    fn shown_surface(&mut self, sheet: Id) -> Option<Arc<Surface>> {
        let surface = self.surface(sheet)?;
        if surface.objects.is_empty() {
            self.refused = Some(match self.only(sheet) {
                Some(_) => "Nothing that shows has the one material that takes paint: pick All materials in the bar",
                None => "Nothing shows this sheet: give it to a material in Properties",
            });
            return None;
        }
        Some(surface)
    }
    /// The view of a surface, and with symmetry the one of its other side.
    fn looks(&self, surface: &Surface) -> Vec<Look> {
        let mut looks = vec![self.look(surface)];
        if self.texture.mirror {
            let about = self.work.selection().active().map_or(Mat4::IDENTITY, |id| self.work.doc().world(id));
            looks.push(self.look_turned(surface, about * Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)) * about.inverse()));
        }
        looks
    }
    /// Why nothing can be painted now.
    fn why_not_paint(&self, sheet: Option<Id>) -> Option<&'static str> {
        let Some(painting) = sheet.and_then(|id| self.view.paintings.get(id)) else {
            return Some(NO_SHEET);
        };
        let inks = self.texture.inks();
        let lays_nothing =
            !self.texture.works_on_paint() && !inks.colour && inks.greys.iter().all(Option::is_none) && !painting.stack.editing_mask();
        let layer = || painting.stack.why_not(Edit::Paint);
        layer().or(lays_nothing.then_some("Tick what the brush lays down: Colour, Rough, Metal or Bumps"))
    }

    /// Painting with the mouse or the pen. `rect` is the 3D view, or with `is_flat` the flat picture.
    pub(super) fn paint_input(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: Rect, is_flat: bool) {
        if matches!(self.texture.does, Does::Text | Does::Decal) {
            return self.place_input(ui, resp, rect, is_flat);
        }
        let ctx = ui.ctx();
        let is_even = ctx.input(|i| i.modifiers.shift);
        let is_free = !ctx.input(|i| i.key_down(egui::Key::Space));
        let mut drew = false;
        for event in tablet::merged(ctx.viewport_id(), &ctx.input(|i| i.events.clone())) {
            match event {
                Event::Touch { phase, force, .. } => self.texture.force = crate::modules::pen_force(self.texture.force, phase, force),
                Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers, .. }
                    if self.texture.going.is_none() && is_free && rect.contains(pos) && resp.contains_pointer() =>
                {
                    self.finish_field();
                    self.refused = None;
                    let picks = modifiers.alt || self.texture.does == Does::Pick;
                    self.press(pos, rect, is_flat, picks);
                    drew = true;
                }
                Event::PointerMoved(pos) if self.is_painting(is_flat) => {
                    let at = self.on_paper(pos, rect, is_flat);
                    let force = self.texture.force.unwrap_or(1.0);
                    if let Some(g) = &mut self.texture.going {
                        for (stroke, coat) in g.strokes() {
                            stroke.lean(tablet::tilt().unwrap_or_default());
                            stroke.barrel(tablet::barrel());
                            stroke.follow(&mut coat.over, at, force, None, true);
                        }
                        if let Some(gradient) = &mut g.gradient {
                            gradient.to = if is_even { constrain(true, gradient.from, at) } else { at };
                        }
                        for part in &mut g.parts {
                            if let Drawn::Outline { of, from, to, .. } = &mut part.line {
                                *to = if is_even { constrain(*of == Outline::Line, *from, at) } else { at };
                            }
                        }
                    }
                    drew = true;
                }
                Event::PointerButton { button: PointerButton::Primary, pressed: false, .. } if self.is_painting(is_flat) => {
                    self.end_stroke();
                    drew = true;
                }
                _ => {}
            }
        }
        if self.is_painting(is_flat) && theme::esc(ctx) {
            self.drop_stroke();
            drew = true;
        }
        // A press that was let go where the window does not see it, or by another button.
        if self.is_painting(is_flat) && !ctx.input(|i| i.pointer.primary_down()) {
            self.end_stroke();
            drew = true;
        }
        if let Some(g) = self.texture.going.as_mut().filter(|g| matches!(g.over, Over::Flat) == is_flat) {
            // An airbrush goes on while the pen rests.
            let force = self.texture.force.unwrap_or(1.0);
            drew = drew || g.strokes().fold(false, |rests, (stroke, coat)| stroke.rest(&mut coat.over, force, None) || rests);
            if drew {
                for (stroke, coat) in g.strokes() {
                    Stroke::show_together(std::iter::once(stroke), &mut coat.over, None);
                }
                let (colour, second, is_filled) = (self.texture.colour, self.texture.second, self.texture.is_filled);
                g.parts.iter_mut().for_each(|part| part.draw_outline(colour, second, is_filled));
                g.lay(&mut self.view.paintings);
                ctx.request_repaint();
            }
        }
        if drew {
            // Shown in this frame, not in the next.
            self.view.paintings.follow(self.work.doc());
        }
    }
    /// Lays what is going on on the sheet, shown in this frame and not in the next.
    fn lay_going(&mut self) {
        if let Some(g) = &mut self.texture.going {
            g.lay(&mut self.view.paintings);
        }
        self.view.paintings.follow(self.work.doc());
    }
    fn is_painting(&self, is_flat: bool) -> bool {
        self.texture.going.as_ref().is_some_and(|g| matches!(g.over, Over::Flat) == is_flat)
    }
    /// Where a place on the screen is in what a stroke is drawn on: pixels of the 3D view, or of the sheet.
    fn on_paper(&self, pos: Pos2, rect: Rect, is_flat: bool) -> (f32, f32) {
        if is_flat {
            let size = self.sheet_size();
            let at = self.flat.view.to_image(rect, WHOLE, pos);
            (at.x * size.x, at.y * size.y)
        } else {
            let at = (pos - rect.min) * self.view.px_per_point();
            (at.x, at.y)
        }
    }
    /// The other way round from `on_paper`.
    fn to_screen(&self, at: Vec2, rect: Rect, is_flat: bool) -> Pos2 {
        if is_flat {
            let at = at / self.sheet_size();
            self.flat.view.to_screen(rect, WHOLE, vec2(at.x, at.y))
        } else {
            let at = at / self.view.px_per_point();
            rect.min + vec2(at.x, at.y)
        }
    }
    fn sheet_size(&self) -> Vec2 {
        let size = self.sheet().and_then(|id| self.work.doc().sheet(id)).map_or([1, 1], |s| s.size);
        Vec2::new(size[0] as f32, size[1] as f32)
    }
    fn press(&mut self, pos: Pos2, rect: Rect, is_flat: bool, picks: bool) {
        self.view.paintings.follow(self.work.doc());
        let sheet = self.sheet();
        let why = if picks && sheet.is_some() { None } else { self.why_not_paint(sheet) };
        let (Some(sheet), None) = (sheet, why) else { return self.refused = why };
        let at = self.on_paper(pos, rect, is_flat);
        if picks && self.texture.does == Does::Clone {
            return self.copy_from(sheet, at, is_flat);
        }
        if picks {
            return self.pick_colour(sheet, at, is_flat);
        }
        if self.texture.does == Does::Fill {
            return self.fill_at(sheet, at, is_flat);
        }
        if self.texture.does == Does::Gradient {
            return self.begin_gradient(sheet, at, is_flat);
        }
        // As wide on the flat picture as it is on the screen, however far that is zoomed.
        let per_point = if is_flat { self.sheet_size().x / self.flat.view.zoom.max(1.0) } else { self.view.px_per_point() };
        let width = (self.texture.width() * per_point).max(1.0);
        let mut brush = self.texture.brush().cloned().unwrap_or_else(kiln::default_brush);
        brush.vals.set(key::SIZE, width);
        let over = if is_flat {
            Over::Flat
        } else {
            let Some(surface) = self.shown_surface(sheet) else { return };
            let looks = self.looks(&surface);
            Over::Model { surface, looks }
        };
        let works = Stroke::works_on_paint(&brush);
        // What shows where, for each side.
        let places: Vec<Vec<Vec2>> = match &over {
            Over::Model { surface, looks } if works => looks.iter().map(|look| look.places(&surface.sheet)).collect(),
            _ => vec![],
        };
        let source = match self.source(sheet, at, &places, &brush) {
            Ok(source) => source,
            Err(why) => return self.refused = Some(why),
        };
        let within = if is_flat { self.takes(sheet) } else { None };
        let Some(painting) = self.view.paintings.get_mut(sheet) else { return };
        let coats = match &over {
            Over::Flat if works => vec![Coat::on_flat(painting).within(within)],
            Over::Flat => vec![Coat::new(painting.size()).within(within)],
            Over::Model { looks, .. } if works => {
                looks.iter().zip(&places).map(|(look, places)| Coat::on_paint(look.size(), places, painting)).collect()
            }
            Over::Model { looks, .. } => vec![Coat::new(looks[0].size())],
        };
        let (blend, keeps) = (painting.stack.blend, works && painting.stack.keeps_alpha());
        let parts = coats.into_iter().map(|coat| self.texture.begin(coat, &brush, at, (blend, keeps), source.as_ref())).collect();
        // As its button is called.
        let does = self.texture.does;
        let name = Does::all().find(|(d, ..)| *d == does).map_or("Paint", |(_, id, _)| keys::label(&keys::TEXTURE, id));
        self.texture.going = Some(Going { sheet, parts, gradient: None, placed: None, works, over, inks: self.texture.inks(), name });
    }
    /// What a brush that copies reads, for a stroke that begins at `at`; None for any other brush. `places` says what
    /// shows in the view, and is empty over the flat picture.
    fn source(&self, sheet: Id, at: (f32, f32), places: &[Vec<Vec2>], brush: &Brush) -> Result<Option<Source>, &'static str> {
        if !Paints::of(brush).copies() {
            return Ok(None);
        }
        let place = self.texture.copies.filter(|(of, _)| *of == sheet).map(|(_, place)| place);
        let place = place.ok_or("Alt+click what to copy first")?;
        let from = match places.first() {
            None => place,
            Some(places) => {
                let (size, w) = (self.sheet_size(), self.view.px().0 as usize);
                let k = nearest(places, place, size)
                    .ok_or("What Clone stamp copies is out of sight: turn to it, or Alt+click another place")?;
                Vec2::new((k % w) as f32, (k / w) as f32)
            }
        };
        let off = from - Vec2::from(at);
        Ok(Some(Source { off: (off.x.round() as i32, off.y.round() as i32), all: None }))
    }
    /// Remembers what Clone stamp copies.
    fn copy_from(&mut self, sheet: Id, at: (f32, f32), is_flat: bool) {
        let place = if is_flat {
            Some(Vec2::from(at))
        } else {
            let Some(surface) = self.surface(sheet) else { return };
            let w = self.sheet_size().x as u32;
            self.texel_at(&surface, at.into()).map(|t| Vec2::new((t.i % w) as f32, (t.i / w) as f32) + 0.5)
        };
        match place {
            Some(place) => self.texture.copies = Some((sheet, place)),
            None => self.refused = Some(ELSEWHERE),
        }
    }
    pub(super) fn end_stroke(&mut self) {
        let Some(mut g) = self.texture.going.take() else { return };
        let t = &self.texture;
        g.parts.iter_mut().for_each(|part| part.draw_outline(t.colour, t.second, t.is_filled));
        for (stroke, coat) in g.strokes() {
            stroke.finish(&mut coat.over, None);
        }
        g.lay(&mut self.view.paintings);
        if let Some(painting) = self.view.paintings.get_mut(g.sheet) {
            painting.end_stroke();
        }
        self.note_painted(g.sheet, g.name);
    }
    /// Gives up the stroke that is going on.
    fn drop_stroke(&mut self) {
        if let Some(painting) = self.texture.going.take().and_then(|g| self.view.paintings.get_mut(g.sheet)) {
            painting.cancel_stroke();
        }
    }
    /// Makes what was done to a painting a step of the scene, so that one undo goes through both.
    pub(super) fn note_painted(&mut self, sheet: Id, name: &str) {
        // A field that is still open would be put back by the next step.
        self.finish_field();
        let Some((at, oldest)) = self.view.paintings.get(sheet).map(|p| (p.at(), p.oldest())) else { return };
        if self.work.doc().sheet(sheet).is_some_and(|s| s.painted.max(oldest) != at) {
            self.work.change(name, |state| {
                if let Some(s) = state.doc.sheet_mut(sheet) {
                    s.painted = at;
                }
            });
        }
    }
    /// The texel of the sheet at a place of the 3D view, with the look it is seen in.
    fn texel_at(&self, surface: &Surface, at: Vec2) -> Option<Texel> {
        let look = self.look(surface);
        let nearest = |reach: f32| {
            let found = look.texels(&surface.sheet, at - reach, at + reach);
            found.into_iter().min_by(|a, b| a.at.distance_squared(at).total_cmp(&b.at.distance_squared(at)))
        };
        REACHES.into_iter().find_map(nearest)
    }
    fn pick_colour(&mut self, sheet: Id, at: (f32, f32), is_flat: bool) {
        let size = self.sheet_size();
        let place = if is_flat {
            let is_in = at.0 >= 0.0 && at.1 >= 0.0 && at.0 < size.x && at.1 < size.y;
            is_in.then(|| at.1 as usize * size.x as usize + at.0 as usize)
        } else {
            let Some(surface) = self.surface(sheet) else { return };
            self.texel_at(&surface, at.into()).map(|t| t.i as usize)
        };
        let found = place.and_then(|i| self.view.paintings.picture(sheet)?.rgba.get(i * 4..i * 4 + 4));
        match found {
            Some([r, g, b, a]) if *a > 0 => self.texture.colour = [*r, *g, *b],
            Some(_) => self.refused = Some("Nothing is painted there"),
            None => self.refused = Some(if is_flat { "That is beside the sheet" } else { ELSEWHERE }),
        }
    }
    /// Fills all of an object that lies on the sheet.
    fn fill_at(&mut self, sheet: Id, at: (f32, f32), is_flat: bool) {
        let Some((surface, object)) = self.object_at(sheet, at, is_flat) else { return };
        let texels = surface.sheet.texels_of(|t| surface.objects[t] == object);
        let (inks, colour) = (self.texture.inks(), self.texture.colour);
        let Some(painting) = self.view.paintings.get_mut(sheet) else { return };
        painting.live.begin();
        inks.fill(&texels, colour, painting);
        painting.end_stroke();
        self.note_painted(sheet, "Fill");
    }
    /// The object of the sheet at a place, and what is on the sheet; None, with the reason told, where there is none.
    fn object_at(&mut self, sheet: Id, at: (f32, f32), is_flat: bool) -> Option<(Arc<Surface>, Id)> {
        let surface = self.surface(sheet)?;
        let tri = if is_flat {
            let place = Vec2::from(at) / self.sheet_size();
            surface.sheet.tris().iter().position(|t| repeats(t.uv, place))
        } else {
            self.texel_at(&surface, at.into()).map(|t| t.tri as usize)
        };
        let object = tri.map(|t| surface.objects[t]);
        if object.is_none() {
            self.refused = Some(if is_flat { "No part of the map is there" } else { ELSEWHERE });
        }
        Some((surface, object?))
    }

    /// Changes the layers of the current sheet, as one step of undo.
    pub(super) fn change_layers(&mut self, name: &str, change: impl FnOnce(&mut crate::gfx::picture::maps::Painting)) {
        self.give_up();
        self.view.paintings.follow(self.work.doc());
        let Some(sheet) = self.sheet() else { return self.refused = Some(NO_SHEET) };
        let Some(painting) = self.view.paintings.get_mut(sheet) else { return };
        change(painting);
        painting.touch();
        painting.stack.track(true);
        self.note_painted(sheet, name);
    }

    /// Where Clone stamp copies from, in either view.
    pub(super) fn copies_mark(&mut self, ui: &egui::Ui, rect: Rect, is_flat: bool) {
        let Some((sheet, place)) = self.texture.copies.filter(|_| self.texture.does == Does::Clone) else { return };
        if self.sheet() != Some(sheet) {
            return;
        }
        let at = if is_flat {
            let at = place / self.sheet_size();
            self.flat.view.to_screen(rect, WHOLE, vec2(at.x, at.y))
        } else {
            let Some(on) = self.surface(sheet).and_then(|surface| surface.sheet.on_mesh(place)) else { return };
            let (at, _, is_ahead) = self.view.cam.project(on, Vec2::new(rect.width(), rect.height()));
            if !is_ahead {
                return;
            }
            rect.min + vec2(at.x, at.y)
        };
        crate::ui::canvas2d::source_mark(&ui.painter_at(rect), at, self.texture.width() / 2.0);
    }

    /// The ring of the brush under the mouse.
    pub(super) fn brush_ring(&self, ui: &egui::Ui, resp: &egui::Response) {
        let Some(at) = ui.input(|i| i.pointer.hover_pos()).filter(|_| resp.contains_pointer() && !self.is_placing()) else { return };
        if self.texture.does.brush().is_none() || self.texture.does.outline().is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            return;
        }
        let p = ui.painter_at(resp.rect);
        let ring = self.texture.width() / 2.0;
        // Dark beside light shows on every colour.
        p.circle_stroke(at, ring + 1.0, egui::Stroke::new(1.0, theme::DOCK));
        p.circle_stroke(at, ring, egui::Stroke::new(1.0, theme::TEXT));
    }

    /// The flat picture of the sheet, with the UV map of what is on it.
    pub(super) fn flat_picture(&mut self, ui: &mut egui::Ui, rect: Rect) {
        ui.painter().rect_filled(rect, 0.0, theme::DOCK);
        let Some(sheet) = self.sheet() else {
            let what = "Nothing to paint on yet";
            let how = "A sheet holds the pictures of a material. Several materials can share one";
            if theme::empty_part(ui, rect, what, how, &["New sheet"]).is_some() {
                self.new_sheet();
            }
            return;
        };
        self.flat.view.apply_fit(rect, WHOLE, AIR);
        let resp = ui.interact(rect, ui.scope_id().with("modelling_flat_picture"), Sense::click_and_drag());
        let resp = theme::kit::name(ui, resp, "Flat picture");
        let is_moving = self.flat.view.input(ui, &resp, rect);
        if !is_moving || self.is_stroking() {
            self.paint_input(ui, &resp, rect, true);
        } else {
            self.keep_placed(ui.ctx(), true);
        }
        let paper = self.flat.view.content_rect(rect, WHOLE);
        let p = ui.painter_at(rect);
        checker(&p, paper.intersect(rect), CHECKER);
        if let Some(texture) = self.flat_texture(ui.ctx(), sheet) {
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            p.image(texture.id(), paper, whole, theme::NO_TINT);
        }
        p.rect_stroke(paper, 0.0, egui::Stroke::new(1.0, theme::TEXT_MUTED), StrokeKind::Outside);
        if self.texture.shows_lines
            && let Some(surface) = self.surface(sheet)
        {
            let key = (self.texture.surface.as_ref().map_or(0, |(made_of, _)| *made_of), paper, rect);
            let drawn = match self.texture.lines.take().filter(|(was, _)| *was == key) {
                Some((_, drawn)) => drawn,
                None => {
                    let mut drawn = egui::Mesh::default();
                    let place = |uv: Vec2| paper.min + vec2(uv.x * paper.width(), uv.y * paper.height());
                    for [a, b] in &surface.lines {
                        super::flat::line(&mut drawn, rect, place(*a), place(*b), super::flat::LINE, theme::TEXT_SECONDARY);
                    }
                    Arc::new(drawn)
                }
            };
            p.add(drawn.clone());
            self.texture.lines = Some((key, drawn));
        }
        let name = self.work.doc().sheet(sheet).map(|s| format!("{}, {} × {}", s.name, s.size[0], s.size[1]));
        super::view_text(&p, rect.min + vec2(theme::size::INSET, theme::size::GAP_M), &name.unwrap_or_default(), theme::TEXT);
        self.copies_mark(ui, rect, true);
        self.show_placed(ui, &resp, rect, true);
        self.brush_ring(ui, &resp);
    }
    /// The sheet's colour as egui draws it. Only what changed is sent again.
    fn flat_texture(&mut self, ctx: &egui::Context, sheet: Id) -> Option<egui::TextureHandle> {
        let id = self.view.paintings.flat_of(sheet);
        let (picture, touched) = (self.view.paintings.picture(id)?, self.view.paintings.touched(id)?);
        let (w, h) = (picture.w as usize, picture.h as usize);
        match &mut self.texture.flat {
            Some((of, rev, texture)) if *of == id && *rev == picture.rev => return Some(texture.clone()),
            Some((of, rev, texture)) if *of == id && *rev == touched.since && texture.size() == [w, h] => {
                let [x, y, across, down] = touched.area.map(|n| n as usize);
                let row = |y: usize| &picture.rgba[(y * w + x) * 4..(y * w + x + across) * 4];
                let part: Vec<u8> = (y..y + down).flat_map(row).copied().collect();
                let part = egui::ColorImage::from_rgba_unmultiplied([across, down], &part);
                texture.set_partial([x, y], part, egui::TextureOptions::LINEAR);
                *rev = picture.rev;
                return Some(texture.clone());
            }
            _ => {}
        }
        let texture = crate::ui::texture::upload(ctx, "modelling_sheet", [w, h], &picture.rgba, egui::TextureOptions::LINEAR);
        self.texture.flat = Some((id, picture.rev, texture.clone()));
        Some(texture)
    }

    /// What the bottom line says of the sheet, in the Texture area.
    pub(super) fn paint_facts(&self) -> Option<Vec<super::bars::Fact>> {
        let sheet = self.sheet().filter(|_| self.is_texturing())?;
        let (sheet, painting) = (self.work.doc().sheet(sheet)?, self.view.paintings.get(sheet)?);
        let stack = &painting.stack;
        let [w, h] = sheet.size;
        // Laid out from the end.
        Some(vec![
            ("Size", format!("{w} × {h}")),
            ("Layers", crate::util::text::pl(format!("{} layer(s)", stack.list.len()))),
            ("Layer", stack.list[stack.active].name.clone()),
        ])
    }
    /// The name of what waits to be kept, and what tells it from another.
    pub(super) fn waiting(&self) -> Option<(&'static str, u64)> {
        let g = self.texture.going.as_ref()?;
        let mut mark = std::hash::DefaultHasher::new();
        g.placed.as_ref()?.mark(&g.inks, &mut mark);
        Some((g.name, std::hash::Hasher::finish(&mark)))
    }
    pub(super) fn is_stroking(&self) -> bool {
        // A decal that waits leaves the mouse free for the view.
        self.texture.going.is_some() && !self.is_placing()
    }
    pub(super) fn is_texturing(&self) -> bool {
        self.area == Area::Texture
    }
}

/// How a map's value shows beside its name.
fn map_ink(value: f32) -> Color32 {
    Color32::from_gray((value.clamp(0.0, 1.0) * 255.0).round() as u8)
}
/// What each map means, for the tips.
fn map_tip(map: Map) -> &'static str {
    match map {
        Map::Rough => "How rough: 0 shines like glass, 1 is dull",
        Map::Metal => "How metal: 0 is not, 1 is bare metal",
        Map::Bumps => "How high it stands out: 0.5 is the surface itself, less goes in",
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/screen/texture/tests.rs"]
mod tests;
