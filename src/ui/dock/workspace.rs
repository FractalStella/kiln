//! Saved workspaces (QA-0202): named dock layouts a module switches between from its module bar. A module gives its
//! built-in workspaces; the user saves more, resets one back, or deletes their own. Kept Kiln-wide per module.
use super::adaptive::{self, Fit};
use crate::theme;
use eframe::egui;
use serde::{Deserialize, Serialize};

/// Where one panel sits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub panel: String,
    pub left: bool,
    pub open: bool,
    pub folded: bool,
    /// Floating as its own panel with its top-left here, instead of docked.
    #[serde(default)]
    pub float: Option<[f32; 2]>,
}

/// Every panel of a module, in order from top to bottom within its side.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub places: Vec<Place>,
}

impl Layout {
    pub fn place(&self, panel: &str) -> Option<&Place> {
        self.places.iter().find(|p| p.panel == panel)
    }
}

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

fn fit_glyph(fit: Option<Fit>) -> &'static str {
    match fit {
        None => "fit",
        Some(Fit::Wide) => "grid",
        Some(Fit::Laptop) => "docks",
        Some(Fit::Narrow) => "menu",
    }
}

/// The workspace switcher for a module bar: the workspaces, Save as, Reset, Delete and the layout choice. `now` is
/// the module's layout this frame; the answer is a layout to apply.
pub fn switcher(ui: &mut egui::Ui, module: &str, presets: &[Workspace], now: &Layout) -> Option<Layout> {
    let ctx = ui.ctx().clone();
    let mut st = store(&ctx, module);
    let shown = st.current.clone().unwrap_or_else(|| "Workspace".to_string());
    let r = theme::icon_text_button(ui, "docks", &shown, false, "Workspaces: switch, save or reset the layout of the panels");
    let draft_id = egui::Id::unique(("dock_workspace_draft", module));
    let mut out = None;
    let mut changed = false;
    egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(theme::size::CARD_W);
        theme::section(ui, "Workspaces");
        for name in st.names(presets) {
            let on = st.current.as_deref() == Some(name.as_str());
            let icon = if Store::is_preset(presets, &name) { "docks" } else { "star" };
            if theme::icon_text_button(ui, icon, &name, on, "Switch to this layout of the panels").clicked() {
                out = st.pick(presets, &name);
                changed = true;
                ui.close();
            }
        }
        ui.separator();
        let mut draft: String = ctx.data(|d| d.get_temp(draft_id)).unwrap_or_default();
        let mut save = false;
        ui.horizontal(|ui| {
            let field =
                ui.add(egui::TextEdit::singleline(&mut draft).hint_text("New workspace name").desired_width(theme::size::CARD_W / 2.0));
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
            if theme::icon_text_button(ui, "undo", &format!("Reset {name}"), false, "Put this workspace back as it was saved").clicked() {
                out = st.reset(presets);
                changed = true;
                ui.close();
            }
            if !Store::is_preset(presets, &name)
                && theme::icon_text_button(ui, "delete", &format!("Delete {name}"), false, "Your own workspaces only").clicked()
            {
                changed |= st.delete(presets, &name);
                ui.close();
            }
        }
        ui.separator();
        theme::section(ui, "Layout");
        let forced = adaptive::forced(&ctx);
        let picks = std::iter::once((None, "Follow the window", "Change the layout when the window crosses a size"))
            .chain(Fit::ALL.iter().map(|f| (Some(*f), f.name(), f.hint())));
        for (fit, name, tip) in picks {
            if theme::icon_text_button(ui, fit_glyph(fit), name, forced == fit, tip).clicked() {
                adaptive::set_forced(&ctx, fit);
            }
        }
    });
    if changed {
        keep(&ctx, module, &st);
    }
    out
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/dock/workspace.rs"]
mod tests;
