use eframe::egui;

pub fn dictionary() -> Option<&'static crate::tabs::office::scribe::rich::proof::Dictionary> {
    static WORDS: std::sync::OnceLock<Option<crate::tabs::office::scribe::rich::proof::Dictionary>> = std::sync::OnceLock::new();
    WORDS
        .get_or_init(|| {
            let own = crate::shell::data_dir(false).map(|d| d.join("dictionaries"));
            crate::tabs::office::scribe::rich::proof::installed(own.as_deref())
                .into_iter()
                .find_map(|p| crate::tabs::office::scribe::rich::proof::Dictionary::load(&p).ok())
        })
        .as_ref()
}

pub fn spelling_marks(ctx: &egui::Context, text: &str, style: crate::ember::Style) -> Vec<(usize, usize)> {
    let Some(words) = dictionary() else { return Vec::new() };
    let key = egui::Id::unique(("spelling", super::text::hash_of(text)));
    if let Some(found) = ctx.data(|d| d.get_temp::<std::sync::Arc<Vec<(usize, usize)>>>(key)) {
        return found.to_vec();
    }
    let found = misspelled(text, style, words);
    ctx.data_mut(|d| d.insert_temp(key, std::sync::Arc::new(found.clone())));
    found
}

pub fn prose_spans(line: &str, style: crate::ember::Style) -> Vec<(usize, usize)> {
    let chars: Vec<char> = line.chars().collect();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let comment = if style == crate::ember::Style::Cs { c == '/' && chars.get(i + 1) == Some(&'/') } else { c == '#' };
        if comment {
            spans.push((i + if style == crate::ember::Style::Cs { 2 } else { 1 }, chars.len()));
            break;
        }
        if c == '"' || c == '\'' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != c {
                if chars[j] == '\\' {
                    j += 1;
                }
                j += 1;
            }
            spans.push((i + 1, j.min(chars.len())));
            i = j + 1;
            continue;
        }
        i += 1;
    }
    spans
}

pub fn misspelled(
    text: &str,
    style: crate::ember::Style,
    words: &crate::tabs::office::scribe::rich::proof::Dictionary,
) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut base = 0;
    for line in text.split('\n') {
        let chars: Vec<char> = line.chars().collect();
        for (from, to) in prose_spans(line, style) {
            let mut k = from;
            while k < to {
                if !chars[k].is_alphabetic() {
                    k += 1;
                    continue;
                }
                let start = k;
                while k < to && (chars[k].is_alphanumeric() || chars[k] == '_' || chars[k] == '\'') {
                    k += 1;
                }
                let word: String = chars[start..k].iter().collect();
                let plain = word.chars().all(|c| c.is_alphabetic() || c == '\'')
                    && word.chars().skip(1).all(|c| !c.is_uppercase())
                    && word.chars().count() >= 3
                    && !(start > 0 && matches!(chars[start - 1], '.' | '/' | '%' | '$' | '@' | ':'))
                    && !(k < chars.len() && matches!(chars[k], '.' | '(' | '/' | ':'));
                if plain && !words.knows(&word) {
                    out.push((base + start, base + k));
                }
            }
        }
        base += chars.len() + 1;
    }
    out
}
