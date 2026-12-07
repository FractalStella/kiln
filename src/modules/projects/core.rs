use git2::{BranchType, Repository, Sort, Status, StatusOptions};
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
    pub ahead: usize,
    pub behind: usize,
    pub remote: String,
    pub is_git: bool,
}

impl Project {
    pub fn name(&self) -> String {
        self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }
    pub fn label(&self) -> String {
        let b = match self.kind {
            Kind::Godot => "Godot",
            Kind::Blender => "Blender",
            Kind::Software => "Software",
            Kind::Web => "Web",
            Kind::Other => "Other",
        };
        if self.detail.is_empty() { b.into() } else { format!("{b} ({})", self.detail) }
    }
    pub fn status(&self) -> String {
        if !self.is_git {
            return "not a git repo".into();
        }
        let mut s = if self.dirty > 0 { format!("{} changed", self.dirty) } else { "clean".into() };
        if self.ahead > 0 {
            s += &format!(" ↑{}", self.ahead);
        }
        if self.behind > 0 {
            s += &format!(" ↓{}", self.behind);
        }
        s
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
    if p.join("project.godot").exists() {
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

pub fn in_workspace(p: &Path) -> Project {
    let mut project = as_project(p).unwrap_or_else(|| {
        let (kind, detail) = detect(p);
        Project { path: p.to_path_buf(), kind, detail, is_git: false, ..Default::default() }
    });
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
    p.ahead = 0;
    p.behind = 0;
    p.branch.clear();
    p.remote.clear();
    if !p.is_git {
        return;
    }
    let Ok(repo) = Repository::open(&p.path) else { return };
    if let Ok(head) = repo.head() {
        p.branch = head.shorthand().unwrap_or("").to_string();
        if let (Some(local), Ok(b)) = (head.target(), repo.find_branch(&p.branch, BranchType::Local)) {
            if let Some(up) = b.upstream().ok().and_then(|u| u.get().target()) {
                if let Ok((a, bh)) = repo.graph_ahead_behind(local, up) {
                    p.ahead = a;
                    p.behind = bh;
                }
            }
        }
    } else {
        p.branch = "(no commits)".into();
    }
    p.remote = repo.find_remote("origin").ok().and_then(|r| r.url().map(String::from)).unwrap_or_default();
    p.dirty = changes(&p.path).len();
}

pub fn changes(path: &Path) -> Vec<(char, String)> {
    #[cfg(feature = "m-engine")]
    crate::modules::engine::newgame::tidy_git_once(path);
    let Ok(repo) = Repository::open(path) else { return vec![] };
    let mut o = StatusOptions::new();
    o.include_untracked(true).recurse_untracked_dirs(true).renames_head_to_index(true);
    let Ok(st) = repo.statuses(Some(&mut o)) else { return vec![] };
    st.iter()
        .filter(|e| !e.status().contains(Status::IGNORED))
        .map(|e| {
            let s = e.status();
            let c = if s.intersects(Status::WT_NEW | Status::INDEX_NEW) {
                'A'
            } else if s.intersects(Status::WT_DELETED | Status::INDEX_DELETED) {
                'D'
            } else if s.intersects(Status::WT_RENAMED | Status::INDEX_RENAMED) {
                'R'
            } else if s.contains(Status::CONFLICTED) {
                'U'
            } else {
                'M'
            };
            (c, e.path().unwrap_or("").to_string())
        })
        .collect()
}

fn describe(files: &[String]) -> String {
    if files.len() <= 2 {
        return files
            .iter()
            .map(|f| Path::new(f).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
            .collect::<Vec<_>>()
            .join(", ");
    }
    let dirs: Vec<Vec<String>> = files
        .iter()
        .map(|f| {
            Path::new(f)
                .parent()
                .map(|p| p.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect())
                .unwrap_or_default()
        })
        .collect();
    let mut common = dirs[0].clone();
    for d in &dirs[1..] {
        let n = common.iter().zip(d).take_while(|(a, b)| a == b).count();
        common.truncate(n);
    }
    if common.is_empty() { format!("{} files", files.len()) } else { format!("{} files in {}", files.len(), common.join("/")) }
}

pub fn suggest_message(path: &Path) -> String {
    let ch = changes(path);
    if ch.is_empty() {
        return "Update project".into();
    }
    let mut groups: Vec<(&str, Vec<String>)> = vec![];
    for (c, f) in ch {
        let verb = match c {
            'A' => "add",
            'D' => "remove",
            'R' => "rename",
            _ => "update",
        };
        match groups.iter_mut().find(|g| g.0 == verb) {
            Some(g) => g.1.push(f),
            None => groups.push((verb, vec![f])),
        }
    }
    let m = groups.iter().map(|(v, f)| format!("{v} {}", describe(f))).collect::<Vec<_>>().join("; ");
    let mut c = m.chars();
    let s: String = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
    s.chars().take(72).collect()
}

// Only the tests use this.
#[cfg(test)]
pub fn commit_all(path: &Path, msg: &str) -> Result<String, String> {
    let e = |x: git2::Error| x.message().to_string();
    let repo = Repository::open(path).map_err(e)?;
    let mut idx = repo.index().map_err(e)?;
    idx.add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None).map_err(e)?;
    idx.update_all(["*"].iter(), None).map_err(e)?;
    idx.write().map_err(e)?;
    let tree = repo.find_tree(idx.write_tree().map_err(e)?).map_err(e)?;
    let sig = super::vcs::author(&repo)?;
    let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
    if let Some(p) = &parent {
        if p.tree_id() == tree.id() {
            return Err("Nothing to commit".into());
        }
    }
    let parents: Vec<&git2::Commit> = parent.iter().collect();
    let id = repo.commit(Some("HEAD"), &sig, &sig, msg, &tree, &parents).map_err(e)?;
    Ok(id.to_string()[..7].to_string())
}

pub fn init_repo(path: &Path) -> Result<(), String> {
    Repository::init(path).map(|_| ()).map_err(|e| e.message().to_string())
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

fn ago(t: i64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let s = (now - t).max(0);
    match s {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86399 => format!("{} h ago", s / 3600),
        86400..=2591999 => format!("{} d ago", s / 86400),
        2592000..=31535999 => format!("{} mo ago", s / 2592000),
        _ => format!("{} y ago", s / 31536000),
    }
}

pub fn graph(path: &Path, limit: usize) -> Vec<Row> {
    let Ok(repo) = Repository::open(path) else { return vec![] };
    let mut refs: HashMap<git2::Oid, Vec<String>> = HashMap::new();
    for r in repo.references().into_iter().flatten().flatten() {
        let Some(n) = r.shorthand() else { continue };
        if r.is_tag() || r.is_branch() || r.is_remote() {
            if let Ok(c) = r.peel_to_commit() {
                refs.entry(c.id()).or_default().push(n.to_string());
            }
        }
    }
    let Ok(mut w) = repo.revwalk() else { return vec![] };
    let _ = w.set_sorting(Sort::TOPOLOGICAL | Sort::TIME);
    let _ = w.push_glob("refs/heads/*");
    let _ = w.push_glob("refs/remotes/*");
    let _ = w.push_glob("refs/tags/*");
    let mut lanes: Vec<Option<git2::Oid>> = vec![];
    let mut rows = vec![];
    for oid in w.flatten().take(limit) {
        let Ok(c) = repo.find_commit(oid) else { continue };
        let above: Vec<usize> = lanes.iter().enumerate().filter(|(_, l)| l.is_some()).map(|(i, _)| i).collect();
        let waiting: Vec<usize> = lanes.iter().enumerate().filter(|(_, l)| **l == Some(oid)).map(|(i, _)| i).collect();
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
        let ps: Vec<git2::Oid> = c.parent_ids().collect();
        let mut pcols = vec![];
        if let Some(&p0) = ps.first() {
            lanes[col] = Some(p0);
            pcols.push(col);
        } else {
            lanes[col] = None;
        }
        for &p in ps.iter().skip(1) {
            let at = lanes.iter().position(|l| *l == Some(p)).unwrap_or_else(|| {
                let s = lanes.iter().position(|l| l.is_none()).unwrap_or_else(|| {
                    lanes.push(None);
                    lanes.len() - 1
                });
                lanes[s] = Some(p);
                s
            });
            pcols.push(at);
        }
        while lanes.last().is_some_and(|l| l.is_none()) {
            lanes.pop();
        }
        let below: Vec<usize> = lanes.iter().enumerate().filter(|(_, l)| l.is_some()).map(|(i, _)| i).collect();
        rows.push(Row {
            hash: oid.to_string()[..7].to_string(),
            refs: refs.get(&oid).cloned().unwrap_or_default(),
            subject: c.summary().unwrap_or("").to_string(),
            when: ago(c.time().seconds()),
            author: c.author().name().unwrap_or("").to_string(),
            email: c.author().email().unwrap_or("").to_string(),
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

/// The engine program Kiln uses for every command line job (export, version): its own bundled one, never a Godot the user happens to have installed.
pub fn godot_tool() -> std::path::PathBuf {
    if let Some(p) = std::env::var_os("KILN_GODOT").map(std::path::PathBuf::from).filter(|p| p.is_file()) {
        return p;
    }
    if let Some(p) = crate::shell::data_dir(false)
        .map(|d| d.join("engine").join(if cfg!(windows) { "kiln-godot.exe" } else { "kiln-godot" }))
        .filter(|p| p.is_file())
    {
        return p;
    }
    std::path::PathBuf::from("godot")
}

pub fn godot_tool_for(project: &Path) -> std::path::PathBuf {
    if crate::csharp::is_csharp_project(project)
        && let Some(launcher) = crate::csharp::setup().filter(|s| s.ready()).and_then(|s| s.write_launcher().ok())
    {
        return launcher;
    }
    godot_tool()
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

pub fn valid_name(name: &str) -> Result<(), String> {
    let mut c = name.chars();
    match c.next() {
        None => return Err("Enter a project name".into()),
        Some(f) if !f.is_ascii_alphanumeric() => return Err("Start with a letter or digit".into()),
        _ => {}
    }
    if name.len() > 100 || !name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) {
        return Err("Use letters, digits, . _ -".into());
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

pub fn scaffold(dest: &Path, template: &str) -> Result<(), String> {
    let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let files: Vec<(String, String)> = match template {
        "godot2d" | "godot3d" => vec![
            (
                "project.godot".into(),
                format!(
                    "; Engine configuration file.\n\nconfig_version=5\n\n[application]\n\nconfig/name=\"{name}\"\nrun/main_scene=\"res://main.tscn\"\nconfig/features=PackedStringArray(\"4.7\", \"Forward Plus\")\n"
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
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    for (rel, text) in files {
        let f = dest.join(&rel);
        if let Some(p) = f.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        crate::util::files::save_file(f, text).map_err(|e| e.to_string())?;
    }
    init_repo(dest)
}

pub fn godot_projects(root: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    for d in visible_dirs(root) {
        if d.join("project.godot").exists() {
            out.push(d);
            continue;
        }
        for s in visible_dirs(&d) {
            if s.join("project.godot").exists() {
                out.push(s);
            }
        }
    }
    out
}
