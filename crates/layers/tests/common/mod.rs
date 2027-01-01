//! Small canvases to test with.
#![allow(dead_code, reason = "each test file uses some of it")]

use kiln_base::blend::BlendSpace;
use kiln_layers::{Area, Kind, Layer, Layers, Made, Pixel, Pixels};
use kiln_nodes::id::Id;

/// Larger than one square on both sides, and no whole number of them.
pub const SIZE: [u32; 2] = [100, 80];

pub const RED: Pixel = [200, 20, 10, 255];
pub const BLUE: Pixel = [10, 40, 220, 255];

/// A picture with this colour in an area and nothing around it.
pub fn block(colour: Pixel, area: Area) -> Pixels {
    let mut pixels = Pixels::new(SIZE);
    pixels.write(area, &vec![colour; (area.w * area.h) as usize]);
    pixels
}

/// A picture with many colours, hard and soft edges, and holes. `seed` makes others.
pub fn busy(seed: i32) -> Pixels {
    Pixels::make(SIZE, [0; 4], |part, square| {
        for ([x, y], row) in part.rows() {
            for (pixel, x) in square[row].iter_mut().zip(x..) {
                let far = f32::hypot((x - 20 - 17 * seed) as f32, (y - 60 + 11 * seed) as f32);
                let much = ((45.0 - far) * 6.0).clamp(0.0, 255.0) as u8;
                let hole = (x + y * seed) % 13 == 0;
                *pixel = if hole { [0; 4] } else { [(x * 2 + seed * 40) as u8, (y * 3) as u8, (x * y + seed) as u8, much] };
            }
        }
    })
}

pub fn paint(name: &str, pixels: Pixels) -> Layer {
    Layer::new(name, Kind::Paint(pixels))
}

pub fn folder(name: &str, isolated: bool) -> Layer {
    Layer::new(name, Kind::Folder { isolated })
}

/// A canvas with these layers, from the lowest up. Each comes with the place in this list of the folder it is in.
pub fn canvas(layers: Vec<(Layer, Option<usize>)>) -> Layers {
    let ids: Vec<Id> = layers.iter().map(|(layer, _)| layer.id).collect();
    let list = layers.into_iter().map(|(layer, folder)| Layer { folder: folder.map(|at| ids[at]), ..layer });
    Layers::new(SIZE, BlendSpace::Linear, list.collect()).expect("the layers fit the canvas")
}

/// The id of the layer with this name.
pub fn id(layers: &Layers, name: &str) -> Id {
    layers.list().iter().find(|layer| layer.name == name).unwrap_or_else(|| panic!("{name} is not there")).id
}

/// The names from the lowest up, each in the brackets of its folders: "a (b c)folder".
pub fn order(layers: &Layers) -> String {
    let names = layers.list().iter().map(|layer| {
        let folders: Vec<&str> = layers.folders_of(layer.id).map(|folder| &*folder.name).collect();
        folders.iter().rev().map(|folder| format!("{folder}/")).collect::<String>() + &layer.name
    });
    names.collect::<Vec<_>>().join(" ")
}

/// The picture, made from nothing.
pub fn picture(layers: &Layers) -> Pixels {
    layers.picture(&mut Made::default(), None)
}
