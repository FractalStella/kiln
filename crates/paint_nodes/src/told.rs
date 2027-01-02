//! What nodes show that say something of a picture, and give nothing of it by a dot.

use kiln_base::text::count;
use kiln_filters::looks::MOST_COLOURS;
use kiln_layers::Pixels;
use kiln_nodes::form::Thing;

/// Lines of words.
#[derive(Clone, Debug, PartialEq)]
pub struct Facts(pub Vec<String>);

/// What can be said of a picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub size: [u32; 2],
    /// How many colours it has, [`MOST_COLOURS`] + 1 when there are more than that.
    pub colours: usize,
    /// How many of its pixels are see-through, at least a little.
    pub clear: usize,
}

/// A picture of three tones, and how much of it each takes: dark, middle and light, from 0 to 1.
#[derive(Clone, Debug)]
pub struct Toned {
    pub picture: Pixels,
    pub shares: [f32; 3],
}

/// Two pictures in one place, with a line between them that the user drags.
#[derive(Clone, Debug)]
pub struct Compared {
    pub before: Pixels,
    pub after: Pixels,
}

/// How close the colours of each picture are to those of the first one, in the order of the wires.
#[derive(Clone, Debug, PartialEq)]
pub struct Matches(pub Vec<Match>);

/// The colours of one picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    /// From 0 to 1.
    pub close: f32,
    /// Its main colours, each with the part of it that it takes.
    pub colours: Vec<([u8; 3], f32)>,
}

impl Thing for Facts {}
impl Thing for Info {}
impl Thing for Toned {}
impl Thing for Compared {}
impl Thing for Matches {}

impl Info {
    /// It in words, for a picture that is printed with so many pixels to an inch.
    pub fn facts(&self, dpi: f32) -> Facts {
        const CENTIMETRES: f32 = 2.54;
        let [w, h] = self.size;
        let [wide, high] = self.size.map(|side| side as f32 / dpi.max(1.0) * CENTIMETRES);
        let colours = if self.colours > MOST_COLOURS { format!("Over {MOST_COLOURS} colours") } else { count(self.colours, "colour") };
        let part = self.clear as f32 / (w as f32 * h as f32).max(1.0) * 100.0;
        let see_through = match self.clear {
            0 => "Nothing see-through".into(),
            _ if part < 1.0 => "Under 1% see-through".into(),
            _ => format!("{part:.0}% see-through"),
        };
        // Old graphics cards and some ways to make textures smaller want both sides to be powers of two.
        let is_power = w.is_power_of_two() && h.is_power_of_two();
        Facts(vec![
            format!("{w} × {h} pixels"),
            format!("{wide:.1} × {high:.1} cm at {dpi} dpi"),
            colours,
            see_through,
            if is_power { "Power-of-two size" } else { "Not a power-of-two size" }.into(),
        ])
    }
}
