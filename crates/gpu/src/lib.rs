//! Drawing on the graphics card: pictures that are kept on it, and the mixer that lays them over each other. It knows no
//! module, and draws nothing by itself.

mod card;
mod mixer;

pub use card::{Card, Picture};
pub use mixer::{Bend, Cut, Look, Mask, Mixer, Step, What};
