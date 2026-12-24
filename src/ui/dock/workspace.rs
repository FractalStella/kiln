//! Saved workspaces (QA-0202): named dock layouts a module switches between from its module bar. A module gives its
//! built-in workspaces; the user saves more, resets one back, or deletes their own. Kept Kiln-wide per module.
use super::adaptive::{self, Fit};
use crate::theme;
use eframe::egui;
use serde::{Deserialize, Serialize};

/// Every panel's place: the module's dock tree (`tree::Tree`), the same value its docks run on.
pub type Layout = super::tree::Tree;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Workspace {
    pub name: String,
    pub layout: Layout,
}

/// The longest workspace name.
pub const NAME_MAX: usize = 32;

/// A typed name made fit to keep: trimmed, at most NAME_MAX characters, None when empty.
pub fn clean_name(name: &str) -> Option<String> {
    let t: String = name.trim().chars().take(NAME_MAX).collect();
    let t = t.trim_end().to_string();
    (!t.is_empty()).then_some(t)
}

/// One module's saved workspaces and the one in use.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Store {
    pub saved: Vec<Workspace>,
    pub current: Option<String>,
}

impl Store {
    /// The built-in names first, then the user's own, each once.
    pub fn names(&self, presets: &[Workspace]) -> Vec<String> {
        let mut out: Vec<String> = presets.iter().map(|w| w.name.clone()).collect();
        for w in &self.saved {
            if !out.iter().any(|n| n.eq_ignore_ascii_case(&w.name)) {
                out.push(w.name.clone());
            }
        }
        out
    }

    /// The name a switcher shows: the one in use, else the first built-in one, which is the layout a module starts with.
    pub fn shown(&self, presets: &[Workspace]) -> String {
        self.current.clone().or_else(|| presets.first().map(|w| w.name.clone())).unwrap_or_default()
    }

    pub fn is_preset(presets: &[Workspace], name: &str) -> bool {
        presets.iter().any(|w| w.name.eq_ignore_ascii_case(name))
    }

    /// The layout kept under `name`: the user's copy first, then the built-in one.
    pub fn find(&self, presets: &[Workspace], name: &str) -> Option<Layout> {
        self.saved.iter().chain(presets).find(|w| w.name.eq_ignore_ascii_case(name)).map(|w| w.layout.clone())
    }

    /// Switches to `name` and gives its layout.
    pub fn pick(&mut self, presets: &[Workspace], name: &str) -> Option<Layout> {
        let layout = self.find(presets, name)?;
        self.current = self.names(presets).into_iter().find(|n| n.eq_ignore_ascii_case(name));
        Some(layout)
    }

    /// Keeps `layout` under `name` (replacing a workspace of that name) and makes it current; the name kept.
    pub fn save_as(&mut self, name: &str, layout: &Layout) -> Option<String> {
        let name = clean_name(name)?;
        self.saved.retain(|w| !w.name.eq_ignore_ascii_case(&name));
        self.saved.push(Workspace { name: name.clone(), layout: layout.clone() });
        self.current = Some(name.clone());
        Some(name)
    }

    /// Puts the current workspace back as it was saved; a built-in one loses the user's changes to it.
    pub fn reset(&mut self, presets: &[Workspace]) -> Option<Layout> {
        let name = self.current.clone()?;
        if let Some(p) = presets.iter().find(|w| w.name.eq_ignore_ascii_case(&name)) {
            self.saved.retain(|w| !w.name.eq_ignore_ascii_case(&name));
            return Some(p.layout.clone());
        }
        self.find(presets, &name)
    }

    /// Deletes a workspace of the user's own; built-in ones cannot be deleted.
    pub fn delete(&mut self, presets: &[Workspace], name: &str) -> bool {
        if Self::is_preset(presets, name) {
            return false;
        }
        let before = self.saved.len();
        self.saved.retain(|w| !w.name.eq_ignore_ascii_case(name));
        if self.current.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(name)) {
            self.current = None;
        }
        self.saved.len() != before
    }
}

fn store_id(module: &str) -> egui::Id {
    egui::Id::unique(("dock_workspaces", module))
}

pub fn store(ctx: &egui::Context, module: &str) -> Store {
    ctx.data_mut(|d| d.get_persisted(store_id(module))).unwrap_or_default()
}

pub fn keep(ctx: &egui::Context, module: &str, store: &Store) {
    ctx.data_mut(|d| d.insert_persisted(store_id(module), store.clone()));
}

/// The widest a workspace's name gets in a bar; its tip has all of it.
const NAME_W: f32 = 120.0;

/// The workspace switcher for a module bar: a button with the workspace's name (without `named`, only its icon and
/// arrow, for a narrow window) over the workspaces, Save as, Reset, Delete and the layout choice. `now` is the module's
/// layout this frame; the answer is a layout to apply.
pub fn switcher(ui: &mut egui::Ui, module: &str, presets: &[Workspace], now: &Layout, named: bool) -> Option<Layout> {
    let name = store(ui.ctx(), module).shown(presets);
    let font = egui::TextStyle::Button.resolve(ui.style());
    let short = theme::elide(ui.painter(), &name, &font, NAME_W, false);
    let text = if named { format!("{short} ▾") } else { "▾".to_string() };
    let tip = format!("Workspace: {name}. Switch, save or reset the layout of the panels");
    let r = theme::icon_text_button(ui, "docks", &text, false, &tip);
    let mut out = None;
    crate::ui::menu::of(&r).stays_open().show(|ui| {
        out = menu(ui, module, presets, now);
    });
    out
}

/// The workspace menu's entries without its button, for a module that puts them in one of its menus (Forge). Returns the layout to apply when one was picked.
pub fn menu(ui: &mut egui::Ui, module: &str, presets: &[Workspace], now: &Layout) -> Option<Layout> {
    let ctx = ui.ctx().clone();
    let mut st = store(&ctx, module);
    let draft_id = egui::Id::unique(("dock_workspace_draft", module));
    let mut out = None;
    let mut changed = false;
    ui.set_min_width(theme::size::CARD_W);
    theme::section(ui, "Workspaces");
    for name in st.names(presets) {
        let on = st.current.as_deref() == Some(name.as_str());
        if crate::ui::menu::choice(ui, on, &name).on_hover_text("Switch to this layout of the panels").clicked() {
            out = st.pick(presets, &name);
            changed = true;
            ui.close();
        }
    }
    ui.separator();
    let mut draft: String = ctx.data(|d| d.get_temp(draft_id)).unwrap_or_default();
    let mut save = false;
    ui.horizontal(|ui| {
        let field = ui.add(
            crate::theme::kit::TextEdit::singleline(&mut draft).hint_text("New workspace name").desired_width(theme::size::CARD_W / 2.0),
        );
        save = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let ok = clean_name(&draft).is_some();
        save |= theme::btn_if(ui, ok, "Save as").on_disabled_hover_text("Type a name first").clicked();
    });
    if save && st.save_as(&draft, now).is_some() {
        draft.clear();
        changed = true;
    }
    ctx.data_mut(|d| d.insert_temp(draft_id, draft));
    if let Some(name) = st.current.clone() {
        if crate::ui::menu::item(ui, "reset", &format!("Reset {name}")).on_hover_text("Put this workspace back as it was saved").clicked() {
            out = st.reset(presets);
            changed = true;
            ui.close();
        }
        if !Store::is_preset(presets, &name)
            && crate::ui::menu::item(ui, "delete", &format!("Delete {name}")).on_hover_text("Your own workspaces only").clicked()
        {
            changed |= st.delete(presets, &name);
            ui.close();
        }
    }
    ui.separator();
    theme::section(ui, "Layout");
    let now_fit = adaptive::fit(&ctx);
    for fit in Fit::ALL {
        if crate::ui::menu::choice(ui, now_fit == fit, fit.name()).on_hover_text(fit.hint()).clicked() {
            adaptive::set_fit(&ctx, fit);
        }
    }
    if changed {
        keep(&ctx, module, &st);
    }
    out
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/dock/workspace.rs"]
mod tests;
