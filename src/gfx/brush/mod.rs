//! One brush for every module: the stored brush (`.kbrush`), its settings, tips and grains, the stroke engine that
//! draws it, and the shared brush library. The Brushes module edits brushes; Paint paints with them.
pub mod editor;
pub mod engine;
pub mod engines;
pub mod kiln;
pub mod kpp;
pub mod library;
pub mod live;
pub mod model;
pub mod packs;
pub mod samples;
pub mod seen;
pub mod settings;
pub mod tipfiles;
pub mod tips;
pub mod wet;
