//! The gradient editor: a strip of the colours with a handle under each. The module gets back what the user did
//! ([`Edit`]). The colours themselves are `kiln_base::gradient`.
use crate::hand::{drag_start, shows_grab};
use egui::epaint::{Vertex, WHITE_UV};
use egui::{Color32, Mesh, Painter, PointerButton, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use kiln_base::gradient::{READY_MADE, Stop, colour_at, evenly, tidy};
use kiln_controls::{Button, Number, by_hand, colour, tip};
use kiln_look::colours::{CONTROL, SEPARATOR, TEXT, TEXT_MUTED};
use kiln_look::sizes::{BORDER, FIELD, SELECTED_EDGE, gap};
use kiln_look::{Icon, states};

const STRIP: f32 = 28.0;
const HANDLE: Vec2 = vec2(10.0, 12.0);
const HANDLE_ROUND: f32 = 2.0;
/// One square of the checkerboard behind see-through colours.
const CHECK: f32 = 7.0;
/// How far a handle can be missed and still be taken.
const MISS: f32 = 4.0;
/// The width of a ready-made gradient.
const SWATCH: f32 = 34.0;

/// What the user did to the stops.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edit {
    /// A new stop, in the colour the gradient has there.
    Add(f32),
    Move(usize, f32),
    Delete(usize),
    Colour(usize, [u8; 4]),
    /// The whole gradient the other way round.
    Flip,
}

impl Edit {
    /// Does it to stops that keep the order they were made in; `kiln_base::gradient::tidy` sorts them for use.
    pub fn apply(self, stops: &mut Vec<Stop>) {
        match self {
            Edit::Add(at) => stops.push(Stop { at, colour: colour_at(&tidy(stops, [[0; 4]; 2]), at) }),
            Edit::Move(n, at) if n < stops.len() => stops[n].at = at,
            Edit::Colour(n, colour) if n < stops.len() => stops[n].colour = colour,
            Edit::Delete(n) if n < stops.len() => _ = stops.remove(n),
            Edit::Flip => stops.iter_mut().for_each(|s| s.at = 1.0 - s.at),
            _ => {}
        }
    }
}

/// The ready-made gradients. The stops of the one that was clicked.
pub fn ready_made(ui: &mut Ui) -> Option<Vec<Stop>> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(gap::S);
        for (name, colours) in READY_MADE {
            let resp = by_hand::area(ui, vec2(SWATCH, FIELD), Sense::click(), name);
            strip(ui.painter(), resp.rect, &evenly(colours));
            let edge = if resp.hovered() { TEXT } else { SEPARATOR };
            ui.painter().rect_stroke(resp.rect, 0.0, Stroke::new(BORDER, edge), StrokeKind::Inside);
            states::focus_ring(ui, &resp);
            if tip::titled(resp, name, "").clicked() {
                picked = Some(evenly(colours));
            }
        }
    });
    picked
}

/// Draws a gradient across `rect`, over a checkerboard. The stops need not be in order.
pub fn strip(p: &Painter, rect: Rect, stops: &[Stop]) {
    let stops = tidy(stops, [[0; 4]; 2]);
    let last = (rect.width() / 2.0).max(1.0) as usize;
    let colours: Vec<[u8; 4]> = (0..=last).map(|n| colour_at(&stops, n as f32 / last as f32)).collect();
    draw_colours(p, rect, &colours);
}

/// Draws colours spread evenly across `rect`, over a checkerboard.
fn draw_colours(p: &Painter, rect: Rect, colours: &[[u8; 4]]) {
    colour::checker(p, rect, CHECK, TEXT_MUTED, CONTROL);
    let last = colours.len().saturating_sub(1).max(1) as f32;
    let mut mesh = Mesh::default();
    for (n, [r, g, b, a]) in colours.iter().enumerate() {
        let color = Color32::from_rgba_unmultiplied(*r, *g, *b, *a);
        let x = rect.left() + rect.width() * n as f32 / last;
        mesh.vertices.extend([rect.top(), rect.bottom()].map(|y| Vertex { pos: pos2(x, y), uv: WHITE_UV, color }));
        if n > 0 {
            let k = n as u32 * 2;
            mesh.indices.extend([k - 2, k - 1, k, k - 1, k, k + 1]);
        }
    }
    p.add(Shape::mesh(mesh));
}

/// The editor. A click on the strip adds a stop, a drag of a handle moves it, a right click takes it away. Under it are
/// the colour and the place of the chosen stop, and buttons to delete it and to flip the gradient.
#[must_use = "call `show`"]
pub struct Editor<'a> {
    pub name: &'a str,
    pub stops: &'a [Stop],
    /// The colours as the owner mixes them, spread evenly, when it does that in a way of its own.
    pub colours: Option<&'a [[u8; 4]]>,
    /// It never has fewer stops than this.
    pub least: usize,
    /// The owner keeps the stops in order, so none is dragged past its neighbour.
    pub ordered: bool,
}

/// What is remembered between frames.
#[derive(Clone, Copy, Default)]
struct Chosen {
    /// Also past the last one for a moment: an owner in another program adds a stop a few frames late.
    stop: usize,
    dragged: bool,
}

impl Editor<'_> {
    /// Draws it: what the user did, if anything. [`Edit::apply`] does it.
    pub fn show(self, ui: &mut Ui) -> Option<Edit> {
        let resp = by_hand::area(ui, vec2(ui.available_width(), STRIP + HANDLE.y), Sense::click_and_drag(), self.name);
        let id = resp.id.with("chosen");
        let mut chosen: Chosen = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        let bar = Rect::from_min_size(resp.rect.min + vec2(HANDLE.x / 2.0, 0.0), vec2(resp.rect.width() - HANDLE.x, STRIP));
        let mut edit = self.press(&resp, bar, &mut chosen);
        let last = self.stops.len().saturating_sub(1);
        let now = chosen.stop.min(last);
        self.draw(ui.painter(), bar, now);
        states::focus_ring(ui, &resp);
        shows_grab(ui, resp.hover_pos().is_some_and(|at| self.near(bar, at).is_some()), resp.dragged() && chosen.dragged);
        tip::titled(resp, self.name, "Click the strip to add a colour and drag a handle to move it. Right-click takes it away");
        ui.horizontal(|ui| edit = self.fields(ui, now, &mut chosen).or(edit));
        ui.data_mut(|d| d.insert_temp(id, chosen));
        edit
    }

    /// The stop whose handle is at a place.
    fn near(&self, bar: Rect, at: Pos2) -> Option<usize> {
        let far = |s: &Stop| (bar.left() + bar.width() * s.at - at.x).abs();
        let nearest = self.stops.iter().enumerate().min_by(|a, b| far(a.1).total_cmp(&far(b.1)))?;
        (far(nearest.1) <= HANDLE.x / 2.0 + MISS && at.y > bar.bottom() - MISS).then_some(nearest.0)
    }

    fn press(&self, resp: &Response, bar: Rect, chosen: &mut Chosen) -> Option<Edit> {
        let stops = self.stops;
        let near = |at: Pos2| self.near(bar, at);
        let pointer = resp.interact_pointer_pos()?;
        let at = ((pointer.x - bar.left()) / bar.width().max(1.0)).clamp(0.0, 1.0);
        if let Some(from) = drag_start(resp) {
            // Only a drag that starts on a handle moves a stop.
            let hit = near(from).filter(|_| resp.drag_started_by(PointerButton::Primary));
            *chosen = Chosen { stop: hit.unwrap_or(chosen.stop), dragged: hit.is_some() };
        }
        if resp.clicked() {
            if let Some(n) = near(pointer) {
                chosen.stop = n;
            } else if bar.contains(pointer) {
                chosen.stop = if self.ordered { stops.iter().filter(|s| s.at < at).count() } else { stops.len() };
                return Some(Edit::Add(at));
            }
        }
        if resp.secondary_clicked()
            && stops.len() > self.least
            && let Some(n) = near(pointer)
        {
            chosen.stop = n.saturating_sub(1);
            return Some(Edit::Delete(n));
        }
        (resp.dragged() && chosen.dragged && chosen.stop < stops.len()).then(|| Edit::Move(chosen.stop, self.held(chosen.stop, at)))
    }

    /// Where stop `n` may go when it is asked to go to `at`.
    fn held(&self, n: usize, at: f32) -> f32 {
        if !self.ordered {
            return at;
        }
        let low = if n == 0 { 0.0 } else { self.stops[n - 1].at };
        let high = self.stops.get(n + 1).map_or(1.0, |s| s.at);
        at.clamp(low, high.max(low))
    }

    fn draw(&self, p: &Painter, bar: Rect, chosen: usize) {
        match self.colours {
            Some(colours) => draw_colours(p, bar, colours),
            None => strip(p, bar, self.stops),
        }
        p.rect_stroke(bar, 0.0, Stroke::new(BORDER, SEPARATOR), StrokeKind::Inside);
        let handle = |n: usize, stop: &Stop| {
            let middle = pos2(bar.left() + bar.width() * stop.at, bar.bottom() + HANDLE.y / 2.0);
            let [r, g, b, _] = stop.colour;
            let edge = if n == chosen { Stroke::new(SELECTED_EDGE, TEXT) } else { Stroke::new(BORDER, SEPARATOR) };
            p.rect(Rect::from_center_size(middle, HANDLE), HANDLE_ROUND, Color32::from_rgb(r, g, b), edge, StrokeKind::Inside);
        };
        self.stops.iter().enumerate().for_each(|(n, stop)| handle(n, stop));
        // Once more, so the chosen one is never under another.
        self.stops.get(chosen).inspect(|stop| handle(chosen, stop));
    }

    fn fields(&self, ui: &mut Ui, now: usize, chosen: &mut Chosen) -> Option<Edit> {
        let mut edit = None;
        if let Some(stop) = self.stops.get(now) {
            let mut colour = stop.colour;
            if colour::button(ui, &mut colour, "Colour of the stop").changed() {
                edit = Some(Edit::Colour(now, colour));
            }
            let mut percent = stop.at * 100.0;
            if Number::new(&mut percent, "Place of the stop").range(0.0..=100.0).unit(" %").show(ui).changed() {
                edit = Some(Edit::Move(now, self.held(now, percent / 100.0)));
            }
        }
        let delete = Button::icon(Icon::Delete, "Delete this stop").on_if(self.stops.len() > self.least);
        if delete.why_off(format!("A gradient needs at least {} stops", self.least)).show(ui).clicked() {
            chosen.stop = now.saturating_sub(1);
            edit = Some(Edit::Delete(now));
        }
        if Button::icon(Icon::Swap, "Flip the gradient").show(ui).clicked() {
            if self.ordered {
                chosen.stop = self.stops.len().saturating_sub(1) - now;
            }
            edit = Some(Edit::Flip);
        }
        edit
    }
}
