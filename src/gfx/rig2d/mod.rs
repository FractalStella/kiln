// Rig 2D's document and runtime, shared by the Rig 2D tab, the file formats (glTF, PSD, rig assets) and
// the compositor: the layer tree (doc), import types (model), the rig runtime (bones, curves, physics,
// mesh generation, drivers), how a rig is kept in undo steps and files (state), and the layer extras (masks, bends, liquids, texts).
pub mod bend;
pub mod doc;
pub mod ext;
pub mod liquid;
pub mod liquid2;
pub mod masks;
pub mod model;
pub mod rig;
pub mod state;
pub mod text;
