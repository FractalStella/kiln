use super::*;
use super::pcfg;
use eframe::egui::{Color32, RichText};

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Preset { pub name: String, pub platform: String, pub runnable: bool, pub filter: String, pub include: String, pub exclude: String, pub features: String, pub path: String, pub extra: Vec<(String, String)>, pub options: Vec<(String, String)> }

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Opt { Bool, Text, Icon, Choice(&'static [&'static str]) }

const FILTERS: [(&str, &str); 4] = [("all_resources", "Everything in the project"), ("scenes", "Only the scenes picked in the preset"), ("resources", "Only the resources picked in the preset"), ("exclude", "Everything except what is picked")];
const ARCH: &[&str] = &["x86_64", "x86_32", "arm64", "arm32", "rv64", "ppc64", "ppc32"];

pub(super) fn schema(platform: &str) -> Vec<(&'static str, &'static str, Opt)> {
    match platform {
        "Windows Desktop" => vec![("application/icon", "Icon", Opt::Icon), ("application/product_name", "Product name", Opt::Text), ("application/company_name", "Company", Opt::Text), ("application/file_version", "File version", Opt::Text), ("application/product_version", "Product version", Opt::Text), ("application/file_description", "Description", Opt::Text), ("application/copyright", "Copyright", Opt::Text), ("binary_format/architecture", "Architecture", Opt::Choice(ARCH)), ("binary_format/embed_pck", "Embed the data in the program", Opt::Bool), ("application/modify_resources", "Write the icon and version into the program", Opt::Bool)],
        "Linux" | "Linux/X11" => vec![("binary_format/architecture", "Architecture", Opt::Choice(ARCH)), ("binary_format/embed_pck", "Embed the data in the program", Opt::Bool)],
        "macOS" => vec![("application/icon", "Icon", Opt::Icon), ("application/bundle_identifier", "Bundle identifier", Opt::Text), ("application/short_version", "Version", Opt::Text), ("application/version", "Build number", Opt::Text), ("application/copyright", "Copyright", Opt::Text), ("binary_format/architecture", "Architecture", Opt::Choice(&["universal", "x86_64", "arm64"]))],
        "Web" => vec![("html/export_icon", "Use the project icon on the page", Opt::Bool), ("html/custom_html_shell", "Custom page template", Opt::Text), ("progressive_web_app/enabled", "Installable web app", Opt::Bool), ("variant/thread_support", "Thread support", Opt::Bool), ("vram_texture_compression/for_desktop", "Desktop texture compression", Opt::Bool), ("vram_texture_compression/for_mobile", "Mobile texture compression", Opt::Bool)],
        "Android" => vec![("package/unique_name", "Package name", Opt::Text), ("package/name", "Game name", Opt::Text), ("version/code", "Version code", Opt::Text), ("version/name", "Version name", Opt::Text), ("launcher_icons/main_192x192", "Icon (192 x 192)", Opt::Icon), ("gradle_build/use_gradle_build", "Gradle build", Opt::Bool), ("architectures/arm64-v8a", "arm64", Opt::Bool), ("architectures/armeabi-v7a", "arm32", Opt::Bool), ("architectures/x86_64", "x86_64", Opt::Bool), ("architectures/x86", "x86", Opt::Bool)],
        _ => vec![],
    }
}

pub(super) fn template_files(platform: &str) -> &'static [&'static str] {
    match platform { "Windows Desktop" => &["windows_release_x86_64.exe", "windows_debug_x86_64.exe"], "Linux" | "Linux/X11" => &["linux_release.x86_64", "linux_debug.x86_64"], "macOS" => &["macos.zip"], "Web" => &["web_release.zip", "web_nothreads_release.zip", "web_dlink_release.zip"], "Android" => &["android_release.apk", "android_source.zip"], _ => &[] }
}
pub(super) fn template_ready(dir: &Path, platform: &str) -> bool { template_files(platform).iter().any(|f| dir.join(f).exists()) }

fn qv(v: &str) -> bool { v.trim().starts_with('"') }
pub(super) fn read(text: &str) -> Vec<Preset> {
    let mut out = vec![];
    for n in 0.. {
        let main = pcfg::section(text, &format!("preset.{n}")); if main.is_empty() { break; }
        let mut p = Preset::default();
        for (k, v) in main { let u = pcfg::unquote(&v); match k.as_str() { "name" => p.name = u, "platform" => p.platform = u, "runnable" => p.runnable = v.trim() == "true", "export_filter" => p.filter = u, "include_filter" => p.include = u, "exclude_filter" => p.exclude = u, "custom_features" => p.features = u, "export_path" => p.path = u, _ => p.extra.push((k, v)) } }
        p.options = pcfg::section(text, &format!("preset.{n}.options")); out.push(p);
    }
    out
}
fn preset_block(i: usize, p: &Preset) -> String {
    let mut s = format!("[preset.{i}]\n\nname={}\nplatform={}\nrunnable={}\n", pcfg::quote(&p.name), pcfg::quote(&p.platform), p.runnable);
    for (k, v) in &p.extra { s.push_str(&format!("{k}={v}\n")); }
    s.push_str(&format!("export_filter={}\ninclude_filter={}\nexclude_filter={}\nexport_path={}\ncustom_features={}\n\n[preset.{i}.options]\n\n", pcfg::quote(&p.filter), pcfg::quote(&p.include), pcfg::quote(&p.exclude), pcfg::quote(&p.path), pcfg::quote(&p.features)));
    for (k, v) in &p.options { s.push_str(&format!("{k}={v}\n")); }
    s
}
pub(super) fn write(text: &str, list: &[Preset]) -> String {
    let mut keep = String::new(); let mut skip = false;
    for l in text.lines() { let t = l.trim(); if t.starts_with('[') && t.ends_with(']') { skip = t.starts_with("[preset."); } if !skip { keep.push_str(l); keep.push('\n'); } }
    let mut out = keep.trim_end().to_string(); if !out.is_empty() { out.push_str("\n\n"); }
    out.push_str(&list.iter().enumerate().map(|(i, p)| preset_block(i, p)).collect::<Vec<_>>().join("\n")); out
}
pub(super) fn write_safe(file: &Path, text: &str) -> Result<(), String> {
    if let Ok(old) = std::fs::read_to_string(file) { if old != text { let _ = std::fs::write(file.with_extension("cfg.bak"), old); } }
    let tmp = file.with_extension("cfg.tmp"); std::fs::write(&tmp, text).map_err(|e| e.to_string())?; std::fs::rename(&tmp, file).map_err(|e| { let _ = std::fs::remove_file(&tmp); e.to_string() })
}

pub(super) fn opt<'a>(p: &'a Preset, key: &str) -> Option<&'a str> { p.options.iter().find(|o| o.0 == key).map(|o| o.1.as_str()) }
pub(super) fn set_opt(p: &mut Preset, key: &str, raw: String) { if let Some(o) = p.options.iter_mut().find(|o| o.0 == key) { o.1 = raw; } else { p.options.push((key.to_string(), raw)); } }
pub(super) fn unique_name(list: &[Preset], base: &str, skip: Option<usize>) -> String { let taken = |n: &str| list.iter().enumerate().any(|(i, p)| Some(i) != skip && p.name == n); if !taken(base) { return base.to_string(); } (2..).map(|k| format!("{base} {k}")).find(|n| !taken(n)).unwrap_or_default() }
pub(super) fn new_preset(list: &[Preset], platform: &str) -> Option<Preset> {
    let (_, path, _) = export::PLATFORMS.iter().find(|p| p.0 == platform)?; let mut p = read(&export::preset_text(0, platform, path)).into_iter().next()?; p.name = unique_name(list, platform, None); Some(p)
}
pub(super) fn duplicate(list: &mut Vec<Preset>, i: usize) -> Option<usize> { let mut p = list.get(i)?.clone(); p.name = unique_name(list, &format!("{} copy", p.name), None); list.insert(i + 1, p); Some(i + 1) }
pub(super) fn rename(list: &mut [Preset], i: usize, to: &str) -> Result<String, String> {
    let to = to.trim(); if to.is_empty() { return Err("A preset needs a name".into()); } if list.iter().enumerate().any(|(k, p)| k != i && p.name == to) { return Err(format!("There is already a preset called {to}")); }
    let old = std::mem::replace(&mut list[i].name, to.to_string()); Ok(old)
}

#[derive(Clone, Default)]
struct Ed { loaded: bool, list: Vec<Preset>, sel: usize, name_buf: String, msg: String, icon_for: Option<String>, templates: Option<(Option<String>, bool, std::time::Instant)> }

fn save(proj: &Path, ed: &mut Ed) -> bool {
    let file = proj.join("export_presets.cfg"); let old = std::fs::read_to_string(&file).unwrap_or_default();
    match write_safe(&file, &write(&old, &ed.list)) { Ok(_) => { ed.msg = "Saved".into(); true } Err(e) => { ed.msg = format!("Could not save: {e}"); false } }
}

pub(super) fn ui(ui: &mut egui::Ui, proj: &Path) -> Option<(String, String)> {
    let id = ui.id().with(("presets_ed", proj.to_path_buf())); let mut ed: Ed = ui.data_mut(|d| d.get_temp::<Ed>(id)).unwrap_or_default(); let mut renamed: Option<(String, String)> = None; let mut changed = false;
    { let p2 = proj.to_path_buf(); let slice = (ui.input(|i| i.time) / 8.0) as u64; match super::bg::cached(&format!("lean:{}", proj.display()), slice, std::time::Duration::ZERO, ui.ctx(), move || super::lean::report(&p2)) { Some(rep) => { super::lean::ui(ui, &rep); } None => { ui.label(RichText::new("Counting what goes into the export…").size(11.5).color(theme::BONE3)); } } ui.add_space(6.0); }
    if !ed.loaded { ed.list = read(&std::fs::read_to_string(proj.join("export_presets.cfg")).unwrap_or_default()); ed.loaded = true; ed.sel = ed.sel.min(ed.list.len().saturating_sub(1)); ed.name_buf = ed.list.get(ed.sel).map(|p| p.name.clone()).unwrap_or_default(); }
    if ed.templates.as_ref().is_none_or(|t| t.2.elapsed().as_secs() > 60) { let (v, _) = (export::tool_version(), ()); let ok = v.as_ref().is_some_and(|v| export::templates_dir(v).is_some_and(|d| d.is_dir())); ed.templates = Some((v, ok, std::time::Instant::now())); }
    let tdir: Option<PathBuf> = ed.templates.as_ref().and_then(|t| t.0.as_ref()).and_then(|v| export::templates_dir(v));
    if let Some(files) = ed.icon_for.clone().and_then(|k| fd::take_many("pe_icon").map(|f| (k, f))) { ed.icon_for = None; if let (Some(f), Some(p)) = (files.1.first(), ed.list.get_mut(ed.sel)) { set_opt(p, &files.0, pcfg::quote(&if f.starts_with(proj) { res_path(proj, f) } else { f.display().to_string() })); changed = true; } }
    theme::row(ui, |ui| {
        egui::ComboBox::from_id_salt("pe_add").selected_text("Add preset").show_ui(ui, |ui| { for (pl, _, _) in export::PLATFORMS { if ui.selectable_label(false, *pl).clicked() { if let Some(p) = new_preset(&ed.list, pl) { ed.list.push(p); ed.sel = ed.list.len() - 1; ed.name_buf = ed.list[ed.sel].name.clone(); changed = true; } } } });
        if theme::sbtn_on(ui, !ed.list.is_empty(), "Duplicate").clicked() { if let Some(n) = duplicate(&mut ed.list, ed.sel) { ed.sel = n; ed.name_buf = ed.list[n].name.clone(); changed = true; } }
        if theme::sbtn_on(ui, !ed.list.is_empty(), "Delete").clicked() { ed.list.remove(ed.sel); ed.sel = ed.sel.min(ed.list.len().saturating_sub(1)); ed.name_buf = ed.list.get(ed.sel).map(|p| p.name.clone()).unwrap_or_default(); changed = true; }
        if theme::sbtn(ui, "Reload").clicked() { ed.loaded = false; }
        if !ed.msg.is_empty() { ui.label(RichText::new(&ed.msg).size(11.5).color(theme::BONE3)); }
    });
    if ed.list.is_empty() { crate::forge_ui::empty(ui, "export", "No export presets yet", "Add one for each platform you ship to."); }
    theme::row(ui, |ui| { for (i, p) in ed.list.clone().iter().enumerate() { let ready = tdir.as_ref().is_some_and(|d| template_ready(d, &p.platform)); if ui.selectable_label(ed.sel == i, format!("{}  {}", p.name, if ready { "●" } else { "○" })).on_hover_text(format!("{}: {}", p.platform, if ready { "export template installed" } else { "export template missing, use Download templates" })).clicked() { ed.sel = i; ed.name_buf = p.name.clone(); } } });
    let sel = ed.sel;
    if let Some(mut p) = ed.list.get(sel).cloned() {
        let ready = tdir.as_ref().is_some_and(|d| template_ready(d, &p.platform)); let before = p.clone();
        crate::forge_ui::slab(ui, "This preset", "Where it goes and what it is for", "export", |ui| {
            crate::forge_ui::field(ui, "Name", "What this preset is called. Build profiles pick it by name.", |ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut ed.name_buf).desired_width(260.0));
                if r.lost_focus() && ed.name_buf != p.name { match rename(&mut ed.list, sel, &ed.name_buf) { Ok(old) => { renamed = Some((old, ed.name_buf.trim().to_string())); p.name = ed.name_buf.trim().to_string(); changed = true; } Err(e) => { ed.msg = e; ed.name_buf = p.name.clone(); } } }
            });
            crate::forge_ui::field(ui, "Platform", "The system this preset exports for.", |ui| { ui.label(RichText::new(&p.platform).color(theme::BONE)); });
            crate::forge_ui::field(ui, "Export template", "Godot's export template for this platform. Without it the export cannot run.", |ui| { ui.label(RichText::new(if ready { "installed" } else { "missing" }).color(if ready { Color32::from_rgb(130, 196, 100) } else { Color32::from_rgb(232, 180, 80) })); });
            crate::forge_ui::field(ui, "Runnable", "Shown as a one-click run target.", |ui| { crate::forge_ui::toggle(ui, &mut p.runnable, "Show as a run target", "Shown as a one-click run target"); });
            crate::forge_ui::field(ui, "Output file", "Where the exported game is written, for example ../exports/game.exe.", |ui| { ui.add(egui::TextEdit::singleline(&mut p.path).desired_width(340.0)); });
        });
        crate::forge_ui::slab(ui, "What goes in", "Which files are packed into the game", "folder", |ui| {
            crate::forge_ui::field(ui, "Resources", "Everything in the project, or only what the chosen scenes use.", |ui| { egui::ComboBox::from_id_salt("pe_filter").selected_text(FILTERS.iter().find(|f| f.0 == p.filter).map(|f| f.1).unwrap_or("Everything in the project")).width(260.0).show_ui(ui, |ui| { for (k, l) in FILTERS { ui.selectable_value(&mut p.filter, k.to_string(), l); } }); });
            crate::forge_ui::field(ui, "Also include", "Extra files that are not resources, such as *.json or data/*. Separate with commas.", |ui| { ui.add(egui::TextEdit::singleline(&mut p.include).hint_text("*.json, data/*").desired_width(340.0)); });
            crate::forge_ui::field(ui, "Leave out", "Files to keep out of the game, such as builds/* or *.md. Separate with commas.", |ui| { ui.add(egui::TextEdit::singleline(&mut p.exclude).hint_text("builds/*, *.md").desired_width(340.0)); });
            crate::forge_ui::field(ui, "Feature tags", "Custom tags scripts and settings can test for, separated by commas.", |ui| { ui.add(egui::TextEdit::singleline(&mut p.features).hint_text("demo, steam").desired_width(340.0)); });
        });
        crate::forge_ui::slab(ui, "Platform options", "Icon, version and the settings this platform needs", "setup", |ui| {
            for (key, label, kind) in schema(&p.platform) {
                let cur = opt(&p, key).map(|v| v.to_string());
                crate::forge_ui::field(ui, label, "", |ui| {
                    match kind {
                        Opt::Bool => { let mut b = cur.as_deref() == Some("true"); if crate::forge_ui::toggle(ui, &mut b, "On", "") { set_opt(&mut p, key, b.to_string()); } }
                        Opt::Text => { let mut s = cur.as_deref().map(pcfg::unquote).unwrap_or_default(); let numeric = key.starts_with("version/code"); if ui.add(egui::TextEdit::singleline(&mut s).desired_width(340.0)).changed() { set_opt(&mut p, key, if numeric && s.parse::<i64>().is_ok() { s } else { pcfg::quote(&s) }); } }
                        Opt::Icon => { ui.horizontal(|ui| { let mut s = cur.as_deref().map(pcfg::unquote).unwrap_or_default(); if ui.add(egui::TextEdit::singleline(&mut s).hint_text("res://icon.png").desired_width(260.0)).changed() { set_opt(&mut p, key, pcfg::quote(&s)); } if theme::sbtn(ui, "Browse").clicked() { ed.icon_for = Some(key.to_string()); let dir = proj.to_path_buf(); fd::pick_many("pe_icon", move || crate::tabs::fd::Dialog::new().set_directory(&dir).add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "svg", "ico", "icns"])); } }); }
                        Opt::Choice(opts) => { let s = cur.as_deref().map(pcfg::unquote).unwrap_or_default(); egui::ComboBox::from_id_salt(("pe_opt", key)).selected_text(s.clone()).width(260.0).show_ui(ui, |ui| { for o in opts { if ui.selectable_label(s == *o, *o).clicked() { set_opt(&mut p, key, pcfg::quote(o)); } } }); }
                    }
                });
            }
        });
        let _ = qv("");
        if p != before { if let Some(slot) = ed.list.get_mut(sel) { *slot = p; } changed = true; }
    }
    if changed { save(proj, &mut ed); }
    ui.data_mut(|d| d.insert_temp(id, ed));
    renamed
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("kiln-pe-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    #[test] fn presets_roundtrip_keeping_unknown_keys_and_other_sections() {
        let mut l = vec![]; for p in ["Windows Desktop", "Web"] { let n = new_preset(&l, p).unwrap(); l.push(n); }
        l[0].options.push(("custom/thing".into(), "5".into())); l[0].extra.push(("script_export_mode".into(), "2".into()));
        let t = write("[misc]\n\nx=1\n", &l); assert!(t.starts_with("[misc]\n\nx=1")); let back = read(&t); assert_eq!(back, l);
        let t2 = write(&t, &back); assert_eq!(t2, t);
    }
    #[test] fn create_rename_duplicate_delete_with_unique_names() {
        let mut l = vec![]; let a = new_preset(&l, "Linux").unwrap(); l.push(a); let b = new_preset(&l, "Linux").unwrap(); assert_eq!(b.name, "Linux 2"); l.push(b);
        assert!(rename(&mut l, 1, "Linux").is_err()); assert!(rename(&mut l, 1, "  ").is_err()); assert_eq!(rename(&mut l, 1, "Steam Linux").unwrap(), "Linux 2");
        let n = duplicate(&mut l, 0).unwrap(); assert_eq!(l[n].name, "Linux copy"); l.remove(0); assert_eq!(l.len(), 2);
    }
    #[test] fn per_platform_options_features_filters_icon_version_are_edited() {
        for p in ["Windows Desktop", "Linux", "macOS", "Web", "Android"] { assert!(!schema(p).is_empty()); }
        let mut p = new_preset(&[], "Windows Desktop").unwrap(); set_opt(&mut p, "application/icon", pcfg::quote("res://icon.svg")); set_opt(&mut p, "application/company_name", pcfg::quote("Acme")); set_opt(&mut p, "application/file_version", pcfg::quote("1.2.3.0")); p.features = "demo, steam".into(); p.filter = "scenes".into(); p.include = "*.json".into(); p.exclude = "builds/*".into(); p.runnable = false;
        let back = read(&write("", &[p.clone()])).remove(0); assert_eq!(back, p); assert_eq!(pcfg::unquote(opt(&back, "application/company_name").unwrap()), "Acme"); assert_eq!(back.features, "demo, steam");
        assert!(schema("Windows Desktop").iter().any(|s| s.0 == "application/icon" && s.2 == Opt::Icon));
    }
    #[test] fn safe_write_keeps_a_backup_and_leaves_no_temp_file() {
        let d = tmp("safe"); let f = d.join("export_presets.cfg"); write_safe(&f, "a=1\n").unwrap(); write_safe(&f, "a=2\n").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "a=2\n"); assert_eq!(std::fs::read_to_string(d.join("export_presets.cfg.bak")).unwrap(), "a=1\n"); assert!(!d.join("export_presets.cfg.tmp").exists());
        let found = crate::tabs::projects::core::godot_presets(&d); assert!(found.is_empty());
        let l = vec![new_preset(&[], "Linux").unwrap()]; write_safe(&f, &write("", &l)).unwrap(); assert_eq!(crate::tabs::projects::core::godot_presets(&d).len(), 1);
    }
    #[test] fn template_status_looks_for_the_platform_files() { let d = tmp("tpl"); assert!(!template_ready(&d, "Linux")); std::fs::write(d.join("linux_release.x86_64"), b"x").unwrap(); assert!(template_ready(&d, "Linux")); assert!(!template_ready(&d, "Web")); }
}

fn form_label(ui: &mut egui::Ui, text: impl Into<egui::RichText>) -> egui::Response { ui.add(egui::Label::new(text.into().color(theme::BONE2)).wrap_mode(egui::TextWrapMode::Extend)) }

#[cfg(test)]
mod godot_file_tests {
    use super::*;

    fn resaved_by_the_engine(folder: &Path, text: &str) -> String {
        let engine: String = std::env::var("KILN_GODOT").expect("KILN_GODOT");
        std::fs::write(folder.join("project.godot"), "config_version=5\n").unwrap();
        std::fs::write(folder.join("in.cfg"), text).unwrap();
        std::fs::write(folder.join("resave.gd"), "extends SceneTree\nfunc _initialize():\n\tvar file := ConfigFile.new()\n\tif file.load(\"res://in.cfg\") != OK:\n\t\tquit(1)\n\t\treturn\n\tfile.save(\"res://out.cfg\")\n\tquit()\n").unwrap();
        let status = std::process::Command::new(engine).arg("--headless").arg("--path").arg(folder).args(["--script", "res://resave.gd"]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().unwrap();
        assert!(status.success(), "the engine could not load what Kiln wrote");
        std::fs::read_to_string(folder.join("out.cfg")).unwrap()
    }

    #[test]
    #[ignore]
    fn preset_files_survive_the_engine_both_ways() {
        let folder: PathBuf = std::env::temp_dir().join(format!("kiln-presets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut list: Vec<Preset> = vec![];
        for (platform, _, _) in export::PLATFORMS.iter() {
            if let Some(mut preset) = new_preset(&list, platform) {
                preset.features = "demo,steam".into();
                preset.exclude = "*.psd, notes/\"quoted\"".into();
                preset.extra.push(("encrypt_pck".into(), "false".into()));
                preset.extra.push(("export_files".into(), "PackedStringArray(\"res://a.tscn\", \"res://b.png\")".into()));
                list.push(preset);
            }
        }
        assert!(list.len() >= 3);
        let ours: String = write("", &list);
        let theirs: String = resaved_by_the_engine(&folder, &ours);
        let back: Vec<Preset> = read(&theirs);
        assert_eq!(back.len(), list.len());
        for (a, b) in list.iter().zip(&back) {
            assert_eq!((&a.name, &a.platform, a.runnable, &a.filter, &a.exclude, &a.features, &a.path), (&b.name, &b.platform, b.runnable, &b.filter, &b.exclude, &b.features, &b.path));
            for (key, value) in &a.options {
                assert_eq!(b.options.iter().find(|o| &o.0 == key).map(|o| &o.1), Some(value), "{} {key}", a.platform);
            }
            for (key, value) in &a.extra {
                assert_eq!(b.extra.iter().find(|o| &o.0 == key).map(|o| &o.1), Some(value), "{} {key}", a.platform);
            }
        }
        let ours_again: String = write(&theirs, &back);
        let settled: String = resaved_by_the_engine(&folder, &ours_again);
        assert_eq!(settled, theirs, "saving in Kiln and again in the engine changed the file");
        println!("byte difference between Kiln's save and the engine's: {}", if ours_again == theirs { "none" } else { "layout only" });
        if ours_again != theirs {
            for (a, b) in ours_again.lines().zip(theirs.lines()).filter(|(a, b)| a != b).take(6) {
                println!("kiln:   {a}\nengine: {b}");
            }
            println!("lines {} vs {}", ours_again.lines().count(), theirs.lines().count());
        }
        let _ = std::fs::remove_dir_all(&folder);
    }
}
