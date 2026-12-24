//! Plain names of characters, to search by and to read. Emoji and most symbols have none: their set names them.
use super::chars;

const DIGITS: [&str; 10] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];

/// The marks of `chars::decompose`.
const ACCENTS: [(char, &str); 15] = [
    ('`', "grave"),
    ('´', "acute"),
    ('ˆ', "circumflex"),
    ('˜', "tilde"),
    ('¨', "diaeresis"),
    ('˚', "ring"),
    ('ˇ', "caron"),
    ('¯', "macron"),
    ('˘', "breve"),
    ('˙', "dot"),
    ('˝', "double acute"),
    ('¸', "cedilla"),
    ('˛', "ogonek"),
    ('΄', "tonos"),
    ('΅', "diaeresis and tonos"),
];

/// Small letters whose name is not the letter itself.
const LETTERS: [(char, &str); 37] = [
    ('æ', "ae"),
    ('œ', "oe"),
    ('ð', "eth"),
    ('þ', "thorn"),
    ('ß', "sharp s"),
    ('ø', "o with stroke"),
    ('đ', "d with stroke"),
    ('ħ', "h with stroke"),
    ('ł', "l with stroke"),
    ('ŧ', "t with stroke"),
    ('ı', "dotless i"),
    ('ŋ', "eng"),
    ('α', "alpha"),
    ('β', "beta"),
    ('γ', "gamma"),
    ('δ', "delta"),
    ('ε', "epsilon"),
    ('ζ', "zeta"),
    ('η', "eta"),
    ('θ', "theta"),
    ('ι', "iota"),
    ('κ', "kappa"),
    ('λ', "lambda"),
    ('μ', "mu"),
    ('ν', "nu"),
    ('ξ', "xi"),
    ('ο', "omicron"),
    ('π', "pi"),
    ('ρ', "rho"),
    ('ς', "final sigma"),
    ('σ', "sigma"),
    ('τ', "tau"),
    ('υ', "upsilon"),
    ('φ', "phi"),
    ('χ', "chi"),
    ('ψ', "psi"),
    ('ω', "omega"),
];

const SIGNS: [(char, &str); 87] = [
    ('!', "Exclamation mark"),
    ('"', "Straight double quote"),
    ('#', "Hash, number sign"),
    ('$', "Dollar"),
    ('%', "Percent"),
    ('&', "Ampersand, and"),
    ('\'', "Straight quote, apostrophe"),
    ('(', "Left round bracket, parenthesis"),
    (')', "Right round bracket, parenthesis"),
    ('*', "Asterisk, star"),
    ('+', "Plus"),
    (',', "Comma"),
    ('-', "Hyphen, minus"),
    ('.', "Full stop, period"),
    ('/', "Slash"),
    (':', "Colon"),
    (';', "Semicolon"),
    ('<', "Less than"),
    ('=', "Equals"),
    ('>', "Greater than"),
    ('?', "Question mark"),
    ('@', "At sign"),
    ('[', "Left square bracket"),
    ('\\', "Backslash"),
    (']', "Right square bracket"),
    ('^', "Caret"),
    ('_', "Underscore"),
    ('`', "Backtick, grave accent"),
    ('{', "Left curly bracket, brace"),
    ('|', "Vertical bar, pipe"),
    ('}', "Right curly bracket, brace"),
    ('~', "Tilde"),
    ('‘', "Left single quote"),
    ('’', "Right single quote, apostrophe"),
    ('“', "Left double quote"),
    ('”', "Right double quote"),
    ('‚', "Low single quote"),
    ('„', "Low double quote"),
    ('–', "En dash"),
    ('—', "Em dash"),
    ('…', "Ellipsis"),
    ('•', "Bullet"),
    ('·', "Middle dot"),
    ('«', "Left double angle quote"),
    ('»', "Right double angle quote"),
    ('‹', "Left single angle quote"),
    ('›', "Right single angle quote"),
    ('¡', "Upside-down exclamation mark"),
    ('¿', "Upside-down question mark"),
    ('§', "Section sign"),
    ('¶', "Paragraph sign"),
    ('†', "Dagger"),
    ('‡', "Double dagger"),
    ('©', "Copyright"),
    ('®', "Registered"),
    ('™', "Trademark"),
    ('°', "Degree"),
    ('€', "Euro"),
    ('£', "Pound"),
    ('¥', "Yen"),
    ('¢', "Cent"),
    ('₽', "Rouble"),
    ('₹', "Rupee"),
    ('₩', "Won"),
    ('₿', "Bitcoin"),
    ('±', "Plus or minus"),
    ('×', "Times, multiply"),
    ('÷', "Divide"),
    ('−', "Minus"),
    ('≠', "Not equal"),
    ('≤', "Less than or equal"),
    ('≥', "Greater than or equal"),
    ('≈', "Almost equal"),
    ('∞', "Infinity"),
    ('√', "Square root"),
    ('‰', "Per mille"),
    ('¼', "One quarter"),
    ('½', "One half"),
    ('¾', "Three quarters"),
    ('µ', "Micro"),
    ('←', "Left arrow"),
    ('↑', "Up arrow"),
    ('→', "Right arrow"),
    ('↓', "Down arrow"),
    ('★', "Filled star"),
    ('☆', "Outlined star"),
    ('✓', "Tick, check mark"),
];

fn named(table: &[(char, &'static str)], c: char) -> Option<&'static str> {
    table.iter().find(|n| n.0 == c).map(|n| n.1)
}

/// What `c` is called, like "Latin small e with acute". Pure.
pub fn of(c: char) -> Option<String> {
    if let Some(sign) = named(&SIGNS, c) {
        return Some(sign.to_owned());
    }
    if let Some(digit) = c.to_digit(10) {
        return Some(format!("Number {}", DIGITS[digit as usize]));
    }
    if let Some(accent) = named(&ACCENTS, c) {
        return Some(format!("Accent mark, {accent}"));
    }
    if let Some((letter, accent, _)) = chars::decompose(c) {
        return Some(format!("{} with {}", of(letter)?, named(&ACCENTS, accent)?));
    }
    let script = match c {
        'A'..='Z' | 'a'..='z' | '\u{C0}'..='\u{24F}' | '\u{1E00}'..='\u{1EFF}' => "Latin",
        '\u{370}'..='\u{3FF}' => "Greek",
        '\u{400}'..='\u{52F}' => "Cyrillic",
        _ => return None,
    };
    let case = match (c.is_uppercase(), c.is_lowercase()) {
        (true, _) => "capital",
        (_, true) => "small",
        _ => return None,
    };
    let small = c.to_lowercase().next().unwrap_or(c);
    let letter = named(&LETTERS, small).map_or_else(|| c.to_string(), str::to_owned);
    Some(format!("{script} {case} {letter}"))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/fonts/tabs/font/names/tests.rs"]
mod tests;
