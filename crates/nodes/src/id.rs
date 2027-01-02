//! The name of a canvas, a node, a group or a whole document: random, so that two people who each add one never get the same.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

/// A random name that never changes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(u128);

/// How many letters an id has in a file.
const LETTERS: usize = 32;

impl Id {
    /// A new one.
    pub fn random() -> Id {
        let mut bytes = [0; 16];
        // Rust's own `HashMap` cannot do without these numbers either, so Kiln would not have started.
        getrandom::fill(&mut bytes).expect("the system gives random numbers");
        Id(u128::from_le_bytes(bytes))
    }

    /// One that is the same each time, for what is made again and has to be known again. `number` has to say what it is too, or
    /// two things could get the same one.
    pub const fn fixed(number: u128) -> Id {
        Id(number)
    }

    /// The same one each time for the so many-th thing that is made out of what has this id.
    pub const fn made_of(self, n: u8) -> Id {
        /// Odd, so that no two get the same, and large, so that what is made of something made is nowhere near it.
        const SPREAD: u128 = 0x9e37_79b9_7f4a_7c15_f39c_c060_5ced_c835;
        Id(self.0.wrapping_add(n as u128 + 1).wrapping_mul(SPREAD))
    }
}

/// As it is in files: 32 letters and digits.
impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:0LETTERS$x}", self.0)
    }
}

impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for Id {
    type Err = &'static str;
    /// Reads only what `Display` writes, so that one thing never has two names.
    fn from_str(text: &str) -> Result<Id, &'static str> {
        let is_right = text.len() == LETTERS && text.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'));
        u128::from_str_radix(text, 16).ok().filter(|_| is_right).map(Id).ok_or("an id is 32 digits or letters from a to f")
    }
}

impl Serialize for Id {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Id, D::Error> {
        String::deserialize(from)?.parse().map_err(de::Error::custom)
    }
}
