//! The text of a drawing: everything but its pictures.

use std::collections::BTreeSet;

use kiln_base::blend::BlendSpace;
use kiln_base::colour::rgb_hex;
use kiln_layers::few::FewColours;
use kiln_layers::machines::Machine;
use kiln_layers::{Brought, Guides, Kind, Layer, Layers, Pixels, Wired};
use kiln_nodes::fields::{Fields, Wrong, exact, read_colour, thin};
use kiln_nodes::id::Id;
use kiln_nodes::save::{self, read_from, write_from};
use kiln_paint_nodes::saved::{read_list_colour, write_colour_list};
use serde_json::{Map, Value, json};

use crate::drawing::Drawing;
use crate::fields::{CANVAS, COLOURS, DRAWING, GUIDES};
use crate::layer::{self, In, Pictures, Seen};

/// The fields that `kiln_nodes` reads and writes.
const LISTS: [&str; 5] = ["canvases", "nodes", "comments", "groups", "documents"];

/// A drawing that was read.
#[derive(Debug)]
pub struct Read {
    pub drawing: Drawing,
    /// What could not be used. The user is told, and asked before the file is saved over.
    pub wrongs: Vec<Wrong>,
    /// What two right changes made wrong together, and was mended without losing anything.
    pub mended: Vec<Wrong>,
    /// What this Kiln cannot use, and saves again as it is: nothing of it is lost.
    pub kept: Vec<Wrong>,
}

/// The drawing without the fields that this Kiln does not know of a mask or of few colours that are gone: they went with them.
pub fn tidy(drawing: &Drawing) -> Drawing {
    let mut tidy = drawing.clone();
    for (id, layers) in &mut tidy.canvases {
        if let Some(canvas) = tidy.board.canvases.get_mut(id).filter(|_| layers.colours().is_none() && layers.palette.is_none()) {
            canvas.other.shift_remove("colours");
        }
        let is_loose = |layer: &&Layer| layer.mask.is_none() && layer.other.contains_key("mask");
        let loose: Vec<Id> = layers.list().iter().filter(is_loose).map(|layer| layer.id).collect();
        for layer in loose {
            layers.get_mut(layer).and_then(|layer| layer.other.remove("mask"));
        }
    }
    tidy
}

/// Writes a drawing as its text and its pictures. Give it one that is [`tidy`].
pub fn write(drawing: &Drawing) -> (Map<String, Value>, Pictures) {
    // Every field is named, so that one that is new cannot be forgotten here.
    let Drawing { board, canvases, main, palette, other, files: _ } = drawing;
    let mut pictures = Pictures::new();
    let mut board = board.clone();
    for (id, canvas) in &mut board.canvases {
        if let Some(layers) = canvases.get(id) {
            let own = write_canvas([board.id, *id], layers, std::mem::take(&mut canvas.other), &mut pictures);
            canvas.other = own;
        }
    }
    let palette: Vec<String> = palette.iter().map(|colour| rgb_hex(*colour)).collect();
    let Value::Object(mut file) = json!({ "id": board.id, "main": main, "palette": palette }) else { unreachable!("it has fields") };
    thin(DRAWING, &mut file);
    other.iter().for_each(|(key, value)| _ = file.entry(key.clone()).or_insert_with(|| value.clone()));
    file.extend(save::write(&board));
    (file, pictures)
}

/// Writes the fields of a canvas of a drawing. `other` are those that Paint keeps as they are.
fn write_canvas([drawing, canvas]: [Id; 2], layers: &Layers, mut other: Map<String, Value>, pictures: &mut Pictures) -> Map<String, Value> {
    let own = In { drawing, canvas, size: layers.size() };
    let list: Vec<Value> = layers.list().iter().map(|layer| layer::write(layer, own, pictures)).collect();
    let mut fields = Map::from_iter([
        ("size".into(), json!(layers.size())),
        ("blend".into(), layers.space.key().into()),
        ("layers".into(), list.into()),
    ]);
    if !layers.guides.is_empty() || other.contains_key("guides") {
        let Guides { upright, level } = &layers.guides;
        let exactly = |list: &[f32]| list.iter().map(|at| exact(*at)).collect::<Vec<_>>();
        let mut item = Map::from_iter([("upright".into(), json!(exactly(upright))), ("level".into(), json!(exactly(level)))]);
        thin(GUIDES, &mut item);
        if let Some(Value::Object(rest)) = other.shift_remove("guides") {
            item.extend(rest);
        }
        fields.insert("guides".into(), item.into());
    }
    if layers.colours().is_some() || layers.palette.is_some() {
        let mut item = match layers.colours().map(|colours| write_colours(colours)) {
            Some(Value::Object(item)) => item,
            _ => Map::new(),
        };
        if let Some(wired) = &layers.palette {
            item.insert("from".into(), write_from(&wired.from, drawing).into());
        }
        if let Some(Value::Object(rest)) = other.shift_remove("colours") {
            item.extend(rest);
        }
        fields.insert("colours".into(), item.into());
    }
    thin(CANVAS, &mut fields);
    other.into_iter().for_each(|(key, value)| _ = fields.entry(key).or_insert(value));
    fields
}

/// The fields of few colours.
pub fn write_colours(colours: &FewColours) -> Value {
    let mut item = json!({ "list": write_colour_list(colours.list()) });
    if let Some(machine) = colours.machine() {
        item["machine"] = machine.key.into();
    }
    item
}

/// Reads a drawing. What cannot be used is as at the start or left out, and told. Fails when it has no id: it is no drawing.
pub fn read(mut file: Map<String, Value>, pictures: Seen) -> Result<Read, String> {
    let id = file.shift_remove("id").and_then(|id| id.as_str()?.parse::<Id>().ok()).ok_or("it does not say which drawing it is")?;
    let mut drawing = Drawing::empty(id);
    let save::Read { mut board, mut wrongs, mut mended } = save::read(id, drawing.board.kinds.clone(), &file);
    file.retain(|key, _| !LISTS.contains(&&**key));
    let mut fields = Fields::new(DRAWING, file.into(), "The drawing", &mut wrongs)?;
    drawing.main = fields.take("main");
    drawing.palette = fields.take::<Vec<String>>("palette").iter().filter_map(|text| read_colour(text)).collect();
    drawing.other = fields.rest();
    let mut kept = vec![];
    board.canvases.retain(|canvas_id, canvas| {
        let name = if canvas.name.is_empty() { "A canvas without a name" } else { &canvas.name };
        let told = [&mut wrongs, &mut mended, &mut kept];
        let read = read_canvas([id, *canvas_id], std::mem::take(&mut canvas.other), name, pictures, told);
        match read {
            Ok((layers, other)) => {
                canvas.other = other;
                drawing.canvases.insert(*canvas_id, layers);
                true
            }
            Err(why) => {
                wrongs.push(Wrong { at: name.into(), says: format!("{why}. It is left out") });
                false
            }
        }
    });
    if drawing.main.take_if(|main| !drawing.canvases.contains_key(main)).is_some() {
        mended.push(Wrong { at: "The drawing".into(), says: "the canvas that stood for it is gone".into() });
    }
    drawing.board = board;
    Ok(Read { drawing, wrongs, mended, kept })
}

/// Reads the layers of a canvas of a drawing, and gives the fields that Paint keeps as they are. The last three are those of [`Read`].
fn read_canvas(
    [drawing, canvas]: [Id; 2],
    fields: Map<String, Value>,
    name: &str,
    pictures: Seen,
    [wrongs, mended, kept]: [&mut Vec<Wrong>; 3],
) -> Result<(Layers, Map<String, Value>), String> {
    let mut told = vec![];
    let mut fields = Fields::new(CANVAS, fields.into(), name, wrongs)?;
    let size: [u32; 2] = fields.take("size");
    let space = fields.read("blend", BlendSpace::from_key).unwrap_or_default();
    let items: Vec<Value> = fields.take("layers");
    let own = In { drawing, canvas, size };
    let read = |item| layer::read(item, own, pictures, &mut told, mended, kept);
    let mut list: Vec<Layer> = items.into_iter().filter_map(read).collect();
    let mut seen = BTreeSet::new();
    for layer in &mut list {
        if !seen.insert(layer.id) {
            fields.wrong(format!("the layer {} has the id of another one. It gets a new one", layer.name));
            layer.id = Id::random();
        }
    }
    if list.is_empty() {
        fields.wrong("it has no layers. It gets an empty one".into());
        list.push(Layer::new("Layer 1", Kind::Paint(Pixels::new(size))));
    }
    mend_layers(&mut list, mended);
    let mut from = None;
    let colours = fields.item("colours").map(|mut item| {
        from = item.take::<Option<Value>>("from").map(|from| read_from(&from, drawing));
        (read_colours(&mut item), item.rest())
    });
    if let Some(Err(why)) = &from {
        fields.wrong(format!("the wire of its colours is lost: {why}"));
    }
    let palette = from.and_then(Result::ok).map(|from| Wired { from, brought: Brought::default() });
    // While nothing came by the wire, there are none yet.
    if matches!(colours, Some((None, _))) && palette.is_none() {
        fields.wrong("none of its few colours can be read. It has all colours now".into());
    }
    let guides = fields.item("guides").map(|mut item| (Guides { upright: item.take("upright"), level: item.take("level") }, item.rest()));
    let mut other = fields.rest();
    let mut layers = Layers::new(size, space, list).ok_or("its layers do not fit it")?;
    layers.palette = palette;
    if let Some((guides, rest)) = guides {
        layers.guides = guides;
        if !rest.is_empty() {
            other.insert("guides".into(), rest.into());
        }
    }
    if let Some((few, rest)) = colours {
        // Each pixel has one of them already, unless something went wrong.
        if few.is_some() {
            layers.set_colours(few);
        }
        if !rest.is_empty() {
            other.insert("colours".into(), rest.into());
        }
    }
    wrongs.extend(told);
    Ok((layers, other))
}

fn read_colours(item: &mut Fields) -> Option<FewColours> {
    let list = item.items("list", read_list_colour);
    FewColours::from_list(&list, item.read("machine", Machine::from_key))
}

/// Reads what [`write_colours`] wrote. None without any colour.
pub fn colours_of(item: Value) -> Option<FewColours> {
    Fields::new(COLOURS, item, "", &mut vec![]).ok().and_then(|mut item| read_colours(&mut item))
}

/// Says what two people can cause together in a list of layers. `Layers::new` puts the folders right.
fn mend_layers(list: &mut [Layer], mended: &mut Vec<Wrong>) {
    let folders: BTreeSet<Id> = list.iter().filter(|layer| layer.is_folder()).map(|layer| layer.id).collect();
    let mut has_reference = false;
    for layer in list {
        let mut tell = |says: &str| mended.push(Wrong { at: layer.name.clone(), says: says.into() });
        if layer.folder.is_some_and(|folder| !folders.contains(&folder)) {
            tell("the folder it was in is gone");
        }
        if layer.reference && has_reference {
            tell("another layer is the reference already");
            layer.reference = false;
        }
        has_reference |= layer.reference;
    }
}
