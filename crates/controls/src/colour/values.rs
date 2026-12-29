//! One row of numbers for a colour: its hue, saturation and value, and its hex.
use super::wheel::{self, Hsv};
use crate::{Field, Number};
use egui::{FontId, Key, Ui, Vec2, vec2};
use kiln_base::colour::{parse_hex, rgb_hex};
use kiln_look::sizes::{CONTROL as HIGH, gap, text};

/// The digits of a hex as they are typed, with or without a "#".
fn hex_digits(text: &str) -> &str {
    text.trim().trim_start_matches('#')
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
const HEX_MARGIN: Vec2 = vec2(gap::S, gap::XS);

/// The widths of a number field and of the hex field of `values` in a row `width` wide.
fn value_widths(width: f32) -> (f32, f32) {
    const NUMBERS: f32 = 3.0;
    let room = width - gap::S * NUMBERS;
    let number = (room / (NUMBERS + HEX_SHARE)).floor().max(1.0);
    (number, (room - number * NUMBERS).max(1.0))
}

/// One row over the whole width: hue, saturation, value and the hex. `live` takes a hex as soon as it is whole, for a
/// card that a click outside closes; without it Enter or leaving the field takes it and Esc does not.
pub fn values(ui: &mut Ui, hsv: &mut Hsv, live: bool) -> Option<Typed> {
    let (w, hex_w) = value_widths(ui.available_width());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap::S;
        // "H 360°" fits a narrow dock's field.
        ui.spacing_mut().button_padding.x = gap::S;
        let mut typed = None;
        for (i, (letter, sign, top, name)) in
            [("H ", "°", 360.0, "Hue"), ("S ", "%", 100.0, "Saturation"), ("V ", "%", 100.0, "Value")].into_iter().enumerate()
        {
            let mut v = hsv[i] * top;
            let field = Number::new(&mut v, name).range(0.0..=top).decimals(0).before(letter).unit(sign).size(vec2(w, HIGH)).tip(name);
            if ui.allocate_ui(vec2(w, HIGH), |ui| field.show(ui)).inner.changed() {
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

/// The colour that a text says.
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

/// The field with the colour as hex.
fn hex_field(ui: &mut Ui, cur: [u8; 3], width: f32, live: bool) -> Option<Hex> {
    let id = ui.make_persistent_id("hex");
    let pass = ui.ctx().cumulative_pass_nr();
    let typing: Option<HexText> = ui.data(|d| d.get_temp(id));
    let mut words = typing.filter(|t| t.holds(cur, pass)).map_or_else(|| rgb_hex(cur), |t| t.text);
    let font = FontId::monospace(text::SMALL);
    let field = Field::line(&mut words, "Hex").id(id).hint("#ff7a2e").width(width).tip("The colour as hex");
    let r = ui.allocate_ui(vec2(width, HIGH), |ui| field.with(|edit| edit.font(font).margin(HEX_MARGIN)).show(ui)).inner;
    let mut out = None;
    if r.has_focus() {
        // Three digits may be the start of six: those wait for Enter.
        if live && r.changed() && hex_digits(&words).len() >= 6 {
            out = read_hex(&words);
        }
        ui.data_mut(|d| d.insert_temp(id, HexText { text: words, from: cur, pass }));
    } else if r.lost_focus() {
        out = hex_commit(&words, cur, ui.input(|i| i.key_pressed(Key::Enter)), ui.input(|i| i.key_pressed(Key::Escape)));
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
