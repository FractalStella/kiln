//! Text that has to fit in a place.
use egui::{Color32, FontId, Galley, Painter, text::LayoutJob, text::TextWrapping};
use std::sync::Arc;

/// `text` on one line, cut at its end with "…" where it is wider than `room` (its `elided` says so).
pub fn one_line(p: &Painter, text: &str, font: FontId, ink: Color32, room: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, ink);
    job.wrap = TextWrapping::truncate_at_width(room.max(0.0));
    p.layout_job(job)
}

/// The width of `text` on one line.
pub fn width(p: &Painter, text: &str, font: FontId) -> f32 {
    p.layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER).size().x
}

/// `text` cut in its middle with "…" where it is wider than `room`: the end of a file's name says what it is.
pub fn cut_middle(p: &Painter, text: &str, font: &FontId, room: f32) -> String {
    let fits = |text: &str| width(p, text, font.clone()) <= room;
    if fits(text) {
        return text.to_owned();
    }
    let letters: Vec<char> = text.chars().collect();
    let keep = |n: usize| -> String {
        let end = letters.len() - n / 2;
        letters[..n - n / 2].iter().chain(&['…']).chain(&letters[end..]).collect()
    };
    // The most letters that fit, found by halving.
    let (mut least, mut most) = (0, letters.len());
    while least < most {
        let half = (least + most).div_ceil(2);
        if fits(&keep(half)) { least = half } else { most = half - 1 }
    }
    keep(least)
}
