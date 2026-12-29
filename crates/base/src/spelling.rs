//! Checks the spelling of words with Hunspell dictionaries, the kind that LibreOffice and Firefox use: a `.dic` file with
//! the words, and an `.aff` file of the same name with their endings.

use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

use encoding_rs::{Encoding, WINDOWS_1252};

use crate::files::has_ext;

/// The file with the words the user added, in the folder of their own dictionaries. It has one word on each line.
pub const MY_WORDS: &str = "my-words.txt";

/// Where Linux keeps its dictionaries.
const SYSTEM_FOLDERS: [&str; 4] = ["/usr/share/hunspell", "/usr/share/myspell/dicts", "/usr/share/myspell", "/usr/local/share/hunspell"];

/// The endings of a plain list: none, only the letters to try for a correction, the most common first.
const LETTERS: &str = "TRY etaoinshrdlucmfwypvbgkjqxz'";

/// The words of a language.
pub struct Dictionary(spellbook::Dictionary);

impl Dictionary {
    /// Opens a `.dic` file with the `.aff` file next to it, or a plain list with one word on each line.
    pub fn load(path: &Path) -> Result<Dictionary> {
        let wrong = |why: String| Error::new(ErrorKind::InvalidData, format!("{}: {why}", path.display()));
        let words = std::fs::read(path).map_err(|e| Error::new(e.kind(), format!("{}: {e}", path.display())))?;
        let hunspell = has_ext(path, &["dic"]);
        // Without its endings, the words still count.
        let endings = if hunspell { std::fs::read(path.with_extension("aff")).unwrap_or_default() } else { vec![] };
        let encoding = encoding_of(&endings);
        let (words, endings) = (decode(&words, encoding), decode(&endings, encoding));
        if !words.contains(char::is_alphabetic) {
            return Err(wrong("there are no words in it".into()));
        }
        let read =
            |endings: &str, words: &str| spellbook::Dictionary::new(endings, words).map(Dictionary).map_err(|e| wrong(e.to_string()));
        if hunspell {
            // The first line says how many words follow. Some files leave it out, and a damaged one can say anything.
            let first = words.lines().next().unwrap_or_default();
            let words = if first.trim().parse::<u64>().is_ok() { &words[first.len()..] } else { &words };
            return read(&endings, &format!("{}\n{words}", words.lines().count()));
        }
        let mut dictionary = read(LETTERS, "0")?;
        words.lines().for_each(|word| dictionary.learn(word));
        Ok(dictionary)
    }

    /// Accepts a word from now on. This does not save it.
    pub fn learn(&mut self, word: &str) {
        // In a dictionary, what follows a `/` tells which endings the word takes.
        let word = word.trim().replace('’', "'").replace('/', "\\/");
        if !word.is_empty() {
            let _ = self.0.add(&word); // Only the endings can be wrong, and there are none.
        }
    }

    /// Tells whether a word is spelled right. Single letters and words in capitals always are.
    pub fn knows(&self, word: &str) -> bool {
        let word = word.replace('’', "'");
        let word = word.trim_matches('\'');
        let owner = word.strip_suffix("'s").unwrap_or(word);
        owner.chars().count() < 2 || !owner.contains(char::is_lowercase) || self.0.check(owner) || self.0.check(word)
    }

    /// Offers up to 5 corrections for a wrong word, the best one first. This can take a quarter of a second, and
    /// more for a very long word, so ask for the word the user is on, not for a whole text.
    pub fn suggest(&self, word: &str) -> Vec<String> {
        let mut found = vec![];
        self.0.suggest(word, &mut found);
        found.truncate(5);
        found
    }
}

/// Lists the dictionaries on the computer: those in the user's `own` folder, then those of the system. English comes
/// first, and a name that is in two folders is listed once.
pub fn installed(own: Option<&Path>) -> Vec<PathBuf> {
    let folders = own.into_iter().chain(SYSTEM_FOLDERS.iter().map(Path::new));
    let files = folders.filter_map(|folder| folder.read_dir().ok()).flat_map(|files| files.flatten().map(|f| f.path()));
    let mut found: Vec<PathBuf> = files.filter(|f| has_ext(f, &["dic", "txt"]) && !f.ends_with(MY_WORDS)).collect();
    found.sort_by_key(|file| {
        let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        (!name.starts_with("en"), !matches!(&*name, "en_US" | "en_GB"), name, file.extension().map(|e| e.to_owned()))
    });
    found.dedup_by(|a, b| a.file_name() == b.file_name());
    found
}

/// Finds how a dictionary writes its letters, from the `SET` line of its `.aff` file.
fn encoding_of(endings: &[u8]) -> Option<&'static Encoding> {
    let name = endings.split(|b| *b == b'\n').find_map(|line| line.strip_prefix(b"SET "))?.trim_ascii();
    Encoding::for_label(name.strip_prefix(b"microsoft-").unwrap_or(name))
}

/// Reads bytes as text. When nothing says how the letters are written, it is UTF-8 if that makes sense, and else the old
/// Western European way.
fn decode(bytes: &[u8], encoding: Option<&'static Encoding>) -> String {
    let guess = || if std::str::from_utf8(bytes).is_ok() { encoding_rs::UTF_8 } else { WINDOWS_1252 };
    encoding.unwrap_or_else(guess).decode(bytes).0.into_owned()
}
