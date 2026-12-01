use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Screen {
    Flat,
    Space,
    Script,
    Game,
}

impl Engine {
    pub(super) fn main_screen_now(&self) -> Screen {
        if self.xf.station == forge::Station::Anvil {
            Screen::Game
        } else if self.center > 0 || self.xf.station == forge::Station::Code {
            Screen::Script
        } else if self.xf.mode2d || self.scene.as_ref().is_some_and(|s| !s.is3d) {
            Screen::Flat
        } else {
            Screen::Space
        }
    }

    pub(super) fn main_screen(&mut self, screen: Screen) {
        match screen {
            Screen::Flat | Screen::Space => {
                self.xf.station = forge::Station::Stage;
                self.center = 0;
                let flat: bool = screen == Screen::Flat;
                let has_space: bool = self.scene.as_ref().is_some_and(|s| s.is3d);
                if has_space && self.xf.mode2d != flat {
                    self.xf.mode2d = flat;
                    self.call("view_mode", json!([if flat { "2d" } else { "3d" }]), Rk::Quiet);
                    self.send_cams();
                } else if !has_space && !flat && self.scene.is_some() {
                    notify(Level::Info, "This scene is flat: open a 3D scene to use the 3D screen");
                }
            }
            Screen::Script => {
                self.xf.station = forge::Station::Code;
                if self.center == 0 && !self.open_files.is_empty() {
                    self.center = 1;
                }
            }
            Screen::Game => self.xf.station = forge::Station::Anvil,
        }
    }

    pub(super) fn main_screen_switcher(&mut self, ui: &mut egui::Ui, dirty: bool) {
        let now: Screen = self.main_screen_now();
        for (screen, name, keys) in [(Screen::Flat, "2D", "screen_2d"), (Screen::Space, "3D", "screen_3d")] {
            let tip = format!("The scene in {name} ({})", keymap::binding(&self.xf.x.settings, keys));
            let unsaved = dirty && now == screen;
            let label = egui::RichText::new(if unsaved { format!("{name} •") } else { name.to_string() });
            if ui.selectable_label(now == screen, if unsaved { label.color(theme::WARN) } else { label }).on_hover_text(tip).clicked() {
                self.main_screen(screen);
            }
        }
    }
}
