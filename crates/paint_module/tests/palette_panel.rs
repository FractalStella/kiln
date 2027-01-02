//! The Palettes panel, the colours that a canvas may have, and palettes in files.
mod common;

use common::by_name::click;
use common::canvas::*;
use common::layers::*;
use common::*;
use egui::{Key, Modifiers};
use kiln_paint_module::palette_files;

const RED: [u8; 3] = [0xc4, 0x2e, 0x2e];

fn in_panel() -> Kiln {
    let (mut kiln, _) = in_canvas();
    click(&mut kiln, "Palettes");
    kiln
}

fn own(kiln: &mut Kiln) -> Option<Vec<[u8; 3]>> {
    layers(kiln).colours().map(|few| few.list().iter().map(|own| own.colour).collect())
}

/// The palette of the drawing, as it is saved.
fn saved(kiln: &mut Kiln) -> Vec<[u8; 3]> {
    kiln.save();
    read(&kiln.art("hero")).palette
}

#[test]
fn a_palette_of_the_drawing_is_taken_added_to_and_undone() {
    let mut kiln = in_panel();
    click(&mut kiln, "PS1 16");
    let ready = palette_files::ready().next().unwrap().1;
    assert_eq!(saved(&mut kiln), ready);
    click(&mut kiln, "Add the colour that you paint with");
    assert_eq!(saved(&mut kiln).last(), Some(&[FIRST[0], FIRST[1], FIRST[2]]));
    kiln.ctrl(Key::Z);
    assert_eq!(saved(&mut kiln), ready);
    kiln.ctrl(Key::Z);
    assert!(saved(&mut kiln).is_empty());
}

#[test]
fn a_canvas_with_few_colours_has_only_those_until_it_may_have_any() {
    let mut kiln = in_panel();
    click(&mut kiln, "PS1 16");
    for entry in ["Palette", "Few colours", "With this palette"] {
        click(&mut kiln, entry);
    }
    assert_eq!(own(&mut kiln).unwrap().len(), 16);
    kiln.key(Modifiers::SHIFT, Key::B);
    drag(&mut kiln, LEFT, NONE, &[[20.5, 40.5], [99.5, 40.5]]);
    let used = own(&mut kiln).unwrap();
    assert!(seen(&mut kiln).iter().all(|[r, g, b, _]| used.contains(&[*r, *g, *b])));
    click(&mut kiln, "Use any colour");
    assert!(own(&mut kiln).is_none());
}

/// A colour that changes takes the picture with it, in one step.
#[test]
fn another_ready_made_palette_recolours_a_canvas_with_few_colours() {
    let mut kiln = in_panel();
    click(&mut kiln, "PS1 16");
    for entry in ["Palette", "Few colours", "With this palette"] {
        click(&mut kiln, entry);
    }
    let before = layers(&mut kiln);
    click(&mut kiln, "Greyscale");
    assert!(seen(&mut kiln).iter().all(|[r, g, b, _]| r == g && g == b));
    kiln.ctrl(Key::Z);
    assert!(layers(&mut kiln) == before);
}

#[test]
fn palettes_of_other_programs_are_read() {
    let gimp = "GIMP Palette\nName: Mine\nColumns: 2\n#\n196  46  46\tRed\n  0   0   0\tBlack\n";
    let jasc = "JASC-PAL\n0100\n2\n196 46 46\n0 0 0\n";
    let paint_net = "; Paint.NET Palette\n; facade\nFFC42E2E\nFF000000\n";
    let plain = "c42e2e\n#000000\n\nnot a colour\n";
    for file in [gimp, jasc, paint_net, plain] {
        assert_eq!(palette_files::read(file), [RED, [0; 3]], "{file}");
    }
    assert!(palette_files::read("nothing of use").is_empty());
}

#[test]
fn what_is_exported_is_read_again() {
    for (name, colours) in palette_files::ready() {
        assert_eq!(palette_files::read(&palette_files::write(&colours)), colours, "{name}");
    }
}
