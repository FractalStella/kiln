//! Sizes of a canvas: in pixels or on paper, the ready-made ones, and those that the user keeps.
use kiln_layers::machines::MACHINES;
use serde::{Deserialize, Serialize};

/// The most pixels across or down: enough for A3 at 300 pixels per inch, and what graphics cards take.
pub const MOST_SIDE: u32 = 8192;
/// The least.
pub const LEAST_SIDE: u32 = 8;
const MM_PER_INCH: f32 = 25.4;
const CM_PER_INCH: f32 = 2.54;
/// The size that is offered before any canvas was made.
const FIRST_SIDE: f32 = 1024.0;
/// How many pixels an inch has on a screen, and in print.
const SCREEN_DPI: u32 = 72;
const PRINT_DPI: u32 = 300;
/// The resolutions that are one click away, and the most that can be typed.
pub const RESOLUTIONS: [u32; 4] = [SCREEN_DPI, 150, PRINT_DPI, 600];
pub const MOST_DPI: u32 = 4800;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    Px,
    Mm,
    Cm,
    In,
}

impl Unit {
    /// Each with its short and its long name.
    pub const ALL: [(Unit, &'static str, &'static str); 4] =
        [(Unit::Px, "px", "Pixels"), (Unit::Mm, "mm", "Millimetres"), (Unit::Cm, "cm", "Centimetres"), (Unit::In, "in", "Inches")];

    pub fn short(self) -> &'static str {
        Unit::ALL.iter().find(|(unit, ..)| *unit == self).map_or("", |(_, short, _)| short)
    }
    /// How many pixels one of it is.
    pub fn pixels(self, dpi: u32) -> f32 {
        let dpi = dpi.max(1) as f32;
        match self {
            Unit::Px => 1.0,
            Unit::In => dpi,
            Unit::Mm => dpi / MM_PER_INCH,
            Unit::Cm => dpi / CM_PER_INCH,
        }
    }
    /// How many decimals it is shown with.
    pub fn decimals(self) -> usize {
        match self {
            Unit::Px => 0,
            Unit::Mm => 1,
            Unit::Cm | Unit::In => 2,
        }
    }
}

/// A size as the user gives it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Size {
    pub width: f32,
    pub height: f32,
    pub unit: Unit,
    /// Pixels per inch.
    pub dpi: u32,
}

impl Default for Size {
    fn default() -> Size {
        Size { width: FIRST_SIDE, height: FIRST_SIDE, unit: Unit::Px, dpi: SCREEN_DPI }
    }
}

impl Size {
    /// In whole pixels.
    pub fn pixels(&self) -> [u32; 2] {
        [self.width, self.height].map(|side| (side * self.unit.pixels(self.dpi)).round() as u32)
    }
    /// The same number of pixels, said in another unit.
    pub fn in_unit(&self, unit: Unit) -> Size {
        let scale = self.unit.pixels(self.dpi) / unit.pixels(self.dpi);
        Size { width: self.width * scale, height: self.height * scale, unit, dpi: self.dpi }
    }
    /// Whether a canvas can have it.
    pub fn is_possible(&self) -> bool {
        self.pixels().iter().all(|side| (LEAST_SIDE..=MOST_SIDE).contains(side))
    }
    /// Taller than wide, or wider than tall. None for a square.
    pub fn stands(&self) -> Option<Stands> {
        match self.width.total_cmp(&self.height) {
            std::cmp::Ordering::Less => Some(Stands::Portrait),
            std::cmp::Ordering::Greater => Some(Stands::Landscape),
            std::cmp::Ordering::Equal => None,
        }
    }
    /// A quarter turned.
    pub fn turned(&self) -> Size {
        Size { width: self.height, height: self.width, ..*self }
    }
    /// "210 × 297 mm".
    pub fn text(&self) -> String {
        // Whole numbers need no decimals: 210, but 215.9.
        let side = |side: f32| {
            let text = format!("{side:.0$}", self.unit.decimals());
            if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_string() } else { text }
        };
        format!("{} × {} {}", side(self.width), side(self.height), self.unit.short())
    }
}

/// Which way a canvas stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    Portrait,
    Landscape,
}

/// A ready-made size.
#[derive(Clone, Copy, Debug)]
pub struct Ready {
    pub name: &'static str,
    width: f32,
    height: f32,
    unit: Unit,
}

const fn px(name: &'static str, width: f32, height: f32) -> Ready {
    Ready { name, width, height, unit: Unit::Px }
}
const fn mm(name: &'static str, width: f32, height: f32) -> Ready {
    Ready { name, width, height, unit: Unit::Mm }
}

impl Ready {
    /// The size that it gives when `now` is there. Paper at the resolution of a screen gets one for print, and lies when what
    /// is there lies. Other sizes stand as their names say.
    pub fn size(&self, now: &Size) -> Size {
        let Ready { width, height, unit, .. } = *self;
        let is_paper = unit != Unit::Px;
        let dpi = if is_paper && now.dpi < PRINT_DPI / 2 { PRINT_DPI } else { now.dpi };
        let size = Size { width, height, unit, dpi };
        if is_paper && now.stands() == Some(Stands::Landscape) { size.turned() } else { size }
    }
}

/// The lists of ready-made sizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Game,
    Print,
    Screen,
    Retro,
}

const GAME: [Ready; 8] = [
    px("64 × 64 px", 64.0, 64.0),
    px("128 × 128 px", 128.0, 128.0),
    px("256 × 256 px", 256.0, 256.0),
    px("512 × 512 px", 512.0, 512.0),
    px("1024 × 1024 px", 1024.0, 1024.0),
    px("2048 × 2048 px", 2048.0, 2048.0),
    px("4096 × 4096 px", 4096.0, 4096.0),
    px("8192 × 8192 px", 8192.0, 8192.0),
];
const PRINT: [Ready; 8] = [
    mm("A3", 297.0, 420.0),
    mm("A4", 210.0, 297.0),
    mm("A5", 148.0, 210.0),
    mm("A6", 105.0, 148.0),
    mm("B5", 176.0, 250.0),
    mm("US Letter", 215.9, 279.4),
    mm("US Legal", 215.9, 355.6),
    mm("Postcard", 100.0, 148.0),
];
const SCREEN: [Ready; 6] = [
    px("Kiln background", 2560.0, 1440.0),
    px("HD", 1280.0, 720.0),
    px("Full HD", 1920.0, 1080.0),
    px("QHD", 2560.0, 1440.0),
    px("4K", 3840.0, 2160.0),
    px("Phone, upright", 1080.0, 1920.0),
];
/// The screens of the machines whose colours a canvas can have.
const RETRO: [Ready; MACHINES.len()] = {
    let mut all = [px("", 1.0, 1.0); MACHINES.len()];
    let mut n = 0;
    while n < all.len() {
        let [width, height] = MACHINES[n].screen;
        all[n] = px(MACHINES[n].name, width as f32, height as f32);
        n += 1;
    }
    all
};

impl Group {
    /// Each with its name, and what is in it.
    pub const ALL: [(Group, &'static str, &'static str); 4] = [
        (Group::Game, "Game", "Square sizes for textures"),
        (Group::Print, "Print", "Paper"),
        (Group::Screen, "Screen", "Monitors and phones"),
        (Group::Retro, "Retro", "The screens of old machines"),
    ];

    pub fn sizes(self) -> &'static [Ready] {
        match self {
            Group::Game => &GAME,
            Group::Print => &PRINT,
            Group::Screen => &SCREEN,
            Group::Retro => &RETRO,
        }
    }
    /// The first list that has this size.
    pub fn with(size: &Size) -> Group {
        let has = |group: &Group| group.sizes().iter().any(|ready| ready.size(size) == *size);
        Group::ALL.into_iter().map(|(group, ..)| group).find(has).unwrap_or(Group::Game)
    }
}

/// A size that the user keeps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub name: String,
    pub size: Size,
}
