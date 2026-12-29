//! The order of a booklet's pages: covers outside, double pages across the fold, blank pages where paper needs them, and
//! the sheets a printer folds. Faces are counted in reading order: face 0 is the front cover, faces 1 and 2 lie side by
//! side when the first sheet has turned, and so on.

/// What a picture is in the booklet.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    #[default]
    Page,
    Cover,
    /// One picture across two facing pages.
    Double,
    BackCover,
}

/// Which part of its picture a face shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Whole,
    /// The half of a double page that is read first.
    First,
    Second,
}

impl Part {
    /// The left and right edge of this part in its picture, from 0 to 1.
    pub fn span(self, right_to_left: bool) -> [f32; 2] {
        match (self, right_to_left) {
            (Part::Whole, _) => [0.0, 1.0],
            (Part::First, false) | (Part::Second, true) => [0.0, 0.5],
            (Part::Second, false) | (Part::First, true) => [0.5, 1.0],
        }
    }
}

/// A side of a leaf: the picture on it, by its place in the list given to `faces`; None for blank paper.
pub type Face = Option<(usize, Part)>;

/// A sheet of paper is folded into two leaves, so a booklet has four faces for each.
const PER_SHEET: usize = 4;

/// The faces of a booklet of pictures with these roles, in reading order. Only the first cover goes outside in front and
/// only the last back cover behind; the insides of a printed cover stay blank. Blank pages fill the last sheet, before the
/// back cover.
pub fn faces(roles: &[Role]) -> Vec<Face> {
    let front = roles.iter().position(|r| *r == Role::Cover);
    let back = roles.iter().rposition(|r| *r == Role::BackCover);
    let mut out: Vec<Face> = vec![];
    if let Some(k) = front {
        out.extend([Some((k, Part::Whole)), None]);
    }
    for (k, role) in roles.iter().enumerate() {
        if Some(k) == front || Some(k) == back {
            continue;
        }
        if *role == Role::Double {
            // Its halves face each other only from an odd face on.
            if out.len() % 2 == 0 {
                out.push(None);
            }
            out.extend([Some((k, Part::First)), Some((k, Part::Second))]);
        } else {
            out.push(Some((k, Part::Whole)));
        }
    }
    let end: &[Face] = match (back, front) {
        (Some(k), Some(_)) => &[None, Some((k, Part::Whole))],
        (Some(k), None) => &[Some((k, Part::Whole))],
        (None, Some(_)) => &[None, None],
        (None, None) => &[],
    };
    while !(out.len() + end.len()).is_multiple_of(PER_SHEET) {
        out.push(None);
    }
    out.extend_from_slice(end);
    out
}

/// How many blank pages the paper added: those beside the insides of a cover, which are blank on purpose.
pub fn blanks_added(roles: &[Role]) -> usize {
    let blank = faces(roles).iter().filter(|f| f.is_none()).count();
    let (front, back) = (roles.contains(&Role::Cover), roles.contains(&Role::BackCover));
    blank.saturating_sub(if front { if back { 2 } else { 1 } } else { 0 })
}

/// The faces on each side of each sheet, left and right as printed, for a booklet folded and stapled in the middle:
/// the outside of a sheet, then its inside.
pub fn folded(faces: usize, right_to_left: bool) -> Vec<[usize; 2]> {
    let side = |first: usize, last: usize| if right_to_left { [last, first] } else { [first, last] };
    (0..faces / PER_SHEET).flat_map(|s| [side(faces - 1 - 2 * s, 2 * s), side(2 * s + 1, faces - 2 - 2 * s)]).collect()
}

/// The faces that show when `turned` leaves have been turned, in reading order; at the covers there is only one.
pub fn showing(faces: usize, turned: usize) -> [Option<usize>; 2] {
    [(2 * turned).checked_sub(1), Some(2 * turned).filter(|f| *f < faces)]
}

/// How many leaves are turned when `face` shows.
pub fn turned_to(face: usize) -> usize {
    face.div_ceil(2)
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/booklet/pages.rs"]
mod tests;
