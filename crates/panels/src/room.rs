//! What shows when there is little room. The room decides, not the size of the window: the docks at the sides get narrower
//! first, then the left one becomes a strip of icons, then the right one; in a column that is too short, the docks used
//! longest ago fold. The layout the user made is not changed by any of this.
use crate::layout::Side;
use egui::{Context, Id, Vec2, vec2};
use kiln_look::sizes::{SEAM, TOOL, TOOL_HEIGHT, gap};
use serde::{Deserialize, Serialize};

/// How wide docks at the left and right start and may go, or how high those at the top and bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub start: f32,
    pub least: f32,
    pub most: f32,
}

impl Room {
    /// A list of short names.
    pub const NARROW: Room = Room { start: 190.0, least: 160.0, most: 280.0 };
    /// Most docks at the left.
    pub const MEDIUM: Room = Room { start: 260.0, least: 200.0, most: 380.0 };
    /// Rows with a name, a picture and buttons.
    pub const WIDE: Room = Room { start: 330.0, least: 260.0, most: 480.0 };
    /// Rows of a name and a slider, which are cut in less.
    pub const TOOLS: Room = Room { start: 260.0, least: 256.0, most: 420.0 };
    /// Every dock at the right.
    pub const RIGHT: Room = Room { start: 344.0, least: 256.0, most: 480.0 };
    /// Docks at the top and bottom.
    pub const ROW: Room = Room { start: 120.0, least: 60.0, most: 300.0 };
}

/// The sizes docks may have in a module.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rooms {
    pub left: Room,
    /// At the top and bottom.
    pub row: Room,
}

impl Rooms {
    /// Those at `side`.
    pub fn at(self, side: Side) -> Room {
        match side {
            Side::Left => self.left,
            Side::Right => Room::RIGHT,
            Side::Top | Side::Bottom => self.row,
        }
    }
}

/// The size of a panel that floats or opens as a card, when its module says no other.
pub(crate) const CARD: Vec2 = vec2(280.0, 420.0);

/// How the docks of all of Kiln follow the size of the window. It is chosen in the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fit {
    #[default]
    Window,
    Docks,
    Strips,
}

impl Fit {
    pub const ALL: [Fit; 3] = [Fit::Window, Fit::Docks, Fit::Strips];

    /// Its name in the settings.
    pub fn name(self) -> &'static str {
        match self {
            Fit::Window => "Follow the window",
            Fit::Docks => "Docks",
            Fit::Strips => "Icon strips",
        }
    }

    /// What it does, for its tooltip.
    pub fn tip(self) -> &'static str {
        match self {
            Fit::Window => "Panels get narrower in a small window, then become a strip of icons",
            Fit::Docks => "Panels get narrower but never become a strip of icons",
            Fit::Strips => "Panels are always a strip of icons. A click on one opens it",
        }
    }

    /// The one in use.
    pub fn of(ctx: &Context) -> Fit {
        ctx.data(|data| data.get_temp(Id::NULL)).unwrap_or_default()
    }

    /// Uses it for every module from now on. Kiln calls it when it starts and when the setting changes.
    pub fn apply(self, ctx: &Context) {
        ctx.data_mut(|data| data.insert_temp(Id::NULL, self));
    }
}

/// What one side of the work shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Shown {
    Nothing,
    /// Docks this wide.
    Docks(f32),
    /// A strip of icons this wide.
    Strip(f32),
}

impl Shown {
    /// The room it takes from the work.
    fn width(self) -> f32 {
        match self {
            Shown::Nothing => 0.0,
            Shown::Docks(width) | Shown::Strip(width) => width,
        }
    }
}

/// What the docks at the left or right ask for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Wish {
    pub width: f32,
    pub least: f32,
    /// Not even one open dock and the headers of the others fit the height.
    pub too_short: bool,
    /// The width of its strip of icons.
    pub strip: f32,
}

/// What shows at the left and at the right of a module this wide, whose work keeps `share` of the width.
pub(crate) fn sides(fit: Fit, width: f32, share: f32, wishes: [Option<Wish>; 2]) -> [Shown; 2] {
    let short = |wish: &Option<Wish>| wish.is_some_and(|wish| wish.too_short);
    // The right one is the last to become a strip, so then the left is one too.
    let too_short = [short(&wishes[0]) || short(&wishes[1]), short(&wishes[1])];
    let as_strip = |wish: Wish| Shown::Strip(wish.strip);
    let mut shown = [0, 1].map(|i| match wishes[i] {
        None => Shown::Nothing,
        Some(wish) if fit == Fit::Strips || (fit == Fit::Window && too_short[i]) => as_strip(wish),
        Some(wish) => Shown::Docks(wish.width),
    });
    let missing = |shown: &[Shown; 2]| width * share - (width - shown[0].width() - shown[1].width());
    let wide = shown.map(|side| if let Shown::Docks(width) = side { width } else { 0.0 });
    let narrow = narrower(missing(&shown), wide, wishes.map(|wish| wish.map_or(0.0, |wish| wish.least)));
    for (side, narrow) in shown.iter_mut().zip(narrow) {
        if let Shown::Docks(width) = side {
            *width = narrow;
        }
    }
    if fit == Fit::Docks {
        return shown;
    }
    let still_missing = |shown: &[Shown; 2], i: usize| missing(shown) > 0.5 && matches!(shown[i], Shown::Docks(_));
    if let Some(left) = wishes[0].filter(|_| still_missing(&shown, 0)) {
        shown[0] = as_strip(left);
        // The right one gets the room the left one gave.
        if let (Shown::Docks(now), Some(right)) = (&mut shown[1], wishes[1]) {
            *now = (width * (1.0 - share) - left.strip).min(right.width).max(right.least);
        }
    }
    if let Some(right) = wishes[1].filter(|_| still_missing(&shown, 1)) {
        shown[1] = as_strip(right);
    }
    shown
}

/// Two sizes that give up `missing` together, each by what it has above its least.
fn narrower(missing: f32, sizes: [f32; 2], least: [f32; 2]) -> [f32; 2] {
    let spare = [0, 1].map(|i| (sizes[i] - least[i]).max(0.0));
    let all = spare[0] + spare[1];
    if missing <= 0.0 || all <= 0.0 {
        return sizes;
    }
    [0, 1].map(|i| sizes[i] - missing.min(all) * spare[i] / all)
}

/// What the docks at the top or bottom ask for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct RowWish {
    pub height: f32,
    pub least: f32,
    /// The height of only their headers.
    pub folded: f32,
    /// The user opened it although there is no room.
    pub opened: bool,
}

/// The heights of the docks at the top and bottom of a module this high: they get lower together, then the top one shows
/// only its headers, then the bottom one.
pub(crate) fn rows(height: f32, share: f32, wishes: [RowWish; 2]) -> [f32; 2] {
    let missing = |now: [f32; 2]| height * share - (height - now[0] - now[1]);
    let sizes = wishes.map(|wish| wish.height);
    let mut now = narrower(missing(sizes), sizes, wishes.map(|wish| wish.least));
    for i in 0..2 {
        if missing(now) > 0.5 && !wishes[i].opened {
            now[i] = now[i].min(wishes[i].folded);
        }
    }
    now
}

/// One part of a split that gets its length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Slot {
    pub share: f32,
    /// The least it takes while it is open.
    pub least: f32,
    /// A little less, for when the column is too short for `least`.
    pub tight: f32,
    /// The length it always has: a folded dock is as high as its header.
    pub fixed: Option<f32>,
    /// When it can fold: how recently it was used, 0 for the last one.
    pub folds: Option<usize>,
}

/// Makes the parts of a column fit `room`: first they take their tight height, then those used longest ago fold to
/// `header`. The one used last always stays open.
pub(crate) fn fold_to_fit(room: f32, slots: &mut [Slot], header: f32) {
    let length = |slot: &Slot| slot.fixed.unwrap_or(slot.least);
    if slots.iter().map(length).sum::<f32>() <= room {
        return;
    }
    slots.iter_mut().for_each(|slot| slot.least = slot.least.min(slot.tight));
    let folded = |slot: &Slot| slot.fixed.unwrap_or(if slot.folds.is_some() { header } else { slot.least });
    let mut used: f32 = slots.iter().map(folded).sum();
    let mut order: Vec<usize> = (0..slots.len()).filter(|i| slots[*i].folds.is_some() && slots[*i].fixed.is_none()).collect();
    // Of those never used, the largest is the first to stay.
    order.sort_by(|a, b| slots[*a].folds.cmp(&slots[*b].folds).then(slots[*b].share.total_cmp(&slots[*a].share)));
    for (nth, i) in order.into_iter().enumerate() {
        let more = slots[i].least - header;
        if nth == 0 || used + more <= room {
            used += more;
        } else {
            slots[i].fixed = Some(header);
        }
    }
}

/// Shares `room` between the parts of a split. A fixed one has its length; the others follow their shares but keep their
/// least, taken from the rest. When not even those fit, the open ones get smaller together.
pub(crate) fn share_out(room: f32, slots: &[Slot]) -> Vec<f32> {
    let mut lengths: Vec<Option<f32>> = slots.iter().map(|slot| slot.fixed).collect();
    loop {
        let left = (room - lengths.iter().flatten().sum::<f32>()).max(0.0);
        let open = || (0..slots.len()).filter(|i| lengths[*i].is_none());
        let shares = open().map(|i| slots[i].share).sum::<f32>().max(1e-3);
        let wanted = |i: usize| left * slots[i].share / shares;
        let short: Vec<usize> = open().filter(|i| wanted(*i) < slots[*i].least).collect();
        if short.is_empty() {
            let rest: Vec<(usize, f32)> = open().map(|i| (i, wanted(i))).collect();
            rest.into_iter().for_each(|(i, length)| lengths[i] = Some(length));
            break;
        }
        short.into_iter().for_each(|i| lengths[i] = Some(slots[i].least));
    }
    let mut lengths: Vec<f32> = lengths.into_iter().flatten().collect();
    let sum = |fixed: bool| slots.iter().zip(&lengths).filter(|(slot, _)| slot.fixed.is_some() == fixed).map(|(_, l)| l).sum::<f32>();
    let (fixed, open) = (sum(true), sum(false));
    if fixed + open > room && open > 0.0 {
        let smaller = (room - fixed).max(0.0) / open;
        slots.iter().zip(&mut lengths).filter(|(slot, _)| slot.fixed.is_none()).for_each(|(_, length)| *length *= smaller);
    }
    lengths
}

/// How many icons a strip this high has under each other.
pub(crate) fn icons_down(height: f32) -> usize {
    (((height - gap::S) / (TOOL_HEIGHT + gap::S)) as usize).max(1)
}

/// The width of a strip with `icons` in this height: a second column when one is too short, so no icon is cut.
pub(crate) fn strip_width(icons: usize, height: f32) -> f32 {
    let columns = icons.div_ceil(icons_down(height)).max(1) as f32;
    columns * (TOOL + gap::S) + gap::S + SEAM
}
