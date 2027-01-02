//! Text: names, counts, sizes, search and fingerprints.

use sanitize_filename::Options;
use sha2::{Digest, Sha256};

/// Writes a number with its word, plural when needed: `count(1, "layer")` is "1 layer", `count(2, "mesh")` is "2 meshes".
pub fn count(n: usize, word: &str) -> String {
    match n {
        // The crate also makes words singular, and gets some wrong ("1 axi"). Kiln's words are singular already.
        1 => format!("1 {word}"),
        // It would write "2 LODS".
        _ if word.ends_with(char::is_uppercase) => format!("{n} {word}s"),
        _ => format!("{n} {}", pluralizer::pluralize(word, 2, false)),
    }
}

/// Writes a file size for people, counted like Windows Explorer: "512 B", "3.4 kB", "33.2 MB".
pub fn size_text(bytes: u64) -> String {
    humansize::format_size(bytes, humansize::WINDOWS.decimal_places(1))
}

/// Searches a list as you type: "d01" finds "Day01.cs". Gives the places of the matches in the list, best first.
pub fn search(typed: &str, list: &[impl AsRef<str>]) -> Vec<usize> {
    let letters: String = typed.split_whitespace().collect();
    // No guessing at typos, and capitals never matter: "day" must find "Day01.cs" before "yesterday.txt".
    let scoring = frizbee::Scoring { matching_case_bonus: 0, ..Default::default() };
    let config = frizbee::Config::default().max_typos(Some(0)).casing(frizbee::CaseMatching::Ignore).scoring(scoring);
    frizbee::Matcher::new(&letters, &config).match_list(list).iter().map(|found| found.index as usize).collect()
}

/// Turns a title into a file name that works on Windows and Linux: "Boss: part 1/2" is "Boss_ part 1_2".
/// Gives `empty` when the title is empty.
pub fn file_name(title: &str, empty: &str) -> String {
    // Disks take 255 bytes, and the ending and a number come after it.
    const MOST: usize = 200;
    let options = Options { windows: true, truncate: true, replacement: "_" };
    let name = sanitize_filename::sanitize_with_options(title.trim(), options);
    let name = &name[..name.floor_char_boundary(MOST)];
    // Cutting a long name can leave a space or a dot at the end, which Windows refuses.
    let name = name.trim_end_matches([' ', '.']);
    if name.is_empty() { empty.into() } else { name.into() }
}

/// Turns a name into small plain letters and digits, for files that code refers to: "Été à Paris" is "ete_a_paris" when
/// `gap` is "_". An emoji becomes its name. Gives `empty` when nothing is left.
pub fn slug(name: &str, gap: &str, empty: &str) -> String {
    let slug = ::slug::slugify(name).replace('-', gap);
    if slug.is_empty() { empty.into() } else { slug }
}

/// Keeps only the letters that `keep` accepts, and puts one `gap` in place of each run of others: "Day 1: go" is
/// "Day-1-go".
pub fn keep_letters(name: &str, gap: &str, keep: impl Fn(char) -> bool) -> String {
    name.split(|c: char| !keep(c)).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(gap)
}

/// Adds the lines that a text lacks at its end, such as the rules of a `.gitignore`.
pub fn with_lines(text: &str, lines: &[&str]) -> String {
    let missing: Vec<_> = lines.iter().filter(|line| !text.lines().any(|there| there.trim() == **line)).copied().collect();
    if missing.is_empty() {
        return text.into();
    }
    let gap = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
    format!("{text}{gap}{}\n", missing.join("\n"))
}

/// Finds a free name by counting up: tries `name(from)`, then `name(from + 1)`, until one is not taken.
pub fn free_name(from: usize, name: impl Fn(usize) -> String, taken: impl Fn(&str) -> bool) -> String {
    (from..).map(name).find(|n| !taken(n)).unwrap_or_default()
}

/// Adds a number to a name that is taken: "Hero" stays "Hero" if it is free, else becomes "Hero 2", "Hero 3"... `gap`
/// goes before the number.
pub fn numbered_name(base: &str, gap: &str, taken: impl Fn(&str) -> bool) -> String {
    free_name(1, |n| if n == 1 { base.to_string() } else { format!("{base}{gap}{n}") }, taken)
}

/// Makes the SHA-256 fingerprint of some bytes, to check a download or to see whether something changed.
pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
