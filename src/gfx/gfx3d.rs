pub mod camera;
pub mod gizmo;
pub mod humanoid;
pub mod mesh;
pub mod pick;
pub mod target;
pub mod transform;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GizmoMode {
    Translate,
    Rotate,
    Scale,
}
