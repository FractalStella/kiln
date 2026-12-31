//! The one colour picker (docs/architecture.md, "Shared pieces"). `button` shows a colour and opens a card with the
//! wheel, hue, saturation and value, a hex field and a row of swatches; `choice` puts a module's own swatches before
//! that button. Paint's Colour dock is built from the same parts: `wheel`, `values` and `Swatches`.
//!
//! Colours are kept as the screen shows them (sRGB), also those stored as 0 to 1. A type says by its `Colour` whether it
//! has opacity and whether it can be no colour at all.

pub mod wheel;

use crate::theme::{self, BORDER_WIDTH, kit, size};
use crate::util::color::{hex_digits, parse_hex, rgb_hex, to_byte};
use eframe::egui::{self, Color32, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};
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
const CHOICE: f32 = size::ICON;
/// One square of the checkerboard that shows see-through.
const CHECK: f32 = 5.0;
pub const SWATCH_ROUND: f32 = 3.0;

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
fn unit(v: u8) -> f32 {
    f32::from(v) / 255.0
}
impl Colour for [f32; 3] {
    fn rgba(&self) -> Option<[u8; 4]> {
        Some(opaque(self.map(to_byte)))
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
        Some(self.map(to_byte))
    }
    fn set(&mut self, rgba: Option<[u8; 4]>) {
        if let Some(c) = rgba {
            *self = c.map(unit);
        }
    }
}

pub fn opaque([r, g, b]: [u8; 3]) -> [u8; 4] {
    [r, g, b, 255]
}

/// Draws a colour: over a checkerboard when it is see-through, crossed out when it is none.
pub fn swatch(p: &egui::Painter, rect: Rect, colour: Option<[u8; 4]>) {
    // Swatches never show the background picture (docs/design.md); only the swatch is backed, not the panel.
    if let Some(fill) = crate::wallpaper::solid_fill(crate::wallpaper::Solid::Swatches) {
        p.rect_filled(rect, SWATCH_ROUND, fill);
    }
    let Some([r, g, b, a]) = colour else {
        let line = Stroke::new(BORDER_WIDTH, theme::TEXT_MUTED);
        p.rect_stroke(rect, SWATCH_ROUND, line, StrokeKind::Inside);
        p.line_segment([rect.left_bottom(), rect.right_top()], line);
        return;
    };
    if a < 255 {
        crate::ui::canvas2d::checker_with(p, rect, CHECK, theme::TEXT_MUTED, theme::CONTROL);
    }
    if a == 0 {
        return;
    }
    p.rect_filled(rect, SWATCH_ROUND, Color32::from_rgba_unmultiplied(r, g, b, a));
    // A thin light edge on dark colours and a dark one on light colours, so the swatch shows on the dark dock (QA-0159).
    let dark = crate::util::color::luma([r, g, b].map(unit)) < 0.5;
    let edge = if dark { theme::a(theme::TEXT, 140) } else { theme::a(theme::SHADOW, 110) };
    p.rect_stroke(rect, SWATCH_ROUND, Stroke::new(BORDER_WIDTH, edge), StrokeKind::Inside);
}

/// A swatch to click, with the light outline of a chosen tile when it is the current one.
fn swatch_button(ui: &mut Ui, side: f32, colour: Option<[u8; 4]>, picked: bool, drags: bool) -> Response {
    let sense = if drags { Sense::click_and_drag() } else { Sense::click() };
    let name = if colour.is_none() { "No colour" } else { "Colour swatch" };
    let (rect, resp) = kit::hand_drawn_selected(ui, Vec2::splat(side), sense, name, picked);
    swatch(ui.painter(), rect, colour);
    if picked || resp.hovered() {
        let edge = Stroke::new(if picked { size::SELECTED_EDGE } else { BORDER_WIDTH }, theme::TEXT);
        ui.painter().rect_stroke(rect, SWATCH_ROUND, edge, StrokeKind::Inside);
    }
    theme::focus_ring(ui, &resp);
    resp
}

/// What was done to one of `Swatches`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    Pick([u8; 3]),
    /// The right button, for a second colour.
    Second([u8; 3]),
    Remove(usize),
    /// The colour picked for one of them in its card.
    Change(usize, [u8; 3]),
    /// One dragged to the place of another.
    Move(usize, usize),
}

/// Rows of swatches, as many in a row as fit.
#[must_use = "call `show`"]
pub struct Swatches<'a> {
    list: &'a [[u8; 3]],
    side: f32,
    picked: Option<[u8; 3]>,
    second: bool,
    removable: bool,
    editable: bool,
    tip: &'a str,
    more: &'a str,
}

impl<'a> Swatches<'a> {
    pub fn new(list: &'a [[u8; 3]], side: f32) -> Self {
        Self { list, side, picked: None, second: false, removable: false, editable: false, tip: "", more: "" }
    }
    /// Marks the current colour.
    pub fn picked(mut self, colour: Option<[u8; 3]>) -> Self {
        self.picked = colour;
        self
    }
    /// A right click picks the second colour.
    pub fn second(mut self) -> Self {
        self.second = true;
        self
    }
    /// Shift and a click take one out.
    pub fn removable(mut self) -> Self {
        self.removable = true;
        self
    }
    /// A double click opens the picker on one, and a drag moves it.
    pub fn editable(mut self) -> Self {
        self.editable = true;
        self
    }
    /// What a click does, when it does not pick the colour.
    pub fn tip(mut self, tip: &'a str) -> Self {
        self.tip = tip;
        self
    }
    /// What the caller does with a click and a key held, as "key = what".
    pub fn more(mut self, more: &'a str) -> Self {
        self.more = more;
        self
    }
    pub fn show(self, ui: &mut Ui) -> Option<Press> {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(theme::SPACE_XS);
            self.each(ui)
        })
        .inner
    }
    fn each(&self, ui: &mut Ui) -> Option<Press> {
        let mut press = None;
        // Where they are, and the one that is dragged with whether it is let go.
        let (mut places, mut dragged) = (vec![], None);
        for (i, c) in self.list.iter().enumerate() {
            let resp = swatch_button(ui, self.side, Some(opaque(*c)), self.picked == Some(*c), self.editable);
            places.push(resp.rect);
            let mut tip = rgb_hex(*c);
            if !self.tip.is_empty() {
                tip += ": ";
                tip += self.tip;
            }
            if self.second {
                tip += "  ·  click = primary, right-click = secondary";
            }
            if self.removable {
                tip += ", Shift+click = remove";
            }
            if self.editable {
                tip += ", double-click = change, drag = move";
            }
            if !self.more.is_empty() {
                tip += ", ";
                tip += self.more;
            }
            let resp = resp.on_hover_text(tip);
            if resp.clicked() {
                let remove = self.removable && ui.input(|i| i.modifiers.shift);
                press = Some(if remove { Press::Remove(i) } else { Press::Pick(*c) });
            }
            if self.second && resp.secondary_clicked() {
                press = Some(Press::Second(*c));
            }
            if self.editable {
                let mut now = *c;
                if change(ui, &resp, &mut now) {
                    press = Some(Press::Change(i, now));
                }
                if drag_scrolls(ui, &resp) {
                    ui.scroll_with_delta(Vec2::Y * resp.drag_delta().y);
                } else if resp.dragged() || resp.drag_stopped() {
                    dragged = Some((i, resp.drag_stopped()));
                }
            }
        }
        if let Some((from, stopped)) = dragged
            && let Some(at) = ui.ctx().pointer_latest_pos()
            && let Some(to) = places.iter().position(|r| r.contains(at)).filter(|to| *to != from)
        {
            let edge = Stroke::new(size::SELECTED_EDGE, theme::SELECTED_EDGE);
            ui.painter().rect_stroke(places[to], SWATCH_ROUND, edge, StrokeKind::Outside);
            if stopped {
                press = Some(Press::Move(from, to));
            }
        }
        press
    }
}

/// Whether the drag of swatch `resp` scrolls the list it is in: one with a pen or a finger that began up or down. One that
/// began sideways, or with the mouse, takes the swatch along.
fn drag_scrolls(ui: &Ui, resp: &Response) -> bool {
    let id = resp.id.with("scrolls");
    if resp.drag_started() {
        let way = resp.total_drag_delta().unwrap_or_default();
        let scrolls = ui.input(|i| i.any_touches()) && way.y.abs() > way.x.abs();
        ui.data_mut(|d| d.insert_temp(id, scrolls));
    }
    ui.data(|d| d.get_temp(id)).unwrap_or(false)
}

/// The picker of a swatch that a click does something else with: a double click on it opens the card. True when `colour`
/// changed.
pub fn change(ui: &mut Ui, swatch: &Response, colour: &mut [u8; 3]) -> bool {
    card_of(ui, swatch, crate::ui::menu::of(swatch).stays_open().on_double_click(), colour)
}

/// `change` for a swatch that is there to be changed: one click opens the card.
pub fn change_at_once(ui: &mut Ui, swatch: &Response, colour: &mut [u8; 3]) -> bool {
    card_of(ui, swatch, crate::ui::menu::of(swatch).stays_open(), colour)
}

fn card_of(ui: &mut Ui, swatch: &Response, menu: crate::ui::menu::Menu, colour: &mut [u8; 3]) -> bool {
    let new = card(ui, swatch.id.with("colour"), Some(opaque(*colour)), false, false, |_, add| menu.show(add).map(|r| r.inner));
    let Some(Some([r, g, b, _])) = new else { return false };
    let was = std::mem::replace(colour, [r, g, b]);
    *colour != was
}

/// A module's own swatches, then a button for any other colour. True when it changed.
pub fn choice<C: Colour>(ui: &mut Ui, list: &[[u8; 3]], colour: &mut C) -> bool {
    let now = colour.rgba().map(|[r, g, b, _]| [r, g, b]);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(theme::SPACE_XS);
        let mut changed = false;
        if C::NONE && swatch_button(ui, CHOICE, None, now.is_none(), false).on_hover_text("No colour").clicked() {
            colour.set(None);
            changed = true;
        }
        if let Some(Press::Pick(c)) = Swatches::new(list, CHOICE).picked(now).each(ui) {
            colour.set(Some(opaque(c)));
            changed = true;
        }
        // A colour that is one of the swatches, or none, is not shown a second time.
        let own = now.is_some_and(|c| !list.contains(&c));
        changed | opener(ui, colour, own).on_hover_text("Pick any colour").changed()
    })
    .inner
}

/// A button that shows `colour` and opens the picker. Its response says `changed` when the colour did.
pub fn button<C: Colour>(ui: &mut Ui, colour: &mut C) -> Response {
    opener(ui, colour, true)
}

/// `button`, or with `shows` off a plus in its place.
fn opener<C: Colour>(ui: &mut Ui, colour: &mut C, shows: bool) -> Response {
    let (rect, mut resp) = kit::hand_drawn(ui, ui.spacing().interact_size, Sense::click(), "Colour");
    let now = colour.rgba();
    if shows {
        swatch(ui.painter(), rect, now);
    } else {
        let state = theme::look::State::of(&resp, false);
        theme::look::control(ui.painter(), rect, state);
        theme::glyph(ui.painter(), "plus", rect.center(), state.ink());
    }
    if resp.hovered() {
        ui.painter().rect_stroke(rect, SWATCH_ROUND, Stroke::new(BORDER_WIDTH, theme::TEXT), StrokeKind::Inside);
    }
    theme::focus_ring(ui, &resp);
    let id = resp.id.with("colour");
    // A type that forgets the colour of what is fully see-through gives back less than was picked.
    let kept: Option<Kept> = ui.data(|d| d.get_temp(id.with("kept")));
    let shown = kept.filter(|k| now == Some(k.read)).map_or(now, |k| Some(k.picked));
    if let Some(new) = card(ui, id, shown, C::ALPHA, C::NONE, |ui, add| crate::ui::menu::card(ui, &resp, add))
        && new != shown
    {
        colour.set(new);
        resp.mark_changed();
        let kept = new.zip(colour.rgba()).map(|(picked, read)| Kept { picked, read });
        ui.data_mut(|d| match kept.filter(|k| k.picked != k.read) {
            Some(k) => {
                d.insert_temp(id.with("kept"), k);
            }
            None => d.remove::<Kept>(id.with("kept")),
        });
    }
    resp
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

/// The colours a card gives when one was picked in this pass.
type Picked = Option<Option<[u8; 4]>>;

/// The picker's card, drawn by `under` while it is open; gives the colour picked in this pass.
fn card(
    ui: &mut Ui,
    id: egui::Id,
    now: Option<[u8; 4]>,
    alpha: bool,
    none: bool,
    under: impl FnOnce(&Ui, &mut dyn FnMut(&mut Ui) -> Picked) -> Option<Picked>,
) -> Picked {
    // With no colour yet it starts at a full red, so that turning only the hue already gives a colour.
    let [r, g, b, a] = now.unwrap_or([255, 0, 0, 255]);
    let rgb = [r, g, b];
    let kept: Option<Open> = ui.data(|d| d.get_temp(id));
    let mut open = kept.unwrap_or(Open { hsv: wheel::hsv_from_rgb(rgb), picked: false });
    if now.is_some() {
        wheel::follow(&mut open.hsv, rgb);
    }
    let shown = under(ui, &mut |ui: &mut Ui| {
        ui.set_width(CARD_W);
        let mut out = None;
        let mut a = a;
        let turned = ui.vertical_centered(|ui| wheel::wheel(ui, &mut open.hsv, wheel::Shape::Square, CARD_WHEEL)).inner;
        ui.add_space(size::GAP_S);
        let typed = values(ui, &mut open.hsv, true);
        if let Some(Typed::Hex(Some(typed_a))) = typed {
            a = typed_a;
        }
        let mut dimmed = false;
        // Typed digits for an opacity the colour cannot have are dropped by its `Colour::set`.
        if alpha {
            let mut percent = unit(a) * 100.0;
            if ui.add(theme::BarSlider::new(&mut percent, 0.0..=100.0, "Opacity").suffix(" %")).changed() {
                a = to_byte(percent / 100.0);
                dimmed = true;
            }
        }
        if turned || typed.is_some() || dimmed {
            let [r, g, b] = wheel::rgb_from_hsv(open.hsv);
            out = Some(Some([r, g, b, a]));
        }
        ui.add_space(size::GAP_S);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = size::GAP_S;
            let row = quick_colours(ui.ctx(), CARD_SWATCHES - usize::from(none));
            let gaps = size::GAP_S * (CARD_SWATCHES - 1) as f32;
            let side = ((CARD_W - gaps) / CARD_SWATCHES as f32).floor();
            if none && swatch_button(ui, side, None, now.is_none(), false).on_hover_text("No colour").clicked() {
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

/// One row of `n` colours at hand, for a tool strip: those picked last in any module, then the basic ones. A right click
/// picks the second colour.
pub fn quick(ui: &mut Ui, n: usize, now: [u8; 3]) -> Option<Press> {
    let row = quick_colours(ui.ctx(), n);
    Swatches::new(&row, size::ICON).picked(Some(now)).second().show(ui)
}

fn recent_id() -> egui::Id {
    egui::Id::unique("colour_recent")
}

/// Puts a picked colour first in the row every card shows.
fn remember(ctx: &egui::Context, colour: [u8; 3]) {
    ctx.data_mut(|d| {
        let list: &mut Vec<[u8; 3]> = d.get_persisted_mut_or_default(recent_id());
        list.retain(|c| *c != colour);
        list.insert(0, colour);
        list.truncate(RECENT);
    });
}

/// `n` swatches: the colours picked last, then the basic ones.
fn quick_colours(ctx: &egui::Context, n: usize) -> Vec<[u8; 3]> {
    let mut row: Vec<[u8; 3]> = ctx.data_mut(|d| d.get_persisted(recent_id())).unwrap_or_default();
    for c in BASIC {
        if !row.contains(&c) {
            row.push(c);
        }
    }
    row.truncate(n);
    row
}

/// How `values` changed the colour.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Typed {
    /// One of hue, saturation and value.
    Value,
    /// The hex field, with the opacity when it had eight digits.
    Hex(Option<u8>),
}

/// How much of `values`' row the hex gets, a number field being 1: seven letters show whole in the narrowest dock.
const HEX_SHARE: f32 = 1.3;
const HEX_MARGIN: egui::Vec2 = vec2(size::GAP_S, theme::SPACE_XS);

/// The widths of a number field and of the hex field of `values` in a row `width` wide. Pure.
fn value_widths(width: f32) -> (f32, f32) {
    const NUMBERS: f32 = 3.0;
    let room = width - size::GAP_S * NUMBERS;
    let number = (room / (NUMBERS + HEX_SHARE)).floor().max(1.0);
    (number, (room - number * NUMBERS).max(1.0))
}

/// One row over the whole width: hue, saturation, value and the hex. `live` takes a hex as soon as it is whole, for a
/// card that a click outside closes; without it Enter or leaving the field takes it and Esc does not.
pub fn values(ui: &mut Ui, hsv: &mut Hsv, live: bool) -> Option<Typed> {
    let (w, hex_w) = value_widths(ui.available_width());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = size::GAP_S;
        // "H 360°" fits a narrow dock's field.
        ui.spacing_mut().button_padding.x = size::GAP_S;
        let mut typed = None;
        for (i, (letter, sign, top, tip)) in
            [("H ", "°", 360.0, "Hue"), ("S ", "%", 100.0, "Saturation"), ("V ", "%", 100.0, "Value: how bright it is")]
                .into_iter()
                .enumerate()
        {
            let mut v = hsv[i] * top;
            let field = theme::drag_value(&mut v).range(0.0..=top).max_decimals(0).prefix(letter).suffix(sign);
            if ui.add_sized(vec2(w, size::CONTROL), field).on_hover_text(tip).changed() {
                hsv[i] = v / top;
                typed = Some(Typed::Value);
            }
        }
        if let Some(c) = hex_field(ui, wheel::rgb_from_hsv(*hsv), hex_w, live) {
            wheel::follow(hsv, c.rgb);
            typed = Some(Typed::Hex(c.alpha));
        }
        typed
    })
    .inner
}

/// What a hex field reads: the opacity only when it was typed.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Hex {
    rgb: [u8; 3],
    alpha: Option<u8>,
}

fn read_hex(text: &str) -> Option<Hex> {
    let [r, g, b, a] = parse_hex(text)?;
    Some(Hex { rgb: [r, g, b], alpha: (hex_digits(text).len() == 8).then_some(a) })
}

/// What is being typed in a hex field.
#[derive(Clone)]
struct HexText {
    text: String,
    /// The colour it was made from.
    from: [u8; 3],
    /// The pass it was last drawn in: a card closed meanwhile leaves it behind.
    pass: u64,
}

impl HexText {
    /// Whether the field still shows it. A colour changed elsewhere (the wheel, a swatch) while the field has the focus
    /// takes its place, or leaving the field would set the old one again.
    fn holds(&self, cur: [u8; 3], pass: u64) -> bool {
        self.pass + 1 >= pass && (self.from == cur || read_hex(&self.text).is_some_and(|c| c.rgb == cur))
    }
}

fn hex_field(ui: &mut Ui, cur: [u8; 3], width: f32, live: bool) -> Option<Hex> {
    let id = ui.make_persistent_id("hex");
    let pass = ui.ctx().cumulative_pass_nr();
    let typing: Option<HexText> = ui.data(|d| d.get_temp(id));
    let mut text = typing.filter(|t| t.holds(cur, pass)).map_or_else(|| rgb_hex(cur), |t| t.text);
    let field = kit::TextEdit::singleline(&mut text)
        .id(id)
        .font(egui::FontId::monospace(theme::text::SMALL))
        .align(egui::Align2::LEFT_CENTER)
        .margin(HEX_MARGIN)
        .hint_text("#ff7a2e");
    let r = ui.add_sized(vec2(width, size::CONTROL), field).on_hover_text("The colour as hex");
    let mut out = None;
    if r.has_focus() {
        // Three digits may be the start of six: those wait for Enter.
        if live && r.changed() && hex_digits(&text).len() >= 6 {
            out = read_hex(&text);
        }
        ui.data_mut(|d| d.insert_temp(id, HexText { text, from: cur, pass }));
    } else if r.lost_focus() {
        out = hex_commit(&text, cur, theme::enter_pressed(ui), theme::esc_pressed(ui.ctx()));
        ui.data_mut(|d| d.remove::<HexText>(id));
    }
    out
}

/// The colour a hex field sets when it loses focus with `text` in it, the colour being `cur`: Enter sets what it
/// reads, Esc nothing, and a click away only a colour that was typed, so leaving the field untouched keeps a
/// transparent brush colour transparent. None also when the text is not a colour.
fn hex_commit(text: &str, cur: [u8; 3], enter: bool, escape: bool) -> Option<Hex> {
    if escape {
        return None;
    }
    let c = read_hex(text)?;
    (enter || c.alpha.is_some() || c.rgb != cur).then_some(c)
}

#[cfg(test)]
#[path = "../../tests/unit/ui/colour.rs"]
mod tests;
