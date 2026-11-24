use super::*;
use eframe::egui::{pos2, vec2, Rect};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dock {
    Parts,
    Traits,
    Shelf,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Docked,
    Floating,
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

    pub fn key(self) -> &'static str {
        match self {
            Dock::Parts => "parts",
            Dock::Traits => "traits",
            Dock::Shelf => "shelf",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Dock::Parts => "Parts",
            Dock::Traits => "Traits",
            Dock::Shelf => "Library and tools",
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
            Mode::Hidden => "hidden",
        }
    }

    pub fn from_name(name: &str) -> Mode {
        match name {
            "floating" => Mode::Floating,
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
    pub salt: u32,
}

impl Default for Layout {
    fn default() -> Self {
        Layout { parts: Mode::Docked, traits: Mode::Docked, shelf: Mode::Docked, salt: 0 }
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

    pub fn to_json(&self) -> Value {
        json!({"parts": self.parts.name(), "traits": self.traits.name(), "shelf": self.shelf.name(), "salt": self.salt})
    }

    pub fn from_json(value: &Value) -> Layout {
        Layout {
            parts: Mode::from_name(value["parts"].as_str().unwrap_or("docked")),
            traits: Mode::from_name(value["traits"].as_str().unwrap_or("docked")),
            shelf: Mode::from_name(value["shelf"].as_str().unwrap_or("docked")),
            salt: value["salt"].as_u64().unwrap_or(0) as u32,
        }
    }
}

pub const PRESETS: [(&str, &str); 4] = [
    ("Build", "Everything docked, Library at the bottom"),
    ("Animate", "The Animation timeline at the bottom"),
    ("Review", "Parts and the output, Traits hidden"),
    ("Focus", "Only the view"),
];

/// One click sets the station, the bottom panel and the Library filter for a job (the plan in Redesign.md: workspaces per job).
pub const WORKSPACES: [(&str, &str); 8] = [
    ("Scene", "Parts, traits and the Library"), ("Art", "Pictures and the editors that make them"), ("Motion", "Animation timeline and states"), ("Audio", "Sounds, buses and music"),
    ("Story", "Cast, moments and the story map (needs the Content package)"), ("Code", "Scripts, problems and the debugger"), ("Test", "Run the game and watch it"), ("Ship", "Budget, profiles and builds"),
];

impl Engine {
    /// Which workspace the current station belongs to (none on Home and Project).
    pub(super) fn workspace_now(&self) -> usize {
        match self.xf.station {
            forge::Station::Stage => self.xf.x.workspace.min(3),
            forge::Station::Code => 5, forge::Station::Anvil => 6, forge::Station::Fire => 7,
            forge::Station::Cast | forge::Station::Moments | forge::Station::Flow | forge::Station::Ledger => 4,
            _ => usize::MAX,
        }
    }

    pub(super) fn apply_workspace(&mut self, index: usize) {
        self.xf.x.workspace = index.min(3);
        match index {
            0 => { self.xf.station = forge::Station::Stage; self.bottom = Bottom::Library; self.xf.lib_tab = 0; self.show_bottom = true; self.center = 0; }
            1 => { self.xf.station = forge::Station::Stage; self.bottom = Bottom::Library; self.xf.lib_tab = 2; self.show_bottom = true; self.center = 0; }
            2 => { self.xf.station = forge::Station::Stage; self.bottom = Bottom::Anim; self.show_bottom = true; self.center = 0; }
            3 => { self.xf.station = forge::Station::Stage; self.bottom = Bottom::Audio; self.show_bottom = true; self.center = 0; }
            4 => { self.xf.station = if self.content_installed() { forge::Station::Moments } else { forge::Station::Systems }; }
            5 => { self.xf.station = forge::Station::Code; }
            6 => { self.xf.station = forge::Station::Anvil; }
            _ => { self.xf.station = forge::Station::Fire; }
        }
    }

    pub(super) fn dock_panel(&mut self, ui: &mut egui::Ui, dock: Dock, body: impl FnOnce(&mut Engine, &mut egui::Ui)) {
        let mode: Mode = self.xf.x.layout.mode(dock);
        let salt: u32 = self.xf.x.layout.salt;
        match mode {
            Mode::Hidden => {}
            Mode::Docked => {
                let id: egui::Id = egui::Id::new((dock.id(), salt));
                let panel = match dock {
                    Dock::Parts => egui::Panel::left(id).default_size(290.0).size_range(210.0..=480.0),
                    Dock::Traits => egui::Panel::right(id).default_size(340.0).size_range(260.0..=560.0),
                    Dock::Shelf => egui::Panel::bottom(id).default_size(260.0).size_range(100.0..=520.0),
                };
                panel.frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| body(self, ui)));
            }
            Mode::Floating => {
                let mut open: bool = true;
                let area: Rect = ui.max_rect();
                egui::Window::new(dock.title()).id(egui::Id::new(("float", dock.id(), salt))).open(&mut open).default_size(dock.float_size()).default_pos(dock.float_pos(area)).resizable(true).show(ui.ctx(), |ui| body(self, ui));
                if !open {
                    self.xf.x.layout.set(dock, Mode::Hidden);
                }
            }
        }
    }

    pub(super) fn apply_layout_cmd(&mut self, command: &str) {
        if let Some((key, mode)) = command.split_once(':') {
            for dock in Dock::ALL {
                if dock.key() == key {
                    self.xf.x.layout.set(dock, Mode::from_name(mode));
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
        ui.label(egui::RichText::new("Panels").color(theme::BONE3).size(11.0));
        for dock in Dock::ALL {
            ui.horizontal(|ui| {
                ui.add_sized([110.0, 18.0], egui::Label::new(dock.title()));
                for mode in [Mode::Docked, Mode::Floating, Mode::Hidden] {
                    if ui.selectable_label(layout.mode(dock) == mode, mode.name()).clicked() {
                        command = Some(format!("{}:{}", dock.key(), mode.name()));
                    }
                }
            });
        }
        ui.separator();
        ui.label(egui::RichText::new("Workspaces").color(theme::BONE3).size(11.0));
        for (name, tip) in PRESETS {
            if ui.button(name).on_hover_text(tip).clicked() {
                command = Some(format!("preset:{name}"));
                ui.close();
            }
        }
        if !layouts.is_empty() {
            ui.separator();
            for name in layouts.keys() {
                ui.horizontal(|ui| {
                    if ui.button(name).clicked() {
                        command = Some(format!("load:{name}"));
                        ui.close();
                    }
                    if ui.small_button("x").on_hover_text("Forget this layout").clicked() {
                        command = Some(format!("delete:{name}"));
                    }
                });
            }
        }
        ui.separator();
        let name_id: egui::Id = egui::Id::new("layout_name");
        let mut name: String = ui.data(|data| data.get_temp::<String>(name_id)).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut name).hint_text("name this layout").desired_width(130.0));
            if ui.button("Save").clicked() && !name.trim().is_empty() {
                command = Some(format!("save:{}", name.trim()));
            }
        });
        ui.data_mut(|data| data.insert_temp(name_id, name));
        if ui.button("Reset the layout").clicked() {
            command = Some("reset".into());
            ui.close();
        }
        ui.separator();
        if ui.button("Stage settings...").clicked() {
            command = Some("settings".into());
            ui.close();
        }
        if ui.button("Help and shortcuts...").clicked() {
            command = Some("help".into());
            ui.close();
        }
    });
    command
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_round_trip() {
        let mut layout: Layout = Layout::default();
        layout.set(Dock::Traits, Mode::Floating);
        layout.set(Dock::Shelf, Mode::Hidden);
        layout.salt = 3;
        assert_eq!(Layout::from_json(&layout.to_json()), layout);
        assert_eq!(Layout::from_json(&Value::Null), Layout::default());
    }

    #[test]
    fn modes_are_set_per_dock() {
        let mut layout: Layout = Layout::default();
        layout.set(Dock::Parts, Mode::Hidden);
        assert_eq!(layout.mode(Dock::Parts), Mode::Hidden);
        assert_eq!(layout.mode(Dock::Traits), Mode::Docked);
    }
}
