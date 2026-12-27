// Rig 2D's document and runtime, shared by the Rig 2D tab, the file formats (glTF, PSD, rig assets) and
// the compositor: the layer tree (doc), import types (model), the rig runtime (bones, curves, physics,
// mesh generation, drivers), how a rig is kept in undo steps and files (state), and the layer extras (masks, bends, liquids, texts).
//
// What changes the document is here too, so that every command and import does it the same way: the tree (tree, remove),
// bones, merging layers (merge), meshes made anew (mesh_carry) and the file a rig follows (source).
pub mod bend;
pub mod bones;
pub mod doc;
pub mod ext;
pub mod liquid;
pub mod liquid2;
pub mod masks;
pub mod merge;
pub mod mesh_carry;
pub mod model;
pub mod remove;
pub mod rig;
pub mod source;
pub mod state;
pub mod text;
pub mod tree;
