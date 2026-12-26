//! Ember, the language of `.ember` files. Its compiler and its language server are one library (the crate `ember-lang`) that
//! Kiln holds: this is all of Kiln that talks to it. `crate::gdscript` is GDScript.

use crate::gdscript::Diag;
use crate::gdscript::ide::{Sym, SymKind, Syms};
use crate::gdscript::names;
use crate::project::class_cache;
use crate::util::files::{has_ext, source_files};
use ember_lang::check::{self, Checked};
use ember_lang::editor::View;
use ember_lang::editor::outline::{Entry, Kind};
use ember_lang::editor::paused;
use ember_lang::godot::Godot;
use ember_lang::project::{Project, Source};
use ember_lang::source::{Level, Lines, Problem};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, mpsc};

pub const EXT: &str = "ember";
/// Kiln started with this is Ember's language server, over its input and output.
pub const SERVER_FLAG: &str = "--ember-server";
/// Code inside code takes a lot of memory in the compiler, more than a thread of Kiln has.
const MEMORY: usize = 64 << 20;
const STOPPED: &str = "The Ember compiler stopped. This is a bug in Kiln";

pub fn is_ember(path: &Path) -> bool {
    has_ext(path, &[EXT])
}

pub fn has_scripts(root: &Path) -> bool {
    !source_files(root, &[EXT]).is_empty()
}

fn godot() -> &'static Godot {
    static GODOT: OnceLock<Godot> = OnceLock::new();
    GODOT.get_or_init(Godot::load)
}

/// Runs a piece of the compiler on a thread of its own. A mistake in the compiler is an error here, never the end of Kiln.
fn apart<T: Send>(work: impl FnOnce() -> Result<T, String> + Send) -> Result<T, String> {
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new().stack_size(MEMORY).spawn_scoped(scope, work).map_err(|e| e.to_string())?;
        thread.join().unwrap_or_else(|_| Err(STOPPED.into()))
    })
}

pub fn serve() -> Result<(), String> {
    apart(|| ember_lang::editor::server::run(std::io::stdin(), std::io::stdout()))
}

/// What the compiler found in a game's Ember scripts.
#[derive(Default)]
pub struct Built {
    pub problems: Vec<(PathBuf, Diag)>,
    /// What the engine has to read again, with what builds before this one left.
    pub changes: Changes,
    /// What the engine runs now. None when a mistake kept the scripts from being written.
    pub game: Option<Game>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    /// Scripts (res://).
    pub scripts: BTreeSet<String>,
    /// The game has other class names than before.
    pub classes: bool,
}

/// The changes of each game that Forge hasn't given to its engine yet: an export or an import compiles too. Held while a
/// build runs, since a save and Play can both ask, and they write the same files.
static WAITING: Mutex<Option<HashMap<PathBuf, Changes>>> = Mutex::new(None);

type Question = Box<dyn FnOnce(&View) + Send>;

/// The checked scripts of one build, kept to answer questions about the game that runs them, also when the files have
/// changed since. They live on the thread that checked them, which ends when this is dropped.
pub struct Game(mpsc::Sender<Question>);

impl Built {
    pub fn errors(&self) -> impl Iterator<Item = &(PathBuf, Diag)> {
        self.problems.iter().filter(|(_, d)| !d.warn)
    }

    /// `player.ember:12: amuont doesn't exist`, for the first mistake that stops the game from running.
    pub fn first_error(&self) -> Option<String> {
        let (path, d) = self.errors().next()?;
        Some(format!("{}:{}: {}", path.file_name().unwrap_or_default().to_string_lossy(), d.line + 1, d.msg))
    }
}

fn diag_of(lines: &Lines, text: &str, problem: &Problem) -> Diag {
    let from = lines.line_and_column(problem.span.start);
    let line_text = text.lines().nth(from.0 as usize - 1).unwrap_or("");
    // Counted in letters from 0; a mistake that goes on below ends with its first line.
    let column = |at: u32| {
        let start = lines.start(from.0).unwrap_or(0);
        line_text.char_indices().take_while(|(i, _)| start as usize + i < at as usize).count() as u32
    };
    let col = column(problem.span.start);
    let faded = matches!(problem.level, Level::Warning("unused" | "unreachable"));
    Diag {
        line: from.0 - 1,
        col,
        end: column(problem.span.end).max(col + 1),
        msg: problem.message.clone(),
        warn: !problem.is_error(),
        code: None,
        faded,
    }
}

/// Finds the mistakes in every Ember script of the game and, when there are none, writes what the engine runs. The engine
/// runs only what was written here, so this comes before each start, reload and export.
pub fn build(root: &Path) -> Result<Built, String> {
    build_then(root, false)
}

/// `build` for the engine that has the game open: it gets each change once.
pub fn build_for_engine(root: &Path) -> Result<Built, String> {
    build_then(root, true)
}

fn build_then(root: &Path, take: bool) -> Result<Built, String> {
    // Scripts that were all deleted leave something to clear.
    if !has_scripts(root) && !root.join(".godot/ember").is_dir() {
        return Ok(Built::default());
    }
    let mut waiting = WAITING.lock().unwrap_or_else(|broken| broken.into_inner());
    let waiting = waiting.get_or_insert_default();
    let before = waiting.remove(root).unwrap_or_default();
    // A compiler that crashes has written nothing yet.
    let kept = before.clone();
    let (done, result) = mpsc::channel();
    let (key, root) = (root, root.to_path_buf());
    let work = move || {
        let project = match Project::load(&root) {
            Ok(project) => project,
            Err(why) => {
                _ = done.send((Err(why), before));
                return;
            }
        };
        let checked = check::check(&project, godot());
        let (ask, questions) = mpsc::channel::<Question>();
        // With a mistake nothing was written: `ask` ends here, and with it this thread.
        let keep = (!checked.problems.has_errors()).then_some(Game(ask));
        let mut changes = before;
        let written = write(&root, &project, &checked, &mut changes);
        _ = done.send((written.map(|problems| Built { problems, changes: changes.clone(), game: keep }), changes));
        let view = View::new(&checked);
        for question in questions {
            question(&view);
        }
    };
    std::thread::Builder::new().stack_size(MEMORY).spawn(work).map_err(|e| e.to_string())?;
    let (built, changes) = result.recv().unwrap_or_else(|_| (Err(STOPPED.into()), kept));
    if changes != Changes::default() && !(take && built.is_ok()) {
        waiting.insert(key.to_path_buf(), changes);
    }
    built
}

type Problems = Vec<(PathBuf, Diag)>;

fn write(root: &Path, project: &Project, checked: &Checked, changes: &mut Changes) -> Result<Problems, String> {
    let mut found = Problems::new();
    for (source, problems) in project.sources.iter().zip(&checked.problems.files) {
        let path = root.join(source.path.trim_start_matches("res://"));
        found.extend(problems.iter().map(|p| (path.clone(), diag_of(&source.lines, &source.text, p))));
    }
    if !checked.problems.has_errors() {
        let before = class_cache::known(root);
        let written = ember_lang::emit::build(checked, root);
        class_cache::sync(root);
        changes.classes |= before != class_cache::known(root);
        match written {
            Ok(scripts) => changes.scripts.extend(scripts),
            Err(why) => {
                // Some of them were written, and nobody knows which.
                changes.scripts.extend(project.sources.iter().map(|s| s.path.clone()));
                return Err(why);
            }
        }
    }
    Ok(found)
}

/// Before an export: a game whose Ember scripts have mistakes, or were never compiled, would start without them.
pub fn check_export(root: &Path) -> anyhow::Result<()> {
    let built = build(root).map_err(|why| anyhow::anyhow!(why))?;
    match built.first_error() {
        Some(error) => Err(anyhow::anyhow!("An Ember script has a mistake: {error}")),
        None => Ok(()),
    }
}

/// A call of the paused game as Godot's debugger gives it: res:// path, line from 1, function.
pub type Call = (String, i64, String);

fn frame((path, line, function): &Call) -> paused::Frame {
    paused::Frame { path: path.clone(), line: (*line).max(0) as u32, function: function.clone() }
}

/// A variable of the paused game as its author wrote it.
#[derive(Clone, Debug, PartialEq)]
pub struct Variable {
    /// Which of the debugger's variables this is.
    pub from: usize,
    pub name: String,
    /// The name behind a number: a state or an enum value.
    pub value: Option<String>,
    /// The value is in this field of the object that the debugger has.
    pub inside: Option<&'static str>,
}

impl Game {
    fn ask<T: Send + 'static>(&self, question: impl FnOnce(&View) -> T + Send + 'static) -> Option<T> {
        let (tx, rx) = mpsc::channel();
        self.0.send(Box::new(move |view| _ = tx.send(question(view)))).ok()?;
        rx.recv().ok()
    }

    /// Where the engine can stop for breakpoints on these lines (from 0) of a script (res://): the first line at or below
    /// each that does something.
    pub fn stops(&self, script: &str, lines: &[u32]) -> Vec<Option<u32>> {
        let (path, asked) = (script.to_string(), lines.to_vec());
        let found = self.ask(move |view| {
            let file = view.file(&path)?;
            Some(asked.iter().map(|line| view.breakpoint(file, line + 1).map(|l| l - 1)).collect())
        });
        found.flatten().unwrap_or_else(|| vec![None; lines.len()])
    }

    /// The calls with the names their author gave them. None for a call nobody wrote.
    pub fn calls(&self, calls: &[Call]) -> Option<Vec<Option<String>>> {
        let frames: Vec<paused::Frame> = calls.iter().map(frame).collect();
        self.ask(move |view| view.calls(&frames))
    }

    /// The debugger's variables (name, value) in the script's own words. Those the compiler made are left out.
    pub fn variables(&self, call: &Call, given: Vec<(String, String)>) -> Option<Vec<Variable>> {
        let call = frame(call);
        self.ask(move |view| {
            let shown = view.variables(&call, &given).into_iter().flat_map(|g| g.variables);
            let found = shown.filter_map(|v| {
                let from = given.iter().position(|(name, _)| *name == v.raw)?;
                Some(Variable { from, name: v.name, value: v.value, inside: v.inside })
            });
            found.collect()
        })
    }

    /// What the debugger has to work out for an Ember expression in this call, or what is wrong with it.
    pub fn expression(&self, call: &Call, text: &str) -> Result<String, String> {
        let (call, text) = (frame(call), text.to_string());
        self.ask(move |view| view.evaluate(&call, &text)).unwrap_or_else(|| Err(STOPPED.into()))
    }
}

fn in_ember(call: &Call) -> bool {
    is_ember(Path::new(&call.0))
}

/// The names of a paused game's calls, in any language. None for those that Ember's compiler made, which are not shown.
pub fn call_names(game: Option<&Game>, calls: &[Call]) -> Vec<Option<String>> {
    let game = game.filter(|_| calls.iter().any(in_ember));
    game.and_then(|game| game.calls(calls)).unwrap_or_else(|| calls.iter().map(|call| Some(call.2.clone())).collect())
}

/// What the debugger has to work out for an expression written in the language of this call.
pub fn expression(game: Option<&Game>, call: &Call, text: &str) -> Result<String, String> {
    game.filter(|_| in_ember(call)).map_or_else(|| Ok(text.to_string()), |game| game.expression(call, text))
}

/// The classes, states, functions and fields of one script, without a look at the rest of the game.
pub fn outline(text: &str) -> Syms {
    let found = apart(|| {
        let path = "res://script.ember";
        let project = Project { sources: vec![Source::new(path, text.to_string())], ..Default::default() };
        let checked = check::check(&project, godot());
        let entries = View::new(&checked).outline(0);
        let mut out = Syms::default();
        list(&entries, &project.sources[0], &mut out);
        Ok(out)
    });
    found.unwrap_or_default()
}

/// `int[]` of `[Export] private int[] sizes = [];`.
fn type_of(entry: &Entry, text: &str) -> Option<String> {
    const BEFORE: [&str; 7] = ["public", "private", "protected", "static", "readonly", "const", "late"];
    let mut rest = text.get(entry.span.start as usize..entry.name_span.start as usize)?.trim();
    while let Some((_, after)) = rest.strip_prefix('[').and_then(|tag| tag.split_once(']')) {
        rest = after.trim_start();
    }
    while let Some((_, after)) = rest.split_once(char::is_whitespace).filter(|(word, _)| BEFORE.contains(word)) {
        rest = after.trim_start();
    }
    (!rest.is_empty()).then(|| rest.to_string())
}

fn list(entries: &[Entry], source: &Source, out: &mut Syms) {
    for entry in entries {
        let line = |at: u32| source.lines.line(at) - 1;
        let kind = match entry.kind {
            Kind::Class | Kind::Interface | Kind::State => Some(SymKind::Class),
            Kind::Enum => Some(SymKind::Enum),
            Kind::Function | Kind::Constructor | Kind::When => Some(SymKind::Func),
            Kind::Field => Some(SymKind::Var),
            Kind::Constant => Some(SymKind::Const),
            Kind::Signal => Some(SymKind::Signal),
            Kind::Region => None,
        };
        if let Some(kind) = kind {
            if kind == SymKind::Func {
                out.funcs.push((entry.name.clone(), line(entry.span.start), line(entry.span.end)));
            }
            let ty = if kind == SymKind::Var { type_of(entry, &source.text) } else { None };
            out.members.push(Sym { name: entry.name.clone(), kind, ty, line: line(entry.name_span.start), col: 0, detail: String::new() });
        }
        list(&entry.inside, source, out);
    }
}

/// The class of a script file with this name (without its ending). Godot's own names are taken.
pub fn class_name(stem: &str) -> String {
    let name = names::to_pascal(stem);
    let name = if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) { format!("Script{name}") } else { name };
    if godot().class_ids.contains_key(name.as_str()) { format!("{name}Script") } else { name }
}

/// The class that a file is.
pub fn main_class(text: &str) -> Option<String> {
    outline(text).members.into_iter().find(|m| m.kind == SymKind::Class).map(|m| m.name)
}

/// A new script for a node of this class. The number is its place in Forge's list: empty, every frame, input, movement, signal.
pub fn template(stem: &str, base: &str, number: u8) -> String {
    const WALK: &str = "Vector2 direction = Input.get_vector(\"ui_left\", \"ui_right\", \"ui_up\", \"ui_down\");";
    let is_a = |class: &str| {
        let id = godot().class_ids.get(base);
        id.is_some_and(|id| godot().lines(*id).any(|line| godot().class(line).name == class))
    };
    let body = match number {
        1 => "\nvoid ready() {\n}\n\nvoid process(float delta) {\n}\n".to_string(),
        2 => "\nvoid process() {\n    if (Input.is_action_just_pressed(\"ui_accept\")) print(\"pressed\");\n}\n".into(),
        3 if is_a("CharacterBody2D") => format!(
            "\n[Export] float speed = 220.0;\n\nvoid physics_process() {{\n    {WALK}\n    velocity = direction * speed;\n    move_and_slide();\n}}\n"
        ),
        3 if is_a("CharacterBody3D") => "
[Export] float speed = 4.0;
[Export] float jump_velocity = 4.5;

void physics_process(float delta) {
    if (not is_on_floor()) velocity += get_gravity() * delta;
    if (Input.is_action_just_pressed(\"ui_accept\") and is_on_floor()) velocity.y = jump_velocity;
    Vector2 input = Input.get_vector(\"ui_left\", \"ui_right\", \"ui_up\", \"ui_down\");
    Vector3 direction = (transform.basis * Vector3(input.x, 0.0, input.y)).normalized();
    velocity.x = direction.x * speed;
    velocity.z = direction.z * speed;
    move_and_slide();
}
"
        .into(),
        3 if is_a("Node2D") || is_a("Control") => format!(
            "\n[Export] float speed = 220.0;\n\nvoid process(float delta) {{\n    {WALK}\n    position += direction * speed * delta;\n}}\n"
        ),
        3 if is_a("Node3D") => format!(
            "\n[Export] float speed = 4.0;\n\nvoid process(float delta) {{\n    {WALK}\n    position += Vector3(direction.x, 0.0, direction.y) * speed * delta;\n}}\n"
        ),
        3 => "\nvoid process(float delta) {\n}\n".into(),
        4 => "\nsignal finished();\n\n[Export] float wait_time = 1.0;\n\nvoid ready() {\n    after wait_time finished.emit();\n}\n".into(),
        _ => String::new(),
    };
    format!("class {} : {base}\n{body}", class_name(stem))
}

/// `body: Node2D, names: Array[String]` as Ember has it: `Node2D body, string[] names`.
fn parameters(gdscript: &str) -> String {
    fn ty(name: &str) -> String {
        if let Some(inside) = name.strip_prefix("Array[").and_then(|n| n.strip_suffix(']')) {
            return format!("{}[]", ty(inside));
        }
        match name {
            "" => "Variant",
            "String" => "string",
            "Array" => "Variant[]",
            "Dictionary" => "Dictionary<Variant, Variant>",
            other => other,
        }
        .to_string()
    }
    let one = |p: &str| {
        let (name, kind) = p.split_once(':').unwrap_or((p, ""));
        format!("{} {}", ty(kind.trim()), name.trim())
    };
    let all: Vec<String> = gdscript.split(',').filter(|p| !p.trim().is_empty()).map(one).collect();
    all.join(", ")
}

/// The line (from 0) of a function.
pub fn function_line(text: &str, name: &str) -> Option<u32> {
    outline(text).funcs.into_iter().find(|f| f.0 == name).map(|f| f.1)
}

/// The text with an empty function at the end, for a signal with these arguments (as GDScript writes them).
pub fn with_function(text: &str, name: &str, args: &str) -> String {
    format!("{}\n\nvoid {name}({}) {{\n}}\n", text.trim_end(), parameters(args))
}

/// The page of the spec about a game word, as `Ctrl`+click opens it.
pub fn help(word: &str) -> Option<String> {
    ember_lang::editor::help::page(word)
}

#[cfg(test)]
#[path = "../../tests/unit/lang/dot_ember/tests.rs"]
mod tests;
