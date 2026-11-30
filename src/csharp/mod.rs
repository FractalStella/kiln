pub mod install;
pub mod outline;
pub mod server;

use std::path::{Path, PathBuf};

pub const SDK_VERSION: &str = "4.7.0";
pub const ENGINE_BINARY: &str = if cfg!(windows) { "kiln-godot-mono.exe" } else { "kiln-godot-mono" };
pub const RUNTIME_ID: &str = if cfg!(windows) { "win-x64" } else { "linux-x64" };
pub const FRAMEWORK: &str = "net10.0";

#[derive(Clone, Debug, PartialEq)]
pub struct Setup { pub root: PathBuf, pub dotnet: PathBuf }

impl Setup {
    pub fn at(data: &Path) -> Setup { Setup { root: data.join("csharp"), dotnet: data.join("dotnet") } }
    pub fn engine_dir(&self) -> PathBuf { self.root.join("engine") }
    pub fn engine_binary(&self) -> PathBuf { self.engine_dir().join(ENGINE_BINARY) }
    pub fn launcher(&self) -> PathBuf { self.engine_dir().join("kiln-godot-cs") }
    pub fn nupkgs(&self) -> PathBuf { self.root.join("nupkgs") }
    pub fn packages(&self) -> PathBuf { self.root.join("packages") }
    pub fn dotnet_binary(&self) -> PathBuf { self.dotnet.join(if cfg!(windows) { "dotnet.exe" } else { "dotnet" }) }
    pub fn language_server(&self) -> PathBuf { self.root.join("roslyn").join("tools").join("net10.0").join(RUNTIME_ID).join("Microsoft.CodeAnalysis.LanguageServer.dll") }

    pub fn parts(&self) -> [(&'static str, bool); 4] {
        [("The .NET SDK that compiles your scripts", self.dotnet_binary().is_file()),
         ("The C# completion and error checker", self.language_server().is_file()),
         ("The C# edition of the game engine", self.engine_binary().is_file() && self.engine_dir().join("GodotSharp").is_dir()),
         ("The engine's C# packages", has_package(&self.nupkgs(), "Godot.NET.Sdk"))]
    }
    pub fn ready(&self) -> bool { self.parts().iter().all(|p| p.1) }
    #[cfg(test)] pub fn can_edit(&self) -> bool { self.dotnet_binary().is_file() && self.language_server().is_file() }

    pub fn env(&self) -> Vec<(&'static str, String)> {
        let sep = if cfg!(windows) { ';' } else { ':' };
        let before = std::env::var("PATH").unwrap_or_default();
        let path = if before.starts_with(&format!("{}{sep}", self.dotnet.display())) { before } else { format!("{}{sep}{before}", self.dotnet.display()) };
        vec![("DOTNET_ROOT", self.dotnet.display().to_string()), ("DOTNET_ROOT_X64", self.dotnet.display().to_string()), ("PATH", path), ("KILN_NUPKGS", self.nupkgs().display().to_string()), ("NUGET_PACKAGES", self.packages().display().to_string()),
             ("UseSharedCompilation", "false".into()), ("MSBUILDDISABLENODEREUSE", "1".into()), ("DOTNET_CLI_USE_MSBUILD_SERVER", "0".into()),
             ("DOTNET_CLI_TELEMETRY_OPTOUT", "1".into()), ("DOTNET_NOLOGO", "1".into()), ("DOTNET_SKIP_FIRST_TIME_EXPERIENCE", "1".into()), ("DOTNET_CLI_WORKLOAD_UPDATE_NOTIFY_DISABLE", "true".into())]
    }

    pub fn command(&self) -> std::process::Command { let mut c = crate::engine_command::engine_command(self.dotnet_binary()); c.envs(self.env()); c }

    #[cfg(windows)]
    pub fn write_launcher(&self) -> std::io::Result<PathBuf> {
        for (key, value) in self.env() { if std::env::var(key).ok().as_deref() != Some(value.as_str()) { unsafe { std::env::set_var(key, value) } } }
        Ok(self.engine_binary())
    }

    #[cfg(not(windows))]
    pub fn write_launcher(&self) -> std::io::Result<PathBuf> {
        let quote = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
        let mut text = String::from("#!/bin/sh\n");
        for (key, value) in self.env() { if key == "PATH" { text.push_str(&format!("export PATH={}:\"$PATH\"\n", quote(&self.dotnet.display().to_string()))); } else { text.push_str(&format!("export {key}={}\n", quote(&value))); } }
        text.push_str(&format!("exec {} \"$@\"\n", quote(&self.engine_binary().display().to_string())));
        let out = self.launcher();
        if std::fs::read_to_string(&out).ok().as_deref() != Some(&text) { crate::project::write_bytes_atomic(&out, text.as_bytes()).map_err(std::io::Error::other)?; }
        #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o755))?; }
        Ok(out)
    }
}

pub fn setup() -> Option<Setup> {
    if let Some(p) = std::env::var_os("KILN_CSHARP_DATA") { return Some(Setup::at(Path::new(&p))); }
    crate::shell::data_dir(false).map(|d| Setup::at(&d))
}

fn has_package(dir: &Path, name: &str) -> bool { std::fs::read_dir(dir).is_ok_and(|d| d.flatten().any(|e| { let n = e.file_name().to_string_lossy().into_owned(); n.strip_prefix(name).is_some_and(|r| r.starts_with('.') && r[1..].starts_with(|c: char| c.is_ascii_digit())) && n.ends_with(".nupkg") })) }

pub fn project_file(root: &Path) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(root).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "csproj")).collect();
    found.sort(); found.into_iter().next()
}
pub fn is_csharp_project(root: &Path) -> bool { project_file(root).is_some() }

pub fn identifier(name: &str) -> String {
    let mut out = String::new(); let mut up = true;
    for c in name.chars() { if c.is_ascii_alphanumeric() { out.push(if up { c.to_ascii_uppercase() } else { c }); up = false; } else { up = true; } }
    if out.is_empty() { out = "Game".into(); }
    if out.starts_with(|c: char| c.is_ascii_digit()) { out.insert(0, 'G'); }
    out
}

fn game_name(settings: &str) -> Option<String> { settings.lines().find_map(|l| l.trim().strip_prefix("config/name=")).map(|v| v.trim().trim_matches('"').to_string()).filter(|v| !v.is_empty()) }

pub fn with_dotnet_section(settings: &str, assembly: &str) -> String {
    if settings.lines().any(|l| l.trim() == "[dotnet]") { return settings.to_string(); }
    let mut out = settings.trim_end().to_string(); out.push_str(&format!("\n\n[dotnet]\n\nproject/assembly_name=\"{assembly}\"\n")); out
}

const EDITORCONFIG: &str = "root = true\n\n[*.cs]\ndotnet_diagnostic.CA1050.severity = none\ndotnet_diagnostic.IDE0130.severity = none\nindent_style = space\nindent_size = 4\ncharset = utf-8\ninsert_final_newline = true\ntrim_trailing_whitespace = true\ndotnet_sort_system_directives_first = true\ncsharp_new_line_before_open_brace = all\ncsharp_prefer_braces = true:suggestion\ncsharp_style_var_when_type_is_apparent = true:suggestion\ndotnet_diagnostic.IDE0044.severity = suggestion\ndotnet_diagnostic.IDE0051.severity = warning\ndotnet_diagnostic.IDE0052.severity = warning\ndotnet_diagnostic.IDE0059.severity = suggestion\ndotnet_diagnostic.IDE0060.severity = suggestion\ndotnet_diagnostic.CA1822.severity = none\n";

const NUGET: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<configuration>\n  <packageSources>\n    <add key=\"kiln-csharp\" value=\"%KILN_NUPKGS%\" />\n  </packageSources>\n</configuration>\n";

pub fn solution_text(assembly: &str) -> String {
    let id = "{9F3C8E52-4B1A-4D6E-9C37-5A2E7B0D1F84}"; let kind = "{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}";
    let mut out = format!("Microsoft Visual Studio Solution File, Format Version 12.00\n# Visual Studio 2012\nProject(\"{kind}\") = \"{assembly}\", \"{assembly}.csproj\", \"{id}\"\nEndProject\nGlobal\n\tGlobalSection(SolutionConfigurationPlatforms) = preSolution\n");
    for c in ["Debug", "ExportDebug", "ExportRelease"] { out.push_str(&format!("\t\t{c}|Any CPU = {c}|Any CPU\n")); }
    out.push_str("\tEndGlobalSection\n\tGlobalSection(ProjectConfigurationPlatforms) = postSolution\n");
    for c in ["Debug", "ExportDebug", "ExportRelease"] { out.push_str(&format!("\t\t{id}.{c}|Any CPU.ActiveCfg = {c}|Any CPU\n\t\t{id}.{c}|Any CPU.Build.0 = {c}|Any CPU\n")); }
    out.push_str("\tEndGlobalSection\nEndGlobal\n"); out
}

pub fn ensure_solution(root: &Path) -> Result<(), String> {
    let Some(csproj) = project_file(root) else { return Ok(()) };
    let out = csproj.with_extension("sln"); if out.exists() { return Ok(()); }
    let assembly = csproj.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    crate::project::write_bytes_atomic(&out, solution_text(&assembly).as_bytes()).map_err(|e| format!("Could not write {}: {e}", out.display()))
}

pub fn ensure_project(root: &Path) -> Result<PathBuf, String> {
    if let Some(found) = project_file(root) { ensure_solution(root)?; return Ok(found); }
    let settings_path = root.join("project.godot");
    let settings = std::fs::read_to_string(&settings_path).map_err(|e| format!("This folder has no readable project.godot: {e}"))?;
    let assembly = identifier(&game_name(&settings).unwrap_or_else(|| root.file_name().map_or_else(|| "Game".into(), |n| n.to_string_lossy().into_owned())));
    let csproj = root.join(format!("{assembly}.csproj"));
    let text = format!("<Project Sdk=\"Godot.NET.Sdk/{SDK_VERSION}\">\n  <PropertyGroup>\n    <TargetFramework>{FRAMEWORK}</TargetFramework>\n    <EnableDynamicLoading>true</EnableDynamicLoading>\n    <Nullable>enable</Nullable>\n    <RootNamespace>{assembly}</RootNamespace>\n    <AnalysisLevel>latest</AnalysisLevel>\n    <EnforceCodeStyleInBuild>true</EnforceCodeStyleInBuild>\n  </PropertyGroup>\n</Project>\n");
    let write = |p: &Path, t: &str| crate::project::write_bytes_atomic(p, t.as_bytes()).map_err(|e| format!("Could not write {}: {e}", p.display()));
    write(&csproj, &text)?;
    for (name, content) in [(".editorconfig", EDITORCONFIG), ("nuget.config", NUGET)] { let p = root.join(name); if !p.exists() { write(&p, content)?; } }
    write(&settings_path, &with_dotnet_section(&settings, &assembly))?;
    ensure_solution(root)?;
    Ok(csproj)
}

pub fn script_text(class: &str, base: &str, template: u8) -> String {
    let base = if base.is_empty() { "Node" } else { base };
    let two = base.ends_with("2D");
    let body = match template {
        1 => String::new(),
        2 if base.starts_with("CharacterBody") => if two {
            "    [Export] public float Speed = 220.0f;\n    [Export] public float JumpVelocity = -380.0f;\n\n    public override void _PhysicsProcess(double delta)\n    {\n        Vector2 velocity = Velocity;\n        if (!IsOnFloor())\n        {\n            velocity += GetGravity() * (float)delta;\n        }\n        if (Input.IsActionJustPressed(\"ui_accept\") && IsOnFloor())\n        {\n            velocity.Y = JumpVelocity;\n        }\n        velocity.X = Input.GetAxis(\"ui_left\", \"ui_right\") * Speed;\n        Velocity = velocity;\n        MoveAndSlide();\n    }\n".into()
        } else {
            "    [Export] public float Speed = 5.0f;\n    [Export] public float JumpVelocity = 4.5f;\n\n    public override void _PhysicsProcess(double delta)\n    {\n        Vector3 velocity = Velocity;\n        if (!IsOnFloor())\n        {\n            velocity += GetGravity() * (float)delta;\n        }\n        if (Input.IsActionJustPressed(\"ui_accept\") && IsOnFloor())\n        {\n            velocity.Y = JumpVelocity;\n        }\n        Vector2 input = Input.GetVector(\"ui_left\", \"ui_right\", \"ui_up\", \"ui_down\");\n        Vector3 direction = (Transform.Basis * new Vector3(input.X, 0, input.Y)).Normalized();\n        velocity.X = direction.X * Speed;\n        velocity.Z = direction.Z * Speed;\n        Velocity = velocity;\n        MoveAndSlide();\n    }\n".into()
        },
        _ => "    public override void _Ready()\n    {\n    }\n\n    public override void _Process(double delta)\n    {\n    }\n".into(),
    };
    format!("using Godot;\n\npublic partial class {class} : {base}\n{{\n{body}}}\n")
}

pub fn export_template_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) { PathBuf::from(std::env::var_os("APPDATA")?).join("Godot") }
        else { std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?.join("godot") };
    Some(base.join("export_templates").join("4.7.stable.mono"))
}

pub fn template_file(platform: &str, debug: bool) -> Option<&'static str> {
    match (platform, debug) { ("Linux" | "Linux/X11", false) => Some("linux_release.x86_64"), ("Linux" | "Linux/X11", true) => Some("linux_debug.x86_64"), ("Windows Desktop", false) => Some("windows_release_x86_64.exe"), ("Windows Desktop", true) => Some("windows_debug_x86_64.exe"), _ => None }
}

pub fn export_block(platform: &str, debug: bool, has_template: bool) -> Option<&'static str> {
    if platform == "Web" { return Some("C# games cannot be exported to the web: the engine has no way to run C# in a browser. GDScript and Ember games can."); }
    if template_file(platform, debug).is_none() { return Some("C# games can be exported for Windows and Linux only."); }
    if !has_template && debug { return Some("The debug template for exporting C# games to this system is not installed. Export a release build."); }
    if !has_template { return Some("The template for exporting C# games to this system is not installed. It comes with the C# download."); }
    None
}

pub fn check_export(project: &Path, platform: &str, debug: bool) -> Result<(), String> {
    if !is_csharp_project(project) { return Ok(()); }
    let has_template = template_file(platform, debug).is_some_and(|file| export_template_dir().is_some_and(|d| d.join(file).is_file()));
    if let Some(reason) = export_block(platform, debug, has_template) { return Err(reason.to_string()); }
    ensure_solution(project)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Problem { pub file: PathBuf, pub line: u32, pub col: u32, pub warn: bool, pub code: String, pub message: String }

pub fn parse_build_line(line: &str) -> Option<Problem> {
    let line = line.trim();
    let (at, warn) = match (line.find("): error "), line.find("): warning ")) { (Some(e), Some(w)) => if e < w { (e, false) } else { (w, true) }, (Some(e), None) => (e, false), (None, Some(w)) => (w, true), _ => return None };
    let open = line[..at].rfind('(')?;
    let mut pos = line[open + 1..at].split(','); let row: u32 = pos.next()?.trim().parse().ok()?; let col: u32 = pos.next().and_then(|v| v.trim().parse().ok()).unwrap_or(1);
    let rest = &line[at + if warn { "): warning ".len() } else { "): error ".len() }..];
    let (code, message) = rest.split_once(": ")?;
    let message = message.rfind(" [").map_or(message, |k| &message[..k]);
    Some(Problem { file: PathBuf::from(&line[..open]), line: row.saturating_sub(1), col: col.saturating_sub(1), warn, code: code.to_string(), message: message.to_string() })
}

#[derive(Clone, Debug, Default)]
pub struct Built { pub ok: bool, pub problems: Vec<Problem>, pub log: String, pub exports: u64 }

fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len()); let mut chars = text.chars().peekable(); let mut quote: Option<char> = None;
    while let Some(c) = chars.next() {
        if let Some(q) = quote { out.push(c); if c == '\\' { if let Some(next) = chars.next() { out.push(next); } } else if c == q || c == '\n' { quote = None; } continue; }
        match (c, chars.peek()) {
            ('/', Some('/')) => { for n in chars.by_ref() { if n == '\n' { out.push('\n'); break; } } }
            ('/', Some('*')) => { chars.next(); let mut star = false; for n in chars.by_ref() { if star && n == '/' { break; } star = n == '*'; } out.push(' '); }
            _ => { if c == '"' || c == '\'' { quote = Some(c); } out.push(c); }
        }
    }
    out
}

pub fn export_declarations(text: &str) -> Vec<String> {
    let clean = without_comments(text); let mut found = vec![]; let mut from = 0;
    while let Some(at) = clean[from..].find("[Export").map(|k| k + from) {
        let mut depth = 0i32; let mut end = clean.len();
        for (offset, c) in clean[at..].char_indices() {
            match c { '(' | '[' => depth += 1, ')' | ']' => depth -= 1, ';' | '{' if depth <= 0 => { end = at + offset; break; } _ => {} }
        }
        found.push(clean[at..end].split_whitespace().collect::<Vec<_>>().join(" "));
        from = end.max(at + 1);
    }
    found
}

pub fn script_files(root: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path(); let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || matches!(name.as_str(), "bin" | "obj" | "builds") { continue; }
            if path.is_dir() { walk(&path, out); } else if path.extension().is_some_and(|x| x == "cs") { out.push(path); }
        }
    }
    let mut out = vec![]; walk(root, &mut out); out.sort(); out
}

pub fn export_signature(root: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for path in script_files(root) {
        let found = export_declarations(&std::fs::read_to_string(&path).unwrap_or_default());
        if !found.is_empty() { path.hash(&mut hasher); found.hash(&mut hasher); }
    }
    hasher.finish()
}

pub fn assembly_is_current(root: &Path) -> bool {
    let Some(name) = project_file(root).and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned())) else { return false };
    let modified = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let Some(built) = modified(&root.join(".godot").join("mono").join("temp").join("bin").join("Debug").join(format!("{name}.dll"))) else { return false };
    script_files(root).iter().all(|p| modified(p).is_some_and(|t| t <= built))
}

static BUILDING: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn build(setup: &Setup, root: &Path) -> Built {
    let Some(csproj) = project_file(root) else { return Built { log: "This game has no C# project file".into(), ..Default::default() } };
    let _one_at_a_time = BUILDING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let exports = export_signature(root);
    let run = setup.command().current_dir(root).arg("build").arg(&csproj).args(["-c", "Debug", "-v", "quiet", "-nologo", "-clp:NoSummary", "-nodeReuse:false", "-p:UseSharedCompilation=false"]).output();
    match run {
        Err(e) => Built { log: format!("Could not start the .NET SDK: {e}"), exports, ..Default::default() },
        Ok(out) => {
            let log = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            let mut problems: Vec<Problem> = vec![];
            for p in log.lines().filter_map(parse_build_line) { if !server::QUIET_CODES.contains(&p.code.as_str()) && !problems.contains(&p) { problems.push(p); } }
            Built { ok: out.status.success(), problems, log, exports }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] #[ignore] fn a_csharp_game_builds_runs_and_gets_engine_completion() {
        let setup = super::setup().expect("setup"); assert!(setup.ready(), "{:?}", setup.parts());
        let root = std::env::temp_dir().join(format!("kiln-cs-game-{}", std::process::id())); let _ = std::fs::remove_dir_all(&root); std::fs::create_dir_all(root.join("scripts")).unwrap();
        std::fs::write(root.join("project.godot"), "config_version=5\n\n[application]\n\nconfig/name=\"Spark Test\"\nrun/main_scene=\"res://main.tscn\"\n").unwrap();
        let project = ensure_project(&root).unwrap();
        let script = root.join("scripts/Main.cs");
        let mut text = script_text("Main", "Node", 0).replace("    public override void _Ready()\n    {\n    }", "    [Export] public int Sparks = 41;\n\n    public override void _Ready()\n    {\n        GD.Print($\"csharp says {Sparks + 1}\");\n        GetTree().Quit();\n    }");
        std::fs::write(&script, &text).unwrap();
        std::fs::write(root.join("main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://scripts/Main.cs\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node\"]\nscript = ExtResource(\"1\")\n").unwrap();
        let first = build(&setup, &root); assert!(first.ok, "{}", first.log);
        let engine = setup.write_launcher().unwrap();
        let run = std::process::Command::new(&engine).args(["--headless", "--rendering-driver", "dummy", "--path"]).arg(&root).args(["--quit-after", "600"]).env_remove("DOTNET_ROOT").output().unwrap();
        let printed = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
        assert!(printed.contains("csharp says 42"), "{printed}");
        let broken = text.replace("GetTree().Quit();", "GetTree().Qui();"); std::fs::write(&script, &broken).unwrap();
        let second = build(&setup, &root); assert!(!second.ok); let problem = second.problems.iter().find(|p| p.code == "CS1061").unwrap_or_else(|| panic!("{}", second.log)); assert!(problem.file.ends_with("scripts/Main.cs") && !problem.warn);
        text = text.replace("GetTree().Quit();", "GetTree().\n"); std::fs::write(&script, &text).unwrap();
        let mut live = server::Server::start(setup, root.clone(), project, || {});
        live.sync(&script, &text);
        let line = text.split('\n').position(|l| l.trim() == "GetTree().").unwrap(); let col = text.split('\n').nth(line).unwrap().chars().count();
        let end = std::time::Instant::now() + std::time::Duration::from_secs(120); let mut asked = false; let mut names: Vec<String> = vec![]; let mut hint = None;
        while std::time::Instant::now() < end && (names.is_empty() || hint.is_none()) {
            for reply in live.poll() { match reply { server::Reply::Completion { items, .. } => names = items.into_iter().map(|i| i.label).collect(), server::Reply::Hover { text, .. } => hint = text, _ => {} } }
            if live.ready() && !asked && !live.marks(&script).is_empty() { asked = true; live.complete(&script, line, col, 0, Some('.')); live.hover(&script, line, col - 4, (0, 0)); }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        assert!(names.iter().any(|n| n == "ReloadCurrentScene") && names.iter().any(|n| n == "CreateTimer"), "{} {names:?}", live.status());
        assert!(hint.as_deref().is_some_and(|h| h.contains("GetTree")), "{hint:?}");
        drop(live); let _ = std::fs::remove_dir_all(root);
    }
    #[test] fn csharp_exports_say_why_they_cannot_be_made() {
        assert!(export_block("Web", false, true).unwrap().contains("web")); assert!(export_block("macOS", false, true).is_some()); assert!(export_block("Linux", true, false).unwrap().contains("debug template")); assert_eq!(export_block("Linux", true, true), None); assert!(export_block("Windows Desktop", false, false).is_some()); assert_eq!(export_block("Linux", false, true), None); assert_eq!(export_block("Windows Desktop", false, true), None);
        assert_eq!((template_file("Windows Desktop", false), template_file("Web", false)), (Some("windows_release_x86_64.exe"), None));
        assert_eq!((template_file("Windows Desktop", true), template_file("Linux", true)), (Some("windows_debug_x86_64.exe"), Some("linux_debug.x86_64")));
    }
    #[test] fn export_fields_are_read_without_comments_or_bodies() {
        let text = "public partial class A : Node\n{\n    // [Export] public int Old;\n    /* [Export] public int Gone; */\n    [Export] public int Speed = 3;\n    [Export(PropertyHint.Range, \"0,10;1\")]\n    public float Power { get; set; }\n    public void F() { GD.Print(\"x\"); }\n}\n";
        assert_eq!(export_declarations(text), vec!["[Export] public int Speed = 3".to_string(), "[Export(PropertyHint.Range, \"0,10;1\")] public float Power".to_string()]);
        let changed_body = text.replace("GD.Print(\"x\")", "GD.Print(\"y\")");
        assert_eq!(export_declarations(&changed_body), export_declarations(text));
    }
    #[test] fn build_output_becomes_problems() {
        let p = parse_build_line("/g/scripts/Player.cs(12,9): error CS0103: The name 'Mo' does not exist in the current context [/g/Game.csproj]").unwrap();
        assert_eq!((p.file.to_str(), p.line, p.col, p.warn, p.code.as_str()), (Some("/g/scripts/Player.cs"), 11, 8, false, "CS0103"));
        assert_eq!(p.message, "The name 'Mo' does not exist in the current context");
        assert!(parse_build_line("  C:\\g (x)\\A.cs(1,1): warning IDE0051: Private member 'A.b' is unused [C:\\g\\G.csproj]").unwrap().warn);
        assert!(parse_build_line("Build succeeded.").is_none());
    }
    #[test] fn names_become_class_names_and_projects_are_created_once() {
        assert_eq!(identifier("my cool game!"), "MyCoolGame"); assert_eq!(identifier("3d demo"), "G3dDemo"); assert_eq!(identifier("???"), "Game");
        let d = std::env::temp_dir().join(format!("kiln-csproj-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap();
        assert!(ensure_project(&d).is_err()); assert!(!is_csharp_project(&d));
        std::fs::write(d.join("project.godot"), "config_version=5\n\n[application]\n\nconfig/name=\"Sky Keep\"\n").unwrap();
        let made = ensure_project(&d).unwrap(); assert_eq!(made.file_name().unwrap(), "SkyKeep.csproj"); assert!(is_csharp_project(&d));
        let settings = std::fs::read_to_string(d.join("project.godot")).unwrap(); assert!(std::fs::read_to_string(d.join("SkyKeep.sln")).unwrap().contains("ExportRelease|Any CPU")); assert!(settings.contains("[dotnet]") && settings.contains("project/assembly_name=\"SkyKeep\"") && settings.contains("config/name=\"Sky Keep\""));
        std::fs::write(d.join(".editorconfig"), "mine").unwrap(); assert_eq!(ensure_project(&d).unwrap(), made); assert_eq!(std::fs::read_to_string(d.join(".editorconfig")).unwrap(), "mine");
        assert_eq!(with_dotnet_section(&settings, "SkyKeep"), settings);
        let _ = std::fs::remove_dir_all(d);
    }
    #[test] fn new_scripts_match_their_class() {
        let s = script_text("Player", "CharacterBody2D", 2); assert!(s.contains("public partial class Player : CharacterBody2D") && s.contains("MoveAndSlide"));
        assert!(script_text("A", "CharacterBody3D", 2).contains("Vector3 velocity")); assert!(script_text("A", "", 0).contains(": Node\n") && script_text("A", "", 0).contains("_Ready"));
        assert_eq!(script_text("A", "Node", 1), "using Godot;\n\npublic partial class A : Node\n{\n}\n");
        for t in 0..3 { let s = script_text("X", "Node2D", t); assert_eq!(s.matches('{').count(), s.matches('}').count()); }
    }
}
