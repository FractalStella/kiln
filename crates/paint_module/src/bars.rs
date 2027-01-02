//! What stands beside the panels while the user is in Paint: the bar of the tool in use, and the column of tools.
use crate::actions::{ACTIONS, BIGGER, GO_ROUND, RESIZE, SMALLER, SYMMETRY, TRANSFORM};
use crate::kit::{Kit, OPACITIES, SIZES, STEADY, Tool};
use crate::module::{Paint, Sheets};
use crate::moving::box_values;
use crate::panels::layer_menu;
use crate::select_acts::NO_CANVAS;
use crate::select_values;
use crate::tool_order::{self, Order};
use crate::{edit_menu, filtering, panels, view_menu};
use egui::{Context, Stroke, Ui};
use kiln_brushes::settings::{Key, key};
use kiln_controls::choice::{self, Choice};
use kiln_controls::menu::{self, Item};
use kiln_controls::tip::group_on_if;
use kiln_controls::{Button, Slider, Tick};
use kiln_layers::symmetry::{self, Symmetry};
use kiln_look::Icon;
use kiln_look::colours::ACCENT;
use kiln_look::sizes::{SELECTED_EDGE, gap};
use kiln_nodes::board::Place;
use kiln_panels::bar;
use kiln_panels::tools::Tool as ColumnTool;
use kiln_window::{Module, Requests};
use kiln_work::hand::rests;
use std::ops::RangeInclusive;

/// How many pixels across the picker can take the mean of.
const ACROSS: [(i32, &str, &str); 3] =
    [(1, "1 × 1", "One pixel"), (3, "3 × 3", "The mean of 3 × 3 pixels"), (5, "5 × 5", "The mean of 5 × 5 pixels")];

impl Paint {
    /// Draws them at the edges of what is left in `ui`.
    pub(crate) fn bars(&mut self, ui: &mut Ui, canvas: Option<Place>, kiln: &mut Requests) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (ctx, tool) = (ui.ctx().clone(), self.kit.tool());
        let (facts, mut asked) = (self.view_facts(canvas), view_menu::Asked::default());
        let (edits, mut edit) = (self.edit_facts(canvas), None);
        let (current, mut did) = (self.menu_facts(canvas), vec![]);
        let mut filter = None;
        let is_boxed = canvas.is_some_and(|canvas| self.boxed_on(canvas));
        let has_frame = canvas.is_some_and(|canvas| self.frame_on(canvas).is_some());
        let window = ctx.viewport_id();
        let (filter_name, mut previews) = self.filter_bar(window).map(|(icon, name, previews)| ((icon, name), *previews)).unzip();
        // The values need all of Paint, so the panels are out of it meanwhile.
        let mut arranged = std::mem::replace(&mut self.arranged, panels::arranged());
        let shown = arranged.here(ui, kiln);
        // The menu is over the canvas, so the pen is not read there.
        let hand = self.points.entry(ctx.viewport_id()).or_default();
        hand.hear(&ctx);
        let mut switches = false;
        let (pen, pressure, mut new_pen) = (self.own.pen, hand.raw_pressure(), None);
        let menu = |ui: &mut Ui| {
            let button = Button::icon(Icon::Docks, "Panels").tip("Shows and hides panels, and keeps ways to work");
            button.menu_that_stays(ui, |ui| shown.menu(ui));
            let button = Button::icon(Icon::Rulers, "Guides and grids").tip("Rulers, guides, grids, snapping and drawing rulers");
            button.menu_that_stays(ui, |ui| view_menu::show(ui, &facts, &mut asked));
            let button = Button::icon(Icon::Edit, "Edit").tip("Copy and paste, the selection, and the size of the canvas");
            edit = button.menu(ui, |ui| edit_menu::show(ui, &edits)).inner.flatten();
            let button = Button::icon(Icon::Layers, "Layer").tip("New layers, and what is done to the current one");
            button.on_if(current.is_some()).why_off(NO_CANVAS).menu(ui, |ui| {
                if let Some((layers, id, about)) = &current
                    && let Some(layer) = layers.get(*id)
                {
                    layer_menu::show(ui, (layers, layer), about, &mut did);
                }
            });
            let button =
                Button::icon(Icon::Filter, "Filters").tip("Corrects the colours of the layer, blurs or sharpens it, and much more");
            filter = button.on_if(current.is_some()).why_off(NO_CANVAS).menu(ui, filtering::menu).inner.flatten();
            new_pen = Paint::pen_button(ui, pen, pressure);
        };
        let transform = ACTIONS.get(TRANSFORM);
        let (icon, name) = match filter_name {
            Some(open) => open,
            _ if is_boxed => (Icon::Scale, transform.name),
            _ => (tool.icon(), tool.action().name),
        };
        let mut transforms = false;
        let asks = bar::Tool::new(icon, name)
            .pending(filter_name.is_some() || is_boxed || has_frame)
            .values(|ui| match tool {
                _ if let Some(previews) = &mut previews => {
                    Tick::new(previews, "Preview").tip("Off, the canvas shows the layer as it was").show(ui);
                }
                _ if is_boxed => self.box_bar(ui),
                Tool::Crop => self.frame_bar(ui, canvas),
                Tool::Move => {
                    let tip = "Takes the layer that has paint where you press";
                    Button::icon(Icon::Layers, "Pick the layer").tip(tip).switches(&mut self.kit.picks.takes_layer).show(ui);
                    let button = Button::icon(Icon::Scale, transform.name).keys(ACTIONS.keys(&ctx, TRANSFORM)).tip(transform.tip);
                    transforms = button.on_if(canvas.is_some()).why_off(NO_CANVAS).show(ui).clicked();
                    ui.separator();
                    box_values(ui, canvas.and_then(|canvas| self.canvases.get_mut(&canvas)));
                }
                Tool::Flats => {
                    sliders(ui, &ctx, &mut self.kit);
                    self.flats_bar(ui, canvas, kiln);
                }
                _ if !tool.draws() && tool != Tool::Picker => select_values::show(ui, &mut self.kit),
                _ => {
                    values(ui, &mut self.kit);
                    if tool.draws() {
                        ui.separator();
                        let round = ACTIONS.get(GO_ROUND);
                        Button::icon(Icon::Wrap, round.name).tip(round.tip).switches(&mut self.aids.goes_round).show(ui);
                        let sheets = canvas.and_then(|canvas| self.canvases.get_mut(&canvas));
                        switches = symmetry(ui, sheets, &mut self.arms_mirror, canvas);
                    }
                }
            })
            .view(menu)
            .show(ui, "paint_tool");
        self.arranged = arranged;
        if let (Some(previews), Some((.., shows))) = (previews, self.filter_bar(window)) {
            *shows = previews;
        }
        if let Some(asks) = asks {
            match () {
                _ if filter_name.is_some() => self.end_filter(asks),
                _ if is_boxed => self.end_box(asks, kiln),
                _ => self.end_frame(asks, kiln),
            }
        }
        if let Some(canvas) = canvas.filter(|_| switches) {
            self.switch_symmetry(canvas, kiln);
        }
        if let Some(action) = edit.or(filter).or(transforms.then_some(TRANSFORM)) {
            self.run(ACTIONS.get(action), canvas, kiln);
        }
        if let Some((canvas, (_, id, _))) = canvas.zip(current) {
            did.into_iter().for_each(|did| self.do_to_layer(canvas, id, did, kiln));
        }
        self.view_asked(asked, &ctx, canvas, kiln);
        if let Some(pen) = new_pen {
            (self.own.pen, self.own.is_new) = (pen, true);
        }
        if self.own.is_new && rests(&ctx) {
            self.write_own(kiln);
        }
        self.tool_column(ui, kiln);
    }

    /// The column of tools, in the order of the user.
    fn tool_column(&mut self, ui: &mut Ui, kiln: &mut Requests) {
        let (ctx, tool) = (ui.ctx().clone(), self.kit.tool());
        let (order, before) = (&self.own.tools, &self.own.tools_before);
        let (mut picked, mut new, mut lands) = (None, None, None);
        self.tools.show(ui, "paint_tools", |column| {
            column.drags("Drag it to another place. With Shift its group goes along");
            for (n, group) in order.iter().enumerate() {
                if n > 0 {
                    column.gap();
                }
                for one in group {
                    let action = one.action();
                    let (keys, chosen) = (ACTIONS.keys(&ctx, action.id), (*one == tool).then_some(0));
                    let (clicked, resp) =
                        column.group(action.id, &[ColumnTool::new(one.icon(), action.name).keys(&keys).tip(action.tip)], chosen);
                    if clicked.is_some() {
                        picked = Some(*one);
                    }
                    if resp.drag_started() {
                        resp.dnd_set_drag_payload(Dragged { tool: *one, whole: ctx.input(|i| i.modifiers.shift) });
                    }
                    if let Some(dragged) = resp.dnd_hover_payload::<Dragged>()
                        && dragged.tool != *one
                        && let Some(at) = ctx.pointer_latest_pos()
                    {
                        let after = at.y > resp.rect.center().y;
                        lands = Some((resp.rect, after));
                        if resp.dnd_release_payload::<Dragged>().is_some() {
                            let mut order = order.clone();
                            let moves = if dragged.whole { tool_order::move_group } else { tool_order::move_tool };
                            moves(&mut order, dragged.tool, *one, after);
                            new = Some(order);
                        }
                    }
                    menu::right_click(&resp, |ui| new = column_menu(ui, order, before.as_ref(), *one).or(new.take()));
                }
            }
        });
        if let Some((at, after)) = lands {
            let y = if after { at.bottom() + gap::XS } else { at.top() - gap::XS };
            ui.painter().hline(at.x_range(), y, Stroke::new(SELECTED_EDGE, ACCENT));
        }
        if let Some(new) = new {
            let is_reset = new == tool_order::usual();
            self.own.tools_before = is_reset.then(|| self.own.tools.clone());
            self.set_tools(new, kiln);
        }
        if let Some(tool) = picked {
            self.take_tool(tool, kiln);
        }
    }
}

/// A tool that is dragged in the column, alone or with its group.
#[derive(Clone, Copy)]
struct Dragged {
    tool: Tool,
    whole: bool,
}

/// What a right click on a tool offers. Gives the new order.
fn column_menu(ui: &mut Ui, order: &Order, before: Option<&Order>, tool: Tool) -> Option<Order> {
    let mut new = None;
    let is_alone = order.iter().any(|group| *group == [tool]);
    for (down, name, icon) in [(false, "Move up", Icon::Up), (true, "Move down", Icon::Down)] {
        let moved = tool_order::step(order, tool, down);
        let why = if down { "It is the last one" } else { "It is the first one" };
        if Item::new(name).icon(icon).on_if(moved.is_some()).why_off(why).show(ui).clicked() {
            new = moved;
            ui.close();
        }
    }
    let split = Item::new("Give it its own group").icon(Icon::Ungroup).on_if(!is_alone).why_off("It has one already");
    if split.show(ui).clicked() {
        let mut order = order.clone();
        tool_order::split(&mut order, tool);
        new = Some(order);
        ui.close();
    }
    let usual = tool_order::usual();
    if let Some(before) = before.filter(|_| *order == usual) {
        if Item::new("Bring back my order").icon(Icon::Undo).show(ui).clicked() {
            new = Some(before.clone());
            ui.close();
        }
    } else if Item::new("Kiln's own order").icon(Icon::Reset).on_if(*order != usual).why_off("The tools are in it").show(ui).clicked() {
        new = Some(usual);
        ui.close();
    }
    new
}

/// The values of the tool in use.
fn values(ui: &mut Ui, kit: &mut Kit) {
    let ctx = ui.ctx().clone();
    if kit.tool() == Tool::Picker {
        choice::row(ui, &mut kit.pick_size, &ACROSS.map(|(across, name, tip)| Choice::new(across, name).tip(tip)));
        layers(ui, &mut kit.picks_all, ["Takes the colour of the current layer alone", "Takes the colour that shows"]);
    } else {
        sliders(ui, &ctx, kit);
        plain(ui, kit);
        if kit.copies() {
            layers(ui, &mut kit.copies_all, ["Copies the current layer alone", "Copies the picture as it shows"]);
            let along = "Each stroke goes on from where the last one stopped";
            Button::icon(Icon::Link, "Source goes along").tip(along).switches(&mut kit.copies_along).show(ui);
        }
    }
}

fn sliders(ui: &mut Ui, ctx: &Context, kit: &mut Kit) {
    let keys = |id| ACTIONS.keys(ctx, id);
    let size = format!("How wide it is: {} and {}, or hold {} and move", keys(SMALLER), keys(BIGGER), keys(RESIZE));
    if let Some(tip) = kit.tip_mut() {
        let range = *SIZES.start() as i32..=*SIZES.end() as i32;
        Slider::new(&mut tip.size, range, "Size").unit(" px").decimals(0).logarithmic().tip(size.as_str()).show(ui);
    }
    let Some(brush) = kit.brush_mut() else { return };
    let mut slide = |id: Key, name: &str, range: RangeInclusive<f32>, unit: &str, tip: &str| {
        let mut value = brush.num(id);
        let slider = Slider::new(&mut value, range, name).unit(unit).most_decimals(usize::from(id == key::SIZE));
        let slider = if id == key::SIZE { slider.logarithmic() } else { slider };
        if slider.tip(tip).show(ui).changed() {
            brush.values.set(id, value);
        }
    };
    slide(key::SIZE, "Size", SIZES, " px", &format!("{size}. Alt and right-drag changes the opacity too"));
    slide(key::OPACITY, "Opacity", OPACITIES, " %", "The most that one stroke covers. The keys 1 to 0 set it");
    slide(key::FLOW, "Flow", OPACITIES, " %", "How fast the paint builds up within a stroke");
    slide(key::STEADY, "Stabiliser", STEADY, " %", "Smooths out a shaky hand");
}

/// What else the tools have that draw lines and shapes, or whole pixels.
fn plain(ui: &mut Ui, kit: &mut Kit) {
    let tool = kit.tool();
    let plain = &mut kit.plain;
    if tool == Tool::Line {
        Button::icon(Icon::Right, "Arrow").tip("The line ends in an arrow").switches(&mut plain.arrow).show(ui);
    }
    if tool == Tool::Shape {
        let outlines = [Choice::new(false, "Rectangle"), Choice::new(true, "Ellipse")];
        choice::row(ui, &mut plain.ellipse, &outlines);
        let fills = [Choice::new(false, "Outline"), Choice::new(true, "Filled")];
        choice::row(ui, &mut plain.filled, &fills);
    }
    if tool.draws_shape() || tool == Tool::Eraser {
        let tip = if tool == Tool::Eraser {
            "Erases with its brush. Off, it takes away whole pixels"
        } else {
            "Soft edges. Off, it draws whole pixels"
        };
        Button::icon(Icon::Blend, "Smooth").tip(tip).switches(&mut plain.smooth).show(ui);
    }
    // Last, and in words, or it reads as the shape that is drawn.
    if let Some(tip) = kit.tip_mut() {
        choice::row(ui, &mut tip.round, &[Choice::new(false, "Square tip"), Choice::new(true, "Round tip")]);
    }
}

/// The button that draws a mirror line, and everything about the symmetry under the arrow beside it. Gives whether the button
/// was clicked.
fn symmetry(ui: &mut Ui, sheets: Option<&mut Sheets>, arms_mirror: &mut Option<Place>, canvas: Option<Place>) -> bool {
    let off = if sheets.is_none() { "Click in a canvas first" } else { "" };
    let was = sheets.as_ref().map(|sheets| sheets.symmetry()).unwrap_or_default();
    let (mut now, is_on, arms) = (was, was.is_on(), canvas.is_some() && *arms_mirror == canvas);
    let can_move = sheets.as_ref().is_some_and(|sheets| sheets.holds_symmetry());
    let tip = match (arms, is_on) {
        (true, _) => "Drag across the canvas to draw the mirror line. Esc lets it be",
        (_, true) if can_move => "Drag its dot or its ring to move or turn it. A click turns it off",
        (_, true) => "Pick its layer of rulers to move or turn it. A click turns it off",
        _ => "Click, then drag across the canvas to draw the line that strokes are mirrored at",
    };
    let about = ACTIONS.get(SYMMETRY);
    let button = Button::icon(Icon::Mirror, about.name).keys(ACTIONS.keys(ui.ctx(), SYMMETRY)).chosen(is_on || arms).tip(tip);
    let clicked = button.on_if(off.is_empty()).why_off(off).show(ui).clicked();
    let more = Button::icon(Icon::Down, "More about symmetry").small().on_if(off.is_empty()).why_off(off);
    more.menu_that_stays(ui, |ui| symmetry_menu(ui, &mut now, can_move));
    if let Some(sheets) = sheets.filter(|_| now != was) {
        // The line that was still to be drawn would undo what was picked here.
        *arms_mirror = None;
        let held = ui.input(|i| i.pointer.any_down()).then_some(ui.ctx().viewport_id());
        sheets.set_symmetry(now, held);
    }
    clicked
}

/// Every row is always there, so that none moves under the pointer.
fn symmetry_menu(ui: &mut Ui, now: &mut Symmetry, can_move: bool) {
    let kinds = symmetry::Kind::ALL.map(|(kind, _, name)| Choice::new(kind, name));
    choice::row(ui, &mut now.kind, &kinds);
    let is_mirror = now.kind == symmetry::Kind::Mirror;
    group_on_if(ui, is_mirror, "Only for Mirror", |ui| {
        ui.horizontal(|ui| {
            Tick::new(&mut now.across, "Left and right").show(ui);
            Tick::new(&mut now.down, "Top and bottom").show(ui);
        });
    });
    let count = Slider::new(&mut now.count, symmetry::COUNTS, "Copies").tip("How many go round the middle");
    count.on_if(!is_mirror).why_off("Not for Mirror").show(ui);
    let why = if now.is_on() { "Pick the layer of rulers to move it" } else { "The symmetry is off" };
    let can_move = can_move && now.is_on();
    let (turns, why_not) = if now.kind == symmetry::Kind::Turned { (false, "Copies that only turn have no line") } else { (can_move, why) };
    Slider::new(&mut now.angle, -180.0..=180.0, "Angle").unit("°").decimals(0).on_if(turns).why_off(why_not).show(ui);
    for (part, name) in now.middle.iter_mut().zip(["Middle across", "Middle down"]) {
        Slider::new(part, 0.0..=1.0, name).percent().on_if(can_move).why_off(why).show(ui);
    }
    let centre = Button::quiet("Back to the middle").with_icon(Icon::Centre).tip("In the middle of the canvas, and upright");
    if centre.on_if(can_move).why_off(why).show(ui).clicked() {
        (now.middle, now.angle) = (Symmetry::default().middle, 0.0);
    }
}

/// Whether something is about the current layer or about all of them. `tips` say what each does.
fn layers(ui: &mut Ui, all: &mut bool, [one, every]: [&str; 2]) {
    let choices = [Choice::icon(false, Icon::Pixels, "This layer").tip(one), Choice::icon(true, Icon::Layers, "All layers").tip(every)];
    choice::row(ui, all, &choices);
}
