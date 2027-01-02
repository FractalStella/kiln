//! What is left of the nodes that tell something: what is wrong with a booklet before it is printed. The rest is in
//! `crates/filters/src/looks.rs` and `crates/paint_nodes/src/checks.rs`.
use super::{Finding, Pic};
use crate::gfx::booklet::pages::{self, Role};

/// What a print shop asks for as a rule.
const PRINT_DPI: u32 = 300;
/// A page counts as blank when no pixel is further than this from the first one.
const BLANK_WITHIN: u8 = 3;

fn blank(p: &Pic) -> bool {
    let Some(first) = p.rgba.first_chunk::<4>() else { return true };
    p.rgba.chunks_exact(4).all(|q| q.iter().zip(first).all(|(a, b)| a.abs_diff(*b) <= BLANK_WITHIN))
}

pub(super) fn print_check(book: &[&Pic]) -> Option<Vec<Finding>> {
    use crate::util::text::pl;
    let first = book.iter().find(|p| p.role != Role::Double).or(book.first())?;
    let mut out = vec![];
    let mut say = |good: bool, text: String| out.push(Finding { good, text });
    let roles: Vec<Role> = book.iter().map(|p| p.role).collect();
    let (faces, blanks) = (pages::faces(&roles).len(), pages::blanks_added(&roles));
    match blanks {
        0 => say(true, pl(format!("{faces} page(s) on {} sheet(s)", faces / 4))),
        n => say(false, pl(format!("{n} blank page(s) added to fill {faces}"))),
    }
    let single = |p: &Pic| (if p.role == Role::Double { p.w / 2 } else { p.w }, p.h);
    match book.iter().filter(|p| single(p) != single(first)).count() {
        0 => say(true, format!("All pages are {} × {}", single(first).0, first.h)),
        n => say(false, pl(format!("{n} canvas(es) differ in size from {}", first.name))),
    }
    let low = book.iter().map(|p| p.dpi).min().unwrap_or(PRINT_DPI);
    say(low >= PRINT_DPI, if low >= PRINT_DPI { format!("{low} dpi") } else { format!("{low} dpi, print asks for {PRINT_DPI}") });
    for (role, name) in [(Role::Cover, "cover"), (Role::BackCover, "back cover")] {
        if !roles.contains(&role) {
            say(false, format!("No {name}"));
        }
    }
    let empty: Vec<&str> = book.iter().filter(|p| blank(p)).map(|p| p.name.as_str()).collect();
    match empty.as_slice() {
        [] => {}
        [one] => say(false, format!("{one} is blank")),
        [one, more @ ..] => say(false, format!("{one} and {} more are blank", more.len())),
    }
    Some(out)
}
