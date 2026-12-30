use super::*;
use crate::gfx::gfx3d::{
    GizmoMode,
    camera::Cam,
    grab::{Lock, WORLD},
    mesh::edit::bevel::{Bevel, What},
};
use glam::Vec3;

const MIDDLE: Vec2 = Vec2::new(100.0, 100.0);
fn inset() -> MeshTool {
    MeshTool::Inset { width: 0.0, depth: 0.0, each: false }
}
fn bevel() -> MeshTool {
    MeshTool::Bevel { what: What::Edges, how: Bevel { width: 0.0, segments: 1, shape: 0.5, clamp: true } }
}
fn sizes(pull: &Pull) -> (f32, f32) {
    match pull.tool {
        MeshTool::Inset { width, depth, .. } => (width, depth),
        MeshTool::Bevel { how, .. } => (how.width, how.segments as f32),
        MeshTool::LoopCut { cuts, slide, .. } => (slide, cuts as f32),
        ref other => panic!("{other:?}"),
    }
}

#[test]
fn an_inset_grows_towards_the_middle_and_its_depth_with_ctrl() {
    let start = Vec2::new(200.0, 100.0);
    let mut pull = Pull::new(inset(), Follow::Middle { middle: MIDDLE, scale: -0.01 }, start);
    pull.mouse_to(Vec2::new(150.0, 100.0), false, false);
    assert!((sizes(&pull).0 - 0.5).abs() < 1e-5);
    // Pressing Ctrl changes nothing by itself.
    pull.mouse_to(Vec2::new(150.0, 100.0), false, true);
    assert_eq!(sizes(&pull).1, 0.0);
    pull.mouse_to(Vec2::new(170.0, 100.0), false, true);
    let (width, depth) = sizes(&pull);
    assert!((width - 0.5).abs() < 1e-5 && (depth + 0.2).abs() < 1e-5, "{width} {depth}");
    // Away from the middle there is no width below nothing.
    let mut out = Pull::new(inset(), Follow::Middle { middle: MIDDLE, scale: -0.01 }, start);
    out.mouse_to(Vec2::new(300.0, 100.0), false, false);
    assert_eq!(sizes(&out).0, 0.0);
}

#[test]
fn shift_goes_slowly_and_numbers_win_from_the_mouse() {
    let mut pull = Pull::new(bevel(), Follow::Middle { middle: MIDDLE, scale: 0.01 }, MIDDLE);
    pull.mouse_to(MIDDLE + Vec2::X * 100.0, true, false);
    assert!((sizes(&pull).0 - 0.1).abs() < 1e-5);
    for key in [Key::Period, Key::Num2, Key::Num5] {
        assert!(pull.press(key));
    }
    pull.mouse_to(MIDDLE + Vec2::X * 300.0, false, false);
    assert_eq!(sizes(&pull).0, 0.25);
    assert!(!pull.press(Key::G));
}

#[test]
fn the_wheel_sets_segments_and_cuts() {
    let mut pull = Pull::new(bevel(), Follow::Middle { middle: MIDDLE, scale: 0.01 }, MIDDLE);
    assert!(pull.wheel(3) && pull.words().ends_with("4 segments"), "{}", pull.words());
    assert!(pull.wheel(-9) && sizes(&pull).1 == 1.0);
    let mut cut = Pull::new(MeshTool::LoopCut { edge: 0, cuts: 1, slide: 0.0 }, Follow::Way(Vec2::X * 50.0), MIDDLE);
    cut.mouse_to(MIDDLE + Vec2::new(25.0, 40.0), false, false);
    assert!(cut.wheel(1) && sizes(&cut) == (0.5, 2.0));
    cut.mouse_to(MIDDLE - Vec2::X * 500.0, false, false);
    assert_eq!(sizes(&cut).0, -1.0);
    assert!(!Pull::new(inset(), Follow::Way(Vec2::X), MIDDLE).wheel(1));
}

#[test]
fn what_a_tool_made_goes_where_the_mouse_goes() {
    let cam = Cam::orbit_about(Vec3::ZERO, 0.0, 0.0, 10.0, 1.0, 0.05, 1000.0);
    let eye = Eye { cam: &cam, size: Vec2::new(800.0, 600.0) };
    let mut grab = Grab::new(GizmoMode::Translate, Vec3::ZERO, [WORLD, WORLD], eye.size / 2.0);
    grab.press_axis(Lock::Along(1));
    grab.press(Key::Num2);
    let extrude = Moves::Made(Action::Mesh(MeshTool::Extrude { by: Vec3::ZERO, each: false }));
    let by = Vec3::new(0.0, 2.0, 0.0);
    assert_eq!(extrude.action(&grab, eye, Catch::Nothing), Action::Mesh(MeshTool::Extrude { by, each: false }));
    let selected = |pivot| match (Moves::Selected { pivot, falloff: None }).action(&grab, eye, Catch::Nothing) {
        Action::Transform(t) => t.about,
        other => panic!("{other:?}"),
    };
    assert_eq!((selected(Pivot::Middle), selected(Pivot::Each)), (Some(Vec3::ZERO), None));
}
