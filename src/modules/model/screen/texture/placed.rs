//! The Decal and Text tools: a picture, or words made into one, is put on the view or the flat picture, where it is moved,
//! turned and sized before it is kept. Until then it is a stroke that has not ended.
use super::super::{Modelling, docks};
use super::{Does, Going, Over, Texturing};
use crate::{
    gfx::{
        lettering::{Block, Look as Letters, fonts},
        picture::{
            coat::{Coat, Inks},
            layers::text_image,
            maps::Painting,
            ops::Img,
            warp::mesh_render,
        },
    },
    modules::model::doc::Id,
    theme::{self, kit},
    ui::{
        canvas2d::{handle_box, resize_cursor},
        files,
        font_picker::FontPicker,
    },
};
use eframe::egui::{self, Event, PointerButton, Pos2, Rect, Stroke as Line, vec2};
use glam::{Mat4, Vec2};
use std::{
    hash::{Hash, Hasher},
    path::Path,
    sync::Arc,
};

/// The key of the file window that opens a decal.
const OPENS: &str = "modelling_decal";
/// How large the letters are drawn, in pixels; the picture is then made as large as it is wanted.
const EM: f32 = 256.0;
/// How tall a new decal is, and a line of new words, of the height of the view or the sheet.
const DECAL_PART: f32 = 0.3;
const LINE_PART: f32 = 0.1;
/// The least height it can be given, in pixels.
const LEAST: f32 = 4.0;
/// How many times wider or narrower than its picture it can be made.
const WIDEST: f32 = 50.0;
/// The longest side a decal keeps, in pixels.
const MOST: u32 = 2048;
/// How far from a corner and from the turning knob a press still counts, how large that knob is, and how far from its side,
/// in points.
const KNOB_SIZE: f32 = 6.0;
const NEAR: f32 = 10.0;
const KNOB: f32 = 28.0;
/// Turning with Shift goes in steps of this, in degrees.
const STEP: f32 = 15.0;

#[derive(Clone, PartialEq)]
pub(super) struct Words {
    pub(super) words: String,
    pub(super) font: String,
    pub(super) bold: bool,
    pub(super) italic: bool,
}
impl Words {
    fn picture(&self, [r, g, b]: [u8; 3]) -> Option<Img> {
        let look =
            Letters { font: self.font.clone(), size: EM, ink: [r, g, b, 255], bold: self.bold, italic: self.italic, ..Letters::default() };
        let mut block = Block::new([0.0; 2], look);
        block.rewrite(&self.words);
        text_image(&block, true)
    }
}

/// What the two tools put down, as the Brush panel shows it.
pub(super) struct Placing {
    pub(super) words: Words,
    pub(super) fonts: FontPicker,
    /// The picture of the decal, with its name.
    pub(super) decal: Option<(String, Arc<Img>)>,
}
impl Default for Placing {
    fn default() -> Placing {
        let words = Words { words: "Text".into(), font: fonts::DEFAULT.into(), bold: false, italic: false };
        Placing { words, fonts: FontPicker::default(), decal: None }
    }
}

/// Where it is: its middle and height in pixels of what it is put on, how much wider it is than its picture, and how far
/// it is turned, in degrees.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Spot {
    middle: Vec2,
    height: f32,
    wide: f32,
    pub(super) turn: f32,
}
impl Spot {
    /// Its corners row by row: the upper two, then the lower two. `shape` is how wide it is for its height.
    fn corners(&self, shape: f32) -> [Vec2; 4] {
        let half = Vec2::new(self.height * shape * self.wide, self.height) / 2.0;
        [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|c| self.middle + self.turned(half * Vec2::from(c)))
    }
    fn turned(&self, way: Vec2) -> Vec2 {
        Vec2::from_angle(self.turn.to_radians()).rotate(way)
    }
    /// Its place after a drag of `grip` from `from` to `to`.
    fn dragged(self, grip: Grip, from: Vec2, to: Vec2, is_even: bool) -> Spot {
        let (was, now) = (from - self.middle, to - self.middle);
        // How much farther the mouse is from the middle than it was, along its own sides.
        let along = Vec2::from_angle(-self.turn.to_radians());
        let grown = along.rotate(now).abs() / along.rotate(was).abs().max(Vec2::ONE);
        match grip {
            Grip::Move => Spot { middle: self.middle + to - from, ..self },
            Grip::Size => Spot { height: (self.height * now.length() / was.length().max(1.0)).max(LEAST), ..self },
            Grip::Wide => Spot { wide: (self.wide * grown.x).clamp(1.0 / WIDEST, WIDEST), ..self },
            Grip::High => {
                let height = (self.height * grown.y).max(LEAST);
                Spot { height, wide: (self.wide * self.height / height).clamp(1.0 / WIDEST, WIDEST), ..self }
            }
            Grip::Turn => {
                let turn = self.turn + was.angle_to(now).to_degrees();
                Spot { turn: (if is_even { (turn / STEP).round() * STEP } else { turn } + 180.0).rem_euclid(360.0) - 180.0, ..self }
            }
        }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Grip {
    Move,
    Size,
    /// By a side, across or up.
    Wide,
    High,
    Turn,
}

/// What is put down and not kept yet.
pub(super) struct Placed {
    image: Arc<Img>,
    /// The words and the colour the picture was made of; None for a decal.
    made_of: Option<(Words, [u8; 3], u64)>,
    pub(super) at: Spot,
    /// What is dragged: from where, and where it was then.
    grip: Option<(Grip, Vec2, Spot)>,
    /// Where it was before each change that was let go, for undo, and what undo took back.
    past: Vec<Spot>,
    ahead: Vec<Spot>,
    /// Where it was when the last change was let go.
    settled: Spot,
    coat: Coat,
    /// What was drawn last, and the camera it was seen with.
    drawn: Option<(Spot, Inks)>,
    seen: Mat4,
}
impl Placed {
    fn shape(&self) -> f32 {
        self.image.w as f32 / self.image.h.max(1) as f32
    }
    /// Makes a change that was let go a step of its own.
    fn settle(&mut self) {
        if self.at != self.settled {
            self.past.push(std::mem::replace(&mut self.settled, self.at));
            self.ahead.clear();
        }
    }
    /// Takes the last change back, or makes it again. False when there is none.
    fn step(&mut self, redo: bool) -> bool {
        self.settle();
        let (from, to) = if redo { (&mut self.ahead, &mut self.past) } else { (&mut self.past, &mut self.ahead) };
        let Some(spot) = from.pop() else { return false };
        to.push(self.at);
        (self.at, self.settled, self.grip) = (spot, spot, None);
        true
    }
    pub(super) fn can_redo(&self) -> bool {
        !self.ahead.is_empty() && self.at == self.settled
    }
    /// What tells one picture on the sheet from another: it is saved with the rest, so moving it is unsaved work.
    pub(super) fn mark(&self, inks: &Inks, to: &mut impl Hasher) {
        let Spot { middle, height, wide, turn } = self.at;
        [middle.x, middle.y, height, wide, turn].map(f32::to_bits).hash(to);
        self.seen.to_cols_array().map(f32::to_bits).hash(to);
        (Arc::as_ptr(&self.image) as usize, inks).hash(to);
    }
    pub(super) fn lay(&mut self, over: &Over, painting: &mut Painting, inks: &Inks) {
        if self.drawn.as_ref().is_some_and(|(at, with)| *at == self.at && with == inks) {
            return;
        }
        self.drawn = Some((self.at, inks.clone()));
        let corners = self.at.corners(self.shape()).map(|c| (c.x, c.y));
        let paper = &mut self.coat.over;
        paper.revert();
        paper.begin();
        let (made, x, y) = mesh_render(&self.image, &corners, 2, true, (paper.w, paper.h));
        for (k, c) in made.d.chunks_exact(4).enumerate().filter(|(_, c)| c[3] > 0) {
            let k = k as i32;
            paper.put(x + k % made.w, y + k / made.w, [c[0], c[1], c[2], c[3]]);
        }
        match over {
            Over::Model { surface, looks } => self.coat.lay(looks, &surface.sheet, painting, inks),
            Over::Flat => self.coat.lay_flat(painting, inks),
        }
    }
}

impl Texturing {
    /// What the Brush panel shows for the two tools.
    pub(super) fn placing_rows(&mut self, ui: &mut egui::Ui) {
        if self.does == Does::Decal {
            let name = self.placing.decal.as_ref().map_or("Open a picture…", |(name, _)| name.as_str());
            let tip = self
                .placing
                .decal
                .as_ref()
                .map_or("The one a click puts on the model".into(), |(name, _)| format!("{name}: choose another"));
            kit::prop_row(ui, "Picture", "The one a click puts on the model", |ui| {
                if ui.add(kit::Button::new(name).truncate()).on_hover_text(tip).clicked() {
                    files::pick(OPENS, || files::Dialog::new().add_filter("Pictures", &crate::imgfmt::EXTS));
                }
            });
        } else {
            let Placing { words, fonts, .. } = &mut self.placing;
            theme::named(
                ui.add(
                    kit::TextEdit::multiline(&mut words.words).desired_rows(2).hint_text("Your words").desired_width(ui.available_width()),
                ),
                "Words",
            );
            kit::prop_row(ui, "Font", "", |ui| {
                if let Some(id) = fonts.show(ui, "modelling_text_font", &words.font, None) {
                    words.font = id;
                }
            });
            kit::prop_row(ui, "Style", "", |ui| {
                theme::icon_toggle(ui, &mut words.bold, "bold", "Bold");
                theme::icon_toggle(ui, &mut words.italic, "italic", "Italic");
            });
        }
        let placed = self.going.as_mut().and_then(|g| g.placed.as_mut());
        let (mut none, is_there) = (0.0, placed.is_some());
        let turn = placed.map_or(&mut none, |p| &mut p.at.turn);
        theme::enabled_group(ui, is_there, "Click where it goes first", |ui| {
            kit::slider_row(ui, "Turn", "", false, theme::slider(turn, -180.0..=180.0).max_decimals(0).suffix("°"));
        });
        docks::note(ui, if is_there { "It waits until you keep it" } else { "Click where it goes" });
    }
}

impl Modelling {
    /// Opens the picture that was chosen for the decal.
    pub(in super::super) fn take_decal(&mut self) {
        let Some(path) = files::take(OPENS) else { return };
        self.give_up();
        match read(&path) {
            Some(image) => {
                let name = path.file_stem().map_or("Picture".into(), |s| s.to_string_lossy().into_owned());
                self.texture.placing.decal = Some((name, Arc::new(image)));
                self.texture.does = Does::Decal;
            }
            None => self.refused = Some("Kiln cannot read that file as a picture"),
        }
    }
    /// What waits to be kept, over the flat picture or over the view.
    fn placed(&mut self, is_flat: bool) -> Option<&mut Placed> {
        self.texture.going.as_mut().filter(|g| matches!(g.over, Over::Flat) == is_flat)?.placed.as_mut()
    }
    pub(super) fn is_placing(&self) -> bool {
        self.texture.going.as_ref().is_some_and(|g| g.placed.is_some())
    }
    /// The mouse and keys for the two tools.
    pub(super) fn place_input(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: Rect, is_flat: bool) {
        let ctx = ui.ctx();
        let is_free = !ctx.input(|i| i.key_down(egui::Key::Space));
        let was_placing = self.is_placing();
        for event in ctx.input(|i| i.events.clone()) {
            match event {
                Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers, .. }
                    if is_free && rect.contains(pos) && resp.contains_pointer() =>
                {
                    self.finish_field();
                    self.refused = None;
                    if modifiers.alt && !self.is_placing() {
                        self.press(pos, rect, is_flat, true);
                    } else {
                        self.press_placed(pos, rect, is_flat);
                    }
                }
                Event::PointerMoved(pos) => {
                    let (to, is_even) = (Vec2::from(self.on_paper(pos, rect, is_flat)), ctx.input(|i| i.modifiers.shift));
                    if let Some(p) = self.placed(is_flat)
                        && let Some((grip, from, was)) = p.grip
                    {
                        p.at = was.dragged(grip, from, to, is_even);
                    }
                }
                Event::PointerButton { button: PointerButton::Primary, pressed: false, .. } => {
                    if let Some(p) = self.placed(is_flat) {
                        p.grip = None;
                    }
                }
                _ => {}
            }
        }
        // A button that was let go where the window does not see it.
        if !ctx.input(|i| i.pointer.primary_down())
            && let Some(p) = self.placed(is_flat)
        {
            p.grip = None;
        }
        if self.placed(is_flat).is_some() {
            if theme::esc(ctx) {
                self.drop_stroke();
            } else if !theme::keys_taken(ctx) && theme::enter_pressed(ui) {
                self.end_stroke();
            }
        }
        if was_placing && !self.is_placing() {
            // Shown in this frame, not in the next.
            self.view.paintings.follow(self.work.doc());
            ctx.request_repaint();
        }
        self.keep_placed(ui.ctx(), is_flat);
    }
    /// Draws what waits. Also while the view turns or moves under it.
    pub(in super::super) fn keep_placed(&mut self, ctx: &egui::Context, is_flat: bool) {
        let Some(p) = self.placed(is_flat) else { return };
        if !ctx.input(|i| i.pointer.any_down()) && !ctx.text_edit_focused() {
            p.settle();
        }
        self.renew_placed();
        let inks = self.texture.inks();
        if let Some(g) = &mut self.texture.going {
            g.inks = inks;
        }
        self.lay_going();
    }
    /// Undo or redo of a change of what waits. False when there is none.
    pub(in super::super) fn step_placed(&mut self, redo: bool) -> bool {
        self.texture.going.as_mut().and_then(|g| g.placed.as_mut()).is_some_and(|p| p.step(redo))
    }
    pub(in super::super) fn can_redo_placed(&self) -> bool {
        self.texture.going.as_ref().and_then(|g| g.placed.as_ref()).is_some_and(Placed::can_redo)
    }
    /// What the bottom line says while something waits.
    pub(in super::super) fn placing_words(&self) -> Option<String> {
        let g = self.texture.going.as_ref().filter(|g| g.placed.is_some())?;
        let does = if g.name == "Text" { "Placing text" } else { "Placing a decal" };
        Some(format!("{does}   Enter or a click beside it keeps it   Esc takes it away   Shift turns in steps"))
    }
    /// A press takes hold of what waits, keeps it when it is beside it, or puts something new down.
    fn press_placed(&mut self, pos: Pos2, rect: Rect, is_flat: bool) {
        let at = Vec2::from(self.on_paper(pos, rect, is_flat));
        if self.is_placing() {
            let grip = self.grip_at(pos, rect, is_flat);
            match (grip, self.placed(is_flat)) {
                (Some(grip), Some(p)) => p.grip = Some((grip, at, p.at)),
                _ => self.end_stroke(),
            }
            return;
        }
        self.view.paintings.follow(self.work.doc());
        let sheet = self.sheet();
        let why = self.why_not_paint(sheet);
        let (Some(sheet), None) = (sheet, why) else { return self.refused = why };
        let is_text = self.texture.does == Does::Text;
        let (image, made_of) = if is_text {
            let of = (self.texture.placing.words.clone(), self.texture.colour, fonts::turn());
            let Some(image) = of.0.picture(of.1) else { return self.refused = Some("Type the words first, in the Brush panel") };
            (Arc::new(image), Some(of))
        } else {
            let Some((_, image)) = &self.texture.placing.decal else {
                return self.refused = Some("Open a picture first, in the Brush panel");
            };
            (image.clone(), None)
        };
        let Some((over, size, seen)) = self.paper(sheet, is_flat) else { return };
        let height = if is_text { image.h as f32 / EM * LINE_PART } else { DECAL_PART } * size.1 as f32;
        let within = if is_flat { self.takes(sheet) } else { None };
        let at = Spot { middle: at, height: height.max(LEAST), wide: 1.0, turn: 0.0 };
        let placed = Placed {
            image,
            made_of,
            at,
            grip: None,
            past: vec![],
            ahead: vec![],
            settled: at,
            coat: Coat::new(size).within(within),
            drawn: None,
            seen,
        };
        let name = if is_text { "Text" } else { "Decal" };
        let inks = self.texture.inks();
        self.texture.going = Some(Going { sheet, parts: vec![], gradient: None, placed: Some(placed), works: false, over, inks, name });
    }
    /// What a picture is put on, with its size in pixels and the camera it is seen with. None, with the reason in
    /// `refused`, when nothing there can take it.
    fn paper(&mut self, sheet: Id, is_flat: bool) -> Option<(Over, (i32, i32), Mat4)> {
        if is_flat {
            let size = self.sheet_size();
            return Some((Over::Flat, (size.x as i32, size.y as i32), Mat4::IDENTITY));
        }
        let surface = self.shown_surface(sheet)?;
        let looks = self.looks(&surface);
        let (size, seen) = (looks[0].size(), looks[0].through());
        Some((Over::Model { surface, looks }, size, seen))
    }
    /// Makes the picture again after a change of the words or the colour, and the view when that was turned: what waits
    /// stays where it is on the screen.
    fn renew_placed(&mut self) {
        let words = (self.texture.placing.words.clone(), self.texture.colour, fonts::turn());
        let size = self.view.px();
        let seen = self.view.cam.view_proj(size.0.max(1) as f32 / size.1.max(1) as f32);
        let Some(Going { sheet, over, placed: Some(p), .. }) = &mut self.texture.going else { return };
        if p.made_of.as_ref().is_some_and(|of| *of != words) {
            let line = p.at.height / p.image.h.max(1) as f32;
            // With no words it stays as it was, and gets the next ones.
            if let Some(image) = words.0.picture(words.1) {
                // Every step of it keeps its size of letters.
                let grown = image.h as f32 * line / p.at.height;
                for spot in [&mut p.at, &mut p.settled].into_iter().chain(&mut p.past).chain(&mut p.ahead) {
                    spot.height *= grown;
                }
                (p.image, p.drawn) = (Arc::new(image), None);
            }
            p.made_of = Some(words);
        }
        let sheet = *sheet;
        if matches!(over, Over::Flat) || (p.seen == seen && p.coat.size() == (size.0.max(1) as i32, size.1.max(1) as i32)) {
            return;
        }
        let Some((over, size, seen)) = self.paper(sheet, false) else { return };
        if let Some(painting) = self.view.paintings.get_mut(sheet) {
            painting.cancel_stroke();
        }
        if let Some(Going { over: was, placed: Some(p), .. }) = &mut self.texture.going {
            *was = over;
            (p.coat, p.drawn, p.seen) = (Coat::new(size), None, seen);
        }
    }
    /// Its corners on the screen, row by row, and the knob that turns it.
    fn on_screen(&mut self, rect: Rect, is_flat: bool) -> Option<([Pos2; 4], Pos2)> {
        let p = self.placed(is_flat)?;
        let corners = p.at.corners(p.shape());
        let up = p.at.turned(Vec2::NEG_Y);
        let corners = corners.map(|c| self.to_screen(c, rect, is_flat));
        let top = corners[0] + (corners[1] - corners[0]) / 2.0;
        Some((corners, top + vec2(up.x, up.y) * KNOB))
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
    /// Its box and handles, over the picture that is drawn already.
    pub(in super::super) fn show_placed(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: Rect, is_flat: bool) {
        let Some((corners, knob)) = self.on_screen(rect, is_flat) else { return };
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
        if let Some(pos) = ui.input(|i| i.pointer.hover_pos()).filter(|_| resp.contains_pointer()) {
            let held = self.placed(is_flat).and_then(|p| p.grip).map(|g| g.0);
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
                None => egui::CursorIcon::Default,
            };
            ui.ctx().set_cursor_icon(cursor);
        }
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
fn read(path: &Path) -> Option<Img> {
    let image = crate::imgfmt::open(path).ok()?;
    // It is drawn again for every place of the mouse, and no view or sheet shows more of it.
    let is_large = image.width().max(image.height()) > MOST;
    let image = if is_large { image.thumbnail(MOST, MOST) } else { image }.to_rgba8();
    let (w, h) = (image.width() as i32, image.height() as i32);
    (w > 0 && h > 0).then(|| Img { w, h, d: image.into_raw() })
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/model/screen/texture/placed/tests.rs"]
mod tests;
