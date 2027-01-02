//! A layer as it is in a file. Its pixels are pictures beside the text, one for the layer and one for its mask.

use std::collections::BTreeMap;
use std::sync::Arc;

use kiln_base::blend::Blend;
use kiln_base::colour::{rgb_hex, rgba_hex};
use kiln_layers::correction::Correction;
use kiln_layers::effects::{Effects, Glow, Outline, Shadow};
use kiln_layers::fill::{Fill, Filled, Pattern};
use kiln_layers::flats::{Flats, Scribble, Scribbles};
use kiln_layers::received::{Lies, Received};
use kiln_layers::rulers::{self, Ruler, Rulers};
use kiln_layers::symmetry::{self, Symmetry};
use kiln_layers::wiggle::Wiggle;
use kiln_layers::{Brought, Kind, Layer, Mask, Pixels};
use kiln_nodes::fields::{Fields, Wrong, exact, read_colour, read_pixel, thin};
use kiln_nodes::id::Id;
use kiln_nodes::save::{read_from, write_from};
use kiln_paint_nodes::saved;
use serde_json::{Map, Value, json};

use crate::fields::{EFFECTS, FILL, FLATS, LAYER, MASK, RECEIVED, SYMMETRY};

/// The pictures of a drawing, by the name of their entry in the file.
pub type Pictures = BTreeMap<String, Pixels>;

/// The kinds of layers that this Kiln knows.
const PAINT: &str = "paint";
const FOLDER_KIND: &str = "folder";
const FILL_KIND: &str = "fill";
const CORRECTION: &str = "correction";
const RECEIVED_KIND: &str = "received";
const RULERS: &str = "rulers";
const FLATS_KIND: &str = "flats";
const SYMMETRY_ITEM: &str = "symmetry";

/// The entry with the pixels of a layer. Two canvases can have the same layer, when one is a copy of the other.
pub fn picture_of(canvas: Id, layer: Id) -> String {
    format!("pixels/{canvas}/{layer}")
}

/// The entry with the pixels of its mask.
pub fn mask_of(canvas: Id, layer: Id) -> String {
    format!("mask/{canvas}/{layer}")
}

/// What is known of the pictures while a text is read.
#[derive(Clone, Copy)]
pub enum Seen<'a> {
    All(&'a Pictures),
    /// Nobody looked: the layers are empty then, and it is not told.
    Nobody,
}

/// Puts a picture in `pictures`, or only its colour in `fields` when it has nothing but that.
fn write_pixels(pixels: &Pixels, entry: String, fields: &mut Map<String, Value>, pictures: &mut Pictures) {
    if pixels.is_empty() {
        fields.insert("plain".into(), rgba_hex(pixels.empty()).into());
    } else {
        pictures.insert(entry, pixels.clone());
    }
}

/// Reads what `write_pixels` wrote.
fn read_pixels(fields: &mut Fields, entry: &str, what: &str, size: [u32; 2], pictures: Seen) -> Pixels {
    if let Some(plain) = fields.read("plain", read_pixel) {
        return Pixels::filled(size, plain);
    }
    let Seen::All(pictures) = pictures else { return Pixels::new(size) };
    let Some(pixels) = pictures.get(entry) else {
        fields.wrong(format!("{what} is missing from the file. It is empty now"));
        return Pixels::new(size);
    };
    if pixels.size() == size {
        return pixels.clone();
    }
    let [w, h] = pixels.size();
    fields.wrong(format!("{what} is {w} x {h} pixels, and the canvas is {} x {}. It is cut to fit", size[0], size[1]));
    let mut fitted = Pixels::new(size);
    let area = pixels.area().meet(&fitted.area());
    fitted.write(area, &pixels.read(area));
    fitted
}

/// Puts an item into `fields`, with what this Kiln does not know of it, which `other` holds under the same name.
fn write_item(fields: &mut Map<String, Value>, other: &BTreeMap<String, Value>, key: &str, mut item: Map<String, Value>) {
    item.extend(other.get(key).and_then(Value::as_object).cloned().unwrap_or_default());
    fields.insert(key.into(), item.into());
}

/// The canvas that a layer is in, and the drawing of that.
#[derive(Clone, Copy)]
pub struct In {
    pub drawing: Id,
    pub canvas: Id,
    pub size: [u32; 2],
}

/// Writes a layer of a canvas, and adds its pictures to `pictures`.
pub fn write(layer: &Layer, In { drawing, canvas, .. }: In, pictures: &mut Pictures) -> Value {
    // Every field is named, so that one that is new cannot be forgotten here.
    let Layer {
        id,
        name,
        kind,
        from,
        // It comes again.
        brought: _,
        folder,
        shown,
        opacity,
        blend,
        tint,
        clipped,
        keep_alpha,
        lock_pixels,
        lock_position,
        reference,
        has_dot,
        only_here,
        mask,
        effects,
        other,
    } = layer;
    let of_kind = match kind {
        Kind::Paint(_) => PAINT,
        Kind::Folder { .. } => FOLDER_KIND,
        Kind::Fill(_) => FILL_KIND,
        Kind::Correction(_) => CORRECTION,
        Kind::Received(_) => RECEIVED_KIND,
        Kind::Rulers(_) => RULERS,
        Kind::Flats(_) => FLATS_KIND,
        Kind::Unknown(kind, _) => kind,
    };
    let Value::Object(mut fields) = json!({
        "id": id, "name": name, "kind": of_kind, "folder": folder, "shown": shown, "opacity": exact(*opacity), "mode": blend.key(),
        "tint": tint.map(rgb_hex), "clipped": clipped, "keep_alpha": keep_alpha, "lock_pixels": lock_pixels,
        "lock_position": lock_position, "reference": reference, "has_dot": has_dot, "only_here": only_here
    }) else {
        unreachable!("a layer has fields")
    };
    match kind {
        Kind::Paint(pixels) => write_pixels(pixels, picture_of(canvas, *id), &mut fields, pictures),
        Kind::Folder { isolated } => _ = fields.insert("isolated".into(), (*isolated).into()),
        Kind::Fill(filled) => write_item(&mut fields, other, FILL_KIND, write_fill(filled.fill())),
        Kind::Correction(correction) => {
            let mut item = Map::from_iter([("kind".into(), correction.key().into())]);
            item.extend(saved::write(correction));
            write_item(&mut fields, other, CORRECTION, item);
        }
        Kind::Received(received) => write_item(&mut fields, other, RECEIVED_KIND, write_lies(&received.lies())),
        Kind::Flats(flats) => {
            write_pixels(flats.pixels(), picture_of(canvas, *id), &mut fields, pictures);
            write_item(&mut fields, other, FLATS_KIND, write_flats(flats));
        }
        Kind::Rulers(rulers) => {
            fields.insert(RULERS.into(), rulers.list.iter().map(write_ruler).collect());
            let own = write_symmetry(&rulers.symmetry);
            if !own.is_empty() || other.contains_key(SYMMETRY_ITEM) {
                write_item(&mut fields, other, SYMMETRY_ITEM, own);
            }
        }
        // It is saved as it came: most kinds have no picture.
        Kind::Unknown(_, pixels) if *pixels == Pixels::new(pixels.size()) => {}
        Kind::Unknown(_, pixels) => write_pixels(pixels, picture_of(canvas, *id), &mut fields, pictures),
    }
    if let Some(from) = from {
        fields.insert("from".into(), write_from(from, drawing).into());
    }
    if let Some(mask) = mask {
        let mut item = Map::from_iter([("on".into(), mask.on.into())]);
        write_pixels(&mask.pixels, mask_of(canvas, *id), &mut item, pictures);
        thin(MASK, &mut item);
        write_item(&mut fields, other, "mask", item);
    }
    let own = write_effects(effects);
    if !own.is_empty() || other.contains_key("effects") {
        write_item(&mut fields, other, "effects", own);
    }
    thin(LAYER, &mut fields);
    other.iter().for_each(|(key, value)| _ = fields.entry(key.clone()).or_insert_with(|| value.clone()));
    fields.into()
}

fn write_lies(lies: &Lies) -> Map<String, Value> {
    let Lies { size, corners, smooth } = lies;
    let corners = corners.map(|corner| corner.map(exact));
    let Value::Object(mut fields) = json!({ "size": size, "corners": corners, "smooth": smooth }) else { unreachable!("it has fields") };
    thin(RECEIVED, &mut fields);
    fields
}

fn write_flats(flats: &Flats) -> Map<String, Value> {
    let scribble = |Scribble { ink, width, points }: &Scribble| {
        let points: Vec<_> = points.iter().map(|point| point.map(exact)).collect();
        json!({ "ink": ink.map(rgb_hex), "width": exact(*width), "points": points })
    };
    let Scribbles { list, below } = flats.scribbles().as_ref();
    let list: Vec<Value> = list.iter().map(|one| scribble(one)).collect();
    let Value::Object(mut fields) = json!({ "below": below, "due": flats.due().is_some(), "scribbles": list }) else {
        unreachable!("flats have fields")
    };
    thin(FLATS, &mut fields);
    fields
}

/// Reads the strokes of a flats layer, and whether its picture shows them. One without a point is left out.
fn read_flats(fields: &mut Fields, other: &mut BTreeMap<String, Value>) -> (Scribbles, bool) {
    let Some(mut item) = fields.item(FLATS_KIND) else { return (Scribbles::default(), true) };
    let (below, due): (bool, bool) = (item.take("below"), item.take("due"));
    let mut empty = 0;
    let list = item.items("scribbles", |mut one| {
        let scribble = Scribble { ink: one.read("ink", read_colour), width: one.take("width"), points: one.take("points") };
        one.end();
        empty += usize::from(scribble.points.is_empty());
        (!scribble.points.is_empty()).then(|| Arc::new(scribble))
    });
    if empty > 0 {
        item.wrong(format!("{empty} of its strokes have no points. They are left out"));
    }
    keep(other, FLATS_KIND, item.rest());
    (Scribbles { list: list.into_iter().flatten().collect(), below }, !due)
}

fn write_ruler(Ruler { kind, points }: &Ruler) -> Value {
    json!({ "kind": kind.key(), "points": points.iter().map(|(x, y)| [exact(*x), exact(*y)]).collect::<Vec<_>>() })
}

fn write_symmetry(symmetry: &Symmetry) -> Map<String, Value> {
    let (Symmetry { kind, across, down, count, angle, middle }, usual) = (symmetry, Symmetry::default());
    let fields = json!({
        "kind": kind.key(), "across": across, "down": down, "count": count, "angle": exact(*angle), "middle": (*middle != usual.middle).then(|| middle.map(exact))
    });
    let Value::Object(mut fields) = fields else { unreachable!("a symmetry has fields") };
    thin(SYMMETRY, &mut fields);
    fields
}

/// Reads the rulers of a layer. One that has not the points it needs is left out.
fn read_rulers(fields: &mut Fields, other: &mut BTreeMap<String, Value>) -> Rulers {
    let mut short = 0;
    let list = fields.items(RULERS, |mut item| {
        let kind = item.read("kind", rulers::Kind::from_key).unwrap_or_default();
        let mut points: Vec<(f32, f32)> = item.take("points");
        item.end();
        let [least, most] = rulers::Kind::ALL.iter().find(|row| row.0 == kind).map_or([0; 2], |row| row.2);
        points.truncate(most);
        short += usize::from(points.len() < least);
        (points.len() >= least).then_some(Ruler { kind, points })
    });
    if short > 0 {
        fields.wrong(format!("{short} of its rulers have too few points. They are left out"));
    }
    let symmetry = fields.item(SYMMETRY_ITEM).map(|mut item| {
        let symmetry = Symmetry {
            kind: item.read("kind", symmetry::Kind::from_key).unwrap_or_default(),
            across: item.take("across"),
            down: item.take("down"),
            count: item.take("count"),
            angle: item.take("angle"),
            middle: item.take::<Option<_>>("middle").unwrap_or(Symmetry::default().middle),
        };
        keep(other, SYMMETRY_ITEM, item.rest());
        symmetry
    });
    Rulers { list: list.into_iter().flatten().collect(), symmetry: symmetry.unwrap_or_default() }
}

fn write_fill(fill: Fill) -> Map<String, Value> {
    let Fill { pattern, ink, paper, cell, at } = fill;
    let fields = json!({ "pattern": pattern.key(), "ink": rgba_hex(ink), "paper": rgba_hex(paper), "cell": cell, "at": at });
    let Value::Object(mut fields) = fields else { unreachable!("a fill has fields") };
    thin(FILL, &mut fields);
    fields
}

fn write_effects(effects: &Effects) -> Map<String, Value> {
    let Effects { outlines, shadow, glow, wiggle } = effects;
    let outline = |Outline { colour, size }: &Outline| json!({ "colour": rgba_hex(*colour), "size": size });
    let shadow = shadow.map(|Shadow { colour, moved, blur }| json!({ "colour": rgba_hex(colour), "moved": moved, "blur": blur }));
    let glow = glow.map(|Glow { colour, size }| json!({ "colour": rgba_hex(colour), "size": size }));
    let wiggle = wiggle.map(|Wiggle { amount, size }| json!({ "amount": amount, "size": size }));
    let outlines: Value = outlines.iter().map(outline).collect();
    let fields = json!({ "outlines": outlines, "shadow": shadow, "glow": glow, "wiggle": wiggle });
    let Value::Object(mut fields) = fields else { unreachable!("effects have fields") };
    thin(EFFECTS, &mut fields);
    fields
}

/// Reads a layer of a canvas of this size. What is wrong is told, and what cannot be used and stays as it is goes in `kept`. None
/// when nothing can be made of it.
pub fn read(
    item: Value,
    In { drawing, canvas, size }: In,
    pictures: Seen,
    wrongs: &mut Vec<Wrong>,
    mended: &mut Vec<Wrong>,
    kept: &mut Vec<Wrong>,
) -> Option<Layer> {
    let name = item["name"].as_str().filter(|name| !name.is_empty()).unwrap_or("A layer without a name").to_string();
    let kind = item["kind"].as_str().unwrap_or_default().to_string();
    // A correction has one only when it follows a node.
    let has_wire = kind == RECEIVED_KIND || (kind == CORRECTION && !item["from"].is_null());
    let from = has_wire.then(|| read_from(&item["from"], drawing)).transpose();
    let mut fields = match Fields::new(LAYER, item, &name, wrongs) {
        Ok(fields) => fields,
        Err(why) => {
            wrongs.push(Wrong { at: name, says: format!("{why}. It is left out") });
            return None;
        }
    };
    let id: Id = fields.take::<Option<Id>>("id")?;
    let from = match from {
        Ok(from) => from,
        // It still corrects as it did.
        Err(why) if kind == CORRECTION => {
            fields.wrong(format!("{why}. It follows nothing now"));
            None
        }
        // Nothing would ever come into it.
        Err(why) => {
            fields.wrong(format!("{why}. The layer is left out"));
            return None;
        }
    };
    let mut other = BTreeMap::new();
    let picture = |fields: &mut Fields| read_pixels(fields, &picture_of(canvas, id), "Its picture", size, pictures);
    let kind = match &*kind {
        PAINT => Kind::Paint(picture(&mut fields)),
        FOLDER_KIND => Kind::Folder { isolated: fields.take("isolated") },
        FILL_KIND => {
            let fill = fields.item(FILL_KIND).map(|mut item| {
                let fill = read_fill(&mut item);
                keep(&mut other, FILL_KIND, item.rest());
                fill
            });
            Kind::Fill(Filled::new(fill.unwrap_or_default(), size))
        }
        CORRECTION => {
            let item: Value = fields.take(CORRECTION);
            let mut wrongs = vec![];
            match read_correction(item.clone(), &name, &mut wrongs) {
                Ok((correction, rest)) => {
                    wrongs.into_iter().for_each(|wrong| fields.wrong(wrong.says));
                    keep(&mut other, CORRECTION, rest);
                    Kind::Correction(correction)
                }
                // Such as one of a newer Kiln.
                Err(why) => {
                    kept.push(Wrong { at: name.clone(), says: format!("{why}. It is kept as it is, and shows nothing") });
                    other.insert(CORRECTION.into(), item);
                    Kind::Unknown(CORRECTION.into(), Pixels::new(size))
                }
            }
        }
        RECEIVED_KIND => {
            let lies = fields.item(RECEIVED_KIND).map(|mut item| {
                let lies = Lies { size: item.take("size"), corners: item.take("corners"), smooth: item.take("smooth") };
                keep(&mut other, RECEIVED_KIND, item.rest());
                lies
            });
            Kind::Received(Received::new(lies.unwrap_or_else(|| Lies::waiting(size)), size))
        }
        FLATS_KIND => {
            let (scribbles, is_made) = read_flats(&mut fields, &mut other);
            Kind::Flats(Flats::new(scribbles, picture(&mut fields), is_made))
        }
        RULERS => Kind::Rulers(read_rulers(&mut fields, &mut other)),
        _ => {
            let entry = picture_of(canvas, id);
            let has = fields.has("plain") || matches!(pictures, Seen::All(pictures) if pictures.contains_key(&entry));
            Kind::Unknown(kind, if has { picture(&mut fields) } else { Pixels::new(size) })
        }
    };
    let mask = fields.item("mask").map(|mut mask| {
        let pixels = read_pixels(&mut mask, &mask_of(canvas, id), "The picture of its mask", size, pictures);
        let on = mask.take("on");
        keep(&mut other, "mask", mask.rest());
        Mask { pixels, on }
    });
    let effects = fields.item("effects").map(|mut effects| {
        let read = read_effects(&mut effects);
        keep(&mut other, "effects", effects.rest());
        read
    });
    // What this Kiln does not know takes nothing, and keeps its wire in `other`.
    let from = from.filter(|_| !matches!(kind, Kind::Unknown(..)));
    let mut layer = Layer {
        id,
        name: fields.take("name"),
        kind,
        from,
        brought: Brought::default(),
        folder: fields.take("folder"),
        shown: fields.take("shown"),
        opacity: fields.take("opacity"),
        blend: fields.read("mode", Blend::from_key).unwrap_or(Blend::Normal),
        tint: fields.read("tint", read_colour),
        clipped: fields.take("clipped"),
        keep_alpha: fields.take("keep_alpha"),
        lock_pixels: fields.take("lock_pixels"),
        lock_position: fields.take("lock_position"),
        reference: fields.take("reference"),
        has_dot: fields.take("has_dot"),
        only_here: fields.take("only_here"),
        mask,
        effects: effects.unwrap_or_default(),
        other: BTreeMap::new(),
    };
    let mut rest = fields.rest();
    rest.shift_remove("kind");
    let loose = [rest.shift_remove("from"), rest.shift_remove(RECEIVED_KIND)];
    // One moved it while another made it an ordinary layer.
    if layer.from.is_none() && !matches!(layer.kind, Kind::Unknown(..)) && loose.iter().flatten().next().is_some() {
        mended.push(Wrong { at: name.clone(), says: "it has pixels of its own now, and no wire".into() });
    } else if matches!(layer.kind, Kind::Unknown(..)) {
        other.extend(["from", RECEIVED_KIND].into_iter().zip(loose).filter_map(|(key, value)| Some((key.into(), value?))));
    }
    other.extend(rest);
    layer.other = other;
    Some(layer)
}

/// Keeps what is left of an item where `write_item` finds it.
fn keep(other: &mut BTreeMap<String, Value>, key: &str, rest: Map<String, Value>) {
    if !rest.is_empty() {
        other.insert(key.into(), rest.into());
    }
}

/// Reads a correction, and gives what is left of its fields. When it fails, `wrongs` do not count: nothing of it is used.
fn read_correction(item: Value, name: &str, wrongs: &mut Vec<Wrong>) -> Result<(Correction, Map<String, Value>), String> {
    let Value::Object(mut item) = item else { return Err("it does not say what it corrects".into()) };
    let kind = item.shift_remove("kind").and_then(|kind| kind.as_str().map(String::from)).unwrap_or_default();
    let unknown = || format!("this Kiln does not know the correction {kind:?}");
    let mut item = Fields::new(saved::fields_of(&kind).ok_or_else(unknown)?, item.into(), name, wrongs)?;
    let read = saved::read(&kind, &mut item).ok_or_else(unknown)?;
    Ok((read, item.rest()))
}

fn read_fill(fields: &mut Fields) -> Fill {
    Fill {
        pattern: fields.read("pattern", Pattern::from_key).unwrap_or_default(),
        ink: fields.read("ink", read_pixel).unwrap_or_default(),
        paper: fields.read("paper", read_pixel).unwrap_or_default(),
        cell: fields.take("cell"),
        at: fields.take("at"),
    }
}

fn read_effects(fields: &mut Fields) -> Effects {
    /// Takes the colour of an effect, and tells what is left.
    fn end<T>(mut fields: Fields, read: impl FnOnce(&mut Fields, [u8; 4]) -> T) -> T {
        let colour = fields.read("colour", read_pixel).unwrap_or_default();
        let made = read(&mut fields, colour);
        fields.end();
        made
    }
    let mut outlines = fields.items("outlines", |item| end(item, |item, colour| Outline { colour, size: item.take("size") }));
    if outlines.len() > Effects::MOST_OUTLINES {
        fields.wrong(format!("it has {} outlines, the most is {}. The others are left out", outlines.len(), Effects::MOST_OUTLINES));
        outlines.truncate(Effects::MOST_OUTLINES);
    }
    let shadow =
        fields.item("shadow").map(|item| end(item, |item, colour| Shadow { colour, moved: item.take("moved"), blur: item.take("blur") }));
    let glow = fields.item("glow").map(|item| end(item, |item, colour| Glow { colour, size: item.take("size") }));
    let wiggle = fields.item("wiggle").map(|mut item| {
        let wiggle = Wiggle { amount: item.take("amount"), size: item.take("size") };
        item.end();
        wiggle
    });
    Effects { outlines, shadow, glow, wiggle }
}
