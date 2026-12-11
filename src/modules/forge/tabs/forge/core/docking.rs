use super::*;
use eframe::egui::{Rect, pos2, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dock {
    Parts,
    Traits,
    Shelf,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Left,
    Right,
    Bottom,
}

impl Side {
    pub fn name(self) -> &'static str {
        match self {
            Side::Left => "left",
            Side::Right => "right",
            Side::Bottom => "bottom",
        }
    }

    pub fn from_name(name: &str, fallback: Side) -> Side {
        match name {
            "left" => Side::Left,
            "right" => Side::Right,
            "bottom" => Side::Bottom,
            _ => fallback,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Zone {
    Dock(Side),
    Float,
}

pub fn zone_rects(area: Rect) -> [(Zone, Rect); 3] {
    let wide: f32 = (area.width() * 0.22).clamp(70.0, 360.0);
    let tall: f32 = (area.height() * 0.3).clamp(60.0, 300.0);
    [
        (Zone::Dock(Side::Left), Rect::from_min_max(area.left_top(), pos2(area.left() + wide, area.bottom()))),
        (Zone::Dock(Side::Right), Rect::from_min_max(pos2(area.right() - wide, area.top()), area.right_bottom())),
        (
            Zone::Dock(Side::Bottom),
            Rect::from_min_max(pos2(area.left() + wide, area.bottom() - tall), pos2(area.right() - wide, area.bottom())),
        ),
    ]
}

pub fn zone_at(area: Rect, point: egui::Pos2) -> Zone {
    for (zone, rect) in zone_rects(area) {
        if rect.contains(point) {
            return zone;
        }
    }
    Zone::Float
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Docked,
    Floating,
    Window,
    Hidden,
}

impl Dock {
    pub const ALL: [Dock; 3] = [Dock::Parts, Dock::Traits, Dock::Shelf];

    pub fn id(self) -> &'static str {
        match self {
            Dock::Parts => "eng_left",
            Dock::Traits => "eng_right",
            Dock::Shelf => "eng_bottom",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Dock::Parts => 0,
            Dock::Traits => 1,
            Dock::Shelf => 2,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Dock::Parts => "parts",
            Dock::Traits => "traits",
            Dock::Shelf => "shelf",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Dock::Parts => "Nodes",
            Dock::Traits => "Properties",
            Dock::Shelf => "Library and tools",
        }
    }

    fn side_width(self) -> f32 {
        match self {
            Dock::Parts => 290.0,
            Dock::Traits => 380.0,
            Dock::Shelf => 440.0,
        }
    }

    fn float_size(self) -> egui::Vec2 {
        match self {
            Dock::Parts => vec2(280.0, 460.0),
            Dock::Traits => vec2(330.0, 520.0),
            Dock::Shelf => vec2(720.0, 300.0),
        }
    }

    fn float_pos(self, area: Rect) -> egui::Pos2 {
        match self {
            Dock::Parts => area.left_top() + vec2(24.0, 70.0),
            Dock::Traits => pos2(area.right() - 360.0, area.top() + 70.0),
            Dock::Shelf => pos2(area.left() + 120.0, area.bottom() - 340.0),
        }
    }
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Docked => "docked",
            Mode::Floating => "floating",
            Mode::Window => "window",
            Mode::Hidden => "hidden",
        }
    }

    pub fn from_name(name: &str) -> Mode {
        match name {
            "floating" => Mode::Floating,
            "window" => Mode::Window,
            "hidden" => Mode::Hidden,
            _ => Mode::Docked,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Layout {
    pub parts: Mode,
    pub traits: Mode,
    pub shelf: Mode,
    pub parts_side: Side,
    pub traits_side: Side,
    pub shelf_side: Side,
    pub sizes: [f32; 3],
    pub salt: u32,
    pub tabbed: [bool; 3],
    pub split: [bool; 3],
    pub front: [usize; 3],
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            parts: Mode::Docked,
            traits: Mode::Docked,
            shelf: Mode::Docked,
            parts_side: Side::Left,
            traits_side: Side::Right,
            shelf_side: Side::Bottom,
            sizes: [0.0; 3],
            salt: 0,
            tabbed: [false; 3],
            split: [false; 3],
            front: [0; 3],
        }
    }
}

impl Layout {
    pub fn mode(&self, dock: Dock) -> Mode {
        match dock {
            Dock::Parts => self.parts,
            Dock::Traits => self.traits,
            Dock::Shelf => self.shelf,
        }
    }

    pub fn set(&mut self, dock: Dock, mode: Mode) {
        match dock {
            Dock::Parts => self.parts = mode,
            Dock::Traits => self.traits = mode,
            Dock::Shelf => self.shelf = mode,
        }
    }

    pub fn side(&self, dock: Dock) -> Side {
        match dock {
            Dock::Parts => self.parts_side,
            Dock::Traits => self.traits_side,
            Dock::Shelf => self.shelf_side,
        }
    }

    pub fn group(&self, side: Side, present: &[Dock]) -> Vec<Dock> {
        present.iter().copied().filter(|d| self.mode(*d) == Mode::Docked && self.side(*d) == side).collect()
    }

    pub fn tabs_for(&self, dock: Dock, present: &[Dock]) -> Option<(Vec<Dock>, Dock)> {
        let side = self.side(dock);
        if self.mode(dock) != Mode::Docked || !self.tabbed[side as usize] {
            return None;
        }
        let group = self.group(side, present);
        if group.len() < 2 {
            return None;
        }
        let front = group.iter().copied().find(|d| d.index() == self.front[side as usize]).unwrap_or(group[0]);
        Some((group, front))
    }

    pub fn split_for(&self, dock: Dock, present: &[Dock]) -> Option<Vec<Dock>> {
        let side = self.side(dock);
        if self.mode(dock) != Mode::Docked || !self.split[side as usize] || self.tabbed[side as usize] {
            return None;
        }
        let group = self.group(side, present);
        (group.len() > 1).then_some(group)
    }

    pub fn set_side(&mut self, dock: Dock, side: Side) {
        match dock {
            Dock::Parts => self.parts_side = side,
            Dock::Traits => self.traits_side = side,
            Dock::Shelf => self.shelf_side = side,
        }
    }

    pub fn to_json(&self) -> Value {
        json!({"parts": self.parts.name(), "traits": self.traits.name(), "shelf": self.shelf.name(), "sides": {"parts": self.parts_side.name(), "traits": self.traits_side.name(), "shelf": self.shelf_side.name()}, "sizes": self.sizes, "salt": self.salt, "tabbed": self.tabbed, "split": self.split, "front": self.front})
    }

    pub fn from_json(value: &Value) -> Layout {
        Layout {
            parts: Mode::from_name(value["parts"].as_str().unwrap_or("docked")),
            traits: Mode::from_name(value["traits"].as_str().unwrap_or("docked")),
            shelf: Mode::from_name(value["shelf"].as_str().unwrap_or("docked")),
            parts_side: Side::from_name(value["sides"]["parts"].as_str().unwrap_or(""), Side::Left),
            traits_side: Side::from_name(value["sides"]["traits"].as_str().unwrap_or(""), Side::Right),
            shelf_side: Side::from_name(value["sides"]["shelf"].as_str().unwrap_or(""), Side::Bottom),
            sizes: {
                let read = |i: usize| value["sizes"][i].as_f64().unwrap_or(0.0) as f32;
                [read(0), read(1), read(2)]
            },
            salt: value["salt"].as_u64().unwrap_or(0) as u32,
            tabbed: std::array::from_fn(|i| value["tabbed"][i].as_bool().unwrap_or(false)),
            split: std::array::from_fn(|i| value["split"][i].as_bool().unwrap_or(false)),
            front: std::array::from_fn(|i| value["front"][i].as_u64().unwrap_or(0) as usize),
        }
    }
}

pub const PRESETS: [(&str, &str); 4] = [
    ("Build", "Everything docked, Library at the bottom"),
    ("Animate", "The Animation timeline at the bottom"),
    ("Review", "Nodes and the output, Properties hidden"),
    ("Focus", "Only the view"),
];

/// One click sets the station, the bottom panel and the Library filter for a job (the plan in Redesign.md: workspaces per job).
pub const WORKSPACES: [(&str, &str); 8] = [
    ("Home", "Project overview: scenes, changes, builds"),
    ("Scene", "Nodes, properties and the Library"),
    ("Story", "Cast, moments and the story map"),
    ("Code", "Scripts, problems and the debugger"),
    ("Game", "Run the game and watch it"),
    ("Ship", "Budget, profiles and builds"),
    ("Settings", "Project settings, input, autoloads and packages"),
    ("Animation", "Nodes, properties and the scene view with the timeline underneath"),
];
pub const WORKSPACE_STORY: usize = 2;
pub const WORKSPACE_PROJECT: usize = 6;
pub const WORKSPACE_SHIP: usize = 5;
pub const WORKSPACE_ANIM: usize = 7;
// No Home here: the Forge button at the left of the bar opens the game page (user, 2026-12-10).
pub const BAR_ORDER: [usize; 3] = [1, WORKSPACE_STORY, 3];

impl Engine {
    pub(super) fn workspace_now(&self) -> usize {
        match self.xf.station {
            forge::Station::Forge => 0,
            forge::Station::Stage => {
                if self.xf.x.anim_view {
                    WORKSPACE_ANIM
                } else {
                    1
                }
            }
            forge::Station::Cast | forge::Station::Moments | forge::Station::Flow | forge::Station::Ledger => WORKSPACE_STORY,
            forge::Station::Code => 3,
            forge::Station::Anvil => 4,
            forge::Station::Fire => WORKSPACE_SHIP,
            forge::Station::Systems => WORKSPACE_PROJECT,
        }
    }

    pub(crate) fn apply_workspace(&mut self, index: usize) {
        self.xf.x.anim_view = index == WORKSPACE_ANIM;
        match index {
            WORKSPACE_ANIM => {
                self.xf.station = forge::Station::Stage;
                self.show_bottom = true;
                self.center = 0;
                self.bottom = Bottom::Anim;
            }
            0 => {
                self.xf.station = forge::Station::Forge;
            }
            1 => {
                self.xf.station = forge::Station::Stage;
                self.show_bottom = true;
                self.center = 0;
                self.bottom = Bottom::Library;
            }
            WORKSPACE_STORY => {
                if self.content_installed() {
                    if !matches!(
                        self.xf.station,
                        forge::Station::Cast | forge::Station::Moments | forge::Station::Flow | forge::Station::Ledger
                    ) {
                        self.xf.station = forge::Station::Moments;
                    }
                }
            }
            3 => {
                self.xf.station = forge::Station::Code;
                self.bottom = Bottom::Problems;
                self.show_bottom = true;
                if self.center == 0 && !self.open_files.is_empty() {
                    self.center = 1;
                }
            }
            4 => {
                self.xf.station = forge::Station::Anvil;
            }
            WORKSPACE_SHIP => {
                self.xf.station = forge::Station::Fire;
            }
            _ => {
                self.xf.station = forge::Station::Systems;
            }
        }
    }

    fn dock_body(&mut self, ui: &mut egui::Ui, dock: Dock, acts: &mut Vec<Act>) {
        match dock {
            Dock::Parts if self.xf.station == forge::Station::Code => self.script_list_body(ui, acts),
            Dock::Parts => self.parts_body(ui, acts),
            Dock::Traits => self.traits_body(ui, acts),
            Dock::Shelf => self.shelf_body(ui, acts),
        }
    }

    pub(super) fn dock_panel(&mut self, ui: &mut egui::Ui, dock: Dock, acts: &mut Vec<Act>) {
        let mode: Mode = if self.xf.x.zen { Mode::Hidden } else { self.xf.x.layout.mode(dock) };
        let side: Side = self.xf.x.layout.side(dock);
        let salt: u32 = self.xf.x.layout.salt;
        let present: &[Dock] = if self.xf.station == forge::Station::Code { &[Dock::Parts, Dock::Shelf] } else { &Dock::ALL };
        let tabs = self.xf.x.layout.tabs_for(dock, present);
        if mode == Mode::Docked && tabs.as_ref().is_some_and(|t| t.1 != dock) {
            return;
        }
        let split = self.xf.x.layout.split_for(dock, present);
        if mode == Mode::Docked && split.as_ref().is_some_and(|group| group[0] != dock) {
            return;
        }
        match mode {
            Mode::Hidden => {}
            Mode::Docked => {
                let id: egui::Id = egui::Id::unique((dock.id(), salt, side.name()));
                let (default, low, high): (f32, f32, f32) = match side {
                    Side::Left => (dock.side_width().min((ui.max_rect().width() * 0.2).max(220.0)), 200.0, 760.0),
                    Side::Right => (dock.side_width().min((ui.max_rect().width() * 0.235).max(300.0)), 300.0, 760.0),
                    Side::Bottom => (
                        if self.xf.x.anim_view {
                            (ui.max_rect().height() * 0.46).clamp(300.0, 620.0)
                        } else {
                            (ui.max_rect().height() * if ui.max_rect().height() < 700.0 { 0.32 } else { 0.4 }).clamp(230.0, 500.0)
                        },
                        120.0,
                        640.0,
                    ),
                };
                let stored: f32 = self.xf.x.layout.sizes[dock.index()];
                let size: f32 = if stored > 0.0 { stored.clamp(low, high) } else { default };
                let panel = match side {
                    Side::Left => egui::Panel::left(id),
                    Side::Right => egui::Panel::right(id),
                    Side::Bottom => egui::Panel::bottom(id),
                }
                .resizable(false)
                .exact_size(size);
                let frame = if dock == Dock::Traits {
                    theme::card().fill(theme::BACKGROUND).inner_margin(egui::Margin { left: 0, right: 0, top: 6, bottom: 0 })
                } else {
                    theme::card()
                };
                let shown = panel.frame(frame).show(ui, |ui| {
                    theme::fixed_panel(ui, |ui| {
                        self.dock_grip(ui, dock);
                        if let Some((group, front)) = &tabs {
                            ui.horizontal_wrapped(|ui| {
                                for other in group {
                                    if ui.selectable_label(other == front, self.dock_title(*other)).clicked() {
                                        self.xf.x.layout.front[side as usize] = other.index();
                                    }
                                }
                            });
                        }
                        match &split {
                            Some(group) => {
                                let stacked = side != Side::Bottom;
                                let room = if stacked { ui.available_height() } else { ui.available_width() };
                                for (place, other) in group.iter().enumerate().skip(1).rev() {
                                    let id = egui::Id::unique(("dock_split", other.id(), salt, side.name()));
                                    let inner = if stacked { egui::Panel::bottom(id) } else { egui::Panel::right(id) };
                                    inner
                                        .resizable(true)
                                        .default_size(room / group.len() as f32)
                                        .size_range(60.0..=(room - 60.0 * place as f32).max(61.0))
                                        .show(ui, |ui| {
                                            self.dock_grip(ui, *other);
                                            self.dock_body(ui, *other, acts);
                                            ui.take_available_space();
                                        });
                                }
                                egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.dock_body(ui, dock, acts));
                            }
                            None => self.dock_body(ui, dock, acts),
                        }
                    })
                });
                let card: Rect = shown.response.rect.shrink(4.0);
                crate::wallpaper::dim(card);
                let strip: Rect = match side {
                    Side::Left => Rect::from_min_max(pos2(card.right() - 3.0, card.top()), pos2(card.right() + 5.0, card.bottom())),
                    Side::Right => Rect::from_min_max(pos2(card.left() - 5.0, card.top()), pos2(card.left() + 3.0, card.bottom())),
                    Side::Bottom => Rect::from_min_max(pos2(card.left(), card.top() - 5.0), pos2(card.right(), card.top() + 3.0)),
                };
                self.xf.x.dock_strips[dock.index()] = strip;
                let handle: egui::Response = ui.interact(strip, egui::Id::unique(("dock_resize", dock.id(), salt)), egui::Sense::drag());
                if handle.hovered() || handle.dragged() {
                    ui.ctx().set_cursor_icon(if side == Side::Bottom {
                        egui::CursorIcon::ResizeVertical
                    } else {
                        egui::CursorIcon::ResizeHorizontal
                    });
                    ui.painter().rect_filled(
                        strip.shrink2(if side == Side::Bottom { vec2(40.0, 2.0) } else { vec2(2.0, 40.0) }),
                        2.0,
                        if handle.dragged() { theme::ACCENT } else { theme::ACCENT_FILL },
                    );
                }
                if handle.dragged() {
                    let delta: egui::Vec2 = handle.drag_delta();
                    let grown: f32 = match side {
                        Side::Left => delta.x,
                        Side::Right => -delta.x,
                        Side::Bottom => -delta.y,
                    };
                    self.xf.x.layout.sizes[dock.index()] = (size + grown).clamp(low, high);
                }
            }
            Mode::Floating => {
                let mut open: bool = true;
                let area: Rect = ui.max_rect();
                let mut window = egui::Window::new(self.dock_title(dock))
                    .id(egui::Id::unique(("float", dock.id(), salt)))
                    .open(&mut open)
                    .default_size(dock.float_size())
                    .default_pos(dock.float_pos(area))
                    .resizable(true);
                if let Some((target, at)) = self.xf.x.float_at {
                    if target == dock {
                        window = window.current_pos(at);
                        self.xf.x.float_at = None;
                    }
                }
                window.show(ui.ctx(), |ui| {
                    self.dock_grip(ui, dock);
                    self.dock_body(ui, dock, acts)
                });
                if !open {
                    self.xf.x.layout.set(dock, Mode::Hidden);
                }
            }
            Mode::Window => {
                let id = egui::ViewportId::from_hash_of(("kiln_dock_window", dock.id()));
                let size = dock.float_size();
                let builder = egui::ViewportBuilder::default()
                    .with_title(format!("Kiln: {}", self.dock_title(dock)))
                    .with_inner_size([size.x.max(320.0), size.y.max(240.0)]);
                let mut back = false;
                ui.ctx().show_viewport_immediate(id, builder, |ctx, _class| {
                    egui::CentralPanel::default().frame(theme::card()).show(ctx, |ui| {
                        if ui.small_button("Back into Kiln").clicked() {
                            back = true;
                        }
                        self.dock_body(ui, dock, acts);
                    });
                    if ctx.input(|i| i.viewport().close_requested()) {
                        back = true;
                    }
                });
                if back {
                    self.xf.x.layout.set(dock, Mode::Docked);
                }
            }
        }
    }

    fn dock_title(&self, dock: Dock) -> &'static str {
        if dock == Dock::Parts && self.xf.station == forge::Station::Code { "Scripts" } else { dock.title() }
    }

    fn dock_keys(&mut self, ui: &egui::Ui, dock: Dock, grip: &egui::Response) {
        if !grip.has_focus() {
            return;
        }
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(grip.id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() })
        });
        let pressed = |key: egui::Key| ui.input(|i| i.key_pressed(key));
        for (key, side) in [(egui::Key::ArrowLeft, Side::Left), (egui::Key::ArrowRight, Side::Right), (egui::Key::ArrowDown, Side::Bottom)]
        {
            if pressed(key) {
                self.drop_dock(dock, Zone::Dock(side), egui::Pos2::ZERO);
            }
        }
        if pressed(egui::Key::ArrowUp) {
            self.xf.x.layout.set(dock, Mode::Floating);
        }
        if pressed(egui::Key::T) {
            let side = self.xf.x.layout.side(dock) as usize;
            self.xf.x.layout.tabbed[side] ^= true;
            self.xf.x.layout.front[side] = dock.index();
        }
        ui.painter().rect_stroke(grip.rect, 4.0, egui::Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
    }

    fn dock_grip(&mut self, ui: &mut egui::Ui, dock: Dock) {
        ui.add_space(2.0);
        let (rect, response): (Rect, egui::Response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 18.0), egui::Sense::click_and_drag());
        let dragging: bool = self.xf.x.dock_drag == Some(dock);
        let painter: egui::Painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        if response.hovered() || dragging {
            painter.rect_filled(rect, 4.0, if dragging { theme::ACCENT_FILL } else { theme::SURFACE });
        }
        let color: egui::Color32 = if dragging {
            theme::ACCENT
        } else if response.hovered() {
            theme::TEXT_SECONDARY
        } else {
            theme::TEXT_MUTED.gamma_multiply(0.45)
        };
        for column in 0..5 {
            for row in 0..2 {
                painter.circle_filled(rect.center() + vec2((column as f32 - 2.0) * 6.0, (row as f32 - 0.5) * 4.0), 1.0, color);
            }
        }
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Move the {} panel", dock.title())));
        self.dock_keys(ui, dock, &response);
        let response: egui::Response = response
            .on_hover_text("Drag to move this panel to the left, right or bottom, or out into its own window. Right-click for a menu. With the keyboard: arrows move it, up floats it, T shares the side as tabs.")
            .on_hover_cursor(if dragging { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        if response.drag_started() {
            self.xf.x.dock_drag = Some(dock);
        }
        if response.drag_stopped() {
            if self.xf.x.dock_drag == Some(dock) {
                if let Some(point) = response.ctx.input(|input| input.pointer.latest_pos()) {
                    self.drop_dock(dock, zone_at(self.xf.x.dock_area, point), point);
                }
            }
            self.xf.x.dock_drag = None;
        }
        if dragging && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.xf.x.dock_drag = None;
        }
        response.context_menu(|ui| {
            let side: Side = self.xf.x.layout.side(dock);
            let mode: Mode = self.xf.x.layout.mode(dock);
            for (target, label) in
                [(Side::Left, "Dock on the left"), (Side::Right, "Dock on the right"), (Side::Bottom, "Dock at the bottom")]
            {
                if ui.selectable_label(mode == Mode::Docked && side == target, label).clicked() {
                    self.drop_dock(dock, Zone::Dock(target), egui::Pos2::ZERO);
                    ui.close();
                }
            }
            let slot = side as usize;
            if mode == Mode::Docked
                && ui
                    .selectable_label(self.xf.x.layout.tabbed[slot], "Share this side as tabs")
                    .on_hover_text("Panels docked on the same side show one at a time, with tabs to switch")
                    .clicked()
            {
                self.xf.x.layout.tabbed[slot] ^= true;
                self.xf.x.layout.split[slot] = false;
                self.xf.x.layout.front[slot] = dock.index();
                ui.close();
            }
            if mode == Mode::Docked
                && ui
                    .selectable_label(self.xf.x.layout.split[slot], "Split this side with a divider")
                    .on_hover_text("Panels on the same side share one column or strip, and you drag the line between them")
                    .clicked()
            {
                self.xf.x.layout.split[slot] ^= true;
                self.xf.x.layout.tabbed[slot] = false;
                ui.close();
            }
            if ui.selectable_label(mode == Mode::Floating, "Float in a window").clicked() {
                self.xf.x.layout.set(dock, Mode::Floating);
                ui.close();
            }
            if ui
                .selectable_label(mode == Mode::Window, "Tear off into its own window")
                .on_hover_text("A separate window you can move to another screen")
                .clicked()
            {
                self.xf.x.layout.set(dock, Mode::Window);
                ui.close();
            }
            if theme::menu_item(ui, "Hide (Layout menu brings it back)").clicked() {
                self.xf.x.layout.set(dock, Mode::Hidden);
                ui.close();
            }
        });
    }

    fn drop_dock(&mut self, dock: Dock, zone: Zone, point: egui::Pos2) {
        match zone {
            Zone::Dock(side) => {
                self.xf.x.layout.set_side(dock, side);
                self.xf.x.layout.set(dock, Mode::Docked);
            }
            Zone::Float => {
                self.xf.x.layout.set(dock, Mode::Floating);
                if point != egui::Pos2::ZERO {
                    self.xf.x.float_at = Some((dock, point - vec2(60.0, 8.0)));
                }
            }
        }
    }

    pub(super) fn dock_overlay(&mut self, ui: &egui::Ui) {
        let Some(dock) = self.xf.x.dock_drag else { return };
        let area: Rect = self.xf.x.dock_area;
        let ctx: egui::Context = ui.ctx().clone();
        let pointer: Option<egui::Pos2> = ctx.input(|input| input.pointer.latest_pos());
        let hot: Zone = pointer.map_or(Zone::Float, |point| zone_at(area, point));
        let painter: egui::Painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("kiln_dock_overlay")));
        for (zone, rect) in zone_rects(area) {
            let on: bool = zone == hot;
            painter.rect_filled(rect.shrink(4.0), 10.0, theme::ACCENT.gamma_multiply(if on { 0.38 } else { 0.12 }));
            painter.rect_stroke(
                rect.shrink(4.0),
                10.0,
                egui::Stroke::new(if on { 2.0 } else { 1.0 }, theme::ACCENT.gamma_multiply(if on { 1.0 } else { 0.5 })),
                egui::StrokeKind::Inside,
            );
            let label: &str = match zone {
                Zone::Dock(Side::Left) => "Left",
                Zone::Dock(Side::Right) => "Right",
                _ => "Bottom",
            };
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(crate::theme::text::HEADING),
                if on { crate::theme::TEXT } else { theme::TEXT_SECONDARY },
            );
        }
        if let Some(point) = pointer {
            let text: String =
                format!("{}  {}", dock.title(), if hot == Zone::Float { "(release to float)" } else { "(release to dock here)" });
            let galley = painter.layout_no_wrap(text, egui::FontId::proportional(crate::theme::text::BODY), theme::TEXT);
            let at: Rect = Rect::from_min_size(point + vec2(14.0, 14.0), galley.size() + vec2(16.0, 10.0));
            painter.rect_filled(at, 8.0, theme::SURFACE_SUNKEN);
            painter.rect_stroke(at, 8.0, egui::Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
            painter.galley(at.min + vec2(8.0, 5.0), galley, theme::TEXT);
        }
        ctx.request_repaint();
    }

    pub(super) fn apply_layout_cmd(&mut self, command: &str) {
        if let Some((key, mode)) = command.split_once(':') {
            for dock in Dock::ALL {
                if dock.key() == key {
                    if let Some(side) = mode.strip_prefix("side-") {
                        self.xf.x.layout.set_side(dock, Side::from_name(side, self.xf.x.layout.side(dock)));
                        self.xf.x.layout.set(dock, Mode::Docked);
                    } else {
                        self.xf.x.layout.set(dock, Mode::from_name(mode));
                    }
                }
            }
            if key == "preset" {
                self.apply_preset(mode);
            }
            if key == "load" {
                if let Some(saved) = self.xf.x.layouts.get(mode).cloned() {
                    self.xf.x.layout = saved;
                }
            }
            if key == "delete" {
                self.xf.x.layouts.remove(mode);
            }
            if key == "save" && !mode.trim().is_empty() {
                let snapshot: Layout = self.xf.x.layout.clone();
                self.xf.x.layouts.insert(mode.trim().to_string(), snapshot);
            }
        }
        if command == "reset" {
            let next: u32 = self.xf.x.layout.salt + 1;
            self.xf.x.layout = Layout { salt: next, ..Layout::default() };
        }
        if command == "settings" {
            self.xf.x.settings_open = true;
        }
        if command == "help" {
            self.xf.x.help_open = true;
        }
    }

    fn apply_preset(&mut self, name: &str) {
        let salt: u32 = self.xf.x.layout.salt + 1;
        let mut layout: Layout = Layout { salt, ..Layout::default() };
        match name {
            "Animate" => {
                self.bottom = Bottom::Anim;
            }
            "Review" => {
                layout.traits = Mode::Hidden;
                self.bottom = Bottom::Output;
            }
            "Focus" => {
                layout.parts = Mode::Hidden;
                layout.traits = Mode::Hidden;
                layout.shelf = Mode::Hidden;
            }
            _ => {
                self.bottom = Bottom::Library;
            }
        }
        self.xf.x.layout = layout;
        self.show_bottom = true;
    }
}

pub(super) fn layout_menu(ui: &mut egui::Ui, layout: &Layout, layouts: &std::collections::BTreeMap<String, Layout>) -> Option<String> {
    let mut command: Option<String> = None;
    ui.menu_button("Layout", |ui| {
        ui.label(egui::RichText::new("Panels").color(theme::TEXT_MUTED).size(crate::theme::text::SMALL));
        for dock in Dock::ALL {
            ui.horizontal(|ui| {
                ui.add_sized([110.0, 18.0], egui::Label::new(dock.title()));
                for mode in [Mode::Docked, Mode::Floating, Mode::Hidden] {
                    if ui.selectable_label(layout.mode(dock) == mode, mode.name()).clicked() {
                        command = Some(format!("{}:{}", dock.key(), mode.name()));
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [110.0, 18.0],
                    egui::Label::new(egui::RichText::new("   side").color(theme::TEXT_MUTED).size(crate::theme::text::SMALL)),
                );
                for side in [Side::Left, Side::Right, Side::Bottom] {
                    if ui.selectable_label(layout.mode(dock) == Mode::Docked && layout.side(dock) == side, side.name()).clicked() {
                        command = Some(format!("{}:side-{}", dock.key(), side.name()));
                    }
                }
            });
        }
        ui.separator();
        ui.label(egui::RichText::new("Workspaces").color(theme::TEXT_MUTED).size(crate::theme::text::SMALL));
        for (name, tip) in PRESETS {
            if crate::theme::btn_any(ui, name).on_hover_text(tip).clicked() {
                command = Some(format!("preset:{name}"));
                ui.close();
            }
        }
        if !layouts.is_empty() {
            ui.separator();
            for name in layouts.keys() {
                ui.horizontal(|ui| {
                    if crate::theme::btn_any(ui, name).clicked() {
                        command = Some(format!("load:{name}"));
                        ui.close();
                    }
                    if crate::theme::small(ui, "x").on_hover_text("Forget this layout").clicked() {
                        command = Some(format!("delete:{name}"));
                    }
                });
            }
        }
        ui.separator();
        let name_id: egui::Id = egui::Id::unique("layout_name");
        let mut name: String = ui.data(|data| data.get_temp::<String>(name_id)).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut name).hint_text("name this layout").desired_width(130.0));
            if theme::menu_item(ui, "Save").clicked() && !name.trim().is_empty() {
                command = Some(format!("save:{}", name.trim()));
            }
        });
        ui.data_mut(|data| data.insert_temp(name_id, name));
        if theme::menu_item(ui, "Reset the layout").clicked() {
            command = Some("reset".into());
            ui.close();
        }
        ui.separator();
        if theme::menu_item(ui, "Stage settings...").clicked() {
            command = Some("settings".into());
            ui.close();
        }
        if theme::menu_item(ui, "Help and shortcuts...").clicked() {
            command = Some("help".into());
            ui.close();
        }
    });
    command
}
#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/docking/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/docking/docking_tabs_tests.rs"]
mod tabs_tests;
