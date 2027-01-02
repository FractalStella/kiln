//! The big canvas: everything that stands on the boards of `kiln_nodes`, side by side on one view. Canvases are pictures with
//! their name above them, nodes are cards with settings, and wires join them. It knows no module: a module that is drawn here
//! gives a [`Face`], and the kinds of nodes, their settings and the reasons to refuse a wire come from `kiln_nodes`.
//!
//! - [`BoardView`] is what the program keeps. [`BoardView::show`] draws everything and does what the user asks for, and gives
//!   the changes, each one step of undo.
//! - The boards of documents that stand on the board of a project are drawn where that board says (`stands`).
//! - Its keys are ordinary actions, [`ACTIONS`] and [`ROOM`], which the program hears and gives to [`BoardView::run`].
//! - Which groups are closed, and what is picked, is only on this computer, so it is kept here and not on a board.
mod actions;
mod add;
mod canvases;
mod cards;
mod comments;
mod documents;
mod dots;
mod form;
mod frames;
mod laid;
mod look;
mod map;
mod menus;
mod moving;
mod pull;
mod stands;
mod view;
mod wire;

pub use actions::{ACTIONS, ROOM};
pub use form::settings;
pub use view::{BoardView, Done};

use crate::canvas::View;
use egui::{Color32, Rect, Response, Ui, Vec2};
use kiln_look::Icon;
use kiln_look::colours::GROUPS;
use kiln_nodes::board::{Board, Contents, Node, Place, Whole};
use kiln_nodes::id::Id;
use kiln_nodes::templates::Template;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The width of a node in its own units. One that is made wider is larger as a whole, with all that is in it.
pub const WIDTH: f32 = 200.0;

/// Settings of a node and what they are set to, by their keys.
pub type Settings = Vec<(&'static str, Value)>;

/// How what stands on the boards looks. One of them draws for all modules, and passes each call on.
pub trait Face: Contents {
    /// How large a canvas is.
    fn size(&self, canvas: Place) -> Vec2;
    /// Draws what is in a canvas and lets its tool work on it. Called only for what is in sight. A module that is not open
    /// draws a still picture.
    fn draw(&mut self, ui: &mut Ui, canvas: Place, sheet: &Sheet);
    /// How high the picture is that a node shows above its settings, in the units of the node. 0 for none.
    fn height(&self, _place: Place, _node: &Node) -> f32 {
        0.0
    }
    /// Draws that picture. The boards are there for what it says of where its wires come from.
    fn show(&mut self, _ui: &mut Ui, _place: Place, _node: &Node, _boards: &BTreeMap<Id, Board>, _at: Rect) {}
    /// How high the form is for the settings that the base has no control for, such as a curve. 0 for none.
    fn form_height(&self, _place: Place, _node: &Node) -> f32 {
        0.0
    }
    /// Draws that form. Gives the settings that the user changed, by their keys.
    fn form(&mut self, _ui: &mut Ui, _place: Place, _node: &Node, _at: Rect) -> Settings {
        vec![]
    }
    /// What a new node of this kind is set to, where that is not what it is at the start: to the colour in use, for example.
    fn starts(&self, _document: Id, _kind: &str) -> Settings {
        vec![]
    }
    /// Draws over the open group of a module, by its key, in `at`: what to do in an empty one, or that the module stopped.
    fn over_module(&mut self, _ui: &mut Ui, _module: &str, _at: Rect) {}
}

/// Something that the program puts in the add menu: a module, or a new document of one.
#[derive(Clone, Debug)]
pub struct Offer {
    /// What it stands under.
    pub heading: &'static str,
    pub name: String,
    pub icon: Icon,
    pub colour: Color32,
    pub tip: String,
}

/// An offer that was picked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offered {
    /// Its place among the offers.
    pub offer: usize,
    /// Where it goes on the board of the project, and in which group there.
    pub at: [i32; 2],
    pub group: Option<Id>,
}

/// What the user wants with a template of their own.
#[derive(Clone, Debug)]
pub enum Templating {
    Keep(Box<Template>),
    /// The one with this file.
    Delete(PathBuf),
}

/// Where a canvas is drawn.
pub struct Sheet {
    /// Turns places on screen into places in the canvas and back. Its `rect` is the whole work area.
    pub view: View,
    /// The canvas on screen. Parts of it can be out of sight.
    pub at: Rect,
    /// The pointer, for the tool in use. None while the view is moved, and for a canvas that the user is not in.
    pub tool: Option<Response>,
    /// It is the canvas that the user is in.
    pub is_open: bool,
    /// It fills the work area, alone: what it draws beside itself lies on nothing else.
    pub is_full: bool,
}

/// Something that can be picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Thing {
    Item(Place),
    /// A group with all that is in it, by its document and its id.
    Group(Id, Id),
}

impl Thing {
    pub fn document(self) -> Id {
        match self {
            Thing::Item(place) => place.document,
            Thing::Group(document, _) => document,
        }
    }
}

/// The boards, and what draws them.
struct Desk<'a> {
    boards: &'a mut BTreeMap<Id, Board>,
    face: &'a mut (dyn Face + 'a),
}

impl Desk<'_> {
    fn whole(&mut self) -> Whole<'_> {
        Whole { boards: self.boards, contents: self.face }
    }
}

/// One of the colours for groups, by its number in a file.
fn colour(number: u8) -> Color32 {
    GROUPS[usize::from(number) % GROUPS.len()]
}
