//! Makes the font file from the drawings. `Making` has all it needs, so it runs in the background.
use super::*;
use anyhow::Context;
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::Path;

/// A font to be made: the document as it is now, and the characters it covers.
#[derive(Clone)]
pub(super) struct Making {
    pub(super) doc: Doc,
    pub(super) list: Vec<char>,
}

/// A font file, and what the person who exports it should know.
pub(super) struct Made {
    pub(super) bytes: Vec<u8>,
    /// Undrawn characters that came from the fallback font.
    filled: usize,
    /// The ligatures that are not in it, and why.
    pub(super) left_out: Vec<(String, String)>,
    /// The fallback font that was chosen and could not be read.
    lost: Option<String>,
}

impl Made {
    pub(super) fn told(&self, path: &Path) -> String {
        let mut said = vec![format!("Saved {}", path.display())];
        if self.filled > 0 {
            said.push(pl(format!("{} undrawn character(s) came from the fallback font", self.filled)));
        }
        if let Some(font) = &self.lost {
            said.push(format!("The fallback font {font} could not be read, so the built-in ones were used"));
        }
        if !self.left_out.is_empty() {
            let each: Vec<String> = self.left_out.iter().take(TOLD).map(|(seq, why)| format!("{seq} ({why})")).collect();
            let more = self.left_out.len() - each.len();
            let more = if more > 0 { format!(" and {more} more") } else { String::new() };
            said.push(format!("Ligatures left out: {}{more}", each.join(", ")));
        }
        said.join(". ")
    }
}
/// The ligatures a message names one by one.
const TOLD: usize = 5;

impl Making {
    fn outline(&self, c: char, m: &[u8]) -> Option<ttf::Glyph> {
        let ink = ink_box(m)?;
        let (lsb, adv) = self.doc.spacing(c, ink);
        let rounds = self.doc.smooth.min(4) as usize;
        let mut contours = vec![];
        for mut pts in trace::contours(m, CELL, CELL) {
            if trace::area2(&pts).abs() < 24.0 {
                continue;
            }
            for _ in 0..rounds {
                pts = trace::relax(&pts);
            }
            let poly = crate::util::geom::simplify_loop(&pts, 0.4 + 0.15 * rounds as f32);
            let mut out: Vec<ttf::Pt> = vec![];
            for (x, y, on) in trace::fit(&poly, 50.0, 14.0) {
                let p = ttf::Pt {
                    x: ((x - ink.0 as f32) * UNIT + lsb).round().clamp(-16000.0, 16000.0) as i16,
                    y: ((BASE - y) * UNIT).round().clamp(-16000.0, 16000.0) as i16,
                    on,
                };
                match out.last_mut() {
                    Some(l) if l.x == p.x && l.y == p.y => l.on |= p.on,
                    _ => out.push(p),
                }
            }
            if out.len() > 3 && out[0].x == out[out.len() - 1].x && out[0].y == out[out.len() - 1].y {
                let l = out.pop().map_or(false, |l| l.on);
                out[0].on |= l;
            }
            if out.len() >= 3 {
                contours.push(out);
            }
        }
        (!contours.is_empty()).then(|| ttf::Glyph { ch: c, advance: adv.round().min(60000.0) as u16, contours })
    }
    pub(super) fn build(&self) -> anyhow::Result<Made> {
        let d = &self.doc;
        let mut glyphs: Vec<ttf::Glyph> = d.drawings.par_iter().filter_map(|(c, m)| self.outline(*c, m)).collect();
        if glyphs.is_empty() {
            return Err(anyhow::anyhow!("Nothing to export yet: draw a character first, or import a filled-in template"));
        }
        let space = (d.space + d.tracking).max(0) as u16;
        for c in [' ', '\u{a0}'] {
            if !glyphs.iter().any(|g| g.ch == c) {
                glyphs.push(ttf::Glyph { ch: c, advance: space, contours: vec![] });
            }
        }
        let mut have: HashSet<char> = glyphs.iter().map(|g| g.ch).collect();
        let (mut filled, mut lost, mut notice) = (0, None, String::new());
        if d.fallback {
            let own = fallback::own(&d.fallback_font);
            if own.is_none() && !d.fallback_font.is_empty() {
                lost = Some(d.fallback_font.clone());
            }
            let (extra, from) = self.fallback_glyphs(own, &have);
            (filled, notice) = (extra.len(), from);
            have.extend(extra.iter().map(|g| g.ch));
            glyphs.extend(extra);
        }
        let (mut ligs, mut left_out) = (vec![], vec![]);
        for lig in &d.ligs {
            // One whose ink is only dust has a drawing and no outline.
            let why = d.lig_lacks(lig, |c| have.contains(&c)).or_else(|| (!have.contains(&lig.cp)).then(|| "it is almost empty".into()));
            match why {
                Some(why) => left_out.push((lig.seq.clone(), why)),
                None => ligs.push((lig.seq.chars().collect(), lig.cp)),
            }
        }
        let info = ttf::Info {
            family: &d.name,
            author: &d.author,
            notice: &notice,
            ascender: d.asc,
            descender: -d.desc,
            line_gap: d.line_gap,
            cap_height: d.cap,
            x_height: d.xh,
        };
        Ok(Made { bytes: ttf::build(&info, glyphs, &ligs, &kern::list(&d.kern)), filled, left_out, lost })
    }

    /// The characters nobody drew, from the user's `own` font first, then the built-in ones; and the notices of the
    /// fonts they came from.
    fn fallback_glyphs(&self, own: Option<ab_glyph::FontArc>, have: &HashSet<char>) -> (Vec<ttf::Glyph>, String) {
        let d = &self.doc;
        let (cap, em) = (d.cap as f32, (d.asc + d.desc) as f32);
        // Each: the font, whether "everything the fallback has" counts it, its notice.
        let mut fonts: Vec<(fallback::Source, bool, String)> = vec![];
        if let Some(font) = own {
            let name = fallback::file_name(&d.fallback_font);
            fonts.push((fallback::Source::new(font, cap, em), true, format!("{name}: under the licence of that font.")));
        }
        let builtin = fallback::builtin().iter();
        fonts.extend(builtin.map(|f| (fallback::Source::new(f.font.clone(), cap, em), f.whole, format!("{}: {}", f.name, f.notice))));
        let mut want: Vec<char> = if d.fallback_all {
            fonts.iter().filter(|f| f.1).flat_map(|f| f.0.chars()).collect()
        } else {
            self.list.iter().copied().chain(d.ligs.iter().flat_map(|l| l.seq.chars())).collect()
        };
        want.sort_unstable();
        want.dedup();
        want.retain(|c| !have.contains(c) && !c.is_control() && !d.ligs.iter().any(|l| l.cp == *c));
        want.truncate(60000usize.saturating_sub(have.len()));
        let found: Vec<(usize, ttf::Glyph)> =
            want.par_iter().filter_map(|c| fonts.iter().enumerate().find_map(|(i, f)| Some((i, f.0.glyph(*c, d.tracking)?)))).collect();
        let used: BTreeSet<usize> = found.iter().map(|f| f.0).collect();
        let notices: Vec<&str> = used.iter().map(|i| fonts[*i].2.trim()).collect();
        let head = if used.is_empty() { "" } else { "Some characters of this font come from other fonts.\n\n" };
        (found.into_iter().map(|f| f.1).collect(), format!("{head}{}", notices.join("\n\n")))
    }
}

impl FontTab {
    pub(super) fn making(&self) -> Making {
        Making { doc: self.doc.clone(), list: self.list.clone() }
    }
    pub(super) fn export_font(&self) {
        if self.doc.drawings.is_empty() {
            notify(Level::Warn, "Nothing to export yet: draw a character first, or import a filled-in template");
            return;
        }
        let (making, name) = (self.making(), format!("{}.ttf", slug(&self.doc.name)));
        files::save(
            move || files::Dialog::new().set_title("Export font").add_filter("TrueType font", &["ttf"]).set_file_name(name),
            move |path| {
                let _shown = crate::modules::working("Making the font");
                let made = making.build()?;
                crate::util::files::save_file(path, &made.bytes).with_context(|| format!("Could not write {}", path.display()))?;
                Ok(made.told(path))
            },
        );
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/fonts/tabs/font/build/tests.rs"]
mod tests;
