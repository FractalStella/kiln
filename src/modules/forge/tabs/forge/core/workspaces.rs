use super::*;

/// One click sets the station and the bottom tool for a job.
pub const WORKSPACES: [(&str, &str); 8] = [
    ("Overview", "Project overview: scenes, changes, builds"),
    ("Scene", "Nodes, properties and assets"),
    ("Story", "Cast, moments and the story map"),
    ("Code", "Edit the scripts of this game in Code"),
    ("Game", "Run the game and watch it"),
    ("Export", "Budget, profiles and builds"),
    ("Settings", "Project settings, input, autoloads and packages"),
    ("Animation", "Nodes, properties and the scene view with the timeline underneath"),
];
pub const WORKSPACE_STORY: usize = 2;
pub const WORKSPACE_PROJECT: usize = 6;
pub const WORKSPACE_SHIP: usize = 5;
pub const WORKSPACE_ANIM: usize = 7;
pub const WORKSPACE_GAME: usize = 4;
pub const WORKSPACE_CODE: usize = 3;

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
            forge::Station::Anvil => 4,
            forge::Station::Fire => WORKSPACE_SHIP,
            forge::Station::Systems => WORKSPACE_PROJECT,
        }
    }

    pub(crate) fn apply_workspace(&mut self, index: usize) {
        if index == WORKSPACE_CODE {
            self.show_code();
            return;
        }
        self.xf.x.anim_view = index == WORKSPACE_ANIM;
        match index {
            WORKSPACE_ANIM => {
                self.xf.station = forge::Station::Stage;
                self.center = 0;
                self.open_tool(Bottom::Anim);
            }
            0 => {
                self.xf.station = forge::Station::Forge;
            }
            1 => {
                self.xf.station = forge::Station::Stage;
                self.center = 0;
                self.open_tool(Bottom::Library);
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
}
