//! A painted picture: its layers with masks, effects, corrections and undo, what paints and fills it, and the nodes
//! that make one. Paint is its screen; nothing in here knows about Paint.
pub mod adjust;
pub mod blurs;
pub mod buf;
pub mod bumps;
pub mod coat;
pub mod dots;
pub mod effects;
pub mod fill;
pub mod gpu_stack;
pub mod gradient;
pub mod lasso;
pub mod layers;
pub mod links;
pub mod maps;
pub mod nodes;
pub mod ops;
pub mod packed;
pub mod panel;
pub mod slots;
pub mod soft;
pub mod symmetry;
pub mod templates;
pub mod warp;
use ops::Img;
