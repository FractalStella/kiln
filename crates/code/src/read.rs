//! Reads one line of code: which part is a comment, a text, a keyword. The colours, the brackets, the spelling and the
//! folds all use its answer, so no other code looks for quotes or comments.
use crate::language::Language;
use crate::letters::in_word;

/// What a part of a line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A name, or words in a language without rules.
    Plain,
    /// Brackets, dots, plus and minus.
    Sign,
    Keyword,
    Type,
    /// Between quotes.
    Text,
    Number,
    Comment,
    /// A name with a bracket after it.
    Call,
    /// `@export`, `$HOME`, `#include`.
    Mark,
}

/// A part of a line, from one column up to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub from: usize,
    pub to: usize,
    pub kind: Kind,
}

/// What a line begins inside of, because of the lines above it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Within {
    #[default]
    Code,
    Comment,
    /// A text that ends with this quote.
    Quote(char),
    /// One that ends with three of them.
    Triple(char),
    /// Code inside Markdown.
    Fence,
    /// A tag whose `>` is still to come.
    Tag,
}

/// How a line begins, which depends on all lines above it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Start {
    within: Within,
    /// How many brackets are open.
    pub depth: u32,
}

/// A line while it is read.
struct Reader<'a> {
    signs: Vec<char>,
    at: usize,
    tokens: &'a mut Vec<Token>,
}

impl Reader<'_> {
    fn sees(&self, words: &str) -> bool {
        let mut at = self.at;
        !words.is_empty()
            && words.chars().all(|c| {
                at += 1;
                self.signs.get(at - 1) == Some(&c)
            })
    }
    fn now(&self) -> Option<char> {
        self.signs.get(self.at).copied()
    }
    fn skip(&mut self, wanted: impl Fn(char) -> bool) {
        while self.now().is_some_and(&wanted) {
            self.at += 1;
        }
    }
    /// All from `from` up to here is of one kind.
    fn give(&mut self, from: usize, kind: Kind) {
        self.at = self.at.min(self.signs.len());
        if self.at > from {
            self.tokens.push(Token { from, to: self.at, kind });
        }
    }
    /// Goes past the next `end`. False when the line has none: then it goes to its end.
    fn past(&mut self, end: &str, escapes: bool) -> bool {
        while self.at < self.signs.len() {
            if self.sees(end) {
                self.at += end.chars().count();
                return true;
            }
            self.at += if escapes && self.now() == Some('\\') { 2 } else { 1 };
        }
        false
    }
    /// The next sign that is no space, at or after here.
    fn next(&self) -> Option<char> {
        self.signs[self.at..].iter().copied().find(|c| !matches!(c, ' ' | '\t'))
    }
    /// Whether one of `keys` comes next. `::` is none.
    fn is_key(&self, keys: &str) -> bool {
        let mut rest = self.signs[self.at..].iter().skip_while(|c| matches!(c, ' ' | '\t'));
        rest.next().is_some_and(|c| keys.contains(*c)) && !(self.next() == Some(':') && rest.next() == Some(&':'))
    }
    fn word(&self, from: usize) -> String {
        self.signs[from..self.at].iter().collect()
    }
}

/// Reads a line that begins as `start` says. Its tokens are added to `tokens` and cover the whole line; the answer is
/// how the next line begins.
pub fn read(line: &str, start: Start, language: &Language, tokens: &mut Vec<Token>) -> Start {
    let mut r = Reader { signs: line.chars().collect(), at: 0, tokens };
    let mut now = start;
    if language.markdown {
        now.within = markdown(&mut r, line, start.within);
        return now;
    }
    if !language.is_code() {
        r.at = r.signs.len();
        r.give(0, Kind::Plain);
        return now;
    }
    while r.at < r.signs.len() {
        let from = r.at;
        match now.within {
            Within::Code => code(&mut r, &mut now, language),
            Within::Comment => {
                let ended = r.past(language.block.map_or("", |block| block.1), false);
                r.give(from, Kind::Comment);
                now.within = if ended { Within::Code } else { Within::Comment };
            }
            Within::Quote(quote) | Within::Triple(quote) => {
                let triple = matches!(now.within, Within::Triple(_));
                if r.past(&quote.to_string().repeat(if triple { 3 } else { 1 }), true) {
                    now.within = Within::Code;
                }
                r.give(from, Kind::Text);
            }
            Within::Tag => tag(&mut r, &mut now, language),
            Within::Fence => now.within = Within::Code,
        }
    }
    now
}

/// One token of code.
fn code(r: &mut Reader, now: &mut Start, language: &Language) {
    let from = r.at;
    let Some(c) = r.now() else { return };
    if let Some((open, _)) = language.block.filter(|(open, _)| r.sees(open)) {
        // The begin alone, so that `/*/` does not end what it begins.
        r.at += open.chars().count();
        r.give(from, Kind::Comment);
        now.within = Within::Comment;
    } else if language.line.iter().any(|begin| r.sees(begin)) {
        r.at = r.signs.len();
        r.give(from, Kind::Comment);
    } else if language.tags && c == '<' {
        r.at += 1;
        r.skip(|c| matches!(c, '/' | '?' | '!'));
        r.give(from, Kind::Sign);
        let name = r.at;
        r.skip(in_tag);
        r.give(name, Kind::Keyword);
        now.within = Within::Tag;
    } else if language.headings && c == '[' && r.signs[..from].iter().all(|c| c.is_whitespace()) {
        r.at = r.signs.len();
        r.give(from, Kind::Keyword);
    } else if language.quotes.contains(c) && !language.tags {
        if language.triple && r.sees(&c.to_string().repeat(3)) {
            r.at += 3;
            now.within = Within::Triple(c);
            return r.give(from, Kind::Text);
        }
        r.at += 1;
        let ended = r.past(&c.to_string(), true);
        let kind = if r.is_key_after(language) { Kind::Type } else { Kind::Text };
        r.give(from, kind);
        if !ended && language.long_quotes.contains(c) {
            now.within = Within::Quote(c);
        }
    } else if c.is_ascii_digit() {
        r.skip(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_'));
        r.give(from, Kind::Number);
    } else if language.signs.contains(c) && r.signs.get(from + 1).is_some_and(|c| in_word(*c) || matches!(c, '{' | '(' | '"')) {
        r.at += 1;
        match r.now() {
            Some('{') => _ = r.past("}", false),
            Some('(') => _ = r.past(")", false),
            Some('"') => {
                r.at += 1;
                r.past("\"", true);
            }
            _ => r.skip(|c| in_word(c) || (c == '/' && language.signs.contains('$'))),
        }
        r.give(from, Kind::Mark);
    } else if in_word(c) {
        r.skip(|c| in_word(c) || (c == '-' && language.keys == ":" && !language.capital_types));
        let kind = name(r, from, language);
        r.give(from, kind);
    } else if c.is_whitespace() {
        r.skip(char::is_whitespace);
        r.give(from, Kind::Plain);
    } else {
        match c {
            '(' | '[' | '{' => now.depth += 1,
            ')' | ']' | '}' => now.depth = now.depth.saturating_sub(1),
            _ => {}
        }
        r.at += 1;
        r.give(from, Kind::Sign);
    }
}

impl Reader<'_> {
    fn is_key_after(&self, language: &Language) -> bool {
        self.at <= self.signs.len() && self.is_key(language.keys)
    }
}

/// What the name is that begins at `from` and ends here.
fn name(r: &Reader, from: usize, language: &Language) -> Kind {
    let word = r.word(from);
    let same = |list: &[&str]| if language.any_case { list.contains(&word.to_lowercase().as_str()) } else { list.contains(&word.as_str()) };
    let capital = || word.starts_with(char::is_uppercase) && word.chars().nth(1).is_some();
    if same(language.keywords) {
        Kind::Keyword
    } else if r.is_key_after(language) || same(language.types) || (language.capital_types && capital()) {
        Kind::Type
    } else if r.next() == Some('(') && !language.tags {
        Kind::Call
    } else {
        Kind::Plain
    }
}

fn in_tag(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | ':' | '.')
}

/// One token of what stands in a tag.
fn tag(r: &mut Reader, now: &mut Start, language: &Language) {
    let from = r.at;
    let Some(c) = r.now() else { return };
    if language.quotes.contains(c) {
        r.at += 1;
        r.past(&c.to_string(), false);
        r.give(from, Kind::Text);
    } else if in_tag(c) {
        r.skip(in_tag);
        r.give(from, Kind::Call);
    } else {
        r.at += 1;
        r.give(from, Kind::Sign);
        if c == '>' {
            now.within = Within::Code;
        }
    }
}

/// A line of Markdown.
fn markdown(r: &mut Reader, line: &str, within: Within) -> Within {
    let words = line.trim_start();
    let all = |r: &mut Reader, kind| {
        r.at = r.signs.len();
        r.give(0, kind);
    };
    if words.starts_with("```") || words.starts_with("~~~") {
        all(r, Kind::Comment);
        return if within == Within::Fence { Within::Code } else { Within::Fence };
    }
    if within == Within::Fence {
        all(r, Kind::Text);
        return within;
    }
    if words.starts_with('#') || words.starts_with('>') {
        all(r, if words.starts_with('#') { Kind::Keyword } else { Kind::Comment });
        return within;
    }
    r.skip(char::is_whitespace);
    if ["- ", "* ", "+ "].iter().any(|mark| r.sees(mark)) {
        r.at += 1;
        r.give(0, Kind::Number);
    } else {
        r.give(0, Kind::Plain);
    }
    while r.at < r.signs.len() {
        let from = r.at;
        let code = r.now() == Some('`') && r.signs[from + 1..].contains(&'`');
        r.at += 1;
        if code {
            r.past("`", false);
            r.give(from, Kind::Text);
        } else {
            r.skip(|c| c != '`');
            r.give(from, Kind::Plain);
        }
    }
    within
}
