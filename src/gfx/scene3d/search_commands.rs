//! What Model and Level hand to the one search (`ui::search`): their tools and commands, listed without a tab being
//! built, what running one does, and the quick favourites (Q) that its stars fill.
use super::docks::tool_glyph;
use super::model_keys::{COMMANDS, Cmd};
use super::modifiers::{ModKind, Modifier};
use super::*;
use crate::theme::{action_icon, is_shortcut};
use crate::ui::search::{Command, Source, Stars};
use std::sync::Mutex;

/// What only the search and a menu lead to: id, name, keys.
const MODEL_EXTRAS: &[(&str, &str, &str)] = &[
    ("do:geonodes", "Geometry nodes", ""),
    ("do:matnodes", "Material nodes", ""),
    ("do:bake", "Bake normal map…", ""),
    ("do:collection", "Move to collection", ""),
    ("quad", "Four views", "Alt Q"),
    ("history", "History", ""),
    ("animate", "Animate: open the timeline", ""),
    ("modelling", "Back to modelling", ""),
];

const LEVEL_EXTRAS: &[(&str, &str, &str)] = &[
    ("quad", "Four views", "Alt Q"),
    ("frame", "Frame selection", "F"),
    ("history", "History", ""),
    ("uv", "UV editor", "Shift U"),
    ("isolate", "Isolate selection", "/"),
    ("undo", "Undo", "Ctrl Z"),
    ("redo", "Redo", "Ctrl Shift Z"),
    ("rename", "Rename", "F2"),
    ("wire", "Toggle wireframe", "Z"),
    ("snap", "Toggle snap", "Shift G"),
    ("recalc", "Recalculate normals", ""),
    ("fill", "Fill", ""),
    ("bridge", "Bridge edge loops", ""),
    ("dissolve", "Dissolve", ""),
];

fn command(id: impl Into<String>, name: &str, keys: &'static str) -> Command {
    let keys = if is_shortcut(keys) { keys } else { "" };
    Command { id: id.into(), name: name.to_string(), icon: action_icon(name), keys, tool: false, star: false }
}

fn tools(kind: Kind) -> impl Iterator<Item = Command> {
    TOOLS.into_iter().filter(move |t| kind.allows(*t)).map(|t| Command {
        id: format!("tool:{}", t.name()),
        name: t.name().to_string(),
        icon: tool_glyph(t),
        keys: "",
        tool: true,
        star: false,
    })
}

fn extras(list: &'static [(&'static str, &'static str, &'static str)]) -> impl Iterator<Item = Command> {
    list.iter().map(|(id, name, keys)| command(*id, name, keys))
}

fn model_commands() -> Vec<Command> {
    let edits = COMMANDS.iter().map(|c| {
        // While animating, these two undo the animation (`animate_pending`), which knows them by the shared ids.
        let id = match c.1 {
            "Undo" => "undo".to_string(),
            "Redo" => "redo".to_string(),
            name => format!("cmd:{name}"),
        };
        Command { star: true, ..command(id, c.1, c.2) }
    });
    let timeline = super::animating::COMMANDS.into_iter().map(|c| command(c.1, c.0, ""));
    edits.chain(extras(MODEL_EXTRAS)).chain(timeline).chain(tools(Kind::Model)).collect()
}

fn level_commands() -> Vec<Command> {
    extras(LEVEL_EXTRAS).chain(tools(Kind::Level)).collect()
}

pub(crate) static MODEL: Source =
    Source { tab: "model", list: model_commands, stars: Some(&Stars { has: is_favourite, toggle: toggle_favourite }) };
pub(crate) static LEVEL: Source = Source { tab: "level", list: level_commands, stars: None };

/// The quick favourites, by command name; read from disk once.
static FAVOURITES: Mutex<Option<Vec<String>>> = Mutex::new(None);

fn favourites_path() -> Option<std::path::PathBuf> {
    let test = cfg!(test) || std::env::var("KILN_AUDIO").is_ok_and(|v| v == "off");
    crate::shell::data_dir(test).map(|d| d.join("model_favourites.json"))
}

fn with_favourites<R>(f: impl FnOnce(&mut Vec<String>) -> R) -> R {
    let mut kept = FAVOURITES.lock().unwrap_or_else(|e| e.into_inner());
    f(kept.get_or_insert_with(|| {
        if cfg!(test) {
            vec![]
        } else {
            favourites_path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
        }
    }))
}

pub(super) fn favourites() -> Vec<String> {
    with_favourites(|list| list.clone())
}

// Ignoring case: favourites saved before names became sentence case still match.
pub(super) fn is_favourite(name: &str) -> bool {
    with_favourites(|list| list.iter().any(|n| n.eq_ignore_ascii_case(name)))
}

pub(super) fn toggle_favourite(name: &str) {
    let list = with_favourites(|list| {
        match list.iter().position(|n| n.eq_ignore_ascii_case(name)) {
            Some(i) => {
                list.remove(i);
            }
            None => list.push(name.to_string()),
        }
        list.clone()
    });
    if !cfg!(test)
        && let Some(p) = favourites_path()
        && let Ok(b) = serde_json::to_vec_pretty(&list)
        && let Err(e) = std::fs::write(p, b)
    {
        crate::modules::notify_brief(format!("Could not remember favourites: {e}"));
    }
}

fn named(name: &str) -> Option<Cmd> {
    COMMANDS.iter().find(|c| c.1 == name).map(|c| c.0)
}

impl BuildTab {
    /// Runs a command asked for by `Tab::run_command`.
    pub(super) fn run_asked(&mut self, id: &str, scene: &mut BuildScene, cx: &mut TabCtx, ctx: &egui::Context) {
        if let Some(cmd) = id.strip_prefix("cmd:").and_then(named) {
            self.exec(cmd, scene, cx, ctx);
            return;
        }
        if id.starts_with("anim:") {
            // The timeline takes it from `pending` once it is open.
            self.enter_animate(scene);
            self.pending = Some(id.to_string());
            ctx.request_repaint();
            return;
        }
        match id {
            "do:geonodes" => self.open_nodes_of_picked(scene),
            "do:matnodes" => match self.active_mat {
                Some(mat) => self.open_material_nodes(scene, mat),
                None => crate::modules::notify_brief("Add a material first"),
            },
            "do:bake" => self.open_normal_bake(),
            "do:collection" => self.ask_collection(ctx),
            other => self.run_named(other, scene),
        }
    }

    /// The geometry nodes of the picked mesh, adding the modifier when it has none.
    fn open_nodes_of_picked(&mut self, scene: &mut BuildScene) {
        let picked = self.sel.active().filter(|id| scene.obj(*id).is_some_and(|o| o.is_mesh()));
        let Some(id) = picked else {
            crate::modules::notify_brief("Select a mesh object first");
            return;
        };
        let Some(o) = scene.obj_mut(id) else { return };
        let found = o.mods.iter().position(|m| matches!(m.kind, ModKind::Nodes {}));
        let at = found.unwrap_or(o.mods.len());
        if found.is_none() {
            o.mods.push(Modifier::new(ModKind::Nodes {}));
        }
        let fresh = o.mods[at].graph.is_none();
        if fresh {
            o.mods[at].graph = Some(super::geonodes::starter());
            o.rev = super::model::next_gen();
            scene.touch();
            self.commit(scene, "add geometry nodes");
        }
        self.geo_view = Default::default();
        self.geo_view.open = Some((id, at));
    }
}
