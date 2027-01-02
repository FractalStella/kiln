use super::*;
use crate::gfx::brush::settings::key;

fn brush(uuid: &str, size: f32) -> Brush {
    let mut b = Brush { uuid: uuid.into(), name: uuid.into(), ..Brush::default() };
    b.vals.set(key::SIZE, size);
    b
}

/// The library as it is stored: two brushes of the painter's own.
fn stored(uuid: &str) -> Option<Brush> {
    match uuid {
        "ink" => Some(brush("ink", 4.0)),
        "chalk" => Some(brush("chalk", 30.0)),
        _ => None,
    }
}

#[test]
fn the_brush_button_goes_back_from_a_pinned_brush_to_the_one_before() {
    let mut kit = ToolKit::default();
    kit.pick(brush("ink", 4.0), &stored);
    kit.pick_pinned(brush("chalk", 30.0), true, &stored);
    assert_eq!(kit.brush().uuid, "chalk");
    kit.back_from_pin(&stored);
    assert_eq!(kit.brush().uuid, "ink");
    kit.back_from_pin(&stored);
    assert_eq!(kit.brush().uuid, kiln::default_brush().uuid, "with nothing kept it is the default brush");
}

#[test]
fn a_brush_changed_in_the_brushes_module_follows_unless_paint_changed_it_too() {
    let mut kit = ToolKit::default();
    kit.pick(brush("ink", 4.0), &stored);
    kit.stored_changed(&brush("ink", 4.0), brush("ink", 6.0));
    assert_eq!(kit.brush().vals.num(key::SIZE), 6.0, "an untouched brush takes the new version");
    kit.brush_for_mut(Tool::Brush).vals.set(key::SIZE, 12.0);
    kit.stored_changed(&brush("ink", 6.0), brush("ink", 8.0));
    assert_eq!(kit.brush().vals.num(key::SIZE), 12.0, "Paint's change stays");
    assert_eq!(kit.changed_outside().map(|b| b.vals.num(key::SIZE)), Some(8.0), "the new version is offered");
    kit.take_changed_outside();
    assert_eq!(kit.brush().vals.num(key::SIZE), 8.0);
    assert!(kit.changed_outside().is_none());
    kit.stored_changed(&brush("chalk", 30.0), brush("chalk", 31.0));
    assert_eq!(kit.brush().uuid, "ink", "another brush's change leaves the current one alone");
}

