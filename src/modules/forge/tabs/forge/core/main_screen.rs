use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Screen {
    Flat,
    Space,
    Game,
}

impl Engine {
    /// None while another module's editor fills the centre.
    pub(super) fn main_screen_now(&self) -> Option<Screen> {
        let screen = if self.xf.station == forge::Station::Anvil {
            Screen::Game
        } else if self.center > 0 {
            return None;
        } else if self.xf.mode2d || (self.scene.as_ref().is_some_and(|s| !s.is3d) && !self.xf.force3d) {
            Screen::Flat
        } else {
            Screen::Space
        };
        Some(screen)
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
                } else if !has_space && self.scene.is_some() {
                    self.xf.force3d = !flat;
                    self.xf.mode2d = false;
                    self.call("view_mode", json!([if flat { "2d" } else { "3d" }]), Rk::Quiet);
                    self.send_cams();
                    if !flat {
                        notify(Level::Info, "This scene has only flat nodes: the 3D screen shows an empty world. Add 3D nodes to fill it");
                    }
                }
            }
            Screen::Game => self.xf.station = forge::Station::Anvil,
        }
    }

    /// The one 3D and 2D switch, at the end of the row above the scene.
    pub(super) fn main_screen_switcher(&mut self, ui: &mut egui::Ui) {
        let mut flat = self.main_screen_now() == Some(Screen::Flat);
        let space_tip = keymap::KEYS.tip("The 3D world", "screen_3d");
        let flat_tip = keymap::KEYS.tip("The flat layer: 2D nodes and screens", "screen_2d");
        if theme::segmented(ui, &mut flat, &[(false, "3D", space_tip.as_str()), (true, "2D", flat_tip.as_str())]) {
            self.main_screen(if flat { Screen::Flat } else { Screen::Space });
        }
    }
}
