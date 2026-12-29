use super::*;

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Prefs {
    pub still: bool,
    pub no_heat: bool,
    pub density: u8,
    pub rail_small: bool,
    pub wall: Vec<String>,
    pub off_wall: Vec<String>,
    pub pins: Option<Vec<String>>,
    pub hidden_widgets: Vec<String>,
    pub volume_down: f32,
    pub muted: bool,
    pub group_order: Vec<String>,
    pub update_channel: Option<crate::update::Channel>,
    /// Feature usage counting (Settings > Privacy): None until the user answered the first-start question.
    pub usage: Option<bool>,
}

// `data_dir` and `seed_test_build_dir` are `kiln_settings::folders` in `crates/` now. Reading and saving a file with choices is
// `kiln_settings::kept`: what the user chose goes in `settings/`, the window, open tabs and recent files in `state/`.
// The window's place is `kiln_program::place`, the open tabs and recent files are `kiln_window`.
