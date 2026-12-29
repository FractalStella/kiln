//! The column of tools at the left of a module, and tools that share a button.
use crate::are_hidden;
use egui::containers::scroll_area::ScrollArea;
use egui::{
    Color32, CursorIcon, Frame, Painter, Popup, PopupCloseBehavior, Pos2, Rect, RectAlign, Response, Sense, SetOpenCommand, Shape, Stroke,
    Ui, UiBuilder, Vec2, vec2,
};
use kiln_controls::menu::Item;
use kiln_controls::steady::draw_again;
use kiln_controls::{by_hand, tip};
use kiln_look::colours::{ACCENT, DOCK, TEXT_SECONDARY, WINDOW_GAP};
use kiln_look::sizes::{SEAM, TOOL, TOOL_HEIGHT, gap};
use kiln_look::{Icon, State, see_through, states};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Duration;

/// The most columns the user can drag it to.
const MOST: usize = 3;
/// How long a press opens a group and does not take its tool, in seconds.
const HOLD: f64 = 0.35;
/// One tool and the gap after it.
const STEP: Vec2 = vec2(TOOL + gap::S, TOOL_HEIGHT + gap::S);

/// What a module keeps of its column of tools; it saves this with its layout.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tools {
    /// How many columns the user dragged it to. `None`: one, or two when one is too short.
    pub columns: Option<usize>,
    /// The tool each group had last.
    pub last: BTreeMap<String, String>,
    /// How high the tools are in one column.
    #[serde(skip)]
    height: f32,
}

/// One tool of a [`Group`].
pub struct Tool<'a> {
    name: &'a str,
    keys: &'a str,
    tip: &'a str,
    picture: Picture<'a>,
}

type Picture<'a> = Box<dyn Fn(&Painter, Pos2, Color32) + 'a>;

impl<'a> Tool<'a> {
    /// A tool with this icon and name.
    pub fn new(icon: Icon, name: &'a str) -> Self {
        Self::drawn(name, move |p, at, ink| icon.draw(p, at, ink))
    }

    /// One whose module draws the icon itself, around a point in a colour.
    pub fn drawn(name: &'a str, picture: impl Fn(&Painter, Pos2, Color32) + 'a) -> Self {
        Tool { name, keys: "", tip: "", picture: Box::new(picture) }
    }

    /// Its shortcut.
    pub fn keys(mut self, keys: &'a str) -> Self {
        self.keys = keys;
        self
    }

    /// What it does.
    pub fn tip(mut self, tip: &'a str) -> Self {
        self.tip = tip;
        self
    }
}

/// The column while it is drawn: tools are added to it one after the other.
pub struct Column<'a> {
    ui: &'a mut Ui,
    last: &'a mut BTreeMap<String, String>,
    columns: usize,
    corner: Pos2,
    /// How many stand in the row that is being filled.
    across: usize,
    /// How high it would be in one column.
    height: f32,
    /// What dragging a tool does.
    drag: Option<&'a str>,
}

impl Tools {
    /// Draws the column at the left of what is left in `ui`. When it is too short for one column of tools it has two, and
    /// when that is not enough it scrolls. Its right edge can be dragged to one, two or three columns; a double-click there
    /// makes it follow the window again. Not while the Tab key hides the panels.
    pub fn show(&mut self, ui: &mut Ui, id: &str, add: impl FnOnce(&mut Column)) {
        if are_hidden(ui.ctx()) {
            return;
        }
        let room = ui.available_height();
        let columns = self.columns.unwrap_or(if self.height > room { 2 } else { 1 }).clamp(1, MOST);
        let width = columns as f32 * STEP.x + gap::S + SEAM;
        let fill = see_through::fill(ui.ctx(), DOCK);
        let panel = egui::Panel::left(ui.scope_id().with(("kiln_tools", id))).exact_size(width).resizable(false);
        let height = self.height;
        panel.frame(Frame::NONE.fill(fill)).show_separator_line(false).show(ui, |ui| {
            let full = ui.max_rect();
            ui.spacing_mut().scroll = egui::style::ScrollStyle::floating();
            ui.spacing_mut().scroll.bar_width = gap::S;
            ScrollArea::vertical().id_salt("tools").auto_shrink([false, false]).show(ui, |ui| {
                let corner = ui.cursor().min + Vec2::splat(gap::S);
                let mut column = Column { ui, last: &mut self.last, columns, corner, across: 0, height: gap::S, drag: None };
                add(&mut column);
                self.height = column.finish();
            });
            ui.painter().rect_filled(full.with_min_x(full.right() - SEAM), 0.0, see_through::fill(ui.ctx(), WINDOW_GAP));
            self.edge(ui, full);
        });
        if (self.height - height).abs() > 0.5 && self.columns.is_none() {
            draw_again(ui.ctx(), "the column of tools has other tools");
        }
    }

    /// The right edge, which is dragged to have more columns or fewer.
    fn edge(&mut self, ui: &mut Ui, full: Rect) {
        let edge = full.with_min_x(full.right() - gap::S);
        let resp = by_hand::at(ui, edge, ui.scope_id().with("edge"), Sense::click_and_drag(), "Resize the tools");
        if resp.double_clicked() {
            self.columns = None;
        } else if let Some(at) = resp.interact_pointer_pos().filter(|_| resp.dragged() && resp.drag_delta() != Vec2::ZERO) {
            let wanted = ((at.x - full.left() - gap::S) / STEP.x).round().max(1.0) as usize;
            self.columns = Some(wanted.min(MOST));
        }
        resp.on_hover_and_drag_cursor(CursorIcon::ResizeHorizontal);
    }
}

impl<'a> Column<'a> {
    /// Lets the user drag the groups added after this; the module does it with their answer. `about` says in their tooltip
    /// what it is for: "Drag it to another place".
    pub fn drags(&mut self, about: &'a str) {
        self.drag = Some(about);
    }

    /// Adds a tool: `draw` gets a `Ui` of its size, for a [`kiln_controls::Button::tool`].
    pub fn add<R>(&mut self, draw: impl FnOnce(&mut Ui) -> R) -> R {
        if self.across == self.columns {
            self.end_row();
        }
        let rect = Rect::from_min_size(self.corner + vec2(self.across as f32 * STEP.x, 0.0), vec2(TOOL, TOOL_HEIGHT));
        self.across += 1;
        self.height += STEP.y;
        draw(&mut self.ui.new_child(UiBuilder::new().id_salt(self.height as i32).max_rect(rect)))
    }

    /// A gap between tools of another kind.
    pub fn gap(&mut self) {
        self.end_row();
        self.corner.y += gap::M;
        self.height += gap::M;
    }

    /// Takes the room of all the tools. The answer is their height in one column.
    fn finish(mut self) -> f32 {
        self.end_row();
        self.ui.allocate_space(vec2(0.0, self.corner.y - self.ui.cursor().top()));
        self.height
    }

    /// Goes on under what is there.
    fn end_row(&mut self) {
        if self.across > 0 {
            self.across = 0;
            self.corner.y += STEP.y;
        }
    }

    /// Adds tools that share a button. It shows the one in use, else the one used last. Holding it, or a right click, opens
    /// all of them. `id` is the name of the group in what is saved; `chosen` is the tool of it that is in use. The answer is
    /// the tool that was picked, and the button.
    pub fn group(&mut self, id: &str, tools: &[Tool], chosen: Option<usize>) -> (Option<usize>, Response) {
        let drag = self.drag;
        let before = self.last.get(id).and_then(|last| tools.iter().position(|tool| tool.name == last));
        let shown = chosen.or(before).filter(|i| *i < tools.len()).unwrap_or(0);
        let (picked, resp) = self.add(|ui| group(ui, tools, shown, chosen, drag));
        if let Some(i) = picked.or(chosen).filter(|i| *i < tools.len()) {
            self.last.insert(id.to_string(), tools[i].name.to_string());
        }
        (picked, resp)
    }
}

/// Draws the button of a group and, while it is open, all its tools.
fn group(ui: &mut Ui, tools: &[Tool], shown: usize, chosen: Option<usize>, drag: Option<&str>) -> (Option<usize>, Response) {
    let tool = &tools[shown];
    let several = tools.len() > 1;
    let sense = if drag.is_some() { Sense::click_and_drag() } else { Sense::click() };
    let resp = by_hand::area_chosen(ui, vec2(TOOL, TOOL_HEIGHT), sense, tool.name, chosen.is_some());
    let popup = Popup::default_response_id(&resp);
    let is_open = Popup::is_id_open(ui.ctx(), popup);
    let held = several && !is_open && !resp.dragged() && hold(ui, &resp);
    let p = ui.painter();
    let state = if is_open { State::Hover } else { State::of(&resp, chosen.is_some()) };
    states::choice(p, resp.rect, state);
    (tool.picture)(p, resp.rect.center(), if chosen.is_some() { ACCENT } else { TEXT_SECONDARY });
    if several {
        let corner = resp.rect.max - Vec2::splat(gap::XS);
        let mark = vec![corner, corner - vec2(gap::S, 0.0), corner - vec2(0.0, gap::S)];
        p.add(Shape::convex_polygon(mark, TEXT_SECONDARY, Stroke::NONE));
    }
    states::focus_ring(ui, &resp);
    // The release after a hold is not a click on the tool.
    let key = resp.id.with("held");
    if held {
        ui.data_mut(|data| data.insert_temp(key, true));
    }
    let was_held = ui.data(|data| data.get_temp::<bool>(key)).unwrap_or(false);
    let mut picked = (resp.clicked() && !was_held).then_some(shown);
    if was_held && !resp.is_pointer_button_down_on() {
        ui.data_mut(|data| data.remove::<bool>(key));
    }
    let open = if held || (several && resp.secondary_clicked()) {
        Some(SetOpenCommand::Bool(true))
    } else {
        picked.map(|_| SetOpenCommand::Bool(false))
    };
    let menu = Popup::menu(&resp).open_memory(open).align(RectAlign::RIGHT_START).close_behavior(PopupCloseBehavior::CloseOnClickOutside);
    menu.show(|ui| {
        for (i, tool) in tools.iter().enumerate() {
            let ink = if chosen == Some(i) { ACCENT } else { TEXT_SECONDARY };
            let row = Item::new(tool.name).drawn(|p, rect| (tool.picture)(p, rect.center(), ink)).keys(tool.keys).tip(tool.tip);
            if row.show(ui).clicked() {
                picked = Some(i);
                ui.close();
            }
        }
    });
    let resp = resp.on_hover_ui(|ui| {
        let others = if several { "Hold it, or right-click, to see the other tools" } else { "" };
        let lines: Vec<&str> = [tool.tip, others, drag.unwrap_or_default()].into_iter().filter(|line| !line.is_empty()).collect();
        tip::card(ui, tool.name, tool.keys, &lines.join("\n"), "");
    });
    (picked, resp)
}

/// Whether the button is held long enough to open its group.
fn hold(ui: &Ui, resp: &Response) -> bool {
    if !resp.is_pointer_button_down_on() {
        return false;
    }
    let (now, start) = ui.input(|i| (i.time, i.pointer.press_start_time()));
    let left = HOLD - (now - start.unwrap_or(now));
    if left > 0.0 {
        ui.ctx().request_repaint_after(Duration::from_secs_f64(left));
    }
    left <= 0.0
}
