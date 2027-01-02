//! Filters and corrections on the pixels of a layer: the menu that has them, and the one that is open. It shows on the canvas while
//! its settings are changed, and waits for Apply.
use crate::actions::{ACTIONS, FIFTEEN_BITS, SNAP_TO_PALETTE, filter_kind};
use crate::correction_form::{Tones, tones_of};
use crate::module::{Paint, Sheets};
use crate::setting_form;
use egui::{Context, RichText, ScrollArea, Ui, Vec2, ViewportId};
use kiln_base::correct::Map;
use kiln_controls::Button;
use kiln_controls::menu::Item;
use kiln_controls::message::empty_note;
use kiln_controls::section;
use kiln_filters::{Filter, Picture};
use kiln_layers::few::FewColours;
use kiln_layers::{Area, Edit, Pixels};
use kiln_look::Icon;
use kiln_look::colours::TEXT_MUTED;
use kiln_look::sizes::{gap, text};
use kiln_nodes::board::{Node, Place};
use kiln_nodes::kind::Kind;
use kiln_paint::{Job, On};
use kiln_paint_nodes::{correction_of, effect, filter_of};
use kiln_panels::bar::Pending;
use kiln_window::{Level, Requests};
use serde_json::{Map as Object, Value};
use std::collections::HashMap;

/// The corrections, and then the groups of filters, each with what it is called.
const CORRECTIONS: &[&str] = &[
    "filter_levels",
    "filter_curves",
    "filter_hue",
    "filter_hue_mix",
    "filter_balance",
    "filter_split_tone",
    "filter_gradient_map",
    "filter_threshold",
];
const GROUPS: [(Icon, &str, &[&str]); 5] = [
    (Icon::Fog, "Blur", &["filter_blur", "filter_lens_blur", "filter_motion_blur", "filter_radial_blur", "filter_oil_paint"]),
    (Icon::PenNib, "Sharpen and noise", &["filter_sharpen", "filter_high_pass", "filter_noise", "filter_despeckle"]),
    (
        Icon::Sparkle,
        "Stylise",
        &[
            "filter_pixelate",
            "filter_emboss",
            "filter_find_edges",
            "filter_glow",
            "filter_light_rays",
            "filter_stars",
            "filter_vignette",
            "filter_colour_fringe",
            "filter_lens_bend",
            "filter_halftone",
        ],
    ),
    (
        Icon::PaintDots,
        "Colours",
        &["filter_few_colours", "filter_dither", "filter_posterize", "filter_invert", FIFTEEN_BITS, SNAP_TO_PALETTE],
    ),
    (Icon::Patterns, "Tile", &["filter_offset", "filter_seamless"]),
];

/// Those that move pixels across the whole picture, and so never work on what is selected alone.
const ON_ALL: [&str; 7] = ["offset", "seamless", "radial_blur", "light_rays", "lens_bend", "vignette", "colour_fringe"];
/// Filters so quick that they follow a slider while it is dragged. All others wait until it is let go.
const QUICK: [&str; 6] = ["noise", "pixelate", "vignette", "colour_fringe", "dither", "offset"];
/// These open without a change each time: what suited the last picture does not suit the next one. The others remember.
const FRESH: [&str; 5] = ["levels", "curves", "hue", "hue_mix", "balance"];
/// What has no settings is done at once.
const AT_ONCE: [&str; 1] = ["invert"];

/// What one of them does, as it is set.
enum Does {
    Filter(Filter),
    Colours(Map),
}

impl Does {
    fn of(kind: &'static Kind, node: &Node, seed: u32) -> Option<Does> {
        let filter = || filter_of(kind, node, seed).map(Does::Filter);
        correction_of(kind, node).map(|correction| Does::Colours(correction.map())).or_else(filter)
    }

    fn run(&self, pixels: &mut Pixels, area: Area) {
        match self {
            Does::Colours(map) => pixels.map_in(area, |[r, g, b, a]| {
                let [r, g, b] = if a == 0 { [r, g, b] } else { map.at([r, g, b]) };
                [r, g, b, a]
            }),
            Does::Filter(filter) => {
                // It looks past the edge of what is selected.
                let wide = area.grown(filter.reach()).meet(&pixels.area());
                let mut picture =
                    Picture { size: [wide.w as usize, wide.h as usize], pixels: pixels.read(wide), at: [wide.x, wide.y], whole: None };
                filter.run(&mut picture);
                pixels.write(wide, &picture.pixels);
            }
        }
    }
}

/// The filter that is open on a layer.
pub(crate) struct Filtering {
    pub canvas: Place,
    pub window: ViewportId,
    kind: &'static Kind,
    /// Its settings, as on its node.
    node: Node,
    on: On,
    /// Another grain each time that it opens.
    seed: u32,
    previews: bool,
    /// It is on the pixels of the layer now. Not so while the user paints: it begins again on what was painted.
    is_up: bool,
    /// The settings that show: None for the picture as it was. Before the first time there is nothing to compare with.
    shown: Option<Option<Object<String, Value>>>,
    /// Those of the pixels that it changes.
    tones: Option<Box<Tones>>,
    /// Its panel was in sight, so when it is not any more the user closed it.
    has_panel: bool,
}

/// How the filters were set the last time, by their kind.
pub(crate) type LastSettings = HashMap<&'static str, Object<String, Value>>;

impl Paint {
    pub(crate) fn filters_on(&self, canvas: Place) -> bool {
        self.filtering.as_ref().is_some_and(|open| open.canvas == canvas)
    }

    /// Does what an entry of the menu says, or opens its settings. False when the action is none of these.
    pub(crate) fn filter_action(&mut self, action: &str, canvas: Place, kiln: &mut Requests) -> bool {
        let why = match action {
            FIFTEEN_BITS => self.change_colours(canvas, ACTIONS.get(action).name, fifteen_bits),
            SNAP_TO_PALETTE => self.snap_to_palette(canvas),
            _ => match filter_kind(action).and_then(effect) {
                Some(kind) => self.open_filter(canvas, kind, kiln),
                None => return false,
            },
        };
        if let Err(why) = why {
            kiln.say(Level::Info, why);
        }
        self.give_steps(canvas, kiln);
        true
    }

    fn open_filter(&mut self, canvas: Place, kind: &'static Kind, kiln: &mut Requests) -> Result<(), &'static str> {
        // Who picks one after the other is only looking.
        self.cancel_filter();
        self.end_all(kiln);
        let starts = self.filter_starts(kind);
        let (ctx, last) = (self.ctx.clone(), self.last_filters.get(kind.key).cloned());
        let sheets = self.canvases.get_mut(&canvas).ok_or("This canvas is gone")?;
        let on = sheets.to_filter()?;
        let node = Node { settings: last.unwrap_or(starts.settings), ..starts };
        if AT_ONCE.contains(&kind.key) {
            let does = Does::of(kind, &node, 0).ok_or("This Kiln does not know this filter")?;
            let area = sheets.to_change(false);
            return sheets.painting.work(filters(on, kind), |pixels| does.run(pixels, area));
        }
        self.filtering = Some(Filtering {
            canvas,
            window: ctx.viewport_id(),
            kind,
            node,
            on,
            seed: ctx.input(|i| (i.time * 1e6) as u64 as u32),
            previews: true,
            is_up: false,
            shown: None,
            tones: None,
            has_panel: false,
        });
        Ok(())
    }

    /// How a filter is set before anything is changed.
    fn filter_starts(&self, kind: &'static Kind) -> Node {
        let settings = self.node_starts(kind.key).into_iter().map(|(key, value)| (key.to_string(), value)).collect();
        Node { kind: kind.key.into(), settings, ..Node::default() }
    }

    /// Changes each colour of the layer, or of what is selected, by itself.
    fn change_colours(
        &mut self,
        canvas: Place,
        name: &'static str,
        change: impl Fn([u8; 3]) -> [u8; 3] + Sync,
    ) -> Result<(), &'static str> {
        let sheets = self.canvases.get_mut(&canvas).ok_or("This canvas is gone")?;
        let (on, area) = (sheets.to_filter()?, sheets.to_change(false));
        sheets.painting.work(Job { edit: Edit::Filter, ..Job::new(on, name) }, |pixels| {
            pixels.map_in(area, |[r, g, b, a]| {
                let [r, g, b] = if a == 0 { [r, g, b] } else { change([r, g, b]) };
                [r, g, b, a]
            });
        })
    }

    /// Every colour goes to the nearest one of the palette of the drawing. When nothing would change, it says why.
    fn snap_to_palette(&mut self, canvas: Place) -> Result<(), &'static str> {
        let sheets = self.canvases.get(&canvas).ok_or("This canvas is gone")?;
        let on = sheets.to_filter()?;
        let palette = self.drawings.get(&canvas.document).and_then(|rest| FewColours::new(&rest.drawing.palette, None));
        let palette = palette.ok_or("The palette is empty: add colours to it first")?;
        let area = sheets.to_change(false);
        let is_in = |[x, y]: [i32; 2]| sheets.painting.selection().is_none_or(|selection| selection.cover([x, y]) > 0);
        let pixels = sheets.painting.pixels_on(on).ok_or("This layer has no pixels to paint on")?;
        let (mut has_paint, mut changes) = (false, false);
        let rows = pixels.read(area);
        for (n, [r, g, b, a]) in rows.into_iter().enumerate() {
            let at = [area.x + n as i32 % area.w, area.y + n as i32 / area.w];
            if a > 0 && is_in(at) {
                has_paint = true;
                // The palette is searched for each, so the first one that changes is enough.
                if palette.nearest([r, g, b]) != [r, g, b] {
                    changes = true;
                    break;
                }
            }
        }
        match (has_paint, changes) {
            (false, _) => Err("This layer is empty: pick the layer to snap"),
            (_, false) => Err("Every colour here is already in the palette"),
            _ => self.change_colours(canvas, ACTIONS.get(SNAP_TO_PALETTE).name, |colour| palette.nearest(colour)),
        }
    }

    /// Shows the open filter as it is set now. Called once for each picture of its window.
    pub(crate) fn go_on_filtering(&mut self, ctx: &Context, canvas: Option<Place>, kiln: &mut Requests) {
        let Some(open) = self.filtering.as_mut().filter(|open| open.window == ctx.viewport_id()) else { return };
        // Whoever goes into another canvas is done with it, and so is who closed its panel.
        if Some(open.canvas) != canvas {
            return self.drop_filter(kiln);
        }
        let is_held = ctx.input(|i| i.pointer.any_down());
        let Some(sheets) = self.canvases.get_mut(&open.canvas) else { return self.filtering = None };
        if !open.is_up {
            if self.drag.is_some() || sheets.painting.is_drawing() {
                return;
            }
            if let Err(why) = open.begin(sheets) {
                kiln.say(Level::Info, why);
                return self.cancel_filter();
            }
        }
        let waits = is_held && open.kind.family == "filter" && !QUICK.contains(&open.kind.key);
        if !waits {
            open.show(sheets);
        }
    }

    /// Keeps what the open filter made.
    fn apply_filter(&mut self) {
        let Some(mut open) = self.close_filter() else { return };
        let Some(sheets) = self.canvases.get_mut(&open.canvas).filter(|_| open.is_up) else { return };
        open.previews = true;
        open.show(sheets);
        sheets.painting.lift(0.0);
    }

    /// Puts the layer back as it was before the filter was opened.
    pub(crate) fn cancel_filter(&mut self) {
        let Some(open) = self.close_filter() else { return };
        if let Some(sheets) = self.canvases.get_mut(&open.canvas).filter(|_| open.is_up) {
            sheets.painting.cancel();
        }
    }

    /// Something else is done with the layer, so the open filter goes, and says so: what was set may have taken a while.
    pub(crate) fn drop_filter(&mut self, kiln: &mut Requests) {
        if let Some(open) = &self.filtering {
            kiln.say(Level::Info, format!("“{}” was not applied. Apply keeps it", open.kind.name));
        }
        self.cancel_filter();
    }

    fn close_filter(&mut self) -> Option<Filtering> {
        let open = self.filtering.take()?;
        if !FRESH.contains(&open.kind.key) {
            self.last_filters.insert(open.kind.key, open.node.settings.clone());
        }
        self.filter_ended = open.has_panel.then_some(open.window);
        Some(open)
    }

    pub(crate) fn end_filter(&mut self, asked: Pending) {
        match asked {
            Pending::Apply => self.apply_filter(),
            Pending::Cancel => self.cancel_filter(),
        }
    }

    /// Makes room for a tool that paints: the filter is off the layer until the button is let go. Says why when the tool has to wait.
    pub(crate) fn yield_filter(&mut self, canvas: Place, paints: bool) -> Result<(), String> {
        let Some(open) = self.filtering.as_mut().filter(|open| open.canvas == canvas) else { return Ok(()) };
        if !paints {
            return Err(format!("Apply or cancel “{}” first", open.kind.name));
        }
        if std::mem::take(&mut open.is_up)
            && let Some(sheets) = self.canvases.get_mut(&canvas)
        {
            sheets.painting.cancel();
        }
        Ok(())
    }

    /// The icon and the name of the filter that is open in this window, and whether it shows, for the bar.
    pub(crate) fn filter_bar(&mut self, window: ViewportId) -> Option<(Icon, &'static str, &mut bool)> {
        let open = self.filtering.as_mut().filter(|open| open.window == window)?;
        Some((Icon::named(open.kind.icon).unwrap_or(Icon::Filter), open.kind.name, &mut open.previews))
    }

    /// Whether its panel is to be seen in this window. `is_there` says whether it is now.
    pub(crate) fn wants_filter_panel(&mut self, window: ViewportId, is_there: bool) -> bool {
        let Some(open) = self.filtering.as_mut().filter(|open| open.window == window) else { return false };
        if open.has_panel && !is_there {
            self.cancel_filter();
            return false;
        }
        !std::mem::replace(&mut open.has_panel, true)
    }

    pub(crate) fn filter_panel(&mut self, ui: &mut Ui, canvas: Place) {
        let inks = self.kit.fills();
        let starts = self.filtering.as_ref().map(|open| self.filter_starts(open.kind)).unwrap_or_default();
        let Some(open) = self.filtering.as_mut().filter(|open| open.canvas == canvas) else {
            return empty_note(ui, Icon::Filter, "No filter is open", "Pick one under Filters, at the end of the bar above.");
        };
        let Some(sheets) = self.canvases.get(&canvas) else { return };
        ScrollArea::vertical().id_salt("paint_filter").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(gap::S).show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(gap::S);
                let layer = sheets.painting.layers().get(open.on.layer).map_or("", |layer| &layer.name);
                section::heading(ui, &format!("{} on {}{layer}", open.kind.name, if open.on.mask { "the mask of " } else { "" }));
                ui.push_id(open.kind.key, |ui| setting_form::show(ui, open.kind, &mut open.node, open.tones.as_deref(), inks));
                let reset = Button::new("Reset").with_icon(Icon::Reset).tip("Puts these settings back to how they started");
                let is_changed = open.kind.settings.iter().any(|setting| {
                    let value = |node: &Node| open.kind.value(node, setting.field.key);
                    value(&open.node) != value(&starts)
                });
                if reset.on_if(is_changed).why_off("Nothing is changed yet").show(ui).clicked() {
                    open.node = starts;
                }
                if !ON_ALL.contains(&open.kind.key) && sheets.painting.selection().is_some() {
                    ui.label(RichText::new("Only the selection changes").color(TEXT_MUTED).size(text::SMALL));
                }
            });
        });
    }
}

impl Filtering {
    /// Takes hold of the pixels.
    fn begin(&mut self, sheets: &mut Sheets) -> Result<(), &'static str> {
        sheets.painting.begin_job(filters(self.on, self.kind))?;
        (self.is_up, self.shown) = (true, None);
        self.tones = setting_form::shows_tones(self.kind.key)
            .then(|| {
                let (pixels, area) = (sheets.painting.pixels_on(self.on)?, sheets.to_change(false));
                let part = Pixels::from_rows([area.w, area.h].map(|side| side as u32), &pixels.read(area))?;
                Some(Box::new(tones_of(&part)))
            })
            .flatten();
        Ok(())
    }

    fn show(&mut self, sheets: &mut Sheets) {
        let wanted = self.previews.then(|| self.node.settings.clone());
        if self.shown.as_ref() == Some(&wanted) {
            return;
        }
        let does = wanted.as_ref().and_then(|_| Does::of(self.kind, &self.node, self.seed));
        let area = sheets.to_change(ON_ALL.contains(&self.kind.key));
        // A canvas with few colours shows it in those at once, as it does when it is kept.
        let few = sheets.painting.layers().colours().cloned().filter(|_| !self.on.mask);
        sheets.painting.draw_job(|pixels| {
            if let Some(does) = does {
                does.run(pixels, area);
                few.iter().for_each(|few| few.snap_stroke(pixels, area, &[]));
            }
        });
        self.shown = Some(wanted);
    }
}

impl Sheets {
    /// What a filter changes: the layer or its mask. Says why not.
    fn to_filter(&self) -> Result<On, &'static str> {
        let on = self.on().ok_or("This canvas has no layer")?;
        match self.painting.layers().why_not(Edit::Filter, on.layer, on.mask) {
            Some(why) => Err(why),
            None => Ok(on),
        }
    }

    /// The part of the canvas that a filter changes.
    fn to_change(&self, is_all: bool) -> Area {
        let whole = Area::whole(self.painting.layers().size());
        self.painting.selection().filter(|_| !is_all).map_or(whole, |selection| selection.area().meet(&whole))
    }
}

fn filters(on: On, kind: &'static Kind) -> Job {
    Job { edit: Edit::Filter, everywhere: ON_ALL.contains(&kind.key), ..Job::new(on, kind.name) }
}

/// The colours that an old console with 5 bits for each channel could show.
fn fifteen_bits(colour: [u8; 3]) -> [u8; 3] {
    colour.map(|value| {
        let kept = value >> 3;
        kept << 3 | kept >> 2
    })
}

/// Draws the menu. Gives the action that was asked for.
pub(crate) fn menu(ui: &mut Ui) -> Option<&'static str> {
    let (ctx, mut asked) = (ui.ctx().clone(), None);
    let mut rows = |ui: &mut Ui, ids: &[&'static str]| {
        for id in ids {
            let (action, kind) = (ACTIONS.get(id), filter_kind(id).and_then(effect));
            let (icon, tip) = (action.icon.unwrap_or(Icon::Filter), kind.map_or(action.tip, |kind| kind.tip));
            // The dots say that there is more to set first.
            let opens = kind.is_some_and(|kind| !AT_ONCE.contains(&kind.key));
            let name = if opens { format!("{}…", action.name) } else { action.name.into() };
            if Item::new(&name).icon(icon).keys(ACTIONS.keys(&ctx, id)).tip(tip).show(ui).clicked() {
                asked = Some(*id);
                ui.close();
            }
        }
    };
    rows(ui, CORRECTIONS);
    ui.separator();
    for (icon, name, ids) in GROUPS {
        Item::new(name).icon(icon).sub(ui, |ui| rows(ui, ids));
    }
    asked
}
