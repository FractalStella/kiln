use super::pcfg;
use super::*;
use eframe::egui::RichText;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Preset {
    pub name: String,
    pub platform: String,
    pub runnable: bool,
    pub filter: String,
    pub include: String,
    pub exclude: String,
    pub features: String,
    pub path: String,
    pub extra: Vec<(String, String)>,
    pub options: Vec<(String, String)>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Opt {
    Bool,
    Text,
    Icon,
    Choice(&'static [&'static str]),
}

const FILTERS: [(&str, &str); 4] = [
    ("all_resources", "Everything in the project"),
    ("scenes", "Only the scenes picked in the preset"),
    ("resources", "Only the resources picked in the preset"),
    ("exclude", "Everything except what is picked"),
];
const ARCH: &[&str] = &["x86_64", "x86_32", "arm64", "arm32", "rv64", "ppc64", "ppc32"];

pub(super) fn schema(platform: &str) -> Vec<(&'static str, &'static str, Opt)> {
    match platform {
        "Windows Desktop" => vec![
            ("application/icon", "Icon", Opt::Icon),
            ("application/product_name", "Product name", Opt::Text),
            ("application/company_name", "Company", Opt::Text),
            ("application/file_version", "File version", Opt::Text),
            ("application/product_version", "Product version", Opt::Text),
            ("application/file_description", "Description", Opt::Text),
            ("application/copyright", "Copyright", Opt::Text),
            ("binary_format/architecture", "Architecture", Opt::Choice(ARCH)),
            ("binary_format/embed_pck", "Embed the data in the program", Opt::Bool),
            ("application/modify_resources", "Write the icon and version into the program", Opt::Bool),
        ],
        "Linux" | "Linux/X11" => vec![
            ("binary_format/architecture", "Architecture", Opt::Choice(ARCH)),
            ("binary_format/embed_pck", "Embed the data in the program", Opt::Bool),
        ],
        "macOS" => vec![
            ("application/icon", "Icon", Opt::Icon),
            ("application/bundle_identifier", "Bundle identifier", Opt::Text),
            ("application/short_version", "Version", Opt::Text),
            ("application/version", "Build number", Opt::Text),
            ("application/copyright", "Copyright", Opt::Text),
            ("binary_format/architecture", "Architecture", Opt::Choice(&["universal", "x86_64", "arm64"])),
        ],
        "Web" => vec![
            ("html/export_icon", "Use the project icon on the page", Opt::Bool),
            ("html/custom_html_shell", "Custom page template", Opt::Text),
            ("progressive_web_app/enabled", "Installable web app", Opt::Bool),
            ("variant/thread_support", "Thread support", Opt::Bool),
            ("vram_texture_compression/for_desktop", "Desktop texture compression", Opt::Bool),
            ("vram_texture_compression/for_mobile", "Mobile texture compression", Opt::Bool),
        ],
        "Android" => vec![
            ("package/unique_name", "Package name", Opt::Text),
            ("package/name", "Game name", Opt::Text),
            ("version/code", "Version code", Opt::Text),
            ("version/name", "Version name", Opt::Text),
            ("launcher_icons/main_192x192", "Icon (192 x 192)", Opt::Icon),
            ("gradle_build/use_gradle_build", "Gradle build", Opt::Bool),
            ("architectures/arm64-v8a", "arm64", Opt::Bool),
            ("architectures/armeabi-v7a", "arm32", Opt::Bool),
            ("architectures/x86_64", "x86_64", Opt::Bool),
            ("architectures/x86", "x86", Opt::Bool),
        ],
        _ => vec![],
    }
}

pub(super) fn template_files(platform: &str) -> &'static [&'static str] {
    match platform {
        "Windows Desktop" => &["windows_release_x86_64.exe", "windows_debug_x86_64.exe"],
        "Linux" | "Linux/X11" => &["linux_release.x86_64", "linux_debug.x86_64"],
        "macOS" => &["macos.zip"],
        "Web" => &["web_release.zip", "web_nothreads_release.zip", "web_dlink_release.zip"],
        "Android" => &["android_release.apk", "android_source.zip"],
        _ => &[],
    }
}
pub(super) fn template_ready(dir: &Path, platform: &str) -> bool {
    template_files(platform).iter().any(|f| dir.join(f).exists())
}

fn qv(v: &str) -> bool {
    v.trim().starts_with('"')
}
pub(super) fn read(text: &str) -> Vec<Preset> {
    let mut out = vec![];
    for n in 0.. {
        let main = pcfg::section(text, &format!("preset.{n}"));
        if main.is_empty() {
            break;
        }
        let mut p = Preset::default();
        for (k, v) in main {
            let u = pcfg::unquote(&v);
            match k.as_str() {
                "name" => p.name = u,
                "platform" => p.platform = u,
                "runnable" => p.runnable = v.trim() == "true",
                "export_filter" => p.filter = u,
                "include_filter" => p.include = u,
                "exclude_filter" => p.exclude = u,
                "custom_features" => p.features = u,
                "export_path" => p.path = u,
                _ => p.extra.push((k, v)),
            }
        }
        p.options = pcfg::section(text, &format!("preset.{n}.options"));
        out.push(p);
    }
    out
}
fn preset_block(i: usize, p: &Preset) -> String {
    let mut s = format!("[preset.{i}]\n\nname={}\nplatform={}\nrunnable={}\n", pcfg::quote(&p.name), pcfg::quote(&p.platform), p.runnable);
    for (k, v) in &p.extra {
        s.push_str(&format!("{k}={v}\n"));
    }
    s.push_str(&format!(
        "export_filter={}\ninclude_filter={}\nexclude_filter={}\nexport_path={}\ncustom_features={}\n\n[preset.{i}.options]\n\n",
        pcfg::quote(&p.filter),
        pcfg::quote(&p.include),
        pcfg::quote(&p.exclude),
        pcfg::quote(&p.path),
        pcfg::quote(&p.features)
    ));
    for (k, v) in &p.options {
        s.push_str(&format!("{k}={v}\n"));
    }
    s
}
pub(super) fn write(text: &str, list: &[Preset]) -> String {
    let mut keep = String::new();
    let mut skip = false;
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') && t.ends_with(']') {
            skip = t.starts_with("[preset.");
        }
        if !skip {
            keep.push_str(l);
            keep.push('\n');
        }
    }
    let mut out = keep.trim_end().to_string();
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    out.push_str(&list.iter().enumerate().map(|(i, p)| preset_block(i, p)).collect::<Vec<_>>().join("\n"));
    out
}
pub(super) fn write_safe(file: &Path, text: &str) -> anyhow::Result<()> {
    if let Ok(old) = std::fs::read_to_string(file) {
        if old != text {
            let _ = std::fs::write(file.with_extension("cfg.bak"), old);
        }
    }
    let tmp = file.with_extension("cfg.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, file).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        anyhow::Error::from(e)
    })
}

pub(super) fn opt<'a>(p: &'a Preset, key: &str) -> Option<&'a str> {
    p.options.iter().find(|o| o.0 == key).map(|o| o.1.as_str())
}
pub(super) fn set_opt(p: &mut Preset, key: &str, raw: String) {
    if let Some(o) = p.options.iter_mut().find(|o| o.0 == key) {
        o.1 = raw;
    } else {
        p.options.push((key.to_string(), raw));
    }
}
pub(super) fn unique_name(list: &[Preset], base: &str, skip: Option<usize>) -> String {
    let taken = |n: &str| list.iter().enumerate().any(|(i, p)| Some(i) != skip && p.name == n);
    if !taken(base) {
        return base.to_string();
    }
    (2..).map(|k| format!("{base} {k}")).find(|n| !taken(n)).unwrap_or_default()
}
pub(super) fn new_preset(list: &[Preset], platform: &str) -> Option<Preset> {
    let (_, path, _) = export::PLATFORMS.iter().find(|p| p.0 == platform)?;
    let mut p = read(&export::preset_text(0, platform, path)).into_iter().next()?;
    p.name = unique_name(list, platform, None);
    Some(p)
}
pub(super) fn duplicate(list: &mut Vec<Preset>, i: usize) -> Option<usize> {
    let mut p = list.get(i)?.clone();
    p.name = unique_name(list, &format!("{} copy", p.name), None);
    list.insert(i + 1, p);
    Some(i + 1)
}
pub(super) fn rename(list: &mut [Preset], i: usize, to: &str) -> anyhow::Result<String> {
    let to = to.trim();
    if to.is_empty() {
        return Err(anyhow::anyhow!("A preset needs a name"));
    }
    if list.iter().enumerate().any(|(k, p)| k != i && p.name == to) {
        return Err(anyhow::anyhow!("There is already a preset called {to}"));
    }
    let old = std::mem::replace(&mut list[i].name, to.to_string());
    Ok(old)
}

#[derive(Clone, Default)]
struct Ed {
    loaded: bool,
    list: Vec<Preset>,
    sel: usize,
    name_buf: String,
    msg: String,
    icon_for: Option<String>,
    templates: Option<(Option<String>, bool, std::time::Instant)>,
    key_path: String,
    key_user: String,
    key_password: String,
    picking_key: bool,
}

const SIGNING: [&str; 3] = ["keystore/release", "keystore/release_user", "keystore/release_password"];

pub(super) fn signing_of(credentials: &str, index: usize) -> Option<(String, String)> {
    let head = format!("[preset.{index}.options]");
    let mut inside = false;
    let (mut path, mut user) = (None, None);
    for line in credentials.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == head;
            continue;
        }
        if !inside {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let value = pcfg::unquote(value.trim());
            match key.trim() {
                "keystore/release" if !value.is_empty() => path = Some(value),
                "keystore/release_user" => user = Some(value),
                _ => {}
            }
        }
    }
    path.map(|p| (p, user.unwrap_or_default()))
}

pub(super) fn with_signing(credentials: &str, index: usize, path: &str, user: &str, password: &str) -> String {
    let head = format!("[preset.{index}.options]");
    let wanted = [(SIGNING[0], path), (SIGNING[1], user), (SIGNING[2], password)];
    let mut out: Vec<String> = Vec::new();
    let mut inside = false;
    let mut found = false;
    let mut written = false;
    let flush = |out: &mut Vec<String>| {
        for (key, value) in wanted {
            out.push(format!("{key}={}", quote(value)));
        }
    };
    for line in credentials.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            if inside && !written {
                flush(&mut out);
                written = true;
            }
            inside = trimmed == head;
            found |= inside;
        } else if inside && SIGNING.iter().any(|key| trimmed.split_once('=').is_some_and(|(k, _)| k.trim() == *key)) {
            continue;
        }
        out.push(line.to_string());
    }
    if inside && !written {
        flush(&mut out);
    }
    if !found {
        if out.last().is_some_and(|l| !l.trim().is_empty()) {
            out.push(String::new());
        }
        out.push(head);
        flush(&mut out);
    }
    out.join("\n") + "\n"
}

fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

pub(super) fn new_password() -> String {
    let mut bytes = [0u8; 18];
    if getrandom::fill(&mut bytes).is_err() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(7);
        bytes.iter_mut().enumerate().for_each(|(i, b)| *b = (now >> (i % 16 * 8)) as u8 ^ i as u8);
    }
    const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    bytes.iter().map(|b| LETTERS[*b as usize % LETTERS.len()] as char).collect()
}

pub(super) fn make_release_key(target: &Path, alias: &str, password: &str, who: &str) -> anyhow::Result<()> {
    if target.exists() {
        return Err(anyhow::anyhow!("{} already exists", target.display()));
    }
    if let Some(folder) = target.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let keytool = std::env::var_os("JAVA_HOME")
        .map(|home| PathBuf::from(home).join("bin").join(if cfg!(windows) { "keytool.exe" } else { "keytool" }))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("keytool"));
    let name = who.replace([',', '=', '"', '\\'], " ");
    let out = crate::quiet_command::quiet_command(keytool)
        .args(["-genkeypair", "-keystore"])
        .arg(target)
        .args(["-alias", alias, "-keyalg", "RSA", "-keysize", "2048", "-validity", "10000", "-storepass", password, "-keypass", password])
        .args(["-dname", &format!("CN={}", if name.trim().is_empty() { "Kiln game" } else { name.trim() })])
        .output()
        .map_err(|_| anyhow::anyhow!("Java's keytool was not found. Install a Java JDK (for example OpenJDK 17), then try again"))?;
    if out.status.success() && target.is_file() {
        Ok(())
    } else {
        Err(anyhow::Error::msg(String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("keytool could not make the key").to_string()))
    }
}

fn signing_ui(ui: &mut egui::Ui, proj: &Path, ed: &mut Ed, index: usize, game: &str) {
    let file = proj.join(".godot").join("export_credentials.cfg");
    let credentials = std::fs::read_to_string(&file).unwrap_or_default();
    let current = signing_of(&credentials, index);
    let store = |path: &str, user: &str, password: &str| -> anyhow::Result<()> {
        std::fs::create_dir_all(file.parent().unwrap_or(proj))?;
        crate::util::files::save_file(&file, &with_signing(&credentials, index, path, user, password)).map_err(anyhow::Error::from)
    };
    crate::theme::kit::section_card(ui, "Release signing", "The key the stores use to know updates come from you", "lock", |ui| {
        match &current {
            Some((path, user)) if Path::new(path).is_file() => {
                ui.label(RichText::new(format!("Signed with {path} ({user})")).size(crate::theme::text::BODY).color(theme::SUCCESS));
            }
            Some((path, _)) => {
                ui.label(RichText::new(format!("The key file is missing: {path}")).size(crate::theme::text::BODY).color(theme::DANGER));
            }
            None => {
                ui.label(
                    RichText::new("No release key yet. Builds are signed with a test key that stores refuse.")
                        .size(crate::theme::text::BODY)
                        .color(theme::TEXT_MUTED),
                );
            }
        }
        crate::forge_ui::callout(
            ui,
            crate::forge_ui::Tone::Gold,
            "Keep a backup of the key file. A store refuses updates signed with a different key. The password is kept in the project's .godot folder, which is not shared.",
        );
        ui.horizontal(|ui| {
            if crate::theme::btn_any(ui, "Make a release key")
                .on_hover_text("Uses Java's keytool; the key is kept in Kiln's data folder, outside the project")
                .clicked()
            {
                let stem: String = game.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
                let folder = crate::shell::data_dir(false).unwrap_or_else(|| proj.join(".godot")).join("keys");
                let target = (1..100)
                    .map(|n| folder.join(if n == 1 { format!("{stem}-release.keystore") } else { format!("{stem}-release-{n}.keystore") }))
                    .find(|p| !p.exists())
                    .unwrap_or_else(|| folder.join("release.keystore"));
                let password = new_password();
                ed.msg = match make_release_key(&target, "release", &password, game)
                    .and_then(|_| store(&target.display().to_string(), "release", &password))
                {
                    Ok(()) => format!("Made {}. Back it up somewhere safe.", target.display()),
                    Err(why) => format!("{why:#}"),
                };
            }
            if crate::theme::btn(ui, "Use my own key…").clicked() {
                ed.picking_key = !ed.picking_key;
            }
        });
        if ed.picking_key {
            if let Some(picked) = crate::ui::files::take_many("pe_key").and_then(|mut f| f.pop()) {
                ed.key_path = picked.display().to_string();
            }
            ui.horizontal(|ui| {
                ui.add(
                    crate::theme::kit::TextEdit::singleline(&mut ed.key_path)
                        .hint_text("key file (.keystore or .jks)")
                        .desired_width(260.0),
                );
                if theme::sbtn(ui, "Browse").clicked() {
                    crate::ui::files::pick_many("pe_key", || crate::ui::files::Dialog::new().add_filter("Key files", &["keystore", "jks"]));
                }
            });
            ui.horizontal(|ui| {
                ui.add(crate::theme::kit::TextEdit::singleline(&mut ed.key_user).hint_text("key name (alias)").desired_width(150.0));
                ui.add(
                    crate::theme::kit::TextEdit::singleline(&mut ed.key_password).password(true).hint_text("password").desired_width(150.0),
                );
                let ready = Path::new(&ed.key_path).is_file() && !ed.key_user.trim().is_empty() && !ed.key_password.is_empty();
                if crate::theme::btn_if(ui, ready, "Save").on_disabled_hover_text("Pick the file and fill in both fields").clicked() {
                    ed.msg = match store(&ed.key_path, ed.key_user.trim(), &ed.key_password) {
                        Ok(()) => "Saved".into(),
                        Err(why) => format!("{why:#}"),
                    };
                    ed.key_password.clear();
                    ed.picking_key = false;
                }
            });
        }
    });
}

fn save(proj: &Path, ed: &mut Ed) -> bool {
    let file = proj.join("export_presets.cfg");
    let old = std::fs::read_to_string(&file).unwrap_or_default();
    match write_safe(&file, &write(&old, &ed.list)) {
        Ok(_) => {
            ed.msg = "Saved".into();
            true
        }
        Err(e) => {
            ed.msg = format!("Could not save: {e}");
            false
        }
    }
}

pub(super) fn ui(ui: &mut egui::Ui, proj: &Path) -> Option<(String, String)> {
    let id = ui.scope_id().with(("presets_ed", proj.to_path_buf()));
    let mut ed: Ed = ui.data_mut(|d| d.get_temp::<Ed>(id)).unwrap_or_default();
    let mut renamed: Option<(String, String)> = None;
    let mut changed = false;
    {
        let p2 = proj.to_path_buf();
        let slice = (ui.input(|i| i.time) / 8.0) as u64;
        match super::bg::cached(&format!("lean:{}", proj.display()), slice, std::time::Duration::ZERO, ui.ctx(), move || {
            super::lean::report(&p2)
        }) {
            Some(rep) => {
                super::lean::ui(ui, &rep);
            }
            None => {
                ui.label(RichText::new("Counting what goes into the export…").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
            }
        }
        ui.add_space(6.0);
    }
    if !ed.loaded {
        ed.list = read(&std::fs::read_to_string(proj.join("export_presets.cfg")).unwrap_or_default());
        ed.loaded = true;
        ed.sel = ed.sel.min(ed.list.len().saturating_sub(1));
        ed.name_buf = ed.list.get(ed.sel).map(|p| p.name.clone()).unwrap_or_default();
    }
    if ed.templates.as_ref().is_none_or(|t| t.2.elapsed().as_secs() > 60) {
        let (v, _) = (export::tool_version(), ());
        let ok = v.as_ref().is_some_and(|v| export::templates_dir(v).is_some_and(|d| d.is_dir()));
        ed.templates = Some((v, ok, std::time::Instant::now()));
    }
    let tdir: Option<PathBuf> = ed.templates.as_ref().and_then(|t| t.0.as_ref()).and_then(|v| export::templates_dir(v));
    if let Some(files) = ed.icon_for.clone().and_then(|k| crate::ui::files::take_many("pe_icon").map(|f| (k, f))) {
        ed.icon_for = None;
        if let (Some(f), Some(p)) = (files.1.first(), ed.list.get_mut(ed.sel)) {
            set_opt(p, &files.0, pcfg::quote(&if f.starts_with(proj) { res_path(proj, f) } else { f.display().to_string() }));
            changed = true;
        }
    }
    theme::row(ui, |ui| {
        crate::theme::kit::ComboBox::from_id_salt("pe_add").selected_text("Add preset").show_ui(ui, |ui| {
            for (pl, _, _) in export::PLATFORMS {
                if crate::theme::kit::selectable_label(ui, false, *pl).clicked() {
                    if let Some(p) = new_preset(&ed.list, pl) {
                        ed.list.push(p);
                        ed.sel = ed.list.len() - 1;
                        ed.name_buf = ed.list[ed.sel].name.clone();
                        changed = true;
                    }
                }
            }
        });
        if theme::sbtn_on(ui, !ed.list.is_empty(), "Duplicate").on_disabled_hover_text("There are no presets yet").clicked() {
            if let Some(n) = duplicate(&mut ed.list, ed.sel) {
                ed.sel = n;
                ed.name_buf = ed.list[n].name.clone();
                changed = true;
            }
        }
        if theme::sbtn_on(ui, !ed.list.is_empty(), "Delete").on_disabled_hover_text("There are no presets yet").clicked() {
            ed.list.remove(ed.sel);
            ed.sel = ed.sel.min(ed.list.len().saturating_sub(1));
            ed.name_buf = ed.list.get(ed.sel).map(|p| p.name.clone()).unwrap_or_default();
            changed = true;
        }
        if theme::sbtn(ui, "Reload").clicked() {
            ed.loaded = false;
        }
        if !ed.msg.is_empty() {
            ui.label(RichText::new(&ed.msg).size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
        }
    });
    if ed.list.is_empty() {
        crate::forge_ui::empty(ui, "export", "No export presets yet", "");
    }
    theme::row(ui, |ui| {
        for (i, p) in ed.list.clone().iter().enumerate() {
            let ready = tdir.as_ref().is_some_and(|d| template_ready(d, &p.platform));
            if crate::theme::kit::selectable_label(ui, ed.sel == i, format!("{}  {}", p.name, if ready { "●" } else { "○" }))
                .on_hover_text(format!(
                    "{}: {}",
                    p.platform,
                    if ready { "export template installed" } else { "export template missing, use Download templates" }
                ))
                .clicked()
            {
                ed.sel = i;
                ed.name_buf = p.name.clone();
                ed.msg.clear();
            }
        }
    });
    let sel = ed.sel;
    if let Some(mut p) = ed.list.get(sel).cloned() {
        let ready = tdir.as_ref().is_some_and(|d| template_ready(d, &p.platform));
        let before = p.clone();
        crate::theme::kit::section_card(ui, "This preset", "Where it goes and what it is for", "export", |ui| {
            crate::theme::kit::form_row(ui, "Name", "What this preset is called. Build profiles pick it by name.", |ui| {
                let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut ed.name_buf).desired_width(260.0));
                if r.lost_focus() && ed.name_buf != p.name {
                    match rename(&mut ed.list, sel, &ed.name_buf) {
                        Ok(old) => {
                            renamed = Some((old, ed.name_buf.trim().to_string()));
                            p.name = ed.name_buf.trim().to_string();
                            changed = true;
                        }
                        Err(e) => {
                            ed.msg = format!("{e:#}");
                            ed.name_buf = p.name.clone();
                        }
                    }
                }
            });
            crate::theme::kit::form_row(ui, "Platform", "The system this preset exports for.", |ui| {
                ui.label(RichText::new(&p.platform).color(theme::TEXT));
            });
            crate::theme::kit::form_row(
                ui,
                "Export template",
                "Godot's export template for this platform. Without it the export cannot run.",
                |ui| {
                    ui.label(RichText::new(if ready { "installed" } else { "missing" }).color(if ready {
                        crate::theme::SUCCESS
                    } else {
                        crate::theme::WARNING
                    }));
                },
            );
            crate::theme::kit::form_row(ui, "Runnable", "Shown as a one-click run target.", |ui| {
                crate::forge_ui::toggle(ui, &mut p.runnable, "Show as a run target", "Shown as a one-click run target");
            });
            crate::theme::kit::form_row(ui, "Output file", "Where the exported game is written, for example ../exports/game.exe.", |ui| {
                ui.add(crate::theme::kit::TextEdit::singleline(&mut p.path).desired_width(340.0));
            });
            crate::theme::kit::form_row(
                ui,
                "Game icon",
                "The picture used for the exported game's window and file. Change it in Project settings > Icon.",
                |ui| {
                    let icon: String = std::fs::read_to_string(proj.join(crate::project::godot::GAME_FILE))
                        .ok()
                        .and_then(|t| super::refs::ini_get(&t, "application", "config/icon"))
                        .map(|v| v.trim().trim_matches('"').to_string())
                        .unwrap_or_default();
                    let kiln: bool = icon.is_empty() || icon.contains("kiln_icon");
                    ui.label(RichText::new(if icon.is_empty() { "none set".to_string() } else { icon }).color(if kiln {
                        crate::theme::WARNING
                    } else {
                        theme::TEXT
                    }));
                    if kiln {
                        ui.label(
                            RichText::new("This is Kiln's logo. Pick your game's own icon before you ship.")
                                .size(crate::theme::text::BODY)
                                .color(theme::TEXT_MUTED),
                        );
                    }
                },
            );
        });
        crate::theme::kit::section_card(ui, "What goes in", "Which files are packed into the game", "folder", |ui| {
            crate::theme::kit::form_row(ui, "Resources", "Everything in the project, or only what the chosen scenes use.", |ui| {
                crate::theme::kit::ComboBox::from_id_salt("pe_filter")
                    .selected_text(FILTERS.iter().find(|f| f.0 == p.filter).map(|f| f.1).unwrap_or("Everything in the project"))
                    .width(260.0)
                    .show_ui(ui, |ui| {
                        for (k, l) in FILTERS {
                            crate::theme::kit::selectable_value(ui, &mut p.filter, k.to_string(), l);
                        }
                    });
            });
            crate::theme::kit::form_row(
                ui,
                "Also include",
                "Extra files that are not resources, such as *.json or data/*. Separate with commas.",
                |ui| {
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut p.include).hint_text("*.json, data/*").desired_width(340.0));
                },
            );
            crate::theme::kit::form_row(
                ui,
                "Leave out",
                "Files to keep out of the game, such as builds/* or *.md. Separate with commas.",
                |ui| {
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut p.exclude).hint_text("builds/*, *.md").desired_width(340.0));
                },
            );
            crate::theme::kit::form_row(ui, "Feature tags", "Custom tags scripts and settings can test for, separated by commas.", |ui| {
                ui.add(crate::theme::kit::TextEdit::singleline(&mut p.features).hint_text("demo, steam").desired_width(340.0));
            });
        });
        crate::theme::kit::section_card(ui, "Platform options", "Icon, version and the settings this platform needs", "setup", |ui| {
            for (key, label, kind) in schema(&p.platform) {
                let cur = opt(&p, key).map(|v| v.to_string());
                crate::theme::kit::form_row(ui, label, "", |ui| match kind {
                    Opt::Bool => {
                        let mut b = cur.as_deref() == Some("true");
                        if crate::forge_ui::toggle(ui, &mut b, "On", "") {
                            set_opt(&mut p, key, b.to_string());
                        }
                    }
                    Opt::Text => {
                        let mut s = cur.as_deref().map(pcfg::unquote).unwrap_or_default();
                        let numeric = key.starts_with("version/code");
                        if ui.add(crate::theme::kit::TextEdit::singleline(&mut s).desired_width(340.0)).changed() {
                            set_opt(&mut p, key, if numeric && s.parse::<i64>().is_ok() { s } else { pcfg::quote(&s) });
                        }
                    }
                    Opt::Icon => {
                        ui.horizontal(|ui| {
                            let mut s = cur.as_deref().map(pcfg::unquote).unwrap_or_default();
                            if ui
                                .add(crate::theme::kit::TextEdit::singleline(&mut s).hint_text("res://icon.png").desired_width(260.0))
                                .changed()
                            {
                                set_opt(&mut p, key, pcfg::quote(&s));
                            }
                            if theme::sbtn(ui, "Browse").clicked() {
                                ed.icon_for = Some(key.to_string());
                                let dir = proj.to_path_buf();
                                crate::ui::files::pick_many("pe_icon", move || {
                                    crate::ui::files::Dialog::new()
                                        .set_directory(&dir)
                                        .add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "svg", "ico", "icns"])
                                });
                            }
                        });
                    }
                    Opt::Choice(opts) => {
                        let s = cur.as_deref().map(pcfg::unquote).unwrap_or_default();
                        crate::theme::kit::ComboBox::from_id_salt(("pe_opt", key)).selected_text(s.clone()).width(260.0).show_ui(
                            ui,
                            |ui| {
                                for o in opts {
                                    if crate::theme::kit::selectable_label(ui, s == *o, *o).clicked() {
                                        set_opt(&mut p, key, pcfg::quote(o));
                                    }
                                }
                            },
                        );
                    }
                });
            }
        });
        if p.platform == "Android" {
            let game = opt(&p, "package/name").map(pcfg::unquote).filter(|n| !n.is_empty()).unwrap_or_else(|| p.name.clone());
            signing_ui(ui, proj, &mut ed, sel, &game);
            super::android_setup::panel(ui);
        }
        let slim_file = match p.platform.as_str() {
            "Linux" | "Linux/X11" => Some("linux_release_2d.x86_64"),
            "Windows Desktop" => Some("windows_release_2d_x86_64.exe"),
            _ => None,
        };
        if let Some(file) = slim_file {
            let slim = crate::shell::data_dir(false).map(|d| d.join("engine").join("templates").join("slim").join(file));
            if let Some(slim) = slim.filter(|s| s.is_file()) {
                let using = opt(&p, "custom_template/release").is_some_and(|v| v.contains(file));
                let mut on = using;
                if crate::forge_ui::toggle(
                    ui,
                    &mut on,
                    "Small 2D-only engine",
                    "Kiln's slim template without 3D or XR: a much smaller game download for 2D games",
                ) {
                    set_opt(
                        &mut p,
                        "custom_template/release",
                        if on { format!("\"{}\"", slim.to_string_lossy().replace('\\', "/")) } else { "\"\"".into() },
                    );
                }
            }
        }
        let _ = qv("");
        if p != before {
            if let Some(slot) = ed.list.get_mut(sel) {
                *slot = p;
            }
            changed = true;
        }
    }
    if changed {
        save(proj, &mut ed);
    }
    ui.data_mut(|d| d.insert_temp(id, ed));
    renamed
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/presets_ed/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/presets_ed/godot_file_tests.rs"]
mod godot_file_tests;
