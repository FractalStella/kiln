//! Apple's binary property list, read one object at a time: a file can point at the same object from many places, so
//! unpacking all of it could fill the memory. On top of it `Keyed`, the object graph NSKeyedArchiver writes into one.
//! Written from the format's public description.

use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Bool(bool),
    Number(f64),
    Text(String),
    /// Points at an object of the archive.
    Uid(usize),
    /// Object numbers.
    List(Vec<usize>),
    /// Object numbers of the keys and of their values.
    Dict(Vec<(usize, usize)>),
    /// Data, dates and null: nothing a brush needs.
    Other,
}

pub struct Plist<'a> {
    file: &'a [u8],
    /// Where the table of object places starts, and the bytes of one place and of one object number.
    table: usize,
    place_size: usize,
    number_size: usize,
    count: usize,
    top: usize,
}

const TRAILER: usize = 32;
/// The longest text and list that are read. A brush has a few hundred short ones; a hostile file could point at one huge
/// one thousands of times.
const TEXT_MAX: usize = 1024;
const LIST_MAX: usize = 20_000;

/// A big-endian number of up to 8 bytes.
fn number(b: &[u8]) -> Option<usize> {
    (b.len() <= 8).then(|| b.iter().fold(0u64, |n, v| n << 8 | u64::from(*v))).and_then(|n| usize::try_from(n).ok())
}

impl<'a> Plist<'a> {
    pub fn open(file: &'a [u8]) -> Option<Plist<'a>> {
        if !file.starts_with(b"bplist0") {
            return None;
        }
        let end = file.get(file.len().checked_sub(TRAILER)?..)?;
        let (place_size, number_size) = (usize::from(end[6]), usize::from(end[7]));
        let (count, top, table) = (number(&end[8..16])?, number(&end[16..24])?, number(&end[24..32])?);
        let sizes = (1..=8).contains(&place_size) && (1..=8).contains(&number_size);
        sizes.then_some(Plist { file, table, place_size, number_size, count, top })
    }

    fn bytes(&self, at: usize, len: usize) -> Option<&'a [u8]> {
        self.file.get(at..at.checked_add(len)?)
    }

    pub fn item(&self, object: usize) -> Option<Item> {
        if object >= self.count {
            return None;
        }
        let at = number(self.bytes(self.table.checked_add(object.checked_mul(self.place_size)?)?, self.place_size)?)?;
        let head = *self.file.get(at)?;
        let (kind, low) = (head >> 4, usize::from(head & 15));
        let body = at + 1;
        // The length of a text or list: in the head, or, from 15 on, a whole number after it.
        let sized = || -> Option<(usize, usize)> {
            if low < 15 {
                return Some((low, body));
            }
            let int = *self.file.get(body)?;
            let size = 1usize << (int & 15).min(3);
            (int >> 4 == 1).then_some(())?;
            Some((number(self.bytes(body + 1, size)?)?, body + 1 + size))
        };
        let numbers = |at: usize, n: usize| -> Option<Vec<usize>> {
            self.bytes(at, n.checked_mul(self.number_size)?)?.chunks_exact(self.number_size).map(number).collect()
        };
        Some(match kind {
            0 if low == 8 || low == 9 => Item::Bool(low == 9),
            1 if low <= 3 => {
                let b = self.bytes(body, 1 << low)?;
                // Only 8-byte numbers have a sign.
                Item::Number(if low == 3 { i64::from_be_bytes(b.try_into().ok()?) as f64 } else { number(b)? as f64 })
            }
            2 if low == 2 => Item::Number(f64::from(f32::from_be_bytes(self.bytes(body, 4)?.try_into().ok()?))),
            2 if low == 3 => Item::Number(f64::from_be_bytes(self.bytes(body, 8)?.try_into().ok()?)),
            5 | 7 => {
                let (n, at) = sized().filter(|s| s.0 <= TEXT_MAX)?;
                Item::Text(String::from_utf8_lossy(self.bytes(at, n)?).into_owned())
            }
            6 => {
                let (n, at) = sized().filter(|s| s.0 <= TEXT_MAX)?;
                let units: Vec<u16> =
                    self.bytes(at, n.checked_mul(2)?)?.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
                Item::Text(String::from_utf16_lossy(&units))
            }
            8 => Item::Uid(number(self.bytes(body, low + 1)?)?),
            10 => {
                let (n, at) = sized().filter(|s| s.0 <= LIST_MAX)?;
                Item::List(numbers(at, n)?)
            }
            13 => {
                let (n, at) = sized().filter(|s| s.0 <= LIST_MAX)?;
                let keys = numbers(at, n)?;
                let values = numbers(at + n * self.number_size, n)?;
                Item::Dict(keys.into_iter().zip(values).collect())
            }
            _ => Item::Other,
        })
    }

    /// The object number under `name` in a dictionary.
    fn under(&self, dict: &Item, name: &str) -> Option<usize> {
        let Item::Dict(pairs) = dict else { return None };
        pairs.iter().find(|(k, _)| matches!(self.item(*k), Some(Item::Text(t)) if t == name)).map(|(_, v)| *v)
    }
}

/// An archived object with its fields by name.
pub struct Keyed<'a> {
    list: Plist<'a>,
    objects: Vec<usize>,
    /// The object number of each field: read when asked for.
    root: HashMap<String, usize>,
}
impl<'a> Keyed<'a> {
    pub fn open(file: &'a [u8]) -> Option<Keyed<'a>> {
        let list = Plist::open(file)?;
        let all = list.item(list.top)?;
        let Item::List(objects) = list.item(list.under(&all, "$objects")?)? else { return None };
        let top = list.item(list.under(&all, "$top")?)?;
        let Item::Uid(root) = list.item(list.under(&top, "root")?)? else { return None };
        let Item::Dict(pairs) = list.item(*objects.get(root)?)? else { return None };
        let root = pairs.into_iter().filter_map(|(k, v)| if let Item::Text(k) = list.item(k)? { Some((k, v)) } else { None }).collect();
        Some(Keyed { list, objects, root })
    }
    /// What `item` points at, or itself if it does not point.
    fn follow(&self, item: Item) -> Option<Item> {
        if let Item::Uid(u) = item { self.list.item(*self.objects.get(u)?) } else { Some(item) }
    }
    fn field(&self, name: &str) -> Option<Item> {
        self.follow(self.list.item(*self.root.get(name)?)?)
    }
    pub fn number(&self, name: &str) -> Option<f64> {
        match self.field(name)? {
            Item::Number(n) if n.is_finite() => Some(n),
            Item::Bool(b) => Some(f64::from(u8::from(b))),
            _ => None,
        }
    }
    pub fn text(&self, name: &str) -> Option<String> {
        // The first object of every archive is the text "$null", which stands for nothing.
        match self.field(name)? {
            Item::Text(t) if t != "$null" => Some(t),
            _ => None,
        }
    }
    /// The points of the curve under `name`: an object whose `points` is a list of texts such as "{0.5, 0.25}".
    pub fn curve(&self, name: &str) -> Option<Vec<(f64, f64)>> {
        let field = |of: &Item, name: &str| self.follow(self.list.item(self.list.under(of, name)?)?);
        let curve = self.field(name)?;
        let Item::List(points) = field(&field(&curve, "points")?, "NS.objects")? else { return None };
        points
            .into_iter()
            .map(|p| {
                let Item::Text(t) = self.follow(self.list.item(p)?)? else { return None };
                let (x, y) = t.trim_matches(['{', '}']).split_once(',')?;
                let part = |t: &str| t.trim().parse().ok().filter(|v: &f64| v.is_finite());
                Some((part(x)?, part(y)?))
            })
            .collect()
    }
}
