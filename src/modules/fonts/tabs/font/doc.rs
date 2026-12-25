//! What a font is made of: its settings, sets, ligatures, kerning, marks and drawings. Undo keeps this whole.
use super::*;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(super) struct Doc {
    pub(super) name: String,
    pub(super) author: String,
    pub(super) sets: Vec<String>,
    pub(super) custom: String,
    pub(super) asc: i16,
    pub(super) cap: i16,
    pub(super) xh: i16,
    pub(super) desc: i16,
    pub(super) bearing: i16,
    pub(super) space: i16,
    pub(super) tracking: i16,
    pub(super) line_gap: i16,
    pub(super) adj: BTreeMap<char, [i16; 2]>,
    pub(super) paper: u8,
    pub(super) box_size: u8,
    pub(super) smooth: u8,
    pub(super) fallback: bool,
    pub(super) fallback_all: bool,
    pub(super) fallback_font: String,
    pub(super) ligs: Vec<Lig>,
    pub(super) kern: kern::Pairs,
    pub(super) marks: BTreeMap<char, marks::Mark>,
    /// What is drawn, saved as pictures beside the rest. A character without ink is not in it.
    #[serde(skip)]
    pub(super) drawings: Drawings,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(super) struct Lig {
    pub(super) seq: String,
    pub(super) cp: char,
}
const KNOWN_LIGS: [(&str, char); 6] =
    [("ff", '\u{FB00}'), ("fi", '\u{FB01}'), ("fl", '\u{FB02}'), ("ffi", '\u{FB03}'), ("ffl", '\u{FB04}'), ("st", '\u{FB06}')];
impl Default for Doc {
    fn default() -> Self {
        Doc {
            name: "My Font".into(),
            author: String::new(),
            sets: chars::DEFAULT_SETS.iter().map(|s| s.to_string()).collect(),
            custom: String::new(),
            asc: 800,
            cap: 700,
            xh: 480,
            desc: 250,
            bearing: 40,
            space: 280,
            tracking: 0,
            line_gap: 90,
            adj: BTreeMap::new(),
            paper: 0,
            box_size: 1,
            smooth: 1,
            fallback: false,
            fallback_all: false,
            fallback_font: String::new(),
            ligs: vec![],
            kern: BTreeMap::new(),
            marks: BTreeMap::new(),
            drawings: HashMap::new(),
        }
    }
}
impl Doc {
    /// Drops the drawing of `c` and what is set for it, for a ligature that is removed: its code may go to another one later.
    pub(super) fn forget(&mut self, c: char) {
        self.adj.remove(&c);
        self.marks.remove(&c);
        self.drawings.remove(&c);
        kern::forget(&mut self.kern, c);
    }
    /// The guide lines' heights in a drawing, from the ascender down to the descender.
    pub(super) fn guides(&self) -> sheet::Guides {
        let up = |units: i16| BASE - units as f32 / UNIT;
        [up(self.asc), up(self.cap), up(self.xh), BASE, BASE + self.desc as f32 / UNIT]
    }
    /// The room before the ink of `c`, and its whole width, in font units.
    pub(super) fn spacing(&self, c: char, ink: Ink) -> (f32, f32) {
        let own = self.adj.get(&c).copied().unwrap_or([0, 0]);
        let before = (self.bearing + own[0]) as f32;
        let after = (self.bearing + own[1] + self.tracking) as f32;
        (before, (before + (ink.2 - ink.0 + 1) as f32 * UNIT + after).max(0.0))
    }
    pub(super) fn is_drawn(&self, c: char) -> bool {
        self.drawings.contains_key(&c)
    }
    /// Puts `ink` as the drawing of `c`; blank ink leaves it not drawn.
    pub(super) fn draw(&mut self, c: char, ink: Vec<u8>) {
        let drawing = Drawing::new(ink);
        if drawing.is_blank() {
            self.drawings.remove(&c);
        } else {
            self.drawings.insert(c, drawing);
        }
    }
    /// The mark on `c`. One that is not drawn has none: it counts as empty.
    pub(super) fn mark(&self, c: char) -> Option<marks::Mark> {
        self.marks.get(&c).copied().filter(|_| self.is_drawn(c))
    }
    /// How `c` is written: a ligature as its letters.
    pub(super) fn label(&self, c: char) -> String {
        self.ligs.iter().find(|l| l.cp == c).map_or_else(|| c.to_string(), |l| l.seq.clone())
    }
    /// Adds the ligature of `seq` and gives its character; None when it is there already. `Err` says why it cannot be.
    pub(super) fn add_lig(&mut self, seq: &str) -> Result<Option<char>, &'static str> {
        let seq: String = seq.chars().filter(|c| !c.is_whitespace() && !c.is_control()).collect();
        if !(2..=8).contains(&seq.chars().count()) {
            return Err("A ligature joins 2 to 8 characters, for example fi or ->");
        }
        if self.ligs.iter().any(|l| l.seq == seq) {
            return Ok(None);
        }
        if self.ligs.len() >= ttf::MOST_LIGATURES {
            return Err("That is the most ligatures one font can hold here (400)");
        }
        let free = |c: &char| !self.ligs.iter().any(|l| l.cp == *c) && !self.is_drawn(*c) && !self.custom.contains(*c);
        let known = KNOWN_LIGS.iter().find(|k| k.0 == seq).map(|k| k.1).filter(free);
        let Some(cp) = known.or_else(|| ('\u{E000}'..'\u{F800}').find(free)) else {
            return Err("There is no free character left for another ligature");
        };
        self.ligs.push(Lig { seq, cp });
        Ok(Some(cp))
    }
    /// Why `lig` cannot be in the font; None when it can. `has` says whether the font has a character.
    pub(super) fn lig_lacks(&self, lig: &Lig, has: impl Fn(char) -> bool) -> Option<String> {
        if !self.is_drawn(lig.cp) {
            return Some("it is not drawn".into());
        }
        lig.seq.chars().find(|c| !has(*c)).map(|c| format!("{c} is not in the font"))
    }
    /// `text` with its ligatures joined, as the font shows it.
    pub(super) fn joined(&self, text: &str, has: impl Fn(char) -> bool) -> Vec<char> {
        let src: Vec<char> = text.chars().collect();
        let ligs: Vec<(Vec<char>, char)> =
            self.ligs.iter().filter(|l| self.lig_lacks(l, &has).is_none()).map(|l| (l.seq.chars().collect(), l.cp)).collect();
        let (mut out, mut i) = (Vec::with_capacity(src.len()), 0);
        while i < src.len() {
            let found = ligs.iter().filter(|l| src[i..].starts_with(&l.0)).max_by_key(|l| l.0.len());
            let (shown, taken) = found.map_or((src[i], 1), |l| (l.1, l.0.len()));
            out.push(shown);
            i += taken;
        }
        out
    }
    /// The drawn letter and mark that `c` is built from, and where the mark goes; None when one is missing.
    pub(super) fn parts(&self, c: char) -> Option<(char, char, chars::Place)> {
        let (base, mark, place) = chars::decompose(c)?;
        let drawn = |c: &char| self.is_drawn(*c);
        let marks = if place == chars::Place::Right { ['\u{2019}', '\''] } else { [mark, mark] };
        let mark = marks.into_iter().find(drawn)?;
        let dotless = (base == 'i' && place == chars::Place::Above).then_some('ı');
        let base = dotless.into_iter().chain([base]).find(drawn)?;
        Some((base, mark, place))
    }
    /// Draws every accented letter of `list` whose parts are drawn; says how many.
    pub(super) fn build_accents(&mut self, list: &[char]) -> usize {
        let mut made = vec![];
        for &c in list.iter().filter(|c| !self.is_drawn(**c)) {
            let Some((base, mark, place)) = self.parts(c) else { continue };
            let mut letter = self.drawings[&base].to_vec();
            if place == chars::Place::Above && matches!(base, 'i' | 'j') {
                strip_dot(&mut letter);
            }
            made.extend(compose(&letter, &self.drawings[&mark], place).map(|ink| (c, ink)));
        }
        let count = made.len();
        for (c, ink) in made {
            self.draw(c, ink);
        }
        count
    }
}

/// The template pages saved from this project. Not part of undo: the printed paper stays what it is.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub(super) struct Pages {
    pub(super) next_batch: u8,
    /// The oldest first.
    pub(super) layouts: Vec<sheet::Layout>,
}

impl Pages {
    /// The number for a new print. The code on a page has room for few of them: one that no kept print has, and only when
    /// every number is taken the oldest print's.
    pub(super) fn take_batch(&mut self) -> u8 {
        let free = (0..sheet::BATCHES).map(|i| (self.next_batch + i) % sheet::BATCHES).find(|b| self.layouts.iter().all(|l| l.batch != *b));
        let batch = free.or(self.layouts.first().map(|l| l.batch)).unwrap_or_default();
        self.next_batch = (batch + 1) % sheet::BATCHES;
        batch
    }
}

/// What an undo step from `a` to `b` is called: "Undo kerning".
pub(super) fn step_name(a: &Doc, b: &Doc) -> String {
    match changed(&a.drawings, &b.drawings)[..] {
        [] => {}
        // A ligature that was removed is only in the older one.
        [c] => return format!("change to {}", if b.ligs.iter().any(|l| l.cp == c) { b.label(c) } else { a.label(c) }),
        ref many => return format!("change to {} characters", many.len()),
    }
    let name = if a.ligs != b.ligs {
        "ligatures"
    } else if a.sets != b.sets || a.custom != b.custom {
        "character sets"
    } else if a.kern != b.kern {
        "kerning"
    } else if a.marks != b.marks {
        "mark"
    } else if a.adj != b.adj || (a.bearing, a.space, a.tracking, a.line_gap) != (b.bearing, b.space, b.tracking, b.line_gap) {
        "spacing"
    } else if (a.asc, a.cap, a.xh, a.desc) != (b.asc, b.cap, b.xh, b.desc) {
        "guide lines"
    } else {
        "font settings"
    };
    name.into()
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/fonts/tabs/font/doc/tests.rs"]
mod tests;
