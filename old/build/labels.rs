// Every string literal in src/, one per line, for feature usage (src/ui/usage.rs): a control whose name is not
// Kiln's own wording (a layer, file or scene name) is counted under a generic name, so counts and exports never
// hold the user's names (owner, 2026-12-21). `{...}` placeholders become "#" (digits, which usage folds to "#") and,
// on a second line, nothing (an icon glyph), the two ways Kiln fills them with its own text.
use std::path::Path;

pub fn generate() {
    println!("cargo:rerun-if-changed=src");
    let mut out = std::collections::BTreeSet::new();
    walk(Path::new("src"), &mut out);
    let text: String = out.into_iter().map(|l| l + "\n").collect();
    let dir = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    std::fs::write(dir.join("kiln_labels.txt"), text).unwrap();
}

fn walk(dir: &Path, out: &mut std::collections::BTreeSet<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs")
            && let Ok(src) = std::fs::read_to_string(&p)
        {
            for lit in literals(&src) {
                for v in [fill(&lit, "#"), fill(&lit, "")] {
                    let v: String = v.chars().filter(|c| !c.is_control()).collect();
                    let v = v.split_whitespace().collect::<Vec<_>>().join(" ");
                    if v.chars().any(char::is_alphabetic) {
                        out.insert(v);
                    }
                }
            }
        }
    }
}

// The "..." literals of a Rust file, unescaped, and raw ones as they are. Comments are read as code: a stray word
// from them only widens what counts as Kiln's own.
fn literals(src: &str) -> Vec<String> {
    let b: Vec<char> = src.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            // A char literal: '"' or '\"' must not open a string.
            // A raw string: r"...", r#"..."# (its quotes inside must not flip the reading).
            'r' if (i == 0 || !(b[i - 1].is_alphanumeric() || b[i - 1] == '_')) && raw_start(&b, i + 1).is_some() => {
                let (hashes, open) = raw_start(&b, i + 1).unwrap_or((0, i));
                let mut k = open + 1;
                let close: Vec<char> = std::iter::once('"').chain(std::iter::repeat_n('#', hashes)).collect();
                while k < b.len() && !b[k..].starts_with(&close) {
                    k += 1;
                }
                out.push(b[(open + 1).min(k)..k].iter().collect());
                i = k + close.len();
            }
            '\'' if i + 2 < b.len() && b[i + 2] == '\'' => i += 3,
            '\'' if i + 3 < b.len() && b[i + 1] == '\\' && b[i + 3] == '\'' => i += 4,
            '"' => {
                let mut s = String::new();
                i += 1;
                while i < b.len() && b[i] != '"' {
                    if b[i] == '\\' && i + 1 < b.len() {
                        i += 1;
                        match b[i] {
                            'n' | 't' | 'r' => s.push(' '),
                            '\n' => {
                                // Line continuation: skip the next line's indent.
                                while i + 1 < b.len() && b[i + 1].is_whitespace() {
                                    i += 1;
                                }
                            }
                            'u' => {
                                let end = (i..b.len()).find(|&k| b[k] == '}').unwrap_or(i);
                                let hex: String = b[(i + 2).min(end)..end].iter().collect();
                                if let Some(c) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                                    s.push(c);
                                }
                                i = end;
                            }
                            c => s.push(c),
                        }
                    } else {
                        s.push(b[i]);
                    }
                    i += 1;
                }
                out.push(s);
                i += 1;
            }
            _ => i += 1,
        }
    }
    out
}

// After an `r`: the number of `#` and the index of the opening quote, if a raw string starts here.
fn raw_start(b: &[char], mut i: usize) -> Option<(usize, usize)> {
    let start = i;
    while i < b.len() && b[i] == '#' {
        i += 1;
    }
    (i < b.len() && b[i] == '"').then_some((i - start, i))
}

// `{...}` placeholders replaced by `with`; `{{` and `}}` are plain braces.
fn fill(lit: &str, with: &str) -> String {
    let mut s = String::new();
    let mut it = lit.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '{' if it.peek() == Some(&'{') => {
                it.next();
                s.push('{');
            }
            '}' if it.peek() == Some(&'}') => {
                it.next();
                s.push('}');
            }
            '{' => {
                for d in it.by_ref() {
                    if d == '}' {
                        break;
                    }
                }
                s.push_str(with);
            }
            c => s.push(c),
        }
    }
    s
}
