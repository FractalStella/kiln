//! The one colour picker. [`button`] shows a colour and opens a card with the wheel, hue, saturation and value, a hex field
//! and a row of swatches; [`choice`] puts a module's own swatches before that button. A colour panel is built from the
//! same parts: [`wheel::wheel`], [`values`] and [`Swatches`].
//!
//! Colours are kept as the screen shows them (sRGB), also those stored as 0 to 1. A type says by its [`Colour`] whether it
//! has opacity and whether it can be no colour at all.
mod swatches;
mod values;
pub mod wheel;

pub use swatches::{Press, SWATCH_ROUND, Swatches, checker, swatch};
pub use values::{Typed, values};

use crate::{Slider, by_hand, menu};
use egui::{Color32, Context, Id, Response, Sense, Stroke, StrokeKind, Ui, Vec2};
use kiln_look::colours::TEXT;
use kiln_look::sizes::{BORDER, ICON, gap};
use kiln_look::{Icon, State, states};
use swatches::swatch_button;
use wheel::Hsv;

/// The card a colour button opens: its width, and the wheel's side in it.
const CARD_W: f32 = 240.0;
const CARD_WHEEL: f32 = 200.0;
/// The card's swatches: this many in its one row.
const CARD_SWATCHES: usize = 10;
/// How many picked colours are remembered, over all modules.
const RECENT: usize = 9;
/// The swatches the row starts with, until picked colours take their place.
const BASIC: [[u8; 3]; CARD_SWATCHES] = [
    [255, 255, 255],
    [128, 128, 128],
    [0, 0, 0],
    [214, 60, 52],
    [232, 130, 50],
    [236, 206, 90],
    [100, 170, 90],
    [70, 160, 180],
    [80, 120, 210],
    [160, 100, 200],
];
/// The side of the swatches in `choice`.
const CHOICE: f32 = ICON;

/// A colour a button can edit.
pub trait Colour {
    /// Whether it has opacity.
    const ALPHA: bool = false;
    /// Whether it can be no colour at all.
    const NONE: bool = false;
    /// Red, green, blue and opacity; `None` is no colour.
    fn rgba(&self) -> Option<[u8; 4]>;
    /// `None` is only given to a type with `NONE`.
    fn set(&mut self, rgba: Option<[u8; 4]>);
}

impl Colour for [u8; 3] {
    fn rgba(&self) -> Option<[u8; 4]> {
        Some(opaque(*self))
    }
    fn set(&mut self, rgba: Option<[u8; 4]>) {
        if let Some([r, g, b, _]) = rgba {
            *self = [r, g, b];
        }
    }
}

impl Colour for Option<[u8; 3]> {
    const NONE: bool = true;
    fn rgba(&self) -> Option<[u8; 4]> {
        self.map(opaque)
    }
    fn set(&mut self, rgba: Option<[u8; 4]>) {
        *self = rgba.map(|[r, g, b, _]| [r, g, b]);
    }
}

impl Colour for [u8; 4] {
    const ALPHA: bool = true;
    fn rgba(&self) -> Option<[u8; 4]> {
        Some(*self)
    }
    fn set(&mut self, rgba: Option<[u8; 4]>) {
        if let Some(c) = rgba {
            *self = c;
        }
    }
}

impl Colour for Color32 {
    const ALPHA: bool = true;
    fn rgba(&self) -> Option<[u8; 4]> {
        Some(self.to_srgba_unmultiplied())
    }
    fn set(&mut self, rgba: Option<[u8; 4]>) {
        if let Some([r, g, b, a]) = rgba {
            *self = Color32::from_rgba_unmultiplied(r, g, b, a);
        }
    }
}

/// A part of a colour from 0 to 1, as a byte.
fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A byte of a colour as a part from 0 to 1.
fn unit(v: u8) -> f32 {
    f32::from(v) / 255.0
}

impl Colour for [f32; 3] {
    fn rgba(&self) -> Option<[u8; 4]> {
        Some(opaque(self.map(byte)))
    }
    fn set(&mut self, rgba: Option<[u8; 4]>) {
        if let Some([r, g, b, _]) = rgba {
            *self = [r, g, b].map(unit);
        }
    }
}

impl Colour for [f32; 4] {
    const ALPHA: bool = true;
    fn rgba(&self) -> Option<[u8; 4]> {
        Some(self.map(byte))
    }
    fn set(&mut self, rgba: Option<[u8; 4]>) {
        if let Some(c) = rgba {
            *self = c.map(unit);
        }
    }
}

/// The colour without any see-through.
pub fn opaque([r, g, b]: [u8; 3]) -> [u8; 4] {
    [r, g, b, 255]
}

/// A module's own swatches, then a button for any other colour. True when it changed.
pub fn choice<C: Colour>(ui: &mut Ui, list: &[[u8; 3]], colour: &mut C) -> bool {
    let now = colour.rgba().map(|[r, g, b, _]| [r, g, b]);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(gap::XS);
        let mut changed = false;
        if C::NONE && swatch_button(ui, CHOICE, None, now.is_none()).on_hover_text("No colour").clicked() {
            colour.set(None);
            changed = true;
        }
        if let Some(Press::Pick(c)) = Swatches::new(list, CHOICE).picked(now).each(ui) {
            colour.set(Some(opaque(c)));
            changed = true;
        }
        // A colour that is one of the swatches, or none, is not shown a second time.
        let own = now.is_some_and(|c| !list.contains(&c));
        changed | other(ui, colour, "Another colour", own).changed()
    })
    .inner
}

/// A button that shows `colour` and opens the picker. `name` is what has that colour. `changed` says when it did.
pub fn button<C: Colour>(ui: &mut Ui, colour: &mut C, name: &str) -> Response {
    opener(ui, colour, name, true)
}

/// The last of a row of swatches: picks any other colour. `is_own` when that is the chosen one: then it shows that, else a plus.
pub fn other<C: Colour>(ui: &mut Ui, colour: &mut C, name: &str, is_own: bool) -> Response {
    opener(ui, colour, name, is_own).on_hover_text("Pick any colour")
}

/// `button`, or with `shows` off a plus in its place.
fn opener<C: Colour>(ui: &mut Ui, colour: &mut C, name: &str, shows: bool) -> Response {
    let mut resp = by_hand::area(ui, ui.spacing().interact_size, Sense::click(), name);
    let rect = resp.rect;
    let now = colour.rgba();
    if shows {
        swatch(ui.painter(), rect, now);
    } else {
        let state = State::of(&resp, false);
        states::control(ui.painter(), rect, state);
        Icon::Plus.draw(ui.painter(), rect.center(), state.ink());
    }
    if resp.hovered() {
        ui.painter().rect_stroke(rect, SWATCH_ROUND, Stroke::new(BORDER, TEXT), StrokeKind::Inside);
    }
    states::focus_ring(ui, &resp);
    pick(ui, colour, &mut resp);
    resp
}

/// Opens the picker at a click on what shows `colour`. `hit` says changed when that did.
fn pick<C: Colour>(ui: &mut Ui, colour: &mut C, hit: &mut Response) {
    let (id, now) = (hit.id.with("colour"), colour.rgba());
    // A type that forgets the colour of what is fully see-through gives back less than was picked.
    let kept: Option<Kept> = ui.data(|d| d.get_temp(id.with("kept")));
    let shown = kept.filter(|k| now == Some(k.read)).map_or(now, |k| Some(k.picked));
    if let Some(new) = card(ui, id, hit, shown, C::ALPHA, C::NONE)
        && new != shown
    {
        colour.set(new);
        hit.mark_changed();
        let kept = new.zip(colour.rgba()).map(|(picked, read)| Kept { picked, read });
        ui.data_mut(|d| match kept.filter(|k| k.picked != k.read) {
            Some(k) => {
                d.insert_temp(id.with("kept"), k);
            }
            None => d.remove::<Kept>(id.with("kept")),
        });
    }
}

/// The colour picked, and what the value gave back for it.
#[derive(Clone, Copy)]
struct Kept {
    picked: [u8; 4],
    read: [u8; 4],
}

/// What an open card remembers: the hue of a grey, and whether something was picked.
#[derive(Clone, Copy)]
struct Open {
    hsv: Hsv,
    picked: bool,
}

/// The card of `button`; gives the colour picked in this pass.
fn card(ui: &mut Ui, id: Id, button: &Response, now: Option<[u8; 4]>, alpha: bool, none: bool) -> Option<Option<[u8; 4]>> {
    // With no colour yet it starts at a full red, so that turning only the hue already gives a colour.
    let [r, g, b, a] = now.unwrap_or([255, 0, 0, 255]);
    let rgb = [r, g, b];
    let kept: Option<Open> = ui.data(|d| d.get_temp(id));
    let mut open = kept.unwrap_or(Open { hsv: wheel::hsv_from_rgb(rgb), picked: false });
    if now.is_some() {
        wheel::follow(&mut open.hsv, rgb);
    }
    let shown = menu::card(ui, button, |ui| {
        ui.set_width(CARD_W);
        let mut out = None;
        let mut a = a;
        let turned = ui.vertical_centered(|ui| wheel::wheel(ui, &mut open.hsv, wheel::Shape::Square, CARD_WHEEL)).inner;
        ui.add_space(gap::S);
        let typed = values(ui, &mut open.hsv, true);
        if let Some(Typed::Hex(Some(typed_a))) = typed {
            a = typed_a;
        }
        let mut dimmed = false;
        // Typed digits for an opacity the colour cannot have are dropped by its `Colour::set`.
        if alpha {
            let mut percent = unit(a) * 100.0;
            if Slider::new(&mut percent, 0.0..=100.0, "Opacity").unit(" %").decimals(0).name_inside().show(ui).changed() {
                a = byte(percent / 100.0);
                dimmed = true;
            }
        }
        if turned || typed.is_some() || dimmed {
            let [r, g, b] = wheel::rgb_from_hsv(open.hsv);
            out = Some(Some([r, g, b, a]));
        }
        ui.add_space(gap::S);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap::S;
            let row = quick_colours(ui.ctx(), CARD_SWATCHES - usize::from(none));
            let gaps = gap::S * (CARD_SWATCHES - 1) as f32;
            let side = ((CARD_W - gaps) / CARD_SWATCHES as f32).floor();
            if none && swatch_button(ui, side, None, now.is_none()).on_hover_text("No colour").clicked() {
                out = Some(None);
            }
            if let Some(Press::Pick(c)) = Swatches::new(&row, side).picked(now.map(|_| rgb)).each(ui) {
                wheel::follow(&mut open.hsv, c);
                out = Some(Some([c[0], c[1], c[2], a]));
            }
        });
        out
    });
    match shown {
        Some(out) => {
            open.picked |= out.is_some();
            ui.data_mut(|d| d.insert_temp(id, open));
            out
        }
        None => {
            if let Some(open) = kept {
                ui.data_mut(|d| d.remove::<Open>(id));
                if open.picked && now.is_some() {
                    remember(ui.ctx(), rgb);
                }
            }
            None
        }
    }
}

/// Where the colours picked last are kept.
fn recent_id() -> Id {
    Id::unique("colour_recent")
}

/// Puts a picked colour first in the row every card shows.
fn remember(ctx: &Context, colour: [u8; 3]) {
    ctx.data_mut(|d| {
        let list: &mut Vec<[u8; 3]> = d.get_persisted_mut_or_default(recent_id());
        list.retain(|c| *c != colour);
        list.insert(0, colour);
        list.truncate(RECENT);
    });
}

/// `n` swatches: the colours picked last, then the basic ones.
fn quick_colours(ctx: &Context, n: usize) -> Vec<[u8; 3]> {
    let mut row: Vec<[u8; 3]> = ctx.data_mut(|d| d.get_persisted(recent_id())).unwrap_or_default();
    for c in BASIC {
        if !row.contains(&c) {
            row.push(c);
        }
    }
    row.truncate(n);
    row
}
