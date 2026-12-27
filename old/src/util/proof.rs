// Spelling dictionaries (Hunspell .dic/.aff): loading, affixes, and where installed ones are found.
// Used by Scribe's proofreading and the code editor's spell check.
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

#[derive(Default)]
pub struct Dictionary {
    words: HashSet<String>,
    mine: HashSet<String>,
}

struct Affix {
    suffix: bool,
    strip: String,
    add: String,
    condition: Vec<(bool, Vec<char>)>,
    cross: bool,
}

fn condition_of(text: &str) -> Vec<(bool, Vec<char>)> {
    let mut out = vec![];
    let mut it = text.chars();
    while let Some(c) = it.next() {
        match c {
            '[' => {
                let mut set = vec![];
                let mut not = false;
                for d in it.by_ref() {
                    if d == ']' {
                        break;
                    }
                    if d == '^' && set.is_empty() {
                        not = true;
                    } else {
                        set.push(d);
                    }
                }
                out.push((not, set));
            }
            '.' => out.push((true, vec![])),
            other => out.push((false, vec![other])),
        }
    }
    out
}
fn fits(word: &[char], condition: &[(bool, Vec<char>)], suffix: bool) -> bool {
    if word.len() < condition.len() {
        return false;
    }
    let from = if suffix { word.len() - condition.len() } else { 0 };
    condition.iter().enumerate().all(|(k, (not, set))| set.contains(&word[from + k]) != *not)
}
fn flags(text: &str, kind: &str) -> Vec<String> {
    match kind {
        "long" => text.chars().collect::<Vec<_>>().chunks(2).map(|c| c.iter().collect()).collect(),
        "num" => text.split(',').map(|s| s.trim().to_string()).collect(),
        _ => text.chars().map(|c| c.to_string()).collect(),
    }
}

impl Dictionary {
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }
    pub fn len(&self) -> usize {
        self.words.len()
    }

    pub fn from_hunspell(dic: &str, aff: &str) -> Dictionary {
        let kind = aff.lines().find_map(|l| l.strip_prefix("FLAG ")).map(str::trim).unwrap_or("").to_string();
        let mut rules: HashMap<String, Vec<Affix>> = HashMap::new();
        let mut cross: HashMap<(bool, String), bool> = HashMap::new();
        for line in aff.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            let suffix = match parts.first() {
                Some(&"SFX") => true,
                Some(&"PFX") => false,
                _ => continue,
            };
            if parts.len() == 4 && (parts[2] == "Y" || parts[2] == "N") {
                cross.insert((suffix, parts[1].to_string()), parts[2] == "Y");
                continue;
            }
            if parts.len() < 4 {
                continue;
            }
            let zero = |s: &str| if s == "0" { String::new() } else { s.to_string() };
            let add = zero(parts[3].split('/').next().unwrap_or(""));
            rules.entry(parts[1].to_string()).or_default().push(Affix {
                suffix,
                strip: zero(parts[2]),
                add,
                condition: condition_of(parts.get(4).copied().unwrap_or(".")),
                cross: cross.get(&(suffix, parts[1].to_string())).copied().unwrap_or(false),
            });
        }
        let mut words = HashSet::new();
        for line in dic.lines().skip(usize::from(dic.lines().next().is_some_and(|l| l.trim().parse::<usize>().is_ok()))) {
            let entry = line.split_whitespace().next().unwrap_or("");
            if entry.is_empty() {
                continue;
            }
            let (word, marks) = entry.split_once('/').unwrap_or((entry, ""));
            words.insert(word.to_string());
            let mine: Vec<&Affix> = flags(marks, &kind).iter().filter_map(|f| rules.get(f)).flatten().collect();
            let apply = |base: &str, a: &Affix| -> Option<String> {
                let chars: Vec<char> = base.chars().collect();
                if !fits(&chars, &a.condition, a.suffix) {
                    return None;
                }
                if a.suffix {
                    base.strip_suffix(a.strip.as_str()).map(|s| format!("{s}{}", a.add))
                } else {
                    base.strip_prefix(a.strip.as_str()).map(|s| format!("{}{s}", a.add))
                }
            };
            for a in &mine {
                let Some(made) = apply(word, a) else { continue };
                if a.suffix && a.cross {
                    for p in mine.iter().filter(|p| !p.suffix && p.cross) {
                        if let Some(both) = apply(&made, p) {
                            words.insert(both);
                        }
                    }
                }
                words.insert(made);
            }
        }
        Dictionary { words, mine: HashSet::new() }
    }
    pub fn from_list(text: &str) -> Dictionary {
        Dictionary { words: text.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect(), mine: HashSet::new() }
    }
    pub fn load(path: &Path) -> anyhow::Result<Dictionary> {
        let read = |p: &Path| {
            std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(|e| anyhow::anyhow!("{}: {e}", p.display()))
        };
        let text = read(path)?;
        let made = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("dic")) {
            Dictionary::from_hunspell(&text, &read(&path.with_extension("aff")).unwrap_or_default())
        } else {
            Dictionary::from_list(&text)
        };
        if made.is_empty() { Err(anyhow::anyhow!("{} has no words in it", path.display())) } else { Ok(made) }
    }
    pub fn learn(&mut self, word: &str) {
        self.mine.insert(word.to_string());
    }
    pub fn learned(&self) -> Vec<String> {
        let mut v: Vec<String> = self.mine.iter().cloned().collect();
        v.sort();
        v
    }
    fn has(&self, word: &str) -> bool {
        self.words.contains(word) || self.mine.contains(word)
    }
    pub fn knows(&self, word: &str) -> bool {
        let word = word.replace('’', "'");
        let word = word.trim_matches('\'');
        let word = word.strip_suffix("'s").unwrap_or(word);
        if word.chars().count() < 2 || self.has(word) {
            return true;
        }
        if word.chars().all(|c| !c.is_lowercase()) {
            return true;
        }
        let lower = word.to_lowercase();
        word.chars().next().is_some_and(char::is_uppercase) && word.chars().skip(1).all(|c| !c.is_uppercase()) && self.has(&lower)
    }
    pub fn suggest(&self, word: &str) -> Vec<String> {
        let lower: Vec<char> = word.to_lowercase().chars().collect();
        if lower.len() > 24 {
            return vec![];
        }
        let mut out: Vec<String> = vec![];
        let mut offer = |c: String| {
            if out.len() < 5 && self.has(&c) && !out.contains(&c) {
                out.push(c);
            }
        };
        let alphabet = "etaoinshrdlucmfwypvbgkjqxz'";
        for i in 0..lower.len().saturating_sub(1) {
            let mut c = lower.clone();
            c.swap(i, i + 1);
            offer(c.iter().collect());
        }
        for i in 0..lower.len() {
            for ch in alphabet.chars() {
                if ch != lower[i] {
                    let mut c = lower.clone();
                    c[i] = ch;
                    offer(c.iter().collect());
                }
            }
        }
        for i in 0..=lower.len() {
            for ch in alphabet.chars() {
                let mut c = lower.clone();
                c.insert(i, ch);
                offer(c.iter().collect());
            }
        }
        for i in 0..lower.len() {
            let mut c = lower.clone();
            c.remove(i);
            offer(c.iter().collect());
        }
        for i in 2..lower.len().saturating_sub(1) {
            let (a, b): (String, String) = (lower[..i].iter().collect(), lower[i..].iter().collect());
            if out.len() < 5 && self.has(&a) && self.has(&b) {
                out.push(format!("{a} {b}"));
            }
        }
        if word.chars().next().is_some_and(char::is_uppercase) {
            for s in &mut out {
                let mut it = s.chars();
                if let Some(f) = it.next() {
                    *s = f.to_uppercase().chain(it).collect();
                }
            }
        }
        out
    }
}

pub fn installed(own: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = ["/usr/share/hunspell", "/usr/share/myspell/dicts", "/usr/share/myspell", "/usr/local/share/hunspell"]
        .iter()
        .map(PathBuf::from)
        .collect();
    if let Some(d) = own {
        dirs.insert(0, d.to_path_buf());
    }
    let mut out: Vec<PathBuf> = dirs
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flat_map(|d| d.flatten().map(|e| e.path()))
        .filter(|p| {
            p.extension().is_some_and(|e| {
                e.eq_ignore_ascii_case("dic") || (e.eq_ignore_ascii_case("txt") && p.file_stem().is_none_or(|s| s != "my-words"))
            })
        })
        .collect();
    out.sort_by_key(|p| {
        let n = p.file_stem().map_or_else(String::new, |s| s.to_string_lossy().to_string());
        (!n.starts_with("en"), !(n == "en_US" || n == "en_GB"), n)
    });
    out.dedup_by_key(|p| p.file_name().map(|n| n.to_os_string()));
    out
}
