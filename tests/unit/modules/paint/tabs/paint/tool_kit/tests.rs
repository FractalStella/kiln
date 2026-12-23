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
fn picking_a_brush_makes_it_the_brush_and_coming_back_finds_its_changes() {
    let mut kit = ToolKit::default();
    kit.pick(brush("ink", 4.0), &stored);
    assert_eq!(kit.brush().uuid, "ink");
    kit.brush_for_mut(Tool::Brush).vals.set(key::SIZE, 9.0);
    kit.pick(brush("chalk", 30.0), &stored);
    assert_eq!(kit.brush().uuid, "chalk", "the picked brush is the one drawing");
    kit.pick(brush("ink", 4.0), &stored);
    assert_eq!(kit.brush().vals.num(key::SIZE), 9.0, "the change made to ink waited for its return (QA-0088)");
    kit.reset(&stored);
    assert_eq!(kit.brush().vals.num(key::SIZE), 4.0, "reset puts it back to how it is stored");
    kit.pick(brush("chalk", 30.0), &stored);
    kit.pick(brush("ink", 4.0), &stored);
    assert_eq!(kit.brush().vals.num(key::SIZE), 4.0, "a reset brush keeps no changes");
}

#[test]
fn the_eraser_keeps_its_own_brush_and_each_tool_its_own_tip() {
    let mut kit = ToolKit::default();
    kit.pick(brush("ink", 4.0), &stored);
    kit.brush_for_mut(Tool::Eraser).vals.set(key::SIZE, 50.0);
    assert_eq!(kit.brush_for(Tool::Brush).vals.num(key::SIZE), 4.0, "the eraser's brush is its own");
    assert_eq!(kit.brush_for(Tool::Eraser).vals.num(key::SIZE), 50.0);
    kit.tip_mut(Tool::Pencil).size = 3;
    kit.tip_mut(Tool::Shape).round = true;
    assert_eq!(kit.tip(Tool::Pencil).size, 3);
    assert_eq!(kit.tip(Tool::Line), Tip::default(), "a tool not changed has its first tip");
    assert!(kit.tip(Tool::Shape).round && !kit.tip(Tool::Pencil).round);
    assert!(kit.tip(Tool::Eraser).size > kit.tip(Tool::Pencil).size, "the eraser starts bigger");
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

#[test]
fn deleting_the_current_brush_falls_back_to_the_default_and_saving_keeps_it() {
    let mut kit = ToolKit::default();
    kit.pick(brush("ink", 4.0), &stored);
    kit.brush_for_mut(Tool::Brush).vals.set(key::SIZE, 7.0);
    kit.saved(kit.brush().clone());
    assert_eq!(kit.brush().vals.num(key::SIZE), 7.0, "saving keeps the brush as it is");
    kit.deleted("ink");
    assert_eq!(kit.brush().uuid, kiln::default_brush().uuid);
}

#[test]
fn a_state_saved_before_the_kit_keeps_its_brushes_and_sizes() {
    let old = serde_json::json!({
        "opts": { "size": 5, "round": true, "eraser_size": 20, "brush": serde_json::to_value(brush("ink", 4.0)).unwrap() },
        "brush_tweaks": { "chalk": serde_json::to_value(brush("chalk", 44.0)).unwrap() }
    });
    let mut kit = ToolKit::from_old_state(&old);
    assert_eq!(kit.brush().uuid, "ink");
    assert_eq!(kit.tip(Tool::Pencil), Tip { size: 5, round: true });
    assert_eq!(kit.tip(Tool::Shape), Tip { size: 5, round: true }, "the shapes shared the pencil's size");
    assert_eq!(kit.tip(Tool::Eraser).size, 20);
    kit.pick(brush("chalk", 30.0), &stored);
    assert_eq!(kit.brush().vals.num(key::SIZE), 44.0, "the old tweaks came along");
    let back: ToolKit = serde_json::from_value(serde_json::to_value(&kit).unwrap()).unwrap();
    assert_eq!(back.brush().vals.num(key::SIZE), 44.0, "the kit saves and loads");
    assert_eq!(back.tip(Tool::Pencil), Tip { size: 5, round: true });
}
