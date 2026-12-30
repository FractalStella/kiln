//! What a 3D view shows and how: the options and their rows in a View menu.
use eframe::egui;

pub struct ViewOpts {
    pub shading: u8,
    pub psx: bool,
    pub psx_res: u32,
    pub grid: bool,
    pub wire: bool,
    pub game: bool,
    pub colors_on: bool,
    pub xray: bool,
    pub helpers: bool,
    pub colliders: bool,
    pub filter: Option<crate::screenfx::FxStack>,
    pub filter_on: bool,
    pub transparent: bool,
    pub checker: bool,
    /// Without the light of a game: from beside the eye instead of from it, so that the sides of a shape differ more.
    pub side_light: bool,
}
impl Default for ViewOpts {
    fn default() -> Self {
        ViewOpts {
            shading: 0,
            psx: false,
            psx_res: 320,
            grid: true,
            wire: false,
            game: false,
            colors_on: true,
            xray: true,
            helpers: true,
            colliders: false,
            filter: None,
            filter_on: true,
            transparent: false,
            checker: false,
            side_light: false,
        }
    }
}
impl ViewOpts {
    pub fn active_filter(&self) -> Option<&crate::screenfx::FxStack> {
        self.filter.as_ref().filter(|s| self.filter_on && s.any_active())
    }
    pub fn filter_animates(&self) -> bool {
        self.filter_on && self.filter.as_ref().is_some_and(crate::screenfx::FxStack::any_moving)
    }
    pub fn menu_label(&self) -> String {
        match self.active_filter() {
            Some(f) => format!("View: {}", f.name),
            None => "View".into(),
        }
    }
}
#[derive(Clone, Copy, Default)]
pub struct ViewUi {
    pub game: bool,
    pub xray: bool,
    pub shading: bool,
}
/// The rows of a View menu: what is drawn over the scene, then how it looks.
pub fn view_ui(ui: &mut egui::Ui, salt: &str, v: &mut ViewOpts, show: ViewUi) -> bool {
    let mut ch = shown_ui(ui, v, show.xray);
    ui.separator();
    ch |= look_ui(ui, salt, v, show);
    ch
}
/// What is drawn over the scene. `xray`: the view has an edit mode.
pub fn shown_ui(ui: &mut egui::Ui, v: &mut ViewOpts, xray: bool) -> bool {
    let mut ch = false;
    ch |= crate::ui::menu::check(ui, &mut v.helpers, "Helpers")
        .on_hover_text("Bones, lights, cameras, markers, selection outlines and the grid. Off = clean view of just the models")
        .changed();
    ch |= ui
        .add_enabled(v.helpers, |ui: &mut egui::Ui| crate::ui::menu::check(ui, &mut v.grid, "Grid"))
        .on_disabled_hover_text("The grid is hidden together with the helpers: turn Helpers on to show it")
        .changed();
    if xray {
        ch |= crate::ui::menu::check(ui, &mut v.xray, "Select through mesh")
            .on_hover_text("Edit mode: vertices and edges behind the surface are shown and can be clicked / box-selected")
            .changed();
    }
    ch
}
/// The names of `ViewOpts::shading`, for a menu and for a bar.
pub const SHADINGS: [(u8, &str, &str); 3] = [(0, "Textured and lit", "Lit"), (1, "Unlit", "Unlit"), (2, "Flat colour", "Flat")];
/// How the scene looks: shading, the game's light, wireframe, filters.
pub fn look_ui(ui: &mut egui::Ui, salt: &str, v: &mut ViewOpts, show: ViewUi) -> bool {
    let mut ch = false;
    if show.shading {
        for (s, l, _) in SHADINGS {
            ch |= crate::ui::menu::value(ui, &mut v.shading, s, l).changed();
        }
        ui.separator();
    }
    if show.game {
        ch |= crate::ui::menu::check(ui, &mut v.game, "Game lighting")
            .on_hover_text("Sun, lights, fog and sky as set under Environment. Off = neutral editor light")
            .changed();
    }
    ch |= crate::ui::menu::check(ui, &mut v.wire, "Wireframe").changed();
    ch |= crate::ui::menu::check(ui, &mut v.psx, "PSX look")
        .on_hover_text("Low resolution, affine UVs, vertex snapping, 15-bit dither")
        .changed();
    if v.psx {
        ui.horizontal_wrapped(|ui| {
            for r in [240u32, 320, 480, 640] {
                ch |= crate::theme::kit::selectable_value(ui, &mut v.psx_res, r, format!("{r}p")).changed();
            }
        });
    }
    ui.separator();
    ch |= crate::screenfx::filter::filter_ui_on(ui, salt, &mut v.filter, &mut v.filter_on);
    ch
}
