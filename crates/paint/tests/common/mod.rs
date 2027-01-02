//! What the tests of drawings have in common.
#![allow(dead_code)] // Each file of tests uses only some of it.

use kiln_brushes::{Group, Pen, Setup, packs};
use kiln_documents::entries::Entries;
use kiln_layers::correction::Correction;
use kiln_layers::effects::{Effects, Glow, Outline, Shadow};
use kiln_layers::fill::{Fill, Filled, Pattern};
use kiln_layers::flats::{Flats, Scribble, Scribbles};
use kiln_layers::received::{Lies, Received};
use kiln_layers::rulers::{self, Ruler};
use kiln_layers::symmetry::{self, Symmetry};
use kiln_layers::{Area, Guides, Kind, Layer, Layers, Mask, Pixels, Place};
use kiln_nodes::id::Id;
use kiln_nodes::wires::{Dot, From, WHOLE};
use kiln_paint::file::{Saved, from_entries, to_entries};
use kiln_paint::{Drawing, On, Painting};
use serde_json::{Map, Value, json};
use std::sync::Arc;

pub const SIZE: [u32; 2] = [150, 90];
pub const RED: [u8; 3] = [200, 30, 20];
pub const BLUE: [u8; 3] = [20, 60, 210];

/// A picture with a block of one colour in it.
pub fn block([r, g, b]: [u8; 3], [x, y]: [i32; 2]) -> Pixels {
    let mut pixels = Pixels::new(SIZE);
    pixels.write(Area::new(x, y, 20, 20), &[[r, g, b, 255]; 400]);
    pixels
}

pub fn paint(name: &str, pixels: Pixels) -> Layer {
    Layer::new(name, Kind::Paint(pixels))
}

/// A layer that a wire from a canvas of another drawing brings. No picture came yet.
pub fn received(name: &str) -> Layer {
    let place = kiln_nodes::board::Place::canvas(Id::random(), Id::random());
    let kind = Kind::Received(Received::new(Lies::waiting(SIZE), SIZE));
    Layer { from: Some(From { place, dot: Dot::new(WHOLE) }), ..Layer::new(name, kind) }
}

/// A flats layer with a stroke of this colour and one that keeps a place empty. Its picture is red, and shows them or not yet.
pub fn flats(name: &str, ink: [u8; 3], is_made: bool) -> Layer {
    let strokes = [(Some(ink), 1.0 / 3.0), (None, 7.25)];
    let list = strokes.map(|(ink, width)| Arc::new(Scribble { ink, width, points: vec![[0.1, -3.0], [70.333_33, 40.0]] }));
    Layer::new(name, Kind::Flats(Flats::new(Scribbles { list: list.into(), below: is_made }, block(RED, [20, 20]), is_made)))
}

/// The layer with this name.
pub fn id(layers: &Layers, name: &str) -> Id {
    layers.list().iter().find(|layer| layer.name == name).unwrap_or_else(|| panic!("there is no {name}")).id
}

/// A white background, and a layer above it with a red block.
pub fn simple() -> Layers {
    let mut layers = Layers::blank(SIZE, [255; 4]);
    let top = layers.list()[1].id;
    *layers.get_mut(top).unwrap().paint().unwrap() = block(RED, [10, 10]);
    layers
}

/// Where a palette comes from, a node of this drawing or of any.
pub fn from_palette() -> From {
    From { place: kiln_nodes::board::Place::node(Id::random(), Id::random()), dot: Dot::new("palette") }
}

/// Draws a line with the usual brush.
pub fn stroke(painting: &mut Painting, on: On, colour: [u8; 3], y: f32) -> Result<(), &'static str> {
    let brush = packs::usual();
    painting.press(brush, Setup { colour, ..Setup::default() }, on, &Pen::mouse((20.0, y), 0.0), &Group::seeded(1))?;
    for step in 1..20 {
        painting.follow(&Pen::mouse((20.0 + step as f32 * 5.0, y), f64::from(step) / 60.0));
        painting.show();
    }
    painting.lift(0.5);
    Ok(())
}

/// A canvas with a layer of every kind, and with everything that a layer can have.
pub fn with_everything() -> Layers {
    let mut layers = simple();
    let top = layers.list()[1].id;
    for (key, name) in Correction::KINDS {
        let correction = Correction::new(key).unwrap();
        layers.add(Layer::new(name, Kind::Correction(correction)), Place::Above, top).unwrap();
    }
    // One that a node gives.
    let from = From { place: kiln_nodes::board::Place::node(Id::random(), Id::random()), dot: Dot::new("correction") };
    let wired = Layer { from: Some(from), ..Layer::new("Wired", Kind::Correction(Correction::Invert)) };
    layers.add(wired, Place::Above, top).unwrap();
    for (pattern, _, name) in Pattern::ALL {
        let fill = Fill { pattern, ink: [1, 2, 3, 90], paper: [9, 8, 7, 250], cell: 12, at: [3, -4] };
        layers.add(Layer::new(name, Kind::Fill(Filled::new(fill, SIZE))), Place::Above, top).unwrap();
    }
    let mut full = paint("Full", block(BLUE, [40, 30]));
    let mask = Mask { on: false, pixels: block(RED, [45, 35]) };
    full.effects = Effects {
        outlines: vec![Outline::default()],
        shadow: Some(Shadow::default()),
        glow: Some(Glow::default()),
        wiggle: Some(Default::default()),
    };
    (full.opacity, full.tint, full.mask) = (0.35, Some(BLUE), Some(mask));
    (full.shown, full.clipped, full.keep_alpha, full.lock_pixels) = (false, true, true, true);
    (full.lock_position, full.reference, full.has_dot, full.only_here) = (true, true, true, true);
    full.blend = kiln_base::blend::Blend::Multiply;
    layers.add(full, Place::Above, top).unwrap();
    layers.add(received("Waiting"), Place::Above, top).unwrap();
    let placed = Lies { size: [40, 30], corners: [[1.5, 2.0], [60.25, -4.0], [50.0, 33.0], [0.0, 30.0]], smooth: false };
    let kind = Kind::Received(Received::new(placed, SIZE));
    layers.add(Layer { kind, ..received("Placed") }, Place::Above, top).unwrap();
    layers.add(flats("Flats", BLUE, true), Place::Above, top).unwrap();
    layers.add(flats("Flats that are due", RED, false), Place::Above, top).unwrap();
    let folder = layers.group(&[top]).unwrap();
    layers.get_mut(folder).unwrap().kind = Kind::Folder { isolated: true };
    layers.change_rulers(None, |rulers| {
        for (kind, _, [_, most]) in rulers::Kind::ALL {
            rulers.list.push(Ruler::new(kind, SIZE, most));
        }
        rulers.symmetry =
            Symmetry { kind: symmetry::Kind::Kaleidoscope, across: true, down: true, count: 5, angle: 30.0, middle: [0.25, 0.75] };
    });
    layers.guides = Guides { upright: vec![12.5, 80.0], level: vec![-3.0] };
    layers
}

/// The entries of a drawing.
pub fn entries(drawing: &Drawing) -> Entries {
    to_entries(drawing, &Saved::default()).unwrap()
}

/// The text in them.
pub fn text(entries: &Entries) -> Map<String, Value> {
    entries.json("drawing.json").unwrap().unwrap()
}

/// The same with another text.
pub fn with_text(entries: &Entries, text: &Map<String, Value>) -> Entries {
    let mut entries = entries.clone();
    entries.add_json("drawing.json", text).unwrap();
    entries
}

/// A file with every field there is, those of later steps too: a canvas with everything, and one with few colours.
pub fn full_file() -> Entries {
    let (mut drawing, main) = Drawing::new("Hero", with_everything());
    drawing.palette = vec![RED, BLUE];
    let mut few = simple();
    let list = [[255, 255, 255], RED, [0, 0, 0]];
    few.set_colours(kiln_layers::few::FewColours::new(&list, kiln_layers::machines::MACHINES.first()));
    let few = drawing.add("Few", [400, 0], few);
    let entries = entries(&drawing);
    let mut text = text(&entries);
    let node = Id::random();
    text.extend(
        json!({
            "right_to_left": true, "grid_step": 16, "bleed_mm": 4.0, "margin_mm": 6.5, "hard_pixels": true,
            "paper": {"kind": "Canvas", "scale": 150.0, "depth": 20.0}
        })
        .as_object()
        .unwrap()
        .clone(),
    );
    let canvases = text["canvases"].as_array_mut().unwrap();
    for canvas in canvases.iter_mut().filter_map(Value::as_object_mut) {
        if canvas["id"] == *main.to_string() {
            canvas.extend(
                json!({
                    "dpi": 300.0, "linear": true, "role": "cover", "blend": "gamma", "frames": node,
                    "references": [{"id": node, "name": "Photo", "at": [5.0, -6.5], "width": 90.0}],
                    "animation": {
                        "kind": "flipbook", "speed": 2.0, "strength": 0.25, "direction": [1, -1], "columns": 3, "rows": 2,
                        "fps": 12.0, "spin": -1
                    }
                })
                .as_object()
                .unwrap()
                .clone(),
            );
            let layer = canvas["layers"].as_array_mut().unwrap().iter_mut().find(|layer| layer["name"] == "Full").unwrap();
            (layer["time"], layer["panel"]) = (3.into(), json!(node));
        } else {
            assert_eq!(canvas["id"], *few.to_string());
            canvas["colours"]["list"][1]["began"] = "#c81e15".into();
            canvas["colours"]["from"] = json!({"document": Id::random(), "node": node, "dot": "palette"});
        }
    }
    with_text(&entries, &text)
}

/// Opens entries that are whole.
#[track_caller]
pub fn opened(entries: &Entries) -> Drawing {
    let read = from_entries(entries.clone(), None, &Saved::default()).unwrap();
    assert!(read.wrongs.is_empty() && read.mended.is_empty(), "{:?} {:?}", read.wrongs, read.mended);
    read.drawing
}
