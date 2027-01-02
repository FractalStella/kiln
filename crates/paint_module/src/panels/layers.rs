//! The Layers panel: what the current layer is like, all the layers from the top down, and the buttons under them.
use super::drag::{self, Landing, Listed};
use super::layer_menu::{About, Did};
use super::rename::RenameMany;
use super::row::{self, Facts};
use super::settings::Under;
use super::thumbs::Thumbs;
use crate::actions::{ACTIONS, CLIP_LAYER, DUPLICATE_LAYER, GROUP_LAYERS, MERGE_LAYERS, NEW_LAYER, RENAME_LAYER, UNGROUP_LAYERS};
use crate::layer_acts::{Act, Shows, Switch};
use crate::module::{Paint, Sheets};
use egui::{Align, Key, Layout, Modifiers, ScrollArea, Ui, ViewportId, vec2};
use kiln_base::blend::Blend;
use kiln_base::text::count;
use kiln_controls::list::row::range_between;
use kiln_controls::menu::Item;
use kiln_controls::{Button, DropDown, Slider, colour, keyboard};
use kiln_layers::correction::Correction;
use kiln_layers::{Kind, Layer, Layers, Pixel, Place as Beside};
use kiln_look::Icon;
use kiln_look::colours::GROUP_6;
use kiln_look::sizes::{ROW, gap};
use kiln_nodes::board::Place;
use kiln_nodes::id::Id;
use kiln_panels::bar::Strip;
use kiln_window::{Level, Module, Request, Requests};
use kiln_work::board::Thing;

/// How wide the drop-down for the blend mode is; the opacity has the rest of the row.
const MODE: f32 = 128.0;
/// The colour of a layer that is shown in one colour, until the user picks another one.
const TINT: [u8; 3] = [GROUP_6.r(), GROUP_6.g(), GROUP_6.b()];
/// The blend modes as they are listed, those that do alike together: plain, darker, lighter, more contrast, to compare, and by
/// hue, saturation and light.
const MODES: [&[Blend]; 6] = [
    &[Blend::Normal, Blend::Dissolve],
    &[Blend::Darken, Blend::Multiply, Blend::ColourBurn, Blend::LinearBurn, Blend::DarkerColour],
    &[Blend::Lighten, Blend::Screen, Blend::ColourDodge, Blend::Add, Blend::LighterColour],
    &[Blend::Overlay, Blend::SoftLight, Blend::HardLight, Blend::VividLight, Blend::LinearLight, Blend::PinLight, Blend::HardMix],
    &[Blend::Difference, Blend::Exclusion, Blend::Subtract, Blend::Divide],
    &[Blend::Hue, Blend::Saturation, Blend::Colour, Blend::Luminosity],
];

/// What the panel keeps from frame to frame.
#[derive(Default)]
pub(crate) struct LayerList {
    thumbs: Thumbs,
    /// The layer that is dragged, in this window and canvas.
    dragged: Option<(ViewportId, Place, Id)>,
    /// The layer whose name is being typed, and the window in which.
    pub naming: Option<(ViewportId, Place, Id, String)>,
    /// A name is to be typed in the panel of this window, which comes in sight for it.
    pub wants_rename: Option<ViewportId>,
    /// The Layer settings are to come in sight in this window.
    pub wants_settings: Option<ViewportId>,
    /// What is under a correction layer.
    pub under: Under,
    /// The window to rename several, while it is open.
    pub many: Option<RenameMany>,
}

/// What the blend mode is called. A folder that lets its layers through has none.
pub(crate) fn mode_of(layer: &Layer) -> &'static str {
    if layer.passes_through() { "Pass through" } else { layer.blend.label() }
}

impl Paint {
    pub(crate) fn layer_panel(&mut self, ui: &mut Ui, canvas: Place, kiln: &mut Requests) {
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return };
        let before = sheets.layer();
        let inks = self.kit.pixels();
        let (list, mut acts, mut did) = (&mut self.layer_list, vec![], vec![]);
        let window = ui.ctx().viewport_id();
        if list.wants_rename.take_if(|wants| *wants == window).is_some() {
            begin_rename(list, canvas, sheets, window);
        }
        if ui.rect_contains_pointer(ui.max_rect()) {
            self.over_layers = Some(window);
        }
        if [Key::Delete, Key::Backspace].into_iter().any(|key| keyboard::pressed_over(ui, key)) {
            acts.push(Act::Delete);
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::Frame::NONE.inner_margin(gap::S).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(gap::S, gap::S);
            look(ui, sheets, &mut acts);
            switches(ui, sheets, &mut acts, &mut did);
        });
        Strip::bottom("paint_layers").bare().row(ui, |ui| buttons(ui, sheets, &mut acts));
        rows(ui, (canvas, inks), sheets, list, &mut did, kiln);
        let held = ui.input(|i| i.pointer.any_down()).then_some(window);
        let is_other = sheets.layer() != before;
        // What the box does belongs to the layer of before.
        if is_other {
            self.end_open(canvas, kiln);
        }
        for act in acts {
            self.act_on(canvas, act, held, kiln);
        }
        for (id, did) in did {
            self.do_to_layer(canvas, id, did, kiln);
        }
        let is_there = |id: Id| self.canvases.values().any(|sheets| sheets.painting.layers().get(id).is_some());
        self.layer_list.thumbs.keep(is_there);
    }

    /// Makes an end to what is open on a layer, before another one is taken or changed: the box is applied, a filter goes.
    pub(crate) fn end_open(&mut self, canvas: Place, kiln: &mut Requests) {
        if self.boxed_on(canvas) {
            self.apply_box(kiln);
        }
        if self.filters_on(canvas) {
            self.drop_filter(kiln);
        }
    }

    /// Changes the layers of a canvas, and says why when that cannot be. `held` is the window in which a button is down.
    pub(crate) fn act_on(&mut self, canvas: Place, act: Act, held: Option<ViewportId>, kiln: &mut Requests) {
        self.end_open(canvas, kiln);
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return };
        let has_settings = matches!(act, Act::NewCorrection(key) if key != Correction::Invert.key());
        match sheets.act(act, held) {
            Ok(()) if has_settings => self.layer_list.wants_settings = Some(self.ctx.viewport_id()),
            Ok(()) => {}
            Err(why) => kiln.say(Level::Info, why),
        }
    }

    /// Does what was asked for a layer, in its row or in its menu.
    pub(crate) fn do_to_layer(&mut self, canvas: Place, id: Id, did: Did, kiln: &mut Requests) {
        let window = self.ctx.viewport_id();
        let held = self.ctx.input(|i| i.pointer.any_down()).then_some(window);
        // A menu is about the layer under the pointer, which becomes the current one unless it is among those that are picked.
        let Some(sheets) = self.canvases.get(&canvas) else { return };
        let (is_picked, is_current) = (sheets.targets().contains(&id), sheets.layer() == Some(id));
        let takes = match &did {
            Did::Menu(_) | Did::Rename => !is_picked,
            Did::Settings | Did::Run(_) => !is_current,
            Did::PaintMask(_) | Did::MaskAlone => true,
            _ => false,
        };
        if takes {
            self.end_open(canvas, kiln);
        }
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return };
        let was_alone = is_current && sheets.mask_alone && sheets.is_on_mask();
        if takes {
            sheets.take_layer(id);
        }
        match did {
            Did::Act(act) | Did::Menu(act) => self.act_on(canvas, act, held, kiln),
            Did::Rename => self.layer_list.wants_rename = Some(window),
            Did::Settings => self.layer_list.wants_settings = Some(window),
            Did::PaintMask(on) => sheets.paint_on_mask(on),
            Did::MaskAlone => {
                sheets.paint_on_mask(true);
                sheets.mask_alone = !was_alone;
            }
            Did::SelectMask(id) => self.select_mask(canvas, id, kiln),
            Did::Run(action) => self.run(ACTIONS.get(action), Some(canvas), kiln),
            // The list itself sees to these.
            Did::Click(_) | Did::Fold | Did::Named(_) | Did::Go(_) => {}
        }
        self.give_steps(canvas, kiln);
    }

    /// What the menu of the current layer in the bar needs: it is drawn while the canvas is not at hand.
    pub(crate) fn menu_facts(&self, canvas: Option<Place>) -> Option<(Layers, Id, About)> {
        let sheets = self.canvases.get(&canvas?)?;
        let id = sheets.layer()?;
        Some((sheets.painting.layers().clone(), id, sheets.about(id, &sheets.targets(), self.kit.pixels())))
    }

    /// Does what an action asks with the layers of a canvas.
    pub(crate) fn layer_action(&mut self, id: &str, canvas: Place, kiln: &mut Requests) {
        let act = match id {
            NEW_LAYER => Act::New(Beside::Above),
            DUPLICATE_LAYER => Act::Duplicate,
            MERGE_LAYERS => Act::Merge,
            GROUP_LAYERS => Act::Group,
            UNGROUP_LAYERS => Act::Ungroup,
            CLIP_LAYER => Act::Clip,
            RENAME_LAYER => {
                self.layer_list.wants_rename = Some(self.ctx.viewport_id());
                return;
            }
            _ => return,
        };
        self.act_on(canvas, act, None, kiln);
        self.give_steps(canvas, kiln);
    }
}

/// Opens the field in the row of the current layer, or the window for several.
fn begin_rename(list: &mut LayerList, canvas: Place, sheets: &mut Sheets, window: ViewportId) {
    let targets = sheets.targets();
    let layers = sheets.painting.layers();
    if targets.len() > 1 {
        list.many = Some(RenameMany::new(canvas, window, targets.iter().filter_map(|id| layers.get(*id))));
    } else if let Some(layer) = targets.first().and_then(|id| layers.get(*id)) {
        list.naming = Some((window, canvas, layer.id, layer.name.clone()));
        // Its row has to be there.
        let around: Vec<Id> = layers.folders_of(layer.id).map(|folder| folder.id).collect();
        around.iter().for_each(|folder| _ = sheets.folded.remove(folder));
    }
}

/// The blend mode and the opacity of the current layer.
fn look(ui: &mut Ui, sheets: &Sheets, acts: &mut Vec<Act>) {
    let Some(layer) = sheets.layer().and_then(|id| sheets.painting.layers().get(id)) else { return };
    ui.horizontal(|ui| {
        let down = DropDown::new("Blend mode", mode_of(layer)).width(MODE).tip("How this layer mixes with those below it");
        down.show(ui, |ui| {
            let mut blend = layer.blend;
            for (place, modes) in MODES.iter().enumerate() {
                if place > 0 {
                    ui.separator();
                }
                for mode in *modes {
                    if Item::new(mode.label()).choose(ui, &mut blend, *mode).changed() {
                        acts.push(Act::Blend(*mode));
                    }
                }
            }
        });
        let mut percent = layer.opacity * 100.0;
        let slider = Slider::new(&mut percent, 0.0..=100.0, "Opacity").name_inside().unit(" %").decimals(0);
        if slider.tip("How much of this layer shows").show(ui).changed() {
            acts.push(Act::Opacity(percent / 100.0));
        }
    });
}

/// What is on or off in the current layer.
fn switches(ui: &mut Ui, sheets: &Sheets, acts: &mut Vec<Act>, did: &mut Vec<(Id, Did)>) {
    let Some(layer) = sheets.layer().and_then(|id| sheets.painting.layers().get(id)) else { return };
    let keys = ACTIONS.keys(ui.ctx(), CLIP_LAYER);
    let why = match layer.kind {
        Kind::Folder { .. } => "A folder has no paint of its own",
        Kind::Rulers(_) => "Rulers have no paint of their own",
        Kind::Correction(_) => "A correction layer has no paint of its own",
        _ => "",
    };
    ui.horizontal_wrapped(|ui| {
        let mut switch = |ui: &mut Ui, icon: Icon, name: &str, tip: &str, now: bool, what: Switch| {
            let mut on = now;
            let is_clip = what == Switch::Clipped;
            let button = Button::icon(icon, name).tip(tip).switches(&mut on).on_if(is_clip || why.is_empty()).why_off(why);
            if button.keys(if is_clip { keys.as_str() } else { "" }).show(ui).changed() {
                acts.push(Act::Switch(what));
            }
        };
        let about = "It shows only where the layer below has paint";
        switch(ui, Icon::Clip, "Clip to the layer below", about, layer.clipped, Switch::Clipped);
        ui.separator();
        let about = "Paint goes only where there is paint already";
        switch(ui, Icon::Lock, "Lock opacity", about, layer.keep_alpha, Switch::KeepAlpha);
        switch(ui, Icon::Pixels, "Lock pixels", "Nothing can paint on this layer", layer.lock_pixels, Switch::LockPixels);
        let about = "The Move tool leaves this layer where it is";
        switch(ui, Icon::Anchor, "Lock position", about, layer.lock_position, Switch::LockPosition);
        ui.separator();
        let mut on = layer.tint.is_some();
        let tint = Button::icon(Icon::Highlighter, "Show in one colour").tip("The paint keeps its own colours").switches(&mut on);
        if tint.show(ui).changed() {
            acts.push(Act::Tint(on.then_some(TINT)));
        }
        if let Some(mut tint) = layer.tint
            && colour::button(ui, &mut tint, "Colour of the layer").changed()
        {
            acts.push(Act::Tint(Some(tint)));
        }
        ui.separator();
        let (mut is_reference, has_pixels) = (layer.reference, layer.pixels().is_some());
        let button = Button::icon(Icon::OnionSkin, "Reference layer").switches(&mut is_reference);
        let button = button.tip("The fill tool and the wand look at this layer, whichever is painted on");
        if button.on_if(has_pixels).why_off("It has no picture to look at").show(ui).changed() {
            acts.push(Act::Reference(layer.id));
        }
        let about = "How it is filled, what it corrects, and the outline, shadow and glow round it";
        let button = Button::icon(Icon::EffectLayer, "Layer settings").tip(about);
        if button.on_if(layer.rulers().is_none()).why_off("Rulers are changed on the canvas").show(ui).clicked() {
            did.push((layer.id, Did::Settings));
        }
    });
}

/// What is done to the layers that are picked, with the bin at the right end.
fn buttons(ui: &mut Ui, sheets: &Sheets, acts: &mut Vec<Act>) {
    let (layers, ctx) = (sheets.painting.layers(), ui.ctx().clone());
    let targets = sheets.targets();
    ui.spacing_mut().item_spacing.x = gap::XS;
    ui.add_space(gap::S);
    let mut add = |ui: &mut Ui, button: Button, act: Act| {
        if button.show(ui).clicked() {
            acts.push(act);
        }
    };
    add(ui, ACTIONS.as_button(&ctx, NEW_LAYER), Act::New(Beside::Above));
    add(ui, Button::icon(Icon::Folder, "New folder"), Act::Folder);
    add(ui, ACTIONS.as_button(&ctx, DUPLICATE_LAYER), Act::Duplicate);
    mask_button(ui, sheets, &mut add);
    let why = sheets.merge_why_not();
    add(ui, ACTIONS.as_button(&ctx, MERGE_LAYERS).on_if(why.is_none()).why_off(why.unwrap_or_default()), Act::Merge);
    let can = |up: bool| sheets.layer().is_some_and(|id| layers.can_shift(id, up));
    add(ui, Button::icon(Icon::Up, "Move up").on_if(can(true)).why_off("It is at the top already"), Act::Up);
    add(ui, Button::icon(Icon::Down, "Move down").on_if(can(false)).why_off("It is at the bottom already"), Act::Down);
    if let Some(removed) = sheets.painting.removed() {
        let names: Vec<&str> = removed.layers().map(|layer| layer.name.as_str()).collect();
        let what = if let [name] = names[..] { name.to_string() } else { count(names.len(), "layer") };
        add(ui, Button::icon(Icon::Reset, format!("Bring back {what}")).tip("Also when undo has forgotten it"), Act::BringBack);
    }
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.add_space(gap::S);
        let name = if targets.len() > 1 { format!("Delete {}", count(targets.len(), "layer")) } else { "Delete".into() };
        let button = Button::icon(Icon::Delete, name).removes().keys("Delete").on_if(layers.can_remove(&targets));
        add(ui, button.why_off("A canvas has at least one layer"), Act::Delete);
    });
}

/// Gives the current layer a mask.
fn mask_button(ui: &mut Ui, sheets: &Sheets, add: &mut impl FnMut(&mut Ui, Button, Act)) {
    let Some(layer) = sheets.layer().and_then(|id| sheets.painting.layers().get(id)) else { return };
    let why = match (&layer.mask, layer.rulers()) {
        (Some(_), _) => "It has a mask already",
        (_, Some(_)) => "Rulers are in no picture, so a mask hides nothing of them",
        _ => "",
    };
    let shows = match sheets.painting.selection() {
        _ if ui.input(|i| i.modifiers.alt) => Shows::Nothing,
        Some(_) => Shows::Selection,
        None => Shows::All,
    };
    let tip = "It hides parts of the layer and keeps them. It shows what is selected, or all when nothing is. Alt-click hides all";
    add(ui, Button::icon(Icon::Mask, "Add a mask").tip(tip).on_if(why.is_empty()).why_off(why), Act::AddMask(layer.id, shows));
}

/// The layers from the top down.
fn rows(
    ui: &mut Ui,
    (canvas, inks): (Place, [Pixel; 2]),
    sheets: &mut Sheets,
    list: &mut LayerList,
    asked: &mut Vec<(Id, Did)>,
    kiln: &mut Requests,
) {
    let window = ui.ctx().viewport_id();
    let (current, targets) = (sheets.layer(), sheets.targets());
    sheets.picked.retain(|id| sheets.painting.layers().get(*id).is_some());
    // What a click changes, after all of them were drawn.
    let mut clicked: Option<(Id, Modifiers)> = None;
    let mut folds = None;
    let mut landed = None;
    let layers = sheets.painting.layers();
    let is_out_of_sight = |layer: &Layer| layers.folders_of(layer.id).any(|folder| sheets.folded.contains(&folder.id));
    let listed: Vec<&Layer> = layers.list().iter().rev().filter(|layer| !is_out_of_sight(layer)).collect();
    list.naming.take_if(|(own, place, id, _)| (*own, *place) == (window, canvas) && !listed.iter().any(|layer| layer.id == *id));
    ScrollArea::vertical().id_salt("paint_layers").auto_shrink([false, false]).min_scrolled_height(ROW).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut places = Vec::with_capacity(listed.len());
        for layer in &listed {
            let id = layer.id;
            let facts = Facts {
                layers,
                layer,
                is_current: current == Some(id),
                is_picked: targets.len() > 1 && targets.contains(&id),
                about: sheets.about(id, &targets, inks),
                is_folded: sheets.folded.contains(&id),
                refuses: sheets.refuses(id),
                source: layer.from.as_ref().map(|from| kiln.name(from.place)),
            };
            let naming =
                list.naming.as_mut().filter(|(own, place, of, _)| (*own, *place, *of) == (window, canvas, id)).map(|(.., words)| words);
            let shown = row::show(ui, &facts, &mut list.thumbs, naming);
            places.push(Listed { id, rect: shown.row.rect, level: shown.row.rect.left() + row::level(&facts) });
            if shown.row.drag_started() {
                list.dragged = Some((window, canvas, id));
            }
            for did in shown.did {
                match did {
                    Did::Click(keys) => clicked = Some((id, keys)),
                    Did::Fold => folds = Some(id),
                    Did::Go(place) => kiln.ask(Request::Go(Thing::Item(place))),
                    Did::Named(name) => {
                        list.naming = None;
                        if name != layer.name {
                            asked.push((id, Did::Act(Act::Rename([(id, name)].into()))));
                        }
                    }
                    other => asked.push((id, other)),
                }
            }
        }
        row::clips(ui, layers, &places);
        if let Some((_, _, id)) = list.dragged.filter(|(own, place, _)| (*own, *place) == (window, canvas)) {
            let dragged = layers.outermost(&if targets.contains(&id) { targets.clone() } else { vec![id] });
            let mut held = true;
            let is_folded = |id: Id| sheets.folded.contains(&id);
            landed = drag::drop(ui, layers, &places, &dragged, is_folded, &mut held).map(|landing| (dragged, landing));
            if !held {
                list.dragged = None;
            }
        }
    });
    if let Some((dragged, Landing { to, place })) = landed {
        asked.push((to, Did::Act(Act::Move(dragged, place, to))));
    }
    let order: Vec<Id> = listed.iter().map(|layer| layer.id).collect();
    if let Some((id, keys)) = clicked {
        pick(sheets, id, keys, &order);
    }
    if let Some(id) = folds
        && !sheets.folded.remove(&id)
    {
        sheets.folded.insert(id);
    }
}

impl Sheets {
    /// What the menu of a layer needs to know. `targets` are the layers that are picked.
    pub(crate) fn about(&self, id: Id, targets: &[Id], inks: [Pixel; 2]) -> About {
        About {
            picked: if targets.contains(&id) { targets.len() } else { 1 },
            is_on_mask: self.layer() == Some(id) && self.is_on_mask(),
            has_selection: self.painting.selection().is_some(),
            inks,
        }
    }
}

/// A click takes a layer, with Ctrl it adds one to those that are picked, and with Shift all up to it.
fn pick(sheets: &mut Sheets, id: Id, keys: Modifiers, order: &[Id]) {
    let current = sheets.layer();
    if keys.shift {
        sheets.picked = range_between(order, current.unwrap_or(id), id).into_iter().collect();
    } else if keys.command {
        if sheets.picked.is_empty() {
            sheets.picked.extend(current);
        }
        if !sheets.picked.remove(&id) {
            sheets.picked.insert(id);
        }
    } else {
        sheets.take_layer(id);
    }
}
