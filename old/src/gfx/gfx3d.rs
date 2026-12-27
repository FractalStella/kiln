pub mod camera;
pub mod gizmo;
pub mod humanoid;
pub mod target;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GizmoMode {
    Translate,
    Rotate,
    Scale,
}
