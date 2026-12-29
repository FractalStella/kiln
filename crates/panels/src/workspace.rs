//! Workspaces: layouts of the panels with a name, to switch between. A module can come with some; the user saves more.
use crate::layout::Layout;
use egui::Ui;
use kiln_controls::menu::Item;
use kiln_controls::{Button, Field, keyboard, section};
use kiln_look::Icon;
use serde::{Deserialize, Serialize};

/// The width of the field for the name of a new workspace.
const NAME: f32 = 160.0;

/// The longest name, in letters.
const NAME_MAX: usize = 32;
/// The name of the layout a module starts with, when it does not come with workspaces.
pub(crate) const STANDARD: &str = "Standard";

/// A layout with its name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Workspace {
    pub name: String,
    pub layout: Layout,
}

/// The workspaces of a module that the user made or changed, and the one in use.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Workspaces {
    pub saved: Vec<Workspace>,
    /// `None` for the first of those the module comes with.
    pub current: Option<String>,
}

/// Whether two names are the same to the user.
fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// A name as it is kept: without spaces around it and not too long. `None` for an empty one.
fn clean(name: &str) -> Option<String> {
    let short: String = name.trim().chars().take(NAME_MAX).collect();
    let name = short.trim_end();
    (!name.is_empty()).then(|| name.to_string())
}

impl Workspaces {
    /// Every name: those of `own`, which the module comes with, then the user's.
    pub(crate) fn names(&self, own: &[Workspace]) -> Vec<String> {
        let mut names: Vec<String> = own.iter().map(|workspace| workspace.name.clone()).collect();
        for workspace in &self.saved {
            if !names.iter().any(|name| same(name, &workspace.name)) {
                names.push(workspace.name.clone());
            }
        }
        names
    }

    /// The one in use.
    pub(crate) fn current(&self, own: &[Workspace]) -> String {
        let names = self.names(own);
        let kept = self.current.as_ref().and_then(|current| names.iter().find(|name| same(name, current)));
        kept.or(names.first()).cloned().unwrap_or_default()
    }

    /// The layout of a workspace: as the user saved it, else as the module comes with it.
    pub(crate) fn layout(&self, own: &[Workspace], name: &str) -> Option<Layout> {
        self.saved.iter().chain(own).find(|workspace| same(&workspace.name, name)).map(|workspace| workspace.layout.clone())
    }

    /// Keeps `layout` under a name, in place of one of that name, and uses it. False for an empty name.
    pub(crate) fn save(&mut self, name: &str, layout: &Layout) -> bool {
        let Some(name) = clean(name) else { return false };
        self.saved.retain(|workspace| !same(&workspace.name, &name));
        self.saved.push(Workspace { name: name.clone(), layout: layout.clone() });
        self.current = Some(name);
        true
    }

    /// Forgets what the user saved under a name. One that the module comes with is then as it was; one of the user's is
    /// gone.
    pub(crate) fn forget(&mut self, name: &str) {
        self.saved.retain(|workspace| !same(&workspace.name, name));
    }
}

/// The rows about workspaces in the menu of panels. `draft` is the name being typed, `now` the layout as it is. The answer
/// is a layout to use.
pub(crate) fn rows(ui: &mut Ui, spaces: &mut Workspaces, own: &[Workspace], draft: &mut String, now: &Layout) -> Option<Layout> {
    let mut picked = None;
    section::heading(ui, "Workspaces");
    let current = spaces.current(own);
    for name in spaces.names(own) {
        if Item::round(name == current, &*name).tip("Moves the panels to where this workspace has them").show(ui).clicked() {
            picked = spaces.layout(own, &name);
            spaces.current = Some(name);
            ui.close();
        }
    }
    ui.horizontal(|ui| {
        let field = Field::line(draft, "Name of a new workspace").hint("New workspace").width(NAME).show(ui);
        let entered = keyboard::submitted_here(&field);
        let save = Button::new("Save").on_if(clean(draft).is_some()).why_off("Type a name first");
        if (save.tip("Keeps the panels as they are now under this name").show(ui).clicked() || entered) && spaces.save(draft, now) {
            draft.clear();
        }
    });
    let is_own = own.iter().any(|workspace| same(&workspace.name, &current));
    let reset = Item::new(format!("Reset \"{current}\"")).icon(Icon::Reset);
    if reset
        .tip(if is_own { "Puts every panel back where it started" } else { "Puts every panel back where you saved it" })
        .show(ui)
        .clicked()
    {
        if is_own {
            spaces.forget(&current);
        }
        picked = spaces.layout(own, &current);
        ui.close();
    }
    if !is_own && Item::new(format!("Delete {current}")).icon(Icon::Delete).removes().tip("The panels stay as they are").show(ui).clicked()
    {
        spaces.forget(&current);
        spaces.current = None;
        ui.close();
    }
    picked
}
