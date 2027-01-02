//! A brush as a file: a document of Kiln with its settings as a text, and its own pictures as PNGs.
//!
//! ```text
//! brush.json      its names, `settings`, what they follow (`follows`), and the names of Kiln's own `pictures`
//! tip.png         the user's own tip. The next ones of a tip with several are tip_1.png, tip_2.png...
//! grain.png       their own texture
//! second_tip.png
//! ```

use std::io::{Error, ErrorKind, Result};
use std::path::Path;
use std::sync::LazyLock;

use kiln_base::text::file_name;
use kiln_documents::document::{self, Document};
use kiln_nodes::fields::{Choice, Field, Holds, Start, Wrong, check, exact, thin};
use kiln_nodes::id::Id;
use semver::Version;
use serde_json::{Map, Value, json};

use crate::brush::{Brush, Picture, USUAL, Unknown};
use crate::settings::{Follow, INPUTS, Kind, MIXES, Setting, TABLE, Values};
use crate::tips::{Mask, built_in};

/// The kind of document that it is.
pub const KIND: &str = "brush";
/// What its files end with.
pub const EXTENSION: &str = "kbrush";
/// The entry with its settings.
const TEXT: &str = "brush.json";
/// Its pictures, in the order of `Brush::pictures`.
const PICTURES: [&str; 3] = ["tip", "grain", "second_tip"];
/// The fields of `brush.json` with fields of their own.
const SETTINGS: &str = "settings";
const FOLLOWS: &str = "follows";
const NAMED: &str = "pictures";

/// A field of a file.
const fn field(key: &'static str, holds: Holds, start: Start) -> Field {
    Field { key, holds, start }
}

/// What is in `brush.json`.
static BRUSH: LazyLock<Vec<Field>> = LazyLock::new(|| {
    let words = |key| field(key, Holds::Words, Start::Words(""));
    // Each has its own fields checked apart, so that one that is wrong takes nothing with it.
    vec![
        field("id", Holds::Words, Start::Needed),
        field("name", Holds::Words, Start::Words("Brush")),
        words("author"),
        words("group"),
        words("note"),
        words("pack"),
        field(SETTINGS, Holds::Item(&[]), Start::None),
        field(FOLLOWS, Holds::Item(&[]), Start::None),
        field(NAMED, Holds::Item(&NAMES), Start::None),
    ]
});

/// The names of Kiln's own pictures.
static NAMES: [Field; 3] = [
    field(PICTURES[0], Holds::Words, Start::Words(USUAL[0])),
    field(PICTURES[1], Holds::Words, Start::Words(USUAL[1])),
    field(PICTURES[2], Holds::Words, Start::Words(USUAL[2])),
];

/// Every setting that is a number, a switch or a choice.
static NUMBERS: LazyLock<Vec<Field>> = LazyLock::new(|| {
    let one = |setting: &Setting| {
        let (holds, start) = match setting.kind {
            Kind::Number { least, most, usual, .. } => (Holds::Amount(exact(least), exact(most)), Start::Amount(exact(usual))),
            Kind::Switch(on) => (Holds::YesNo, Start::YesNo(on)),
            Kind::Choice(choices, usual) => (Holds::Choice(choices), Start::Words(choices[usize::from(usual)].key)),
            Kind::Follows(..) | Kind::Picture(_) => return None,
        };
        Some(field(setting.id.0, holds, start))
    };
    TABLE.iter().filter_map(one).collect()
});

/// The inputs as a choice.
static INPUT: [Choice; INPUTS.len()] = {
    let mut all = [Choice { key: "", name: "" }; INPUTS.len()];
    let mut place = 0;
    while place < all.len() {
        all[place] = Choice { key: INPUTS[place].key, name: INPUTS[place].name };
        place += 1;
    }
    all
};

/// What a setting follows. Each setting has its own usual inputs, so one that follows nothing is there too.
static FOLLOW: [Field; 7] = [
    field("by", Holds::List(&Holds::Choice(&INPUT)), Start::Empty),
    field("lowest", Holds::Amount(0.0, 1.0), Start::Amount(0.0)),
    field("curve", CURVE, Start::Amount(1.0)),
    field("jitter", Holds::Amount(0.0, 1.0), Start::Amount(0.5)),
    field("reverse", Holds::YesNo, Start::YesNo(false)),
    field("mix", Holds::Choice(&MIXES), Start::Words(MIXES[0].key)),
    field(CURVES, Holds::Item(&OWN_CURVES), Start::None),
];
/// The inputs with a curve of their own.
const CURVES: &str = "curves";
static OWN_CURVES: [Field; INPUTS.len()] = {
    let mut all = [field("", CURVE, Start::None); INPUTS.len()];
    let mut place = 0;
    while place < all.len() {
        all[place].key = INPUTS[place].key;
        place += 1;
    }
    all
};
/// How bent a curve can be.
const CURVE: Holds = Holds::Amount(0.05, 20.0);

/// Saves a brush. `version` is that of this Kiln.
pub fn save(path: &Path, brush: &Brush, version: &Version) -> Result<()> {
    let mut entries = brush.unknown.entries.clone();
    entries.add_json(TEXT, &to_value(brush))?;
    for (name, picture) in PICTURES.iter().zip(&brush.pictures) {
        for (place, png) in std::iter::once(&picture.png).chain(&picture.later).enumerate() {
            if !png.is_empty() {
                entries.add(&entry(name, place), png.clone());
            }
        }
    }
    document::save_single(path, &Document { kind: KIND.into(), kiln_version: version.clone(), entries })
}

/// The name of a picture in the file.
fn entry(name: &str, place: usize) -> String {
    if place == 0 { format!("{name}.png") } else { format!("{name}_{place}.png") }
}

/// Opens a brush, and tells what in it was wrong. Then the user must be told, and asked before it is saved over.
pub fn open(path: &Path) -> Result<(Brush, Vec<Wrong>)> {
    open_as(path, None)
}

/// The same for a file whose name is the id of the brush, whatever its text says: the user may have copied it.
pub(crate) fn open_as(path: &Path, id: Option<&str>) -> Result<(Brush, Vec<Wrong>)> {
    let bad = |why: String| Error::new(ErrorKind::InvalidData, why);
    let opened = document::open(path)?;
    let Document { kind, mut entries, .. } = opened.document;
    if kind != KIND {
        return Err(bad("it is no brush".into()));
    }
    let text: Value = entries.json(TEXT)?.ok_or_else(|| bad("it has no settings".into()))?;
    let Value::Object(mut text) = text else { return Err(bad("its settings cannot be read".into())) };
    if let Some(id) = id {
        text.insert("id".into(), id.into());
    }
    let (mut brush, mut wrongs) = from_value(text).map_err(bad)?;
    let mut tell = |says: String| wrongs.push(Wrong { at: brush.name.clone(), says });
    for missing in opened.missing {
        tell(format!("{} is damaged", missing.entry));
    }
    for (name, picture) in PICTURES.iter().zip(&mut brush.pictures) {
        let mut readable = |(entry, png): (String, Vec<u8>)| {
            let can = Mask::from_png(&png).is_some();
            if !can {
                tell(format!("{entry} cannot be read. It is left out"));
            }
            can.then_some(png)
        };
        let first = entries.0.remove_entry(&entry(name, 0));
        picture.png = first.and_then(&mut readable).unwrap_or_default();
        let later: Vec<_> = (1..).map_while(|place| entries.0.remove_entry(&entry(name, place))).filter_map(&mut readable).collect();
        // They count from the first, so without it there are none.
        if !picture.png.is_empty() {
            picture.later = later;
        } else if !later.is_empty() {
            tell(format!("{} is missing, so the ones after it are left out", entry(name, 0)));
        }
    }
    entries.0.remove(TEXT);
    brush.unknown.entries = entries;
    Ok((brush, wrongs))
}

/// The settings of a brush as text, for a program that remembers how the user changed it. Its pictures are not in it.
pub fn settings_text(brush: &Brush) -> Value {
    to_value(brush)
}

/// Gives a brush the settings of such a text. What is wrong in it is as usual.
pub fn read_settings(text: Value, brush: &mut Brush) {
    if let Value::Object(text) = text
        && let Ok((read, _)) = from_value(text)
    {
        brush.values = read.values;
    }
}

/// A brush as it is in its file, without its own pictures.
fn to_value(brush: &Brush) -> Value {
    let Brush { id, name, author, group, note, pack, values, pictures, unknown } = brush;
    let mut names: Map<String, Value> =
        PICTURES.iter().zip(pictures).map(|(key, picture)| ((*key).into(), picture.built_in.as_str().into())).collect();
    thin(&NAMES, &mut names);
    let (mut settings, mut follows) = (Map::new(), Map::new());
    // One with something unknown in it is written too, or that alone would say that the setting follows nothing.
    let has_unknown = |setting: &Setting| unknown.fields.get(FOLLOWS).is_some_and(|all| all.get(setting.id.0).is_some());
    for setting in TABLE.iter().filter(|setting| values.is_changed(setting.id) || has_unknown(setting)) {
        let key = setting.id.0.to_string();
        match setting.kind {
            Kind::Follows(..) => _ = follows.insert(key, follow_value(&values.follow(setting.id))),
            _ => _ = settings.insert(key, number_value(setting, values)),
        }
    }
    let all = json!({
        "id": id, "name": name, "author": author, "group": group, "note": note, "pack": pack,
        SETTINGS: settings, FOLLOWS: follows, NAMED: names,
    });
    let Value::Object(mut all) = all else { unreachable!("it was just made so") };
    thin(&BRUSH, &mut all);
    add(&mut all, &unknown.fields);
    all.retain(|_, value| value.as_object().is_none_or(|fields| !fields.is_empty()));
    all.into()
}

/// Adds what is only in `more`, also inside what both have.
fn add(all: &mut Map<String, Value>, more: &Map<String, Value>) {
    for (key, value) in more {
        match (all.get_mut(key), value) {
            (Some(Value::Object(own)), Value::Object(more)) => add(own, more),
            (Some(_), _) => {}
            (None, _) => _ = all.insert(key.clone(), value.clone()),
        }
    }
}

/// A setting that is a number, a switch or a choice, as it is in a file.
fn number_value(setting: &Setting, values: &Values) -> Value {
    match setting.kind {
        Kind::Switch(_) => values.on(setting.id).into(),
        Kind::Choice(choices, usual) => choices.get(values.pick(setting.id)).unwrap_or(&choices[usize::from(usual)]).key.into(),
        _ => exact(values.num(setting.id)).into(),
    }
}

/// What a setting follows, as it is in a file.
fn follow_value(follow: &Follow) -> Value {
    let own = |bit: u32| follow.own[bit.trailing_zeros() as usize];
    let by: Vec<&str> = INPUTS.iter().filter(|input| follow.inputs & input.bit != 0).map(|input| input.key).collect();
    let curved = INPUTS.iter().filter(|input| own(input.bit) > 0.0);
    let curves: Map<String, Value> = curved.map(|input| (input.key.into(), exact(own(input.bit)).into())).collect();
    let all = json!({
        "by": by, "lowest": exact(follow.min), "curve": exact(follow.curve), "jitter": exact(follow.jitter),
        "reverse": follow.reverse, "mix": MIXES[usize::from(follow.mix)].key,
    });
    let Value::Object(mut all) = all else { unreachable!("it was just made so") };
    thin(&FOLLOW, &mut all);
    if !curves.is_empty() {
        all.insert(CURVES.into(), curves.into());
    }
    all.into()
}

/// The brush in `brush.json`, and what in it was wrong. Fails without an id.
fn from_value(mut text: Map<String, Value>) -> std::result::Result<(Brush, Vec<Wrong>), String> {
    let mut wrongs = vec![];
    let at = text.get("name").and_then(Value::as_str).unwrap_or("Brush").to_string();
    check(&BRUSH, &mut text, &at, &mut wrongs)?;
    let mut tell = |says: String| wrongs.push(Wrong { at: at.clone(), says });
    let mut words = |key: &str| match text.shift_remove(key) {
        Some(Value::String(words)) => words,
        _ => String::new(),
    };
    let mut brush = Brush {
        id: words("id"),
        name: at.clone(),
        author: words("author"),
        group: words("group"),
        note: words("note"),
        pack: words("pack"),
        ..Brush::default()
    };
    text.shift_remove("name");
    // It becomes the name of a file.
    if !is_id(&brush.id) {
        tell(format!("its id is {:?}, which cannot be the name of a file. It gets a new one", brush.id));
        brush.id = Id::random().to_string();
    }
    let mut part = |key: &str| match text.get_mut(key) {
        Some(Value::Object(part)) => std::mem::take(part),
        _ => Map::new(),
    };
    let (mut settings, mut follows, mut names) = (part(SETTINGS), part(FOLLOWS), part(NAMED));
    for (place, key) in PICTURES.iter().enumerate() {
        let Some(Value::String(name)) = names.shift_remove(*key) else { continue };
        let all: &[&str] = if place == crate::brush::GRAIN { built_in::GRAINS } else { built_in::TIPS };
        if all.contains(&name.as_str()) {
            brush.pictures[place] = Picture::of(&name);
        } else {
            tell(format!("{key} is {name:?}, which this Kiln does not have. The usual one is used"));
        }
    }
    // Checked apart from the rest, for the names of those that are wrong.
    check(&NUMBERS, &mut settings, &at, &mut wrongs)?;
    let mut unknown = Map::new();
    for setting in TABLE {
        let key = setting.id.0;
        if let Kind::Follows(..) = setting.kind {
            let Some(value) = follows.shift_remove(key) else { continue };
            match read_follow(value, &format!("{at}, {key}"), &mut wrongs) {
                Ok((follow, rest)) => {
                    brush.values.set_follow(setting.id, follow);
                    if !rest.is_empty() {
                        unknown.insert(key.into(), rest.into());
                    }
                }
                Err(says) => wrongs.push(Wrong { at: format!("{at}, {key}"), says: format!("{says}. The usual value is used") }),
            }
        } else if let Some(value) = settings.shift_remove(key)
            && let Some(number) = number_of(setting, &value)
        {
            brush.values.set(setting.id, number);
        }
    }
    // What is left is not known here.
    follows.extend(unknown);
    for (key, rest) in [(SETTINGS, settings), (FOLLOWS, follows), (NAMED, names)] {
        if rest.is_empty() { _ = text.shift_remove(key) } else { _ = text.insert(key.into(), rest.into()) }
    }
    brush.unknown = Unknown { fields: text, ..Unknown::default() };
    Ok((brush, wrongs))
}

/// Whether an id can be the name of a file everywhere.
fn is_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 200 && file_name(id, "") == id
}

/// A checked value as the number that `Values` holds.
fn number_of(setting: &Setting, value: &Value) -> Option<f32> {
    match setting.kind {
        Kind::Switch(_) => Some(f32::from(u8::from(value.as_bool()?))),
        Kind::Choice(choices, _) => Some(choices.iter().position(|choice| value == choice.key)? as f32),
        _ => Some(value.as_f64()? as f32),
    }
}

/// What a setting follows, from a file, and the fields that this Kiln does not know.
fn read_follow(value: Value, at: &str, wrongs: &mut Vec<Wrong>) -> std::result::Result<(Follow, Map<String, Value>), String> {
    let Value::Object(mut item) = value else { return Err("it has to have fields of its own".into()) };
    check(&FOLLOW, &mut item, at, wrongs)?;
    let bit = |value: &Value| INPUTS.iter().find(|input| value == input.key).map_or(0, |input| input.bit);
    let amount = |value: Option<&Value>| value.and_then(Value::as_f64).map(|v| v as f32);
    let list = |key: &str| item.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
    let usual = Follow::default();
    let mut follow = Follow {
        inputs: list("by").iter().map(bit).fold(0, |all, one| all | one),
        min: amount(item.get("lowest")).unwrap_or(usual.min),
        curve: amount(item.get("curve")).unwrap_or(usual.curve),
        jitter: amount(item.get("jitter")).unwrap_or(usual.jitter),
        reverse: item.get("reverse") == Some(&Value::Bool(true)),
        mix: item.get("mix").and_then(|mix| MIXES.iter().position(|one| mix == one.key)).unwrap_or(0) as u8,
        own: usual.own,
    };
    let mut curves = match item.shift_remove(CURVES) {
        Some(Value::Object(curves)) => curves,
        _ => Map::new(),
    };
    for input in &INPUTS {
        if let Some(amount) = amount(curves.shift_remove(input.key).as_ref()) {
            follow.own[input.bit.trailing_zeros() as usize] = amount;
        }
    }
    item.retain(|key, _| FOLLOW.iter().all(|field| field.key != key));
    if !curves.is_empty() {
        item.insert(CURVES.into(), curves.into());
    }
    Ok((follow, item))
}
