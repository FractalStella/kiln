//! The menu of a layer: new layers that fill and correct, masks, effects, and turning things into paint.
mod common;

use common::by_name::click;
use common::canvas::*;
use common::layers::*;
use common::*;
use egui::{Key, Modifiers};
use kiln_layers::correction::Correction;
use kiln_layers::{Area, Kind};

/// The user is in a white canvas with a block in the first colour on Layer 1, which is still selected.
fn with_block() -> Kiln {
    let (mut kiln, _) = in_canvas();
    kiln.key(NONE, Key::M);
    drag(&mut kiln, LEFT, NONE, &[[40.0, 30.0], [50.0, 50.0], [60.0, 50.0]]);
    kiln.key(Modifiers::ALT, Key::Backspace);
    kiln
}

#[test]
fn a_fill_layer_comes_from_the_menu_and_becomes_paint() {
    let (mut kiln, _) = in_canvas();
    pick(&mut kiln, "Layer 1", &["New fill layer", "Solid colour"]);
    let name = names(&mut kiln).pop().unwrap();
    assert!(matches!(layer(&mut kiln, &name).kind, Kind::Fill(_)));
    assert!(seen(&mut kiln).iter().all(|pixel| *pixel == FIRST));
    pick(&mut kiln, &name, &["Turn into paint"]);
    assert!(matches!(layer(&mut kiln, &name).kind, Kind::Paint(_)));
    assert!(seen(&mut kiln).iter().all(|pixel| *pixel == FIRST));
    kiln.ctrl(Key::Z);
    kiln.ctrl(Key::Z);
    assert_eq!(names(&mut kiln), ["Background", "Layer 1"]);
}

#[test]
fn a_correction_layer_changes_only_what_is_selected() {
    let mut kiln = with_block();
    pick(&mut kiln, "Layer 1", &["New correction layer", "Invert colours"]);
    let top = names(&mut kiln).pop().unwrap();
    let layer = layer(&mut kiln, &top);
    assert!(matches!(layer.kind, Kind::Correction(Correction::Invert)) && layer.mask.is_some());
    let now = seen(&mut kiln);
    let [r, g, b, _] = FIRST;
    assert_eq!((pixel(&now, [45, 40]), pixel(&now, [100, 100])), ([255 - r, 255 - g, 255 - b, 255], [255; 4]));
}

#[test]
fn a_mask_from_the_selection_hides_the_rest_until_it_is_deleted() {
    let mut kiln = with_block();
    drag(&mut kiln, LEFT, NONE, &[[40.0, 30.0], [45.0, 50.0], [50.0, 50.0]]);
    pick(&mut kiln, "Layer 1", &["Mask", "Add one from the selection"]);
    let half = |kiln: &mut Kiln| [45, 55].map(|x| pixel(&seen(kiln), [x, 40]));
    assert_eq!(half(&mut kiln), [FIRST, [255; 4]]);
    pick(&mut kiln, "Layer 1", &["Mask", "The mask is on"]);
    assert_eq!(half(&mut kiln), [FIRST, FIRST]);
    kiln.ctrl(Key::Z);
    pick(&mut kiln, "Layer 1", &["Mask", "Apply the mask"]);
    assert_eq!(half(&mut kiln), [FIRST, [255; 4]]);
    let own = layer(&mut kiln, "Layer 1");
    assert!(own.mask.is_none() && own.pixels().unwrap().drawn() == Area::new(40, 30, 10, 20));
    kiln.ctrl(Key::Z);
    pick(&mut kiln, "Layer 1", &["Mask", "Delete the mask"]);
    assert_eq!(half(&mut kiln), [FIRST, FIRST]);
}

#[test]
fn an_effect_is_set_in_the_panel_and_becomes_paint() {
    let mut kiln = with_block();
    pick(&mut kiln, "Layer 1", &["Layer settings"]);
    click(&mut kiln, "Outline");
    assert_eq!(layer(&mut kiln, "Layer 1").effects.outlines.len(), 1);
    let before = seen(&mut kiln);
    assert_ne!(pixel(&before, [39, 40]), [255; 4]);
    pick(&mut kiln, "Layer 1", &["Turn the effects into paint"]);
    assert!(!layer(&mut kiln, "Layer 1").effects.is_drawn());
    assert!(seen(&mut kiln) == before);
}
