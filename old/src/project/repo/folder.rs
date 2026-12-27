//! A project folder: what kind it is, its commits as a graph, its export presets, and the projects folder it is in.
use crate::platform::{accounts, git};
use rayon::prelude::*;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    Godot,
    Blender,
    Software,
    Web,
    #[default]
    Other,
}

#[derive(Clone, Debug, Default)]
pub struct Project {
    pub path: PathBuf,
    pub kind: Kind,
    pub detail: String,
    pub branch: String,
    pub dirty: usize,
    /// Files that need the user's choice (a merge both sides changed).
    pub conflicts: usize,
    /// False until the first save: the folder is under git but nothing is saved yet.
    pub started: bool,
    pub ahead: usize,
    pub behind: usize,
    pub remote: String,
    pub is_git: bool,
    /// git was asked about it (`fill_git`).
    pub read: bool,
    /// The top folder of the larger repository the project is one folder of; None when it has its own.
    pub larger: Option<PathBuf>,
}

impl Project {
    pub fn name(&self) -> String {
        self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }
    pub fn label(&self) -> String {
        let b = match self.kind {
            Kind::Godot => "Game",
            Kind::Blender => "Blender",
            Kind::Software => "Software",
            Kind::Web => "Web",
            Kind::Other => "Other",
        };
        if self.detail.is_empty() { b.into() } else { format!("{b} ({})", self.detail) }
    }
    /// Why what changes the whole repository is off; None when the project has its own.
    pub fn too_wide(&self) -> Option<String> {
        self.larger.as_deref().map(super::vcs::too_wide)
    }
    pub fn status(&self) -> String {
        if !self.is_git {
            return if self.read { "Not tracked" } else { "Loading…" }.into();
        }
        let changed = (self.dirty > 0).then(|| crate::util::text::pl(format!("{} file(s) changed", self.dirty)));
        let said: Vec<String> = changed.into_iter().chain(self.waiting()).collect();
        if said.is_empty() { "Up to date".into() } else { said.join(", ") }
    }
    /// The commits to share and to get: "2 to push".
    pub fn waiting(&self) -> Vec<String> {
        let parts = [(self.ahead, "to push"), (self.behind, "to pull")];
        parts.iter().filter(|(n, _)| *n > 0).map(|(n, what)| format!("{n} {what}")).collect()
    }
}

const LANGS: &[(&str, &[&str])] = &[
    ("rust", &["Cargo.toml"]),
    ("go", &["go.mod"]),
    ("node", &["package.json"]),
    ("python", &["pyproject.toml", "setup.py", "requirements.txt"]),
    ("c/c++", &["CMakeLists.txt", "Makefile", "meson.build"]),
];

fn has_ext(p: &Path, ext: &str) -> bool {
    std::fs::read_dir(p).is_ok_and(|d| d.flatten().any(|e| e.path().extension().is_some_and(|x| x == ext)))
}
fn has_prefix(p: &Path, pre: &str) -> bool {
    std::fs::read_dir(p).is_ok_and(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with(pre)))
}

pub fn detect(p: &Path) -> (Kind, String) {
    if p.join(crate::project::godot::GAME_FILE).exists() || p.join(crate::project::godot::GODOT_FILE).exists() {
        return (Kind::Godot, String::new());
    }
    if has_ext(p, "blend") {
        return (Kind::Blender, String::new());
    }
    if p.join("package.json").exists() && (p.join("index.html").exists() || has_prefix(p, "vite.config.") || has_prefix(p, "astro.config."))
    {
        return (Kind::Web, String::new());
    }
    for (lang, marks) in LANGS {
        if marks.iter().any(|m| p.join(m).exists()) {
            return (Kind::Software, lang.to_string());
        }
    }
    if p.join("index.html").exists() {
        return (Kind::Web, String::new());
    }
    (Kind::Other, String::new())
}

fn as_project(p: &Path) -> Option<Project> {
    let is_git = p.join(".git").exists();
    let (kind, detail) = detect(p);
    if !is_git && kind == Kind::Other {
        return None;
    }
    Some(Project { path: p.to_path_buf(), kind, detail, is_git, ..Default::default() })
}

/// The project in `p`, whatever it holds, before `fill_git`.
pub fn found(p: &Path) -> Project {
    as_project(p).unwrap_or_else(|| {
        let (kind, detail) = detect(p);
        Project { path: p.to_path_buf(), kind, detail, is_git: false, ..Default::default() }
    })
}

pub fn in_workspace(p: &Path) -> Project {
    let mut project = found(p);
    fill_git(&mut project);
    project
}

fn visible_dirs(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|d| d.is_dir() && !d.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')))
        .collect();
    v.sort();
    v
}

pub fn scan(root: &Path) -> Vec<Project> {
    let mut found = vec![];
    for d in visible_dirs(root) {
        if let Some(p) = as_project(&d) {
            found.push(p);
            continue;
        }
        for s in visible_dirs(&d) {
            if let Some(p) = as_project(&s) {
                found.push(p);
            }
        }
    }
    found.par_iter_mut().for_each(fill_git);
    found
}

pub fn fill_git(p: &mut Project) {
    p.dirty = 0;
    p.conflicts = 0;
    p.started = false;
    p.ahead = 0;
    p.behind = 0;
    p.branch.clear();
    p.remote.clear();
    p.read = true;
    p.larger = git::larger(&p.path);
    p.is_git = p.larger.is_some() || p.path.join(".git").exists();
    if !p.is_git {
        return;
    }
    let Ok(status) = git::status(&p.path) else { return };
    p.started = status.head.is_some();
    // No branch text for a folder with nothing saved: the chip tells that with its icon.
    p.branch = match (&status.head, &status.branch) {
        (None, b) => b.clone().unwrap_or_default(),
        (Some(_), Some(b)) => b.clone(),
        (Some(_), None) => "HEAD".into(),
    };
    p.ahead = status.ahead;
    p.behind = status.behind;
    p.remote = git::remote_url(&p.path, "origin").unwrap_or_default();
    p.dirty = status.changes.len();
    p.conflicts = status.changes.iter().filter(|c| c.conflicted).count();
}

// Only the tests use this.
#[cfg(test)]
pub fn commit_all(path: &Path, msg: &str) -> anyhow::Result<String> {
    git::run(path, &["add", "-A"])?;
    super::vcs::commit_staged(path, msg, false)
        .map_err(|e| if e.to_string() == "Nothing staged" { anyhow::anyhow!("Nothing to commit") } else { e })
}

#[derive(Clone, Debug, Default)]
pub struct Row {
    pub hash: String,
    pub refs: Vec<String>,
    pub subject: String,
    pub when: String,
    pub author: String,
    pub email: String,
    pub col: usize,
    pub above: Vec<usize>,
    pub merges: Vec<usize>,
    pub below: Vec<usize>,
    pub parents: Vec<usize>,
}

pub fn graph(path: &Path, limit: usize) -> Vec<Row> {
    let mut refs: HashMap<String, Vec<String>> = HashMap::new();
    let raw = git::run(
        path,
        &["for-each-ref", "--format=%(objectname) %(*objectname) %(refname) %(refname:short)", "refs/heads", "refs/remotes", "refs/tags"],
    )
    .unwrap_or_default();
    for l in raw.lines() {
        let mut f = l.splitn(4, ' ');
        let (Some(direct), Some(peeled), Some(full), Some(short)) = (f.next(), f.next(), f.next(), f.next()) else { continue };
        // origin/HEAD only points at another branch.
        if full.ends_with("/HEAD") {
            continue;
        }
        refs.entry(if peeled.is_empty() { direct } else { peeled }.to_string()).or_default().push(short.to_string());
    }
    let limit = limit.to_string();
    let mut args = vec!["--date-order", "--branches", "--remotes", "--tags", "-n", limit.as_str()];
    let prefix = git::prefix(path).unwrap_or_default();
    if !prefix.is_empty() {
        // The commits that changed the project's folder, each joined to the next one of them.
        args.push("--parents");
        args.extend(git::only(&prefix));
    }
    let commits = git::log(path, &args);
    let mut lanes: Vec<Option<String>> = vec![];
    let mut rows = vec![];
    for c in commits {
        let oid = Some(c.id.clone());
        let above: Vec<usize> = lanes.iter().enumerate().filter(|(_, l)| l.is_some()).map(|(i, _)| i).collect();
        let waiting: Vec<usize> = lanes.iter().enumerate().filter(|(_, l)| **l == oid).map(|(i, _)| i).collect();
        let col = waiting.first().copied().unwrap_or_else(|| {
            lanes.iter().position(|l| l.is_none()).unwrap_or_else(|| {
                lanes.push(None);
                lanes.len() - 1
            })
        });
        let merges: Vec<usize> = waiting.iter().skip(1).copied().collect();
        for &m in &merges {
            lanes[m] = None;
        }
        let mut pcols = vec![];
        if let Some(p0) = c.parents.first() {
            lanes[col] = Some(p0.clone());
            pcols.push(col);
        } else {
            lanes[col] = None;
        }
        for p in c.parents.iter().skip(1) {
            let at = lanes.iter().position(|l| l.as_ref() == Some(p)).unwrap_or_else(|| {
                let s = lanes.iter().position(|l| l.is_none()).unwrap_or_else(|| {
                    lanes.push(None);
                    lanes.len() - 1
                });
                lanes[s] = Some(p.clone());
                s
            });
            pcols.push(at);
        }
        while lanes.last().is_some_and(|l| l.is_none()) {
            lanes.pop();
        }
        let below: Vec<usize> = lanes.iter().enumerate().filter(|(_, l)| l.is_some()).map(|(i, _)| i).collect();
        rows.push(Row {
            hash: c.id.chars().take(7).collect(),
            refs: refs.get(&c.id).cloned().unwrap_or_default(),
            subject: c.subject,
            when: crate::util::time::ago(c.when, crate::util::time::unix_now()),
            author: c.author,
            email: c.email,
            col,
            above,
            merges,
            below,
            parents: pcols,
        });
    }
    rows
}

#[derive(Clone, Debug)]
pub struct Preset {
    pub name: String,
    pub platform: String,
}

/// The engine program Kiln uses for every command line job (export, version): its own bundled one, never a Godot the user
/// happens to have installed, and only one built for this Kiln (an older engine cannot read game.kgame).
pub fn godot_tool() -> Option<std::path::PathBuf> {
    crate::platform::engine::binary()
}

pub fn godot_tool_for(project: &Path) -> anyhow::Result<std::path::PathBuf> {
    if crate::csharp::is_csharp_project(project)
        && let Some(launcher) = crate::csharp::setup().filter(|s| s.ready()).and_then(|s| s.write_launcher().ok())
    {
        return Ok(launcher);
    }
    godot_tool().ok_or_else(|| anyhow::anyhow!("Kiln's engine is missing or out of date: update it in the Engine tab"))
}

pub fn godot_presets(path: &Path) -> Vec<Preset> {
    let Ok(t) = std::fs::read_to_string(path.join("export_presets.cfg")) else { return vec![] };
    let mut out: Vec<(Option<String>, String)> = vec![];
    let mut inp = false;
    for l in t.lines() {
        let l = l.trim();
        if l.starts_with("[preset.") && l.ends_with(']') && !l.contains(".options") {
            out.push((None, String::new()));
            inp = true;
        } else if l.starts_with('[') {
            inp = false;
        } else if inp {
            if let Some(v) = l.strip_prefix("name=\"").and_then(|v| v.strip_suffix('"')) {
                if let Some(o) = out.last_mut() {
                    o.0 = Some(v.to_string());
                }
            } else if let Some(v) = l.strip_prefix("platform=\"").and_then(|v| v.strip_suffix('"')) {
                if let Some(o) = out.last_mut() {
                    o.1 = v.to_string();
                }
            }
        }
    }
    out.into_iter().filter_map(|(n, p)| n.map(|name| Preset { name, platform: p })).collect()
}

pub fn valid_name(name: &str) -> anyhow::Result<()> {
    let mut c = name.chars();
    match c.next() {
        None => return Err(anyhow::anyhow!("Enter a project name")),
        Some(f) if !f.is_ascii_alphanumeric() => return Err(anyhow::anyhow!("Start with a letter or digit")),
        _ => {}
    }
    if name.chars().any(char::is_whitespace) {
        let joined = name.split_whitespace().collect::<Vec<_>>().join("-");
        let instead = if valid_name(&joined).is_ok() { format!(". Try {joined}") } else { String::new() };
        return Err(anyhow::anyhow!("Spaces can't be in a folder name{instead}"));
    }
    if let Some(bad) = name.chars().find(|c| !(c.is_ascii_alphanumeric() || "._-".contains(*c))) {
        return Err(anyhow::anyhow!("“{bad}” can't be in a folder name. Use letters, digits, . _ -"));
    }
    if name.len() > 100 {
        return Err(anyhow::anyhow!("Use 100 characters or fewer"));
    }
    Ok(())
}

pub const TEMPLATES: &[(&str, &str)] = &[
    ("godot2d", "Game (Godot 2D)"),
    ("godot3d", "Game (Godot 3D)"),
    ("static", "Website (static)"),
    ("landing", "Website (landing page)"),
    ("multipage", "Website (multi-page)"),
    ("vite", "Website (Vite, npm)"),
    ("blank", "Blank (README only)"),
];

const GODOT_2D: &str =
    "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node2D\"]\n\n[node name=\"Camera2D\" type=\"Camera2D\" parent=\".\"]\n";
const GODOT_3D: &str = "[gd_scene format=3]\n\n[sub_resource type=\"Environment\" id=\"Environment_1\"]\nbackground_mode = 1\nbackground_color = Color(0.12, 0.12, 0.14, 1)\nambient_light_source = 2\nambient_light_color = Color(0.5, 0.5, 0.55, 1)\n\n[node name=\"Main\" type=\"Node3D\"]\n\n[node name=\"WorldEnvironment\" type=\"WorldEnvironment\" parent=\".\"]\nenvironment = SubResource(\"Environment_1\")\n\n[node name=\"Sun\" type=\"DirectionalLight3D\" parent=\".\"]\ntransform = Transform3D(1, 0, 0, 0, 0.707107, -0.707107, 0, 0.707107, 0.707107, 0, 4, 0)\nshadow_enabled = true\n\n[node name=\"Camera3D\" type=\"Camera3D\" parent=\".\"]\ntransform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 1.5, 4)\n";
const GODOT_IGNORE: &str = "# Godot 4+ specific ignores\n.godot/\n/android/\n*.translation\n";
const WEB_CSS: &str = "*, *::before, *::after { box-sizing: border-box; }\n:root { --bg: #fafaf7; --fg: #1b1b1f; --muted: #6b6b75; --accent: #c2410c; font-family: system-ui, sans-serif; line-height: 1.6; }\n@media (prefers-color-scheme: dark) { :root { --bg: #121214; --fg: #ececf0; --muted: #9a9aa6; --accent: #fb923c; } }\nbody { margin: 0; background: var(--bg); color: var(--fg); }\na { color: var(--accent); }\n.wrap { max-width: 64rem; margin: 0 auto; padding: 0 1.25rem; }\n";

fn page(title: &str, body: &str, head_extra: &str, script: &str, css: bool) -> String {
    let tag = if script.is_empty() { String::new() } else { format!("\n    <script src=\"{script}\" defer></script>") };
    let link = if css { "\n    <link rel=\"stylesheet\" href=\"style.css\">" } else { "" };
    format!(
        "<!doctype html>\n<html lang=\"en\">\n  <head>\n    <meta charset=\"utf-8\">\n    <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n    <title>{title}</title>{link}{head_extra}{tag}\n  </head>\n  <body>\n{body}\n  </body>\n</html>\n"
    )
}

fn web_files(t: &str, name: &str) -> Vec<(String, String)> {
    let s = |a: &str, b: String| (a.to_string(), b);
    match t {
        "landing" => {
            let body = format!(
                "    <header class=\"wrap nav\">\n      <strong>{name}</strong>\n      <nav><a href=\"#features\">Features</a> <a href=\"#contact\">Contact</a></nav>\n    </header>\n    <section class=\"wrap hero\">\n      <h1>{name}</h1>\n      <p class=\"lead\">One sentence that says what this is and who it's for.</p>\n      <a class=\"btn\" href=\"#contact\">Get in touch</a>\n    </section>\n    <section id=\"features\" class=\"wrap grid\">\n      <article><h3>Fast</h3><p>Describe the first benefit.</p></article>\n      <article><h3>Simple</h3><p>Describe the second benefit.</p></article>\n      <article><h3>Yours</h3><p>Describe the third benefit.</p></article>\n    </section>\n    <footer id=\"contact\" class=\"wrap\"><p>&copy; <span id=\"year\"></span> {name}</p></footer>"
            );
            let css = format!(
                "{WEB_CSS}.nav {{ display: flex; justify-content: space-between; padding: 1.25rem; }}\n.nav a {{ margin-left: 1rem; text-decoration: none; }}\n.hero {{ padding: 6rem 1.25rem 4rem; }}\n.hero h1 {{ font-size: clamp(2.5rem, 7vw, 4.5rem); line-height: 1.05; margin: 0 0 1rem; }}\n.lead {{ font-size: 1.25rem; color: var(--muted); max-width: 36rem; }}\n.btn {{ display: inline-block; margin-top: 1rem; padding: .75rem 1.5rem; background: var(--accent); color: var(--bg); text-decoration: none; border-radius: .4rem; }}\n.grid {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(14rem, 1fr)); gap: 2rem; padding-bottom: 4rem; }}\nfooter {{ padding: 2rem 1.25rem; color: var(--muted); }}\n"
            );
            vec![
                s("index.html", page(name, &body, "", "script.js", true)),
                s("style.css", css),
                s("script.js", "document.getElementById('year').textContent = new Date().getFullYear();\n".into()),
                s("README.md", format!("# {name}\n\nLanding page. Open `index.html` in a browser.\n")),
            ]
        }
        "multipage" => {
            let pages = [("index.html", "Home"), ("about.html", "About"), ("contact.html", "Contact")];
            let nav = pages.iter().map(|(f, t)| format!("<a href=\"{f}\">{t}</a>")).collect::<Vec<_>>().join(" ");
            let mut v: Vec<(String, String)> = pages.iter().map(|(f, t)| s(f, page(&format!("{t} · {name}"), &format!("    <header class=\"wrap nav\"><strong>{name}</strong><nav>{nav}</nav></header>\n    <main class=\"wrap\">\n      <h1>{t}</h1>\n      <p>Content for the {} page.</p>\n    </main>", t.to_lowercase()), "", "script.js", true))).collect();
            v.push(s("style.css", format!("{WEB_CSS}.nav {{ display: flex; justify-content: space-between; padding: 1.25rem 0; }}\n.nav a {{ margin-left: 1rem; text-decoration: none; }}\n")));
            v.push(s(
                "script.js",
                "for (const a of document.querySelectorAll('nav a'))\n  if (a.href === location.href) a.style.fontWeight = '700';\n".into(),
            ));
            v.push(s("README.md", format!("# {name}\n\nMulti-page static site. Open `index.html` in a browser.\n")));
            v
        }
        "vite" => {
            let slug: String = name.to_lowercase().chars().map(|c| if c.is_alphanumeric() || "-_".contains(c) { c } else { '-' }).collect();
            vec![
                s(
                    "package.json",
                    format!(
                        "{{\n  \"name\": \"{slug}\",\n  \"private\": true,\n  \"version\": \"0.0.0\",\n  \"type\": \"module\",\n  \"scripts\": {{ \"dev\": \"vite\", \"build\": \"vite build\", \"preview\": \"vite preview\" }},\n  \"devDependencies\": {{ \"vite\": \"^7.0.0\" }}\n}}\n"
                    ),
                ),
                s(
                    "index.html",
                    page(name, "    <div id=\"app\"></div>", "\n    <script type=\"module\" src=\"/src/main.js\"></script>", "", false),
                ),
                s(
                    "src/main.js",
                    format!(
                        "import './style.css'\n\ndocument.querySelector('#app').innerHTML = `\n  <main class=\"wrap\"><h1>{name}</h1><p>Edit <code>src/main.js</code>.</p></main>\n`\n"
                    ),
                ),
                s("src/style.css", WEB_CSS.into()),
                s("public/.gitkeep", String::new()),
                s(".gitignore", "node_modules/\ndist/\n".into()),
                s("README.md", format!("# {name}\n\nVite project.\n\n```sh\nnpm install\nnpm run dev\n```\n")),
            ]
        }
        _ => vec![
            s(
                "index.html",
                page(
                    name,
                    &format!(
                        "    <main class=\"wrap\">\n      <h1>{name}</h1>\n      <p>Edit <code>index.html</code> to get started.</p>\n    </main>"
                    ),
                    "",
                    "script.js",
                    true,
                ),
            ),
            s("style.css", WEB_CSS.into()),
            s("script.js", "console.log('ready');\n".into()),
            s("README.md", format!("# {name}\n\nStatic site. Open `index.html` in a browser.\n")),
        ],
    }
}

pub fn scaffold(dest: &Path, template: &str) -> anyhow::Result<()> {
    let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let files: Vec<(String, String)> = match template {
        "godot2d" | "godot3d" => vec![
            (
                crate::project::godot::GAME_FILE.into(),
                format!(
                    "{}\n\nconfig_version=5\n\n[application]\n\nconfig/name=\"{name}\"\nrun/main_scene=\"res://main.tscn\"\nconfig/features=PackedStringArray(\"{godot}\", \"Forward Plus\")\n",
                    crate::project::kgame::HEADER,
                    godot = crate::project::godot::minor()
                ),
            ),
            ("main.tscn".into(), if template == "godot2d" { GODOT_2D } else { GODOT_3D }.to_string()),
            (".gitattributes".into(), "* text=auto eol=lf\n".into()),
            (".gitignore".into(), GODOT_IGNORE.into()),
            ("README.md".into(), format!("# {name}\n\nGodot project.\n")),
        ],
        "static" | "landing" | "multipage" | "vite" => web_files(template, &name),
        _ => vec![("README.md".into(), format!("# {name}\n\n"))],
    };
    std::fs::create_dir_all(dest)?;
    for (rel, text) in files {
        let f = dest.join(&rel);
        if let Some(p) = f.parent() {
            std::fs::create_dir_all(p)?;
        }
        crate::util::files::save_file(f, text)?;
    }
    git::track(dest).map_err(|e| anyhow::anyhow!("{e:#}"))
}

/// The projects folder that the user chose in Git Tracker, or the usual one.
pub fn root() -> PathBuf {
    accounts::dir()
        .and_then(|s| std::fs::read_to_string(s.join("root.txt")).ok())
        .map(|t| PathBuf::from(t.trim()))
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| crate::workspace::home().join("Projects"))
}

/// Kiln games (game.kgame) in the projects folder.
pub fn godot_projects() -> Vec<PathBuf> {
    folders_with(&root(), crate::project::godot::GAME_FILE)
}

/// Kiln games and stock Godot games (project.godot, made a Kiln game by Import from Godot) in the projects folder.
pub fn any_godot_games() -> Vec<PathBuf> {
    let mut games = godot_projects();
    games.extend(folders_with(&root(), crate::project::godot::GODOT_FILE));
    games.sort();
    games.dedup();
    games
}

/// Folders one or two levels under `root` that hold `file`.
pub fn folders_with(root: &Path, file: &str) -> Vec<PathBuf> {
    let mut out = vec![];
    for d in visible_dirs(root) {
        if d.join(file).exists() {
            out.push(d);
            continue;
        }
        for s in visible_dirs(&d) {
            if s.join(file).exists() {
                out.push(s);
            }
        }
    }
    out
}
