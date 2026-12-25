//! The brush settings panel, the same wherever a brush is edited: a search and the count of changed settings on top, a
//! column of icons that lead to the groups, and the groups, which fold. Everyday settings and what the pen changes are
//! open, the rest is folded. The place that shows it says what is its own through `Host`.

use super::{angle_jitter, dynamic, gated, input_names, needs, other_engine, row, with_pen_room};
use crate::gfx::brush::model::Brush;
use crate::gfx::brush::samples;
use crate::gfx::brush::settings::{K, Key, S, TABLE, Vals, find, key};
use crate::theme::kit::{ComboBox, Fold, PropRow, TextEdit, selectable_value, switch};
use crate::theme::{self, size};
use eframe::egui::{self, vec2};

/// What the place that shows the panel decides.
pub trait Host {
    /// Its name, which keeps its file pickers and its open lists apart from another panel's.
    fn owner(&self) -> &'static str;
    /// Whether the brush uses setting `id` here (an eraser lays no colour).
    fn shows(&self, _id: Key) -> bool {
        true
    }
    /// More for the tooltip of `id`, such as the keys that change it here.
    fn hint(&self, _id: Key) -> Option<String> {
        None
    }
    /// Whether the table sections `secs` keep their values when another brush is picked; None where that has no meaning.
    fn locked(&self, _secs: &[&str]) -> Option<bool> {
        None
    }
    fn lock(&mut self, _secs: &[&str], _on: bool) {}
    /// Whether the group `group`, folded elsewhere, starts open here.
    fn opens(&self, _group: &str) -> bool {
        false
    }
    /// Rows of its own at the end of the group `group`.
    fn after(&mut self, _ui: &mut egui::Ui, _group: &str) {}
}

/// What the panel remembers between frames.
#[derive(Clone)]
pub struct State {
    search: String,
    only_changed: bool,
    /// The dynamic shown under `PEN`.
    follows: Key,
    /// The group to open and scroll to.
    to: Option<&'static str>,
    /// The tip's picture, with what of the brush it was made of.
    tip: Option<(String, egui::TextureHandle)>,
}

impl Default for State {
    fn default() -> Self {
        State { search: String::new(), only_changed: false, follows: key::SIZE_DYN, to: None, tip: None }
    }
}

impl State {
    /// Unfolds the group `group` and scrolls to it, with every setting shown again.
    pub fn go_to(&mut self, group: &'static str) {
        self.find("");
        self.only_changed = false;
        self.to = Some(group);
    }
    /// Shows only the settings that `text` finds.
    pub fn find(&mut self, text: &str) {
        self.search = text.to_string();
    }
}

/// Settings that stand together in a group; every part but the first has a name and folds.
struct Part {
    name: &'static str,
    keys: &'static [Key],
    /// The table sections its lock keeps, if it has one.
    lock: &'static [&'static str],
    /// What the lock keeps, where that is not simply the part's own rows.
    keeps: &'static str,
}

struct Group {
    name: &'static str,
    icon: &'static str,
    help: &'static str,
    open: bool,
    parts: &'static [Part],
}

const fn part(name: &'static str, keys: &'static [Key], lock: &'static [&'static str]) -> Part {
    Part { name, keys, lock, keeps: "" }
}

/// The everyday lock keeps table sections that reach past the everyday rows, and the stabilizer is not in them.
const EVERYDAY_KEEPS: &str = "stroke, size and opacity settings (not the stabiliser)";

/// The group of what the pen changes: one dynamic at a time, picked from a list.
pub const PEN: &str = "Pen and motion";
/// The group of the brush's texture, where Paint adds its paper.
pub const GRAIN: &str = "Grain";
const SCATTER: &str = "Scatter and spray";
/// The group of the tip, under its picture.
pub const SHAPE: &str = "Size and shape";
/// The tip's picture: the side it is drawn at, in pixels, and shown at.
const TIP_PIXELS: usize = 128;
const TIP_SIDE: f32 = 96.0;

/// Every setting but the dynamics (`PEN` lists those) stands in one group, once.
static GROUPS: [Group; 10] = [
    Group {
        name: "Everyday",
        icon: "brush",
        help: "What changes from drawing to drawing",
        open: true,
        parts: &[Part {
            name: "",
            keys: &[key::SIZE, key::OPACITY, key::FLOW, key::HARDNESS, key::SPACING, key::STABILIZE, key::BLEND],
            lock: &["Brush", "Size & opacity"],
            keeps: EVERYDAY_KEEPS,
        }],
    },
    Group {
        name: PEN,
        icon: "pressure",
        help: "What pressure, tilt, speed and the other pen inputs change",
        open: true,
        parts: &[part("", &[key::FADE_STEPS], &[])],
    },
    Group {
        name: SHAPE,
        icon: "nib",
        help: "The tip's picture, angle and edge",
        open: false,
        parts: &[
            part(
                "",
                &[
                    key::TIP,
                    key::TIP_KIND,
                    key::ROUNDNESS,
                    key::ANGLE,
                    key::ANGLE_LOCK,
                    key::ANGLE_FAN,
                    key::FLIP_X,
                    key::FLIP_Y,
                    key::EDGE_ROUGH,
                    key::SPECKLE,
                    key::SHARPNESS,
                    key::SHARP_SOFTEN,
                    key::TIP_ANIM,
                    key::TIP_MODE,
                    key::TIP_LIGHTNESS,
                    key::TIP_SPIKES,
                    key::TIP_DENSITY,
                    key::TIP_GAUSS,
                ],
                &["Tip shape"],
            ),
            part(
                "Bristles",
                &[
                    key::BRISTLES_ON,
                    key::BRISTLE_COUNT,
                    key::BRISTLE_SIZE,
                    key::BRISTLE_DRY,
                    key::BRISTLE_JIT,
                    key::BRISTLE_PRESS_INK,
                    key::BRISTLE_FADES,
                    key::BRISTLE_GREYS,
                    key::BRISTLE_SOAK,
                    key::BRISTLE_PICKUP,
                ],
                &["Bristles"],
            ),
        ],
    },
    Group {
        name: GRAIN,
        icon: "patterns",
        help: "The texture the stroke breaks up on",
        open: false,
        parts: &[part(
            "",
            &[
                key::GRAIN_ON,
                key::GRAIN,
                key::GRAIN_SCALE,
                key::GRAIN_DEPTH,
                key::GRAIN_BLEND,
                key::GRAIN_MOVING,
                key::GRAIN_TURN,
                key::GRAIN_ROTATION,
                key::GRAIN_INVERT,
                key::GRAIN_BRIGHTNESS,
                key::GRAIN_CONTRAST,
                key::GRAIN_SOFT,
                key::GRAIN_NEUTRAL,
                key::GRAIN_CUTOFF,
                key::GRAIN_CUT_LO,
                key::GRAIN_CUT_HI,
            ],
            &["Grain & texture"],
        )],
    },
    Group {
        name: "Paint mixing",
        icon: "paint",
        help: "How colours mix, and a brush that carries paint",
        open: false,
        parts: &[
            part(
                "",
                &[
                    key::MIXING,
                    key::WET_ON,
                    key::WET_LOAD,
                    key::WET_DRAG,
                    key::WET_DILUTION,
                    key::WET_BLUR,
                    key::WET_CLEAN,
                    key::WET_ALL,
                    key::WET_DRY,
                    key::WET_ENDLESS,
                    key::MIX_ON,
                    key::PAINT_AMOUNT,
                ],
                &[],
            ),
            part("Smudge", &[key::SMEAR, key::SMEAR_COLOUR, key::SMEAR_MODE, key::SMEAR_RADIUS, key::SMEAR_LIGHT], &[]),
            part("Thick and wet paint", &[key::IMPASTO, key::IMPASTO_LIGHT, key::BLEED, key::WET_TIME, key::GRANULATE], &[]),
            part(
                "Watercolour edge",
                &[key::WC_ON, key::WC_RANGE, key::WC_OPACITY, key::WC_DARK, key::WC_BLUR, key::WC_RELEASE],
                &["Edges & effects"],
            ),
        ],
    },
    Group {
        name: SCATTER,
        icon: "scatter",
        help: "Stamps thrown beside the line, and small dabs sprayed around the tip",
        open: false,
        parts: &[
            part("", &[key::SCATTER, key::COUNT, key::COUNT_JITTER], &[]),
            part("Spray", &[key::SPRAY_ON, key::SPRAY_SIZE, key::SPRAY_DENSITY, key::SPRAY_DEV, key::SPRAY_DIR], &["Spray"]),
        ],
    },
    Group {
        name: "Colour changes",
        icon: "sparkle",
        help: "Colour that changes along the stroke",
        open: false,
        parts: &[part(
            "",
            &[key::COLOR_SRC, key::HUE_JIT, key::SAT_JIT, key::BRI_JIT, key::COLOR_PER_TIP, key::DARKEN],
            &["Colour dynamics"],
        )],
    },
    Group {
        name: "Second tip",
        icon: "duplicate",
        help: "A second tip that cuts into the first",
        open: false,
        parts: &[part(
            "",
            &[
                key::DUAL_ON,
                key::DUAL_TIP,
                key::DUAL_BLEND,
                key::DUAL_SIZE,
                key::DUAL_SPACING,
                key::DUAL_SCATTER,
                key::DUAL_BOTH,
                key::DUAL_COUNT,
                key::DUAL_FLIP,
            ],
            &[],
        )],
    },
    Group {
        name: "Stroke",
        icon: "pen",
        help: "What the stroke lays down, its ends and how it is steadied",
        open: false,
        parts: &[
            part(
                "",
                &[
                    key::PAINTS,
                    key::DITHER_PAT,
                    key::DITHER_DENSITY,
                    key::FILTER_KIND,
                    key::FILTER_AMOUNT,
                    key::PAINT_MODE,
                    key::BUILD_UP,
                    key::AIRBRUSH_RATE,
                    key::SPACING_ISO,
                    key::SPACING_AUTO,
                ],
                &[],
            ),
            part("Stabiliser", &[key::STAB_MODE, key::STAB_RADIUS, key::STAB_MASS, key::STAB_DRAG], &[]),
            part("Thin ends", &[key::TAPER_START, key::TAPER_END, key::TAPER_SIZE, key::TAPER_OPACITY], &[]),
        ],
    },
    Group {
        name: "Engine",
        icon: "effect",
        help: "How the brush lays down paint, or pushes the picture about",
        open: false,
        parts: &[
            part(
                "",
                &[
                    key::ENGINE,
                    key::HATCH_ANGLE,
                    key::HATCH_GAP,
                    key::HATCH_THICK,
                    key::HATCH_CROSS,
                    key::GRID_CELLS,
                    key::GRID_DOT,
                    key::GRID_JITTER,
                    key::GRID_RAND_OP,
                    key::CURVE_WIDTH,
                    key::CURVE_REACH,
                    key::CURVE_HISTORY,
                    key::CURVE_OPACITY,
                    key::NORMAL_SRC,
                    key::NORMAL_FLAT,
                    key::PARTICLE_COUNT,
                    key::PARTICLE_WEIGHT,
                    key::PARTICLE_DX,
                    key::PARTICLE_DY,
                    key::PARTICLE_GRAVITY,
                    key::PARTICLE_ITER,
                    key::PARTICLE_WIDTH,
                    key::SKETCH_REACH,
                    key::SKETCH_DENSITY,
                    key::SKETCH_WIDTH,
                    key::SKETCH_LINE,
                    key::SKETCH_NEAR_MORE,
                    key::SKETCH_NEAR_DARK,
                    key::SKETCH_RAND_COLOUR,
                    key::SKETCH_RAND_OPACITY,
                ],
                &[],
            ),
            part("Deform", &[key::DEFORM, key::DEFORM_AMOUNT], &[]),
        ],
    },
];

/// The column of icons: a button and its scroll bar's gap.
const RAIL_W: f32 = size::ICON_BUTTON + size::GAP_S;
/// The dot of a group with changed settings, on its icon.
const DOT_R: f32 = 2.0;

/// The names of the groups, in order.
pub fn groups() -> impl Iterator<Item = &'static str> {
    GROUPS.iter().map(|g| g.name)
}

fn is_dynamic(s: &S) -> bool {
    matches!(s.k, K::D(..))
}

fn dynamics(host: &dyn Host) -> impl Iterator<Item = &'static S> {
    TABLE.iter().filter(move |s| is_dynamic(s) && host.shows(s.id))
}

impl Group {
    /// Its settings that this place shows, in order.
    fn settings(&self, host: &dyn Host) -> Vec<&'static S> {
        let mut all: Vec<&'static S> = if self.name == PEN { dynamics(host).collect() } else { vec![] };
        all.extend(self.parts.iter().flat_map(|p| p.keys).filter(|k| host.shows(**k)).filter_map(|k| find(*k)));
        all
    }
}

/// Whether setting `s` of the group `group` is one that `state` looks for (its search and the Changed switch).
fn wanted(state: &State, group: &str, s: &S, v: &Vals) -> bool {
    let q = state.search.trim().to_lowercase();
    let found = q.is_empty() || [s.label, s.help, group].iter().any(|t| t.to_lowercase().contains(&q));
    found && (!state.only_changed || v.changed(s))
}

/// The settings of `brush`, filling `ui`: Paint's brush panel and the Brushes module both show this.
pub fn panel(ui: &mut egui::Ui, brush: &mut Brush, state: &mut State, host: &mut dyn Host) {
    top_row(ui, brush, state, host);
    #[cfg(test)]
    eprintln!("DBG {} min {:?} max {:?}", "top", ui.min_rect(), ui.max_rect());
    ui.add_space(size::GAP_S);
    let body_h = ui.available_height();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.allocate_ui_with_layout(vec2(RAIL_W, body_h), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_min_size(vec2(RAIL_W, body_h));
            // Scrolls when a short dock has no room for every icon.
            egui::ScrollArea::vertical().id_salt("brush_groups").auto_shrink([false, false]).show(ui, |ui| rail(ui, brush, state, host));
        });
        #[cfg(test)]
        eprintln!("DBG {} min {:?} max {:?}", "rail", ui.min_rect(), ui.max_rect());
        ui.allocate_ui_with_layout(vec2(ui.available_width(), body_h), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_min_height(body_h);
            // A heading's band runs past the rows to the clip rect: keep it off the icons.
            ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
            let margin = egui::Margin { left: size::INSET as i8, ..egui::Margin::ZERO };
            egui::Frame::NONE.inner_margin(margin).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("brush_settings").auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(size::GAP_M, size::GAP_S);
                    if state.only_changed || !state.search.trim().is_empty() {
                        matches(ui, brush, state, host);
                    } else {
                        #[cfg(test)]
                        eprintln!("DBG {} min {:?} max {:?}", "before list", ui.min_rect(), ui.max_rect());
                        group_list(ui, brush, state, host);
                        #[cfg(test)]
                        eprintln!("DBG {} min {:?} max {:?}", "list", ui.min_rect(), ui.max_rect());
                    }
                });
            });
        });
    });
}

/// The search field and the switch that leaves only the changed settings, with how many there are.
fn top_row(ui: &mut egui::Ui, brush: &Brush, state: &mut State, host: &dyn Host) {
    let changed = TABLE.iter().filter(|s| host.shows(s.id) && brush.vals.changed(s)).count();
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            switch(ui, &mut state.only_changed, &format!("Changed ({changed})"), "Only the settings that differ from their defaults");
            ui.add(
                TextEdit::search(&mut state.search, "Find a setting")
                    .id(egui::Id::unique(("brush_setting_search", host.owner())))
                    .desired_width(ui.available_width()),
            );
        });
    });
}

/// An icon for each group: a click unfolds it and scrolls to it. A dot marks a group with changed settings.
fn rail(ui: &mut egui::Ui, brush: &Brush, state: &mut State, host: &dyn Host) {
    ui.spacing_mut().item_spacing.y = size::GAP_S;
    for g in &GROUPS {
        let all = g.settings(host);
        if all.is_empty() {
            continue;
        }
        let r = theme::icon_btn(ui, g.icon, &format!("{}: {}", g.name, g.help));
        if all.iter().any(|s| brush.vals.changed(s)) {
            ui.painter().circle_filled(r.rect.right_top() + vec2(-DOT_R, 2.0 * DOT_R), DOT_R, theme::TEXT);
        }
        if r.clicked() {
            state.go_to(g.name);
        }
    }
}

/// The groups, each under its fold.
fn group_list(ui: &mut egui::Ui, brush: &mut Brush, state: &mut State, host: &mut dyn Host) {
    let to = state.to.take();
    for g in &GROUPS {
        if g.settings(host).is_empty() {
            continue;
        }
        let wanted = to == Some(g.name);
        let fold =
            Fold::new(g.name).default_open(g.open || host.opens(g.name)).unfold(wanted).help(g.help).icon(g.icon, theme::TEXT_SECONDARY);
        let head = fold.show(ui, |ui| group_rows(ui, g, brush, state, host)).header_response;
        if wanted {
            head.scroll_to_me(Some(egui::Align::TOP));
        }
    }
}

fn group_rows(ui: &mut egui::Ui, g: &Group, brush: &mut Brush, state: &mut State, host: &mut dyn Host) {
    if g.name == PEN {
        pen_rows(ui, brush, state, host);
    }
    if g.name == SHAPE {
        tip_picture(ui, brush, state);
    }
    for p in g.parts {
        // An engine's own settings show while it is the brush's engine; the search finds them all.
        let rows: Vec<&'static S> =
            p.keys.iter().filter(|k| host.shows(**k) && !other_engine(&brush.vals, **k)).filter_map(|k| find(*k)).collect();
        if rows.is_empty() {
            continue;
        }
        if p.name.is_empty() {
            part_rows(ui, g, p, &rows, brush, state, host);
        } else {
            Fold::new(p.name).plain().show(ui, |ui| part_rows(ui, g, p, &rows, brush, state, host));
        }
    }
    host.after(ui, g.name);
}

fn part_rows(ui: &mut egui::Ui, g: &Group, p: &Part, rows: &[&'static S], brush: &mut Brush, state: &mut State, host: &mut dyn Host) {
    for s in rows {
        setting(ui, brush, s, state, host);
    }
    if g.name == SCATTER && p.name.is_empty() {
        angle_jitter(ui, &mut brush.vals);
    }
    if p.lock.is_empty() {
        return;
    }
    let Some(mut on) = host.locked(p.lock) else { return };
    let what = match (p.keeps, p.name) {
        ("", "") => format!("{} settings", g.name.to_lowercase()),
        ("", name) => format!("{} settings", name.to_lowercase()),
        (keeps, _) => keeps.to_string(),
    };
    let tip = format!("Keep the {what} when another brush is picked");
    if theme::icon_toggle(ui, &mut on, "anchor", &tip).changed() {
        host.lock(p.lock, on);
    }
}

/// One setting's row. Its pen button also brings its curve up under `PEN`.
fn setting(ui: &mut egui::Ui, brush: &mut Brush, s: &'static S, state: &mut State, host: &dyn Host) {
    if row(ui, brush, s, host)
        && let Some(id) = super::dynamic_of(s.id)
    {
        state.follows = id;
    }
}

/// One stamp of the tip as it paints: its shape, roundness, angle and bristles.
fn tip_picture(ui: &mut egui::Ui, brush: &Brush, state: &mut State) {
    let of = samples::key_of(brush);
    if state.tip.as_ref().is_none_or(|(k, _)| *k != of) {
        let m = samples::tip_stamp(brush, TIP_PIXELS);
        let px = super::pictures::inked(&m);
        let t = crate::ui::texture::upload(ui.ctx(), "brush_tip_stamp", [m.w, m.h], &px, egui::TextureOptions::LINEAR);
        state.tip = Some((of, t));
    }
    let Some((_, t)) = &state.tip else { return };
    ui.vertical_centered(|ui| {
        let (r, resp) = ui.allocate_exact_size(vec2(TIP_SIDE, TIP_SIDE), egui::Sense::hover());
        ui.painter().rect_filled(r, size::GAP_S, theme::BACKGROUND);
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter().image(t.id(), r.shrink(size::GAP_S), uv, theme::NO_TINT);
        resp.on_hover_text("One firm stamp of the tip");
    });
}

/// A dynamic's name without the word they all end in.
fn short(s: &S) -> &'static str {
    s.label.strip_suffix(" dynamics").unwrap_or(s.label)
}

/// The setting whose pen inputs are shown, picked from a list that says what each one follows, and those inputs.
fn pen_rows(ui: &mut egui::Ui, brush: &mut Brush, state: &mut State, host: &dyn Host) {
    let all: Vec<&'static S> = dynamics(host).collect();
    let Some(now) = all.iter().find(|s| s.id == state.follows).or(all.first()).copied() else { return };
    let v = &mut brush.vals;
    let mut pick = now.id;
    PropRow::new("Setting").help("What the pen changes: pick a setting, then what it follows").show(ui, |ui| {
        with_pen_room(ui, |ui| {
            ComboBox::from_id_salt((host.owner(), "pen_setting")).truncate().selected_text(short(now)).show_ui(ui, |ui| {
                for s in &all {
                    let src = v.dynm(s.id).src;
                    let name = if src == 0 { short(s).to_string() } else { format!("{}: {}", short(s), input_names(src)) };
                    selectable_value(ui, &mut pick, s.id, name);
                }
            });
        });
    });
    state.follows = pick;
    // The one picked just now shows from the next frame, so a row never draws twice in one.
    gated(ui, needs(v, now.id), |ui| dynamic(ui, v, now, "Follows", host));
}

/// Every setting the search or the Changed switch leaves, under the names of their groups.
fn matches(ui: &mut egui::Ui, brush: &mut Brush, state: &mut State, host: &dyn Host) {
    let mut any = false;
    for g in &GROUPS {
        let rows: Vec<&'static S> = g.settings(host).into_iter().filter(|s| wanted(state, g.name, s, &brush.vals)).collect();
        if rows.is_empty() {
            continue;
        }
        any = true;
        theme::section(ui, g.name);
        for s in rows {
            setting(ui, brush, s, state, host);
        }
    }
    if !any {
        let why = if state.search.trim().is_empty() { "Nothing changed yet" } else { "No setting matches" };
        ui.label(egui::RichText::new(why).color(theme::TEXT_MUTED));
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/brush/editor/panel/tests.rs"]
mod tests;
