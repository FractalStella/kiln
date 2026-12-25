//! Kerning: the room between two characters that stand side by side, and the table that holds it in the font file.
use std::collections::BTreeMap;

/// The pairs of a font: the first character, the one after it, and the units added between them (negative is closer).
pub type Pairs = BTreeMap<char, BTreeMap<char, i16>>;

/// The units added after each character of a line. Pure.
pub fn after(pairs: &Pairs, line: &[char]) -> Vec<i16> {
    let between = |i: usize| pairs.get(&line[i])?.get(line.get(i + 1)?).copied();
    (0..line.len()).map(|i| between(i).unwrap_or(0)).collect()
}

/// Makes a pair of `first` with each of `next`, at no distance yet. A pair that is there keeps its distance.
pub fn add(pairs: &mut Pairs, first: char, next: impl Iterator<Item = char>) {
    for c in next.filter(|c| !c.is_whitespace() && !c.is_control()) {
        pairs.entry(first).or_default().entry(c).or_insert(0);
    }
}

pub fn remove(pairs: &mut Pairs, first: char, next: char) {
    if let Some(after) = pairs.get_mut(&first) {
        after.remove(&next);
        if after.is_empty() {
            pairs.remove(&first);
        }
    }
}

/// Drops every pair with `c`, for a character that is gone.
pub fn forget(pairs: &mut Pairs, c: char) {
    pairs.remove(&c);
    pairs.retain(|_, after| {
        after.remove(&c);
        !after.is_empty()
    });
}

/// The pairs that change something, one by one, for the export.
pub fn list(pairs: &Pairs) -> Vec<(char, char, i16)> {
    let all = pairs.iter().flat_map(|(first, after)| after.iter().map(move |(next, by)| (*first, *next, *by)));
    all.filter(|pair| pair.2 != 0).collect()
}

/// Bytes before the pairs of a `kern` subtable, and of one pair.
const HEAD: u16 = 14;
const PAIR: u16 = 6;
/// A subtable says its length in 16 bits.
const MAX_PAIRS: usize = ((u16::MAX - HEAD) / PAIR) as usize;

/// The font file's `kern` table for pairs of glyph numbers: one horizontal subtable of format 0. It is chosen over GPOS
/// because game engines and small font readers know it, and text engines use it when a font has no GPOS. Pure.
pub fn table(mut pairs: Vec<(u16, u16, i16)>) -> Vec<u8> {
    // Readers search the pairs by halves, so they must be in order.
    pairs.sort_unstable_by_key(|p| (p.0, p.1));
    pairs.truncate(MAX_PAIRS);
    let count = pairs.len() as u16;
    let steps = count.max(1).ilog2() as u16;
    let range = PAIR << steps;
    let (version, tables, sub_version, horizontal) = (0, 1, 0, 1);
    let bytes = count * PAIR;
    let head = [version, tables, sub_version, HEAD + bytes, horizontal, count, range, steps, bytes.saturating_sub(range)];
    let mut out: Vec<u8> = head.iter().flat_map(|w: &u16| w.to_be_bytes()).collect();
    for (first, next, by) in pairs {
        out.extend(first.to_be_bytes());
        out.extend(next.to_be_bytes());
        out.extend(by.to_be_bytes());
    }
    out
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/fonts/tabs/font/kern/tests.rs"]
mod tests;
