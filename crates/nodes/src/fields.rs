//! The fields of what is saved: the name of each, what it can hold, and what it is at the start. One list for each kind of
//! item, used to save, to open, to merge and to convert, so that these can never disagree.

use std::fmt;

use kiln_base::colour::{parse_hex, parse_rgb, rgb_hex, rgba_hex};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use crate::id::Id;

/// One field.
#[derive(Clone, Copy, Debug)]
pub struct Field {
    /// Its name in files. Never changes.
    pub key: &'static str,
    pub holds: Holds,
    pub start: Start,
}

/// What a field can hold.
#[derive(Clone, Copy, Debug)]
pub enum Holds {
    YesNo,
    /// A whole number between these two.
    Whole(i64, i64),
    /// Any number between these two.
    Amount(f64, f64),
    Words,
    /// Such as `#d64a3e`.
    Colour,
    /// A colour that can be clear: `#d64a3e80` is half as opaque as `#d64a3e`.
    Pixel,
    Choice(&'static [Choice]),
    Id,
    /// So many of the same, such as a place.
    Row(usize, &'static Holds),
    /// Any number of the same.
    List(&'static Holds),
    /// Something with fields of its own.
    Item(&'static [Field]),
    /// What is checked elsewhere.
    Other,
}

/// One of the values of a choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    /// Its name in files. Never changes.
    pub key: &'static str,
    /// What the user reads.
    pub name: &'static str,
}

/// What a field is at the start. It is not written while it is that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Start {
    /// It has to be there: without it, the whole item cannot be used.
    Needed,
    /// Nothing, which it can also become again.
    None,
    YesNo(bool),
    Whole(i64),
    Amount(f64),
    Words(&'static str),
    Colour([u8; 3]),
    Pixel([u8; 4]),
    /// A row of so many zeros.
    Zeros(usize),
    /// A list with nothing in it.
    Empty,
}

/// Something in a file that is not as it has to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrong {
    /// What it is about, such as the name of a canvas.
    pub at: String,
    pub says: String,
}

impl fmt::Display for Wrong {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}: {}", self.at, self.says)
    }
}

impl Start {
    /// As it is in a file. None when the field has to be there.
    pub fn value(self) -> Option<Value> {
        Some(match self {
            Start::Needed => return None,
            Start::None => Value::Null,
            Start::YesNo(yes) => yes.into(),
            Start::Whole(number) => number.into(),
            Start::Amount(number) => number.into(),
            Start::Words(words) => words.into(),
            Start::Colour(colour) => rgb_hex(colour).into(),
            Start::Pixel(pixel) => rgba_hex(pixel).into(),
            Start::Zeros(count) => vec![0; count].into(),
            Start::Empty => json!([]),
        })
    }
}

/// Reads a colour as `rgb_hex` writes it, and in no other form.
pub fn read_colour(text: &str) -> Option<[u8; 3]> {
    parse_rgb(text).filter(|colour| rgb_hex(*colour) == text)
}

/// Reads a colour with its opacity as `rgba_hex` writes it, and in no other form.
pub fn read_pixel(text: &str) -> Option<[u8; 4]> {
    parse_hex(text).filter(|pixel| rgba_hex(*pixel) == text)
}

/// The number with the fewest digits that reads back as `v`: 0.1, and not 0.10000000149. For writing it to a file.
pub fn exact(v: f32) -> f64 {
    v.to_string().parse().expect("a number reads back from its own text")
}

/// Whether two values are the same, whether they were written with a point or not.
fn is_same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| is_same(a, b)),
        _ => a == b || a.as_f64().is_some_and(|a| b.as_f64() == Some(a)),
    }
}

impl Field {
    /// Whether `value` is what the field is at the start.
    pub fn is_start(&self, value: &Value) -> bool {
        self.start.value().is_some_and(|start| is_same(&start, value))
    }
    /// Checks one value, and takes what is wrong out of lists in it. Says why it cannot be used.
    pub fn check(&self, value: &mut Value, at: &str, wrongs: &mut Vec<Wrong>) -> Result<(), String> {
        if value.is_null() && self.start == Start::None {
            return Ok(());
        }
        self.holds.check(value, self.key, at, wrongs)
    }
}

impl Holds {
    /// See `Field::check`. `key` is the field it is in.
    fn check(&self, value: &mut Value, key: &str, at: &str, wrongs: &mut Vec<Wrong>) -> Result<(), String> {
        let must = |right: bool, be: &str| if right { Ok(()) } else { Err(format!("{key} has to be {be}")) };
        match self {
            Holds::YesNo => must(value.is_boolean(), "true or false"),
            Holds::Whole(least, most) => {
                must(value.is_i64() || value.is_u64(), "a whole number")?;
                // One that is too large for an i64 is larger than any limit.
                let number = value.as_i64().unwrap_or(i64::MAX);
                between(key, value, number < *least, number > *most, &least, &most)
            }
            Holds::Amount(least, most) => {
                must(value.is_number(), "a number")?;
                let number = value.as_f64().unwrap_or(f64::INFINITY);
                between(key, value, number < *least, number > *most, &least, &most)
            }
            Holds::Words => must(value.is_string(), "text"),
            Holds::Colour => must(value.as_str().and_then(read_colour).is_some(), "a colour such as #d64a3e"),
            Holds::Pixel => must(value.as_str().and_then(read_pixel).is_some(), "a colour such as #d64a3e or #d64a3e80"),
            Holds::Id => must(value.as_str().is_some_and(|id| id.parse::<Id>().is_ok()), "32 digits or letters from a to f"),
            Holds::Choice(choices) => {
                let is_one = choices.iter().any(|choice| value == choice.key);
                let keys = || choices.iter().map(|choice| choice.key).collect::<Vec<_>>().join(", ");
                if is_one { Ok(()) } else { Err(format!("{key} is {value}, which is none of {}", keys())) }
            }
            Holds::Row(count, holds) => {
                let row = value.as_array_mut().filter(|row| row.len() == *count);
                let Some(row) = row else { return Err(format!("{key} has to be a list of {count}")) };
                row.iter_mut().try_for_each(|value| holds.check(value, key, at, wrongs))
            }
            Holds::List(holds) => {
                let Some(list) = value.as_array_mut() else { return Err(format!("{key} has to be a list")) };
                // One that is wrong does not take the others with it.
                list.retain_mut(|value| {
                    let why = holds.check(value, key, at, wrongs).err();
                    let is_right = why.is_none();
                    wrongs.extend(why.map(|says| Wrong { at: at.into(), says: format!("{says}. It is left out") }));
                    is_right
                });
                Ok(())
            }
            Holds::Item(fields) => {
                let Some(item) = value.as_object_mut() else { return Err(format!("{key} has to have fields of its own")) };
                check(fields, item, at, wrongs).map_err(|why| format!("in {key}, {why}"))
            }
            Holds::Other => Ok(()),
        }
    }
}

/// Says which limit a number breaks.
fn between(
    key: &str,
    value: &Value,
    is_less: bool,
    is_more: bool,
    least: &dyn fmt::Display,
    most: &dyn fmt::Display,
) -> Result<(), String> {
    match (is_less, is_more) {
        (true, _) => Err(format!("{key} is {value}, the least is {least}")),
        (_, true) => Err(format!("{key} is {value}, the most is {most}")),
        _ => Ok(()),
    }
}

/// Checks every field of an item. One that is wrong is taken out, so that it is as at the start, and is told. Fields that no
/// list names are left alone: a newer Kiln may have written them. Fails when a field is missing that has to be there.
pub fn check(fields: &[Field], item: &mut Map<String, Value>, at: &str, wrongs: &mut Vec<Wrong>) -> Result<(), String> {
    for field in fields {
        let why = match item.get_mut(field.key) {
            Some(value) => field.check(value, at, wrongs).err(),
            None if field.start == Start::Needed => Some(format!("{} is missing", field.key)),
            None => None,
        };
        let Some(why) = why else { continue };
        if field.start == Start::Needed {
            return Err(why);
        }
        item.shift_remove(field.key);
        wrongs.push(Wrong { at: at.into(), says: format!("{why}. The usual value is used") });
    }
    Ok(())
}

/// Takes out what is as at the start, which keeps files small.
pub fn thin(fields: &[Field], item: &mut Map<String, Value>) {
    item.retain(|key, value| !fields.iter().any(|field| field.key == key && field.is_start(value)));
}

/// The fields of an item, checked, to take out one by one. What is left in the end is for a later step, or of a newer Kiln.
pub struct Fields<'a> {
    list: &'static [Field],
    item: Map<String, Value>,
    at: String,
    wrongs: &'a mut Vec<Wrong>,
}

impl<'a> Fields<'a> {
    /// Checks them. `at` is what the item is for the user, such as its name. Fails when the item cannot be used.
    pub fn new(list: &'static [Field], item: Value, at: &str, wrongs: &'a mut Vec<Wrong>) -> Result<Fields<'a>, String> {
        let Value::Object(mut item) = item else { return Err("it has no fields".into()) };
        check(list, &mut item, at, wrongs)?;
        Ok(Fields { list, item, at: at.into(), wrongs })
    }

    /// The value of a field, or what it is at the start.
    pub fn take<T: DeserializeOwned + Default>(&mut self, key: &str) -> T {
        let start = || self.list.iter().find(|field| field.key == key).and_then(|field| field.start.value()).unwrap_or_default();
        let value = self.item.shift_remove(key).unwrap_or_else(start);
        serde_json::from_value(value).unwrap_or_else(|why| {
            // The lists here and the types belong together, and a test compares them. Should they differ, nothing is hidden.
            self.wrong(format!("{key}: {why}"));
            T::default()
        })
    }

    /// Whether a field is there.
    pub fn has(&self, key: &str) -> bool {
        self.item.contains_key(key)
    }

    /// A field that is a word or a colour, read by `read`.
    pub fn read<T>(&mut self, key: &str, read: impl Fn(&str) -> Option<T>) -> Option<T> {
        self.take::<Option<String>>(key).and_then(|text| read(&text))
    }

    /// An item with fields of its own, when it is there. The list of fields says which.
    pub fn item(&mut self, key: &str) -> Option<Fields<'_>> {
        let Holds::Item(list) = self.list.iter().find(|field| field.key == key)?.holds else { return None };
        let item = self.item.shift_remove(key).filter(|item| !item.is_null())?;
        // It was checked with the item that it is in.
        Fields::new(list, item, &self.at, self.wrongs).ok()
    }

    /// Each item of a list, read by `read`.
    pub fn items<T>(&mut self, key: &str, mut read: impl FnMut(Fields) -> T) -> Vec<T> {
        let holds = self.list.iter().find(|field| field.key == key).map(|field| field.holds);
        let Some(Holds::List(Holds::Item(list))) = holds else { return vec![] };
        let mut made = vec![];
        for item in self.take::<Vec<Value>>(key) {
            made.extend(Fields::new(list, item, &self.at, self.wrongs).ok().map(&mut read));
        }
        made
    }

    pub fn wrong(&mut self, says: String) {
        self.wrongs.push(Wrong { at: self.at.clone(), says });
    }

    /// What was not taken, to save it again.
    pub fn rest(self) -> Map<String, Value> {
        self.item
    }

    /// For an item that has no room for what was not taken: the user is told that it goes.
    pub fn end(self) {
        for key in self.item.keys() {
            let says = format!("this Kiln does not know {key}, and loses it when it saves");
            self.wrongs.push(Wrong { at: self.at.clone(), says });
        }
    }
}

/// A list of things that have a name in files and one for the user, as the choices of a field.
#[macro_export]
macro_rules! choices {
    ($all:expr, $row:ident => $key:expr, $name:expr) => {{
        const COUNT: usize = $all.len();
        const LIST: [$crate::fields::Choice; COUNT] = {
            let mut list = [$crate::fields::Choice { key: "", name: "" }; COUNT];
            let mut place = 0;
            while place < COUNT {
                let $row = &$all[place];
                list[place] = $crate::fields::Choice { key: $key, name: $name };
                place += 1;
            }
            list
        };
        &LIST
    }};
}
