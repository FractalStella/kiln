//! The panels of the Sculpt area: how the brush works, and the detail levels with the sculpt layers.
use super::super::docks::note;
use super::{Does, Feel, Kind, Modelling, NO_MESH, Pull, RADII, keys, rebuild::REBUILDING};
use crate::{
    gfx::gfx3d::{
        mesh::{
            levels::{Layer, Levels, MOST_FACES},
            remesh::LEAST_FACES,
        },
        transform::PropShape,
    },
    theme::{self, kit},
    ui::{
        menu,
        tree_list::{Part, Row},
    },
};
use eframe::egui;

/// How much stronger than it was sculpted a layer can be made, in percent.
const MOST_AMOUNT: f32 = 200.0;
/// How far from the surface a plane can lie, and how far apart dabs, in percent of the radius.
const OFFSETS: std::ops::RangeInclusive<f32> = -50.0..=50.0;
const SPACINGS: std::ops::RangeInclusive<f32> = 2.0..=100.0;

/// What is asked of a layer in the list.
enum Ask {
    Pick(usize),
    Show(usize),
    Join(usize),
    Delete(usize),
    Name(usize, String),
}

/// A share, shown in percent.
fn percent(ui: &mut egui::Ui, label: &str, help: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) {
    let mut shown = *value * 100.0;
    let was = shown;
    kit::slider_row(ui, label, help, false, theme::slider(&mut shown, range).max_decimals(0).suffix(" %"));
    if shown != was {
        *value = shown / 100.0;
    }
}
fn tick(ui: &mut egui::Ui, label: &str, help: &str, on: &mut bool) {
    kit::prop_row(ui, label, help, |ui| theme::named(ui.add(kit::Checkbox::without_text(on)), label));
}
fn scrolled(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, add);
}

impl Modelling {
    pub(in super::super) fn sculpt_brush_panel(&mut self, ui: &mut egui::Ui) {
        scrolled(ui, |ui| {
            let s = &mut self.sculpt;
            let (does, mut feel) = (s.does, s.feel());
            kit::Fold::new(does.label()).id_salt("modelling_brush").default_open(true).show(ui, |ui| {
                theme::enabled_group(ui, does.why_no_size().is_none(), does.why_no_size().unwrap_or_default(), |ui| {
                    let field = theme::slider(&mut s.radius, RADII).logarithmic(true).max_decimals(0).suffix(" px");
                    kit::slider_row(ui, "Radius", "On the screen: come closer for finer detail", false, field);
                });
                let is_dab = matches!(does, Does::Dab(_));
                let why_no_strength = does.why_no_strength();
                theme::enabled_group(ui, why_no_strength.is_none(), why_no_strength.unwrap_or_default(), |ui| {
                    percent(ui, "Strength", "How much one dab does", &mut feel.strength, 0.0..=100.0);
                });
                let is_pushing = why_no_strength.is_none() && !matches!(does, Does::Dab(Kind::Smooth | Kind::Mask));
                theme::enabled_group(ui, is_pushing, "This brush has nothing to smooth after it", |ui| {
                    percent(ui, "Auto smooth", "Evens out what the brush leaves behind", &mut feel.smooths, 0.0..=100.0);
                });
                theme::enabled_group(ui, does.has_plane(), "For the brushes that work to a level, such as Clay", |ui| {
                    percent(ui, "Plane offset", "How far above the surface the level lies, of the radius", &mut feel.offset, OFFSETS);
                });
                theme::enabled_group(ui, does.turns_round(), "This brush has one way to work", |ui| {
                    kit::prop_row(ui, "Direction", "Ctrl turns it round while you draw", |ui| {
                        let does_paint = matches!(does, Does::Dab(Kind::Mask | Kind::FaceSet));
                        let (adds, takes) = if does_paint { ("Paints", "Erases") } else { ("Builds up", "Takes away") };
                        let ways = [(false, "Add", adds), (true, "Carve", takes)];
                        kit::segmented(ui, &mut feel.carves, &ways);
                    });
                });
                theme::enabled_group(ui, is_dab, "It does not work dab by dab", |ui| {
                    percent(ui, "Spacing", "From one dab to the next, of the radius", &mut feel.spacing, SPACINGS);
                });
                let is_fixed = matches!(
                    does,
                    Does::Trim | Does::Dab(Kind::Strips | Kind::Sharp | Kind::FaceSet) | Does::Pull(Pull::Elastic | Pull::Pose)
                );
                theme::enabled_group(ui, !is_fixed, "The falloff of this brush is part of what it is", |ui| {
                    kit::prop_row(ui, "Falloff", "How it fades to its edge", |ui| {
                        let name = PropShape::ALL.iter().find(|(shape, _)| *shape == feel.falloff).map_or("", |(_, name)| name);
                        menu::field(ui, name, |ui| {
                            for (shape, name) in PropShape::ALL {
                                menu::value(ui, &mut feel.falloff, shape, name);
                            }
                        });
                    });
                });
                if feel != s.feel() {
                    s.feels.insert(does, feel);
                }
                if theme::btn(ui, "Reset this brush").clicked() {
                    s.feels.insert(does, Feel::of(does));
                }
            });
            kit::Fold::new("Every brush").default_open(true).show(ui, |ui| {
                tick(ui, "Pen sizes", "The pressure at the start of a stroke makes the ring smaller or wider", &mut s.pen_sizes);
                tick(ui, "Pen strengthens", "Pressing harder does more", &mut s.pen_strengthens);
                tick(ui, "Front faces", "Leaves what faces away alone, as the back of a thin wall", &mut s.front_only);
                tick(ui, "Hold edges", "Points at an open edge stay where they are", &mut s.holds_edges);
            });
        });
    }

    pub(in super::super) fn detail_panel(&mut self, ui: &mut egui::Ui) {
        scrolled(ui, |ui| {
            let Some((_, mesh)) = self.sculpted() else { return theme::empty_note(ui, "mesh", NO_MESH, "") };
            let Some(body) = self.work.doc().body(mesh) else { return };
            let levels = body.listed_levels().cloned().unwrap_or_else(|| Levels::new(&body.mesh));
            let why_no_bake = self.sheets_to_bake().err();
            let mut run = None;
            kit::Fold::new("Levels").default_open(true).show(ui, |ui| {
                let (mut level, top) = (levels.level(), levels.top());
                theme::enabled_group(ui, top > 0, "There is only the simple mesh: add a level", |ui| {
                    let help = "The one you sculpt: 0 is the simple mesh, each next one has four times the faces";
                    kit::slider_row(ui, "Level", help, false, theme::slider(&mut level, 0..=top.max(1)).suffix(format!(" of {top}")));
                });
                kit::prop_row(ui, "Faces", "At this level, and at the finest", |ui| {
                    ui.label(format!("{} of {}", levels.faces(levels.level()), levels.faces(top)));
                });
                ui.horizontal_wrapped(|ui| {
                    for (id, tip, why) in [
                        ("add_level", "Four times the faces, for finer detail", levels.why_no_level()),
                        ("drop_levels", "Those finer than the one that shows", levels.why_no_drop()),
                        ("reshape", "Moves the simple mesh, which the game gets, to the form you sculpted", levels.why_no_reshape()),
                    ] {
                        let button = theme::btn_if(ui, why.is_none(), keys::label(&keys::SCULPT, id));
                        let button = button.on_hover_text(keys::SCULPT.tip(tip, id));
                        if button.on_disabled_hover_text(why.unwrap_or_default()).clicked() {
                            run = Some(id);
                        }
                    }
                });
                if level != levels.level() {
                    self.change_levels("Show a detail level", |levels, mesh| levels.show(mesh, level));
                }
            });
            kit::Fold::new("Faces under the brush").default_open(true).show(ui, |ui| {
                let why = self.why_not_grow();
                theme::enabled_group(ui, why.is_none(), why.unwrap_or_default(), |ui| {
                    tick(ui, "Add faces", "Splits long edges where a brush touches the mesh", &mut self.sculpt.grows);
                    theme::enabled_group(ui, self.sculpt.grows, "Turn on Add faces", |ui| {
                        kit::prop_row(ui, "Longest edge", "Shorter gives finer detail, and more faces", |ui| {
                            ui.add(theme::drag_value(&mut self.sculpt.finest).speed(0.001).range(0.001..=5.0).suffix(" m"));
                        });
                    });
                });
            });
            kit::Fold::new("Even faces").default_open(true).show(ui, |ui| {
                let rebuild = &mut self.sculpt.rebuild;
                let help = "About how many the rebuilt mesh gets. Few for the game, many to sculpt on";
                kit::prop_row(ui, "Faces", help, |ui| {
                    ui.add(theme::drag_value(&mut rebuild.faces).speed(50.0).range(LEAST_FACES..=MOST_FACES));
                });
                let help = "Adds levels until they hold what is sculpted, so that it can be baked on a light mesh";
                tick(ui, "Keep detail", help, &mut rebuild.keeps_detail);
                let is_busy = rebuild.is_going();
                theme::enabled_group(ui, !is_busy, "It is being rebuilt", |ui| {
                    let tip = "One skin of even squares, also where parts run into each other. The sculpt layers become part of the \
                               form, and it needs unwrapping again";
                    if theme::btn(ui, keys::label(&keys::SCULPT, "remesh")).on_hover_text(keys::SCULPT.tip(tip, "remesh")).clicked() {
                        run = Some("remesh");
                    }
                });
                if is_busy {
                    note(ui, REBUILDING);
                }
            });
            kit::Fold::new("Bumps for the game").default_open(true).show(ui, |ui| {
                if let Some(share) = self.sculpt.baked() {
                    ui.add(theme::look::progress(share));
                    if theme::btn(ui, "Stop baking").clicked() {
                        self.sculpt.stop_baking();
                    }
                } else {
                    theme::enabled_group(ui, why_no_bake.is_none(), why_no_bake.unwrap_or_default(), |ui| {
                        let tip = "The game gets the simple mesh. This draws the sculpted detail on its sheet, as bumps in the light";
                        let button = theme::btn(ui, keys::label(&keys::SCULPT, "bake_bumps"));
                        if button.on_hover_text(keys::SCULPT.tip(tip, "bake_bumps")).clicked() {
                            run = Some("bake_bumps");
                        }
                    });
                }
            });
            kit::Fold::new("Sculpt layers").default_open(true).show(ui, |ui| self.sculpt_layers(ui, &levels, &mut run));
            if let Some(id) = run {
                self.run_named(id);
            }
        });
    }
    /// The layers, the last one on top, with the strength of the current one.
    fn sculpt_layers(&mut self, ui: &mut egui::Ui, levels: &Levels, run: &mut Option<&'static str>) {
        let active = levels.active();
        let mut amount = levels.layers()[active].amount;
        let was = amount;
        theme::enabled_group(ui, active > 0, "The form itself is always whole: pick a layer over it", |ui| {
            percent(ui, "Layer strength", "Over 100 % exaggerates what is sculpted on it", &mut amount, 0.0..=MOST_AMOUNT);
        });
        if amount != was
            && let Some((_, mesh)) = self.sculpted()
        {
            let mut refused = None;
            self.change_field("Change a sculpt layer", |state| {
                if let Some(body) = state.doc.body_mut(mesh) {
                    refused = body.change_levels(|levels, mesh| levels.change_layer(mesh, active, |l| l.amount = amount)).err();
                }
            });
            self.refused = refused.or(self.refused);
        }
        let mut ask = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (k, layer) in levels.layers().iter().enumerate().rev() {
                ask = self.sculpt_layer(ui, k, layer, k == active).or(ask.take());
            }
        });
        ui.horizontal(|ui| {
            if theme::icon_btn(ui, "plus", &keys::SCULPT.tip("New sculpt layer", "add_sculpt_layer")).clicked() {
                *run = Some("add_sculpt_layer");
            }
            let is_over = active > 0;
            let tip = |words: &str| if is_over { words.to_owned() } else { format!("{words}: not the form itself") };
            if theme::icon_btn_if(ui, is_over, "merge", &tip("Join with the layer under it")).clicked() {
                ask = Some(Ask::Join(active));
            }
            if theme::icon_btn_if(ui, is_over, "delete", &tip("Delete this sculpt layer")).clicked() {
                ask = Some(Ask::Delete(active));
            }
        });
        match ask {
            None => {}
            Some(Ask::Pick(k)) => self.change_levels("Pick a sculpt layer", |l, mesh| l.pick_layer(mesh, k).map(|()| mesh.clone())),
            Some(Ask::Show(k)) => {
                self.change_levels("Show or hide a sculpt layer", |l, mesh| l.change_layer(mesh, k, |l| l.is_shown ^= true));
            }
            Some(Ask::Join(k)) => self.change_levels("Join sculpt layers", |l, mesh| l.join_down(mesh, k)),
            Some(Ask::Delete(k)) => self.change_levels("Delete a sculpt layer", |l, mesh| l.delete_layer(mesh, k)),
            Some(Ask::Name(k, name)) => {
                self.change_levels("Rename a sculpt layer", |l, mesh| l.change_layer(mesh, k, |l| l.name = name));
            }
        }
    }
    fn sculpt_layer(&mut self, ui: &mut egui::Ui, k: usize, layer: &Layer, is_active: bool) -> Option<Ask> {
        let mut ask = None;
        let mut renaming = self.sculpt.renaming.take_if(|(at, ..)| *at == k);
        let (mut done, mut kept) = (false, false);
        let row = Row::new(egui::Id::unique(("modelling_sculpt_layer", k)), &layer.name)
            .selected(is_active)
            .ink(if layer.is_shown { theme::TEXT } else { theme::TEXT_MUTED })
            .eye_right()
            .renaming(renaming.is_some())
            .show(ui, |ui, part| match part {
                // The form itself always shows.
                Part::Eye if k > 0 => {
                    if theme::eye_toggle(ui, layer.is_shown, "Show or hide it").clicked() {
                        ask = Some(Ask::Show(k));
                    }
                }
                Part::Name => {
                    if let Some((_, name, had)) = &mut renaming {
                        (done, kept) = super::super::docks::name_field(ui, name, had);
                    }
                }
                Part::Marks if k > 0 => note(ui, &format!("{:.0} %", layer.amount * 100.0)),
                _ => {}
            });
        if row.row.double_clicked() && k > 0 {
            self.sculpt.renaming = Some((k, layer.name.clone(), false));
        } else if row.row.clicked() && !is_active {
            ask = Some(Ask::Pick(k));
        }
        match renaming {
            Some((_, name, _)) if kept && !name.trim().is_empty() => ask = Some(Ask::Name(k, name.trim().to_owned())),
            Some(typed) if !done => self.sculpt.renaming = Some(typed),
            _ => {}
        }
        ask
    }
}
