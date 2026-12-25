//! Ember in Forge: its scripts are compiled when something changes and before a play, the engine reads the new ones, and a
//! paused game shows its calls and variables in Ember's own words.

use super::*;
use crate::lang::dot_ember::{self, Built, Game};

#[derive(Default)]
pub(crate) struct EmberBuild {
    job: Option<mpsc::Receiver<Result<Built, String>>>,
    /// Something changed while the job was running.
    again: bool,
    /// The game that was looked at when it opened.
    seen: Option<PathBuf>,
    /// The last build without mistakes: it is what the engine runs.
    pub(super) game: Option<Game>,
}

/// A variable whose value is in a field of the object that the debugger gave: the object is asked for it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Boxed {
    var: usize,
    object: u64,
    field: &'static str,
}

/// Whether a change of this file can bring or solve a mistake in a script.
pub(super) fn matters(path: &Path) -> bool {
    const READ: [&str; 6] = [dot_ember::EXT, "gd", "cs", "tscn", "tres", "kgame"];
    crate::util::files::has_ext(path, &READ)
}

impl Engine {
    /// Compiles in the background; the result comes with `ember_tick`.
    pub(super) fn ember_changed(&mut self) {
        let Some(root) = self.project() else { return };
        if self.xf.x.ember.job.is_some() {
            self.xf.x.ember.again = true;
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = crate::ui::files::ctx();
        std::thread::spawn(move || {
            _ = tx.send(dot_ember::build_for_engine(&root));
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
        self.xf.x.ember.job = Some(rx);
    }

    pub(super) fn ember_tick(&mut self) {
        let project = self.project();
        if self.xf.x.ember.seen != project {
            self.xf.x.ember = EmberBuild { seen: project, ..Default::default() };
            self.ember_changed();
        }
        let Some(job) = &self.xf.x.ember.job else { return };
        let built = match job.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err("The Ember compiler stopped".into()),
            Ok(built) => built,
        };
        self.xf.x.ember.job = None;
        self.ember_built(built);
        if std::mem::take(&mut self.xf.x.ember.again) {
            self.ember_changed();
        }
    }

    /// Compiles now. False when a mistake keeps the game from running.
    pub(super) fn build_ember(&mut self) -> bool {
        let Some(root) = self.project() else { return true };
        let built = dot_ember::build_for_engine(&root);
        let runs = built.as_ref().is_ok_and(|b| b.first_error().is_none());
        if let Some(error) = built.as_ref().ok().and_then(Built::first_error) {
            notify(Level::Error, error);
        }
        self.ember_built(built);
        runs
    }

    fn ember_built(&mut self, built: Result<Built, String>) {
        let built = match built {
            Ok(built) => built,
            Err(why) => {
                notify(Level::Error, format!("The Ember scripts were not compiled: {why}"));
                return;
            }
        };
        self.project_diags.retain(|(path, _)| !dot_ember::is_ember(path));
        self.project_diags.extend(built.problems);
        self.xf.x.game.classes_changed |= built.changes.classes;
        if built.game.is_some() {
            self.xf.x.ember.game = built.game;
            self.place_breakpoints();
        }
        let scripts = built.changes.scripts;
        if scripts.is_empty() {
            return;
        }
        // The game that runs keeps its state, as with GDScript.
        if self.host.as_ref().is_some_and(|h| h.is_ready()) {
            self.call("hot_reload", json!([scripts]), if self.playing { Rk::Quiet } else { Rk::Mut });
        }
        if let Some(game) = self.game_host.as_mut() {
            for script in &scripts {
                game.greload(script);
            }
        }
    }

    /// The names of the paused game's calls. None for those that the compiler made, which are not shown.
    pub(super) fn call_names(&self, frames: &[(String, i64, String)]) -> Vec<Option<String>> {
        let is_ember = |f: &(String, i64, String)| dot_ember::is_ember(Path::new(&f.0));
        let game = self.xf.x.ember.game.as_ref().filter(|_| frames.iter().any(is_ember));
        game.and_then(|game| game.calls(frames)).unwrap_or_else(|| frames.iter().map(|f| Some(f.2.clone())).collect())
    }

    /// All variables of a call are here: an Ember one gets them as they are written in the script.
    pub(super) fn name_variables(&mut self) {
        let Some((game, paused)) = self.xf.x.ember.game.as_ref().zip(self.paused.as_mut()) else { return };
        let Some(call) = paused.frames.get(paused.frame_sel).filter(|f| dot_ember::is_ember(Path::new(&f.0))) else { return };
        let given: Vec<(String, String)> = paused.vars.iter().map(|v| (v.0.clone(), v.2.clone())).collect();
        let Some(named) = game.variables(call, given) else { return };
        let (mut vars, mut raw, mut boxed) = (vec![], vec![], vec![]);
        paused.engine_names.clear();
        for variable in named {
            let (Some(old), Some(value)) = (paused.vars.get(variable.from), paused.raw.get(variable.from)) else { continue };
            if let (Some(field), dbg::Var::Obj(object)) = (variable.inside, value) {
                boxed.push(Boxed { var: vars.len(), object: *object, field });
            }
            paused.engine_names.insert(variable.name.clone(), old.0.clone());
            vars.push((variable.name, old.1, variable.value.unwrap_or_else(|| old.2.clone())));
            raw.push(value.clone());
        }
        (paused.want_vars, paused.vars, paused.raw) = (vars.len(), vars, raw);
        let objects: Vec<dbg::Var> = boxed.iter().map(|b| dbg::Var::Int(b.object as i64)).collect();
        paused.boxed = boxed;
        if let Some(d) = self.dbg.as_ref().filter(|_| !objects.is_empty()) {
            d.send("scene:inspect_objects", vec![dbg::Var::Arr(objects), dbg::Var::Bool(false)]);
        }
    }
}

impl Pause {
    /// The objects that were asked for came: their values take their places.
    pub(super) fn unbox(&mut self) {
        let (inside, vars, raw) = (&self.inside, &mut self.vars, &mut self.raw);
        self.boxed.retain(|b| {
            let Some(fields) = inside.get(&b.object) else { return true };
            let value = fields.iter().find(|(name, _)| name == b.field).map(|(_, value)| value);
            if let (Some(value), Some(var), Some(raw)) = (value, vars.get_mut(b.var), raw.get_mut(b.var)) {
                var.2 = value.show();
                *raw = value.clone();
            }
            false
        });
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/script/ember_build/tests.rs"]
mod tests;
