use super::doc::{Block, Doc, Pid};
pub use crate::util::proof::{Dictionary, installed};

#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub at: Pid,
    pub from: usize,
    pub to: usize,
    pub message: String,
    pub fixes: Vec<String>,
    pub spelling: Option<String>,
}

struct Word {
    from: usize,
    to: usize,
    text: String,
}
fn words(chars: &[char]) -> Vec<Word> {
    let mut out = vec![];
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_alphabetic() {
            let from = i;
            while i < chars.len()
                && (chars[i].is_alphabetic() || (matches!(chars[i], '\'' | '’') && chars.get(i + 1).is_some_and(|c| c.is_alphabetic())))
            {
                i += 1;
            }
            out.push(Word { from, to: i, text: chars[from..i].iter().collect() });
        } else {
            i += 1;
        }
    }
    out
}
fn in_address(chars: &[char], w: &Word) -> bool {
    let mut a = w.from;
    while a > 0 && !chars[a - 1].is_whitespace() {
        a -= 1;
    }
    let mut b = w.to;
    while b < chars.len() && !chars[b].is_whitespace() {
        b += 1;
    }
    let around: String = chars[a..b].iter().collect();
    let around = around.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '"']);
    around.contains("://")
        || around.contains('@')
        || around.starts_with("www.")
        || around.chars().any(|c| c.is_ascii_digit())
        || around.contains('_')
        || around.contains('/') && around.contains('.')
}
fn like(model: &str, text: &str) -> String {
    if model.chars().next().is_some_and(char::is_uppercase) {
        let mut it = text.chars();
        it.next().map_or_else(String::new, |f| f.to_uppercase().chain(it).collect())
    } else {
        text.to_string()
    }
}
fn wants_an(word: &str) -> Option<bool> {
    let w = word.to_lowercase();
    if word.chars().count() < 2 || word.chars().all(char::is_uppercase) {
        return None;
    }
    if ["hour", "honest", "honour", "honor", "heir"].iter().any(|p| w.starts_with(p)) {
        return Some(true);
    }
    if ["uni", "use", "usu", "euro", "ewe", "one", "once", "ubi", "uk", "ufo"].iter().any(|p| w.starts_with(p)) {
        return if w.starts_with("unim") || w.starts_with("unin") { Some(true) } else { Some(false) };
    }
    Some(w.starts_with(['a', 'e', 'i', 'o', 'u']))
}

const PAIRS: [(&str, &str, &str, &str); 16] = [
    ("could", "of", "could have", "“of” should be “have” here"),
    ("should", "of", "should have", "“of” should be “have” here"),
    ("would", "of", "would have", "“of” should be “have” here"),
    ("must", "of", "must have", "“of” should be “have” here"),
    ("your", "welcome", "you're welcome", "“you're” means “you are”"),
    ("their", "is", "there is", "“there” is the one that points to a place or fact"),
    ("their", "are", "there are", "“there” is the one that points to a place or fact"),
    ("better", "then", "better than", "Comparisons use “than”"),
    ("more", "then", "more than", "Comparisons use “than”"),
    ("less", "then", "less than", "Comparisons use “than”"),
    ("rather", "then", "rather than", "Comparisons use “than”"),
    ("to", "much", "too much", "“too” means more than wanted"),
    ("to", "many", "too many", "“too” means more than wanted"),
    ("its", "a", "it's a", "“it's” means “it is”"),
    ("its", "not", "it's not", "“it's” means “it is”"),
    ("then", "ever", "than ever", "Comparisons use “than”"),
];

pub fn check_line(at: Pid, line: &str, dictionary: &Dictionary, prose: bool) -> Vec<Issue> {
    let chars: Vec<char> = line.chars().collect();
    let list = words(&chars);
    let mut out = vec![];
    let mut push = |from: usize, to: usize, message: &str, fixes: Vec<String>, spelling: Option<String>| {
        out.push(Issue { at, from, to, message: message.to_string(), fixes, spelling })
    };
    let text = |a: usize, b: usize| chars[a..b].iter().collect::<String>();
    for (k, w) in list.iter().enumerate() {
        if in_address(&chars, w) {
            continue;
        }
        let low = w.text.to_lowercase();
        if let Some(next) = list.get(k + 1).filter(|n| chars[w.to..n.from].iter().all(|c| *c == ' ')) {
            let after = next.text.to_lowercase();
            if low == after && !["had", "that", "very", "no", "so", "bye", "ha", "there"].contains(&low.as_str()) {
                push(w.from, next.to, "The same word twice", vec![w.text.clone()], None);
            }
            if let Some(p) = PAIRS.iter().find(|p| p.0 == low && p.1 == after) {
                push(w.from, next.to, p.3, vec![like(&w.text, p.2)], None);
            }
            if prose
                && (low == "a" || low == "an")
                && let Some(an) = wants_an(&next.text)
                && an != (low == "an")
            {
                push(
                    w.from,
                    w.to,
                    if an { "Use “an” before a vowel sound" } else { "Use “a” before a consonant sound" },
                    vec![like(&w.text, if an { "an" } else { "a" })],
                    None,
                );
            }
        }
        if prose && w.text == "i" && chars.get(w.to) != Some(&'.') {
            push(w.from, w.to, "“I” is written with a capital", vec!["I".into()], None);
            continue;
        }
        if low == "alot" {
            push(w.from, w.to, "“a lot” is two words", vec![like(&w.text, "a lot")], None);
            continue;
        }
        if !dictionary.is_empty() && !dictionary.knows(&w.text) {
            push(w.from, w.to, "Not in the dictionary", dictionary.suggest(&w.text), Some(w.text.clone()));
        }
    }
    if prose {
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == ' ' && i > 0 && chars.get(i + 1) == Some(&' ') && !chars[..i].iter().all(|c| *c == ' ') {
                let mut j = i;
                while chars.get(j) == Some(&' ') {
                    j += 1;
                }
                push(i, j, "More than one space", vec![" ".into()], None);
                i = j;
                continue;
            }
            if c == ' '
                && i > 0
                && chars[i - 1] != ' '
                && matches!(chars.get(i + 1), Some(',' | '.' | ';' | ':' | '!' | '?'))
                && chars.get(i + 2).is_none_or(|n| n.is_whitespace())
            {
                push(i, i + 2, "No space before punctuation", vec![text(i + 1, i + 2)], None);
            }
            if matches!(c, ',' | ';' | '!' | '?')
                && chars.get(i + 1).is_some_and(|n| n.is_alphabetic())
                && i > 0
                && chars[i - 1].is_alphabetic()
            {
                push(i, i + 1, "A space is missing after this", vec![format!("{c} ")], None);
            }
            if matches!(c, '.' | '!' | '?')
                && chars.get(i + 1) == Some(&' ')
                && let Some(w) = list.iter().find(|w| w.from == i + 2)
            {
                let before: String = chars[..=i].iter().collect::<String>().to_lowercase();
                let short = ["e.g.", "i.e.", "etc.", "vs.", "mr.", "mrs.", "dr.", "approx.", "..."].iter().any(|a| before.ends_with(a));
                if !short && w.text.chars().next().is_some_and(char::is_lowercase) && w.text.chars().skip(1).all(|c| !c.is_uppercase()) {
                    push(w.from, w.to, "A new sentence starts with a capital", vec![like("A", &w.text)], None);
                }
            }
            i += 1;
        }
    }
    out.sort_by_key(|i| (i.from, i.to));
    out
}

pub fn lines(doc: &Doc) -> Vec<(Pid, String, bool)> {
    let mut out = vec![];
    for (b, block) in doc.blocks.iter().enumerate() {
        match block {
            Block::Para(p) => out.push((Pid::top(b), p.text(), p.kind != super::doc::Kind::Code)),
            Block::Table(t) => {
                for (r, row) in t.rows.iter().enumerate() {
                    for (c, cell) in row.iter().enumerate() {
                        out.push((Pid { block: b, cell: Some((r, c)) }, cell.text(), true));
                    }
                }
            }
            _ => {}
        }
    }
    out
}
pub fn check(doc: &Doc, dictionary: &Dictionary, limit: usize) -> Vec<Issue> {
    let mut out = vec![];
    for (at, text, prose) in lines(doc) {
        if !prose {
            continue;
        }
        out.extend(check_line(at, &text, dictionary, prose));
        if out.len() >= limit {
            out.truncate(limit);
            break;
        }
    }
    out
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/scribe/tabs/scribe/rich/proof/tests.rs"]
mod tests;
