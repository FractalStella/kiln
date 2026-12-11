//! One brush for every module: the stored brush (`.kbrush`), its settings, tips and grains, the stroke engine that
//! draws it, and the shared brush library. The Brushes module edits brushes; Paint paints with them.
pub mod engine;
pub mod model;
pub mod settings;
pub mod tips;
pub mod live;
pub mod kiln;
pub mod library;
pub mod badge;
