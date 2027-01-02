//! The menu of a layer: on its row, and for the current one in the bar of the tool. Each entry is about the layers that are picked
//! when this is one of them.
use crate::actions::{
    ACTIONS, CLIP_LAYER, DUPLICATE_LAYER, GROUP_LAYERS, MERGE_LAYERS, NEW_LAYER, RENAME_LAYER, SELECT_PIXELS, UNGROUP_LAYERS,
};
use crate::layer_acts::{Act, NO_PICTURE, Shows, Switch};
use egui::{Modifiers, Ui};
use kiln_base::text::count;
use kiln_controls::menu::Item;
use kiln_layers::correction::Correction;
use kiln_layers::fill::{Fill, Pattern};
use kiln_layers::{Kind, Layer, Layers, Pixel, Place as Beside};
use kiln_look::Icon;
use kiln_nodes::board::Place;
use kiln_nodes::id::Id;
use kiln_paint_nodes::kinds;

/// Why a correction that comes by a wire has no settings here.
pub(crate) const FOLLOWS: &str = "It follows the node that it is wired from. Make it mine to set it here";
pub(crate) const NO_SETTINGS: &str = "This correction has nothing to set";

/// What was done to a row, or asked for in the menu.
pub(crate) enum Did {
    Click(Modifiers),
    Fold,
    /// Something about this layer alone, whichever is current.
    Act(Act),
    /// To what the layer comes from.
    Go(Place),
    /// From its menu.
    Menu(Act),
    Rename,
    /// The name that was typed.
    Named(String),
    /// Shows the settings of the layer.
    Settings,
    /// Paints on the mask of this layer from now on, or on its pixels.
    PaintMask(bool),
    /// Shows that mask alone, or the picture again.
    MaskAlone,
    /// Selects what this mask shows.
    SelectMask(Id),
    /// One of the actions, about this layer.
    Run(&'static str),
}

/// What the menu needs to know beside the layer itself.
#[derive(Clone, Copy)]
pub(crate) struct About {
    /// How many layers go along with it.
    pub picked: usize,
    /// Its mask is painted on.
    pub is_on_mask: bool,
    pub has_selection: bool,
    /// The two colours that the user paints with.
    pub inks: [Pixel; 2],
}

/// The entries, and what was picked among them.
struct Rows<'a> {
    did: &'a mut Vec<Did>,
}

impl Rows<'_> {
    /// An entry with the keys of an action, if it does the same as one, and why it is off.
    fn row(&mut self, ui: &mut Ui, icon: Icon, name: &str, keys: Option<&str>, why: Option<&str>, did: Did) {
        let keys = keys.map(|id| ACTIONS.keys(ui.ctx(), id)).unwrap_or_default();
        let item = Item::new(name).icon(icon).keys(keys).on_if(why.is_none()).why_off(why.unwrap_or_default());
        let item = if matches!(did, Did::Menu(Act::Delete)) { item.removes().keys("Delete") } else { item };
        if item.show(ui).clicked() {
            self.did.push(did);
        }
    }
    /// One without keys that can always be done.
    fn act(&mut self, ui: &mut Ui, icon: Icon, name: &str, act: Act) {
        self.row(ui, icon, name, None, None, Did::Menu(act));
    }
    /// A switch.
    fn tick(&mut self, ui: &mut Ui, is_on: bool, name: &str, tip: &str, act: Act) {
        let mut on = is_on;
        if Item::tick(&mut on, name).tip(tip).show(ui).changed() {
            self.did.push(Did::Menu(act));
        }
    }
}

/// Draws the menu of this layer.
pub(crate) fn show(ui: &mut Ui, (layers, layer): (&Layers, &Layer), about: &About, did: &mut Vec<Did>) {
    let many = about.picked > 1;
    let what = match layer.is_folder() {
        _ if many => count(about.picked, "layer"),
        true => "folder".into(),
        false => "layer".into(),
    };
    let rows = &mut Rows { did };
    if layers.list().len() > 1 {
        rows.act(ui, Icon::Eye, "Show alone, or all again", Act::ShowAlone(layer.id));
        ui.separator();
    }
    rows.row(ui, Icon::Plus, "New layer above", Some(NEW_LAYER), None, Did::Menu(Act::New(Beside::Above)));
    rows.act(ui, Icon::Plus, "New layer below", Act::New(Beside::Below));
    Item::new("New fill layer").icon(Icon::Bucket).sub(ui, |ui| {
        rows.act(ui, Icon::Bucket, "Solid colour", Act::NewFill(Fill::solid(about.inks[0])));
        let [ink, paper] = about.inks;
        rows.act(ui, Icon::Patterns, "Pattern", Act::NewFill(Fill { pattern: Pattern::Checker, ink, paper, ..Fill::default() }));
    });
    let tip = "It changes the colours of everything below it. With a selection, only there";
    Item::new("New correction layer").icon(Icon::Sliders).tip(tip).sub(ui, |ui| {
        for (key, name) in Correction::KINDS {
            let icon = kinds().get(key).and_then(|kind| Icon::named(kind.icon)).unwrap_or(Icon::Sliders);
            rows.act(ui, icon, name, Act::NewCorrection(key));
        }
    });
    rows.act(ui, Icon::Measure, "New ruler layer on top", Act::NewRulers);
    ui.separator();
    rows.row(ui, Icon::Duplicate, &format!("Duplicate {what}"), Some(DUPLICATE_LAYER), None, Did::Menu(Act::Duplicate));
    rows.row(ui, Icon::Folder, &format!("Group {what}"), Some(GROUP_LAYERS), None, Did::Menu(Act::Group));
    if layer.is_folder() {
        rows.row(ui, Icon::Ungroup, "Ungroup", Some(UNGROUP_LAYERS), None, Did::Menu(Act::Ungroup));
    }
    let words = if many { format!("Rename {what}…") } else { "Rename".into() };
    rows.row(ui, Icon::Rename, &words, Some(RENAME_LAYER), None, Did::Rename);
    ui.separator();
    // Rulers are in no picture, so nothing of this is about them.
    if layer.rulers().is_none() {
        about_picture(ui, rows, layer, about);
        ui.separator();
    }
    let only = (layer.is_folder() && !many).then_some("A folder becomes one layer with Convert to layer");
    let below = only.or_else(|| if many { None } else { layers.below(layer.id).err() });
    let name = if many { format!("Merge {what}") } else { "Merge down".into() };
    rows.row(ui, Icon::Merge, &name, Some(MERGE_LAYERS), below, Did::Menu(Act::Merge));
    if layer.is_folder() && !many {
        rows.act(ui, Icon::Layers, "Convert to layer", Act::Flatten);
    }
    let shown = layers.merge_why_not(&layers.shown()).map(|_| "Fewer than two layers show");
    rows.row(ui, Icon::Merge, "Merge visible", None, shown, Did::Menu(Act::MergeShown));
    ui.separator();
    let stays = (layers.list().len() == 1).then_some("A canvas has at least one layer");
    rows.row(ui, Icon::Delete, &format!("Delete {what}"), None, stays, Did::Menu(Act::Delete));
}

/// What changes how the layer looks: its settings and effects, what it is clipped to, its mask.
fn about_picture(ui: &mut Ui, rows: &mut Rows, layer: &Layer, about: &About) {
    let (name, why) = match &layer.kind {
        Kind::Correction(_) if layer.from.is_some() => ("Correction settings", Some(FOLLOWS)),
        Kind::Correction(Correction::Invert) => ("Correction settings", Some(NO_SETTINGS)),
        Kind::Correction(_) => ("Correction settings", None),
        Kind::Fill(_) => ("Fill and effects", None),
        _ => ("Layer effects", None),
    };
    rows.row(ui, if matches!(layer.kind, Kind::Correction(_)) { Icon::Sliders } else { Icon::EffectLayer }, name, None, why, Did::Settings);
    let has_paint = layer.pixels().is_some();
    if has_paint && layer.effects.is_drawn() {
        rows.act(ui, Icon::Pixels, "Turn the effects into paint", Act::ApplyEffects);
    }
    match &layer.kind {
        Kind::Fill(_) | Kind::Unknown(..) => rows.act(ui, Icon::Pixels, "Turn into paint", Act::ToPaint),
        Kind::Flats(_) => {
            rows.act(ui, Icon::Pixels, "Turn into paint", Act::ToPaint);
            rows.act(ui, Icon::Layers, "Turn into one layer for each colour", Act::SplitFlats);
        }
        Kind::Correction(_) if layer.from.is_some() => rows.act(ui, Icon::Edit, "Make it mine", Act::ToPaint),
        Kind::Received(received) => {
            let why = received.source().is_none().then_some(NO_PICTURE);
            rows.row(ui, Icon::Edit, "Make it mine", None, why, Did::Menu(Act::ToPaint));
            rows.tick(ui, layer.only_here, "Only to look at", "It is in no export", Act::OnlyHere);
        }
        Kind::Folder { isolated } => {
            rows.tick(ui, *isolated, "Isolate", "What is in the folder is mixed on its own first", Act::Switch(Switch::Isolated));
        }
        _ => {}
    }
    let name = if layer.clipped { "Unclip" } else { "Clip to the layer below" };
    rows.row(ui, Icon::Clip, name, Some(CLIP_LAYER), None, Did::Menu(Act::Clip));
    if has_paint {
        rows.row(ui, Icon::Select, ACTIONS.get(SELECT_PIXELS).name, Some(SELECT_PIXELS), None, Did::Run(SELECT_PIXELS));
    }
    Item::new("Mask").icon(Icon::Mask).sub(ui, |ui| mask(ui, rows, layer, about));
}

fn mask(ui: &mut Ui, rows: &mut Rows, layer: &Layer, about: &About) {
    let id = layer.id;
    let Some(mask) = &layer.mask else {
        rows.act(ui, Icon::Mask, "Add one that shows all", Act::AddMask(id, Shows::All));
        rows.act(ui, Icon::Hole, "Add one that hides all", Act::AddMask(id, Shows::Nothing));
        let why = (!about.has_selection).then_some("Select something first");
        rows.row(ui, Icon::SelectBox, "Add one from the selection", None, why, Did::Menu(Act::AddMask(id, Shows::Selection)));
        return;
    };
    let has_paint = layer.pixels().is_some();
    if about.is_on_mask && has_paint {
        rows.row(ui, Icon::Brush, "Paint on the layer", None, None, Did::PaintMask(false));
    } else {
        let why = about.is_on_mask.then_some("It is painted on already");
        rows.row(ui, Icon::Brush, "Paint on the mask", None, why, Did::PaintMask(true));
    }
    rows.row(ui, Icon::Eye, "Show the mask alone, or the picture again", None, None, Did::MaskAlone);
    rows.tick(ui, mask.on, "The mask is on", "Off, all of the layer shows", Act::MaskOn(id));
    rows.row(ui, Icon::Select, "Select from the mask", None, None, Did::SelectMask(id));
    ui.separator();
    if has_paint {
        rows.act(ui, Icon::Check, "Apply the mask", Act::ApplyMask(id));
    }
    rows.act(ui, Icon::Delete, "Delete the mask", Act::DeleteMask(id));
}
