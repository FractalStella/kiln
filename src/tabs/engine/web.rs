use super::*;
use eframe::egui::{Color32, RichText};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::sync::Arc;

const SHELL: &str = include_str!("../../../assets/web/shell.html");
const SITE: &str = include_str!("../../../assets/web/site.html");

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub(super) struct Link { pub label: String, pub url: String }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct WebOpts {
    pub template: String, pub title: String, pub tagline: String, pub description: String, pub lang: String,
    pub width: u32, pub height: u32, pub fit: String, pub sharpness: String,
    pub bg_mode: String, pub bg: String, pub bg2: String, pub bg_image: String, pub accent: String, pub theme: String, pub radius: u32,
    pub loader: String, pub logo: String, pub loading_text: String, pub show_percent: bool, pub gate: bool, pub gate_text: String,
    pub fullscreen_button: bool, pub orientation: String, pub orientation_hint: bool, pub threads: bool, pub pwa: bool,
    pub head: String, pub links: Vec<Link>, pub features: Vec<String>, pub screenshots: Vec<String>, pub hosts: Vec<String>, pub zip: bool,
}

impl Default for WebOpts {
    fn default() -> Self {
        WebOpts { template: "game".into(), title: "My game".into(), tagline: String::new(), description: String::new(), lang: "en".into(), width: 1152, height: 648, fit: "contain".into(), sharpness: "auto".into(),
            bg_mode: "color".into(), bg: "#0d0f12".into(), bg2: "#1c2230".into(), bg_image: String::new(), accent: "#ff7a2e".into(), theme: "dark".into(), radius: 14,
            loader: "bar".into(), logo: "icon".into(), loading_text: "Loading".into(), show_percent: true, gate: false, gate_text: "Play".into(),
            fullscreen_button: true, orientation: "any".into(), orientation_hint: true, threads: false, pwa: false,
            head: String::new(), links: vec![], features: vec![], screenshots: vec![], hosts: vec![], zip: false }
    }
}

pub(super) const INTENTS: &[(&str, &str, &str)] = &[
    ("game", "A game page", "One page with the game filling the window. The simplest thing to upload anywhere."),
    ("framed", "A page with a frame", "The game in a framed box on a background you choose, with a title and your links."),
    ("landing", "A full website", "A landing page: title, play button, description, features, screenshots and links. Upload the folder and you are online."),
    ("itch", "itch.io", "A zip with the game page at the root, ready for an HTML5 upload."),
    ("embed", "Embed in my own site", "The game page plus a snippet to paste into your own page."),
];

pub(super) fn apply_intent(o: &mut WebOpts, intent: &str) {
    o.template = match intent { "framed" => "framed", "landing" => "landing", "embed" => "embed", _ => "game" }.into();
    o.zip = intent == "itch"; o.hosts.retain(|h| h != "itch"); if intent == "itch" { o.hosts.push("itch".into()); }
    o.fit = match intent { "itch" | "embed" => "fill", "framed" | "landing" => "fill", _ => "contain" }.into();
    o.gate = intent == "landing" && false; o.fullscreen_button = true; o.threads = false;
    o.pwa = false;
    if intent == "game" { o.gate = false; }
}

pub(super) struct Info { pub name: String, pub width: u32, pub height: u32, pub orientation: String, pub has_icon: bool }

pub(super) fn project_info(project: &Path) -> Info {
    let t = std::fs::read_to_string(project.join("project.godot")).unwrap_or_default();
    let num = |k: &str, d: u32| super::refs::ini_get(&t, "display", k).and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(d);
    let name = super::refs::ini_get(&t, "application", "config/name").map(|v| v.trim().trim_matches('"').to_string()).filter(|v| !v.is_empty()).unwrap_or_else(|| project.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "My game".into()));
    let orientation = match super::refs::ini_get(&t, "display", "window/handheld/orientation").and_then(|v| v.trim().parse::<u32>().ok()) { Some(0) | Some(4) if false => "landscape", Some(0) => "landscape", Some(1) => "portrait", _ => "any" }.to_string();
    let has_icon = super::refs::ini_get(&t, "application", "config/icon").is_some_and(|v| v.trim().trim_matches('"').len() > 6);
    Info { name, width: num("window/size/viewport_width", 1152), height: num("window/size/viewport_height", 648), orientation, has_icon }
}

pub(super) fn config_path(project: &Path) -> PathBuf { project.join("kiln").join("web_export.json") }

pub(super) fn load(project: &Path) -> WebOpts {
    let info = project_info(project);
    let mut o: WebOpts = std::fs::read_to_string(config_path(project)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| WebOpts { title: info.name.clone(), width: info.width, height: info.height, orientation: info.orientation.clone(), ..Default::default() });
    if !info.has_icon && o.logo == "icon" { o.logo = "none".into(); }
    if o.width == 0 { o.width = info.width; } if o.height == 0 { o.height = info.height; } if o.title.trim().is_empty() { o.title = info.name; }
    o
}

pub(super) fn save(project: &Path, o: &WebOpts) -> Result<(), String> {
    let _ = std::fs::create_dir_all(project.join("kiln")); std::fs::write(config_path(project), serde_json::to_string_pretty(o).map_err(|e| e.to_string())? + "\n").map_err(|e| e.to_string())
}

pub(super) fn esc(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }
fn js(s: &str) -> String { serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()).replace("</", "<\\/") }
fn safe_url(u: &str) -> String { let u = u.trim(); if u.starts_with("http://") || u.starts_with("https://") || u.starts_with("mailto:") || u.starts_with('#') { esc(u) } else if u.is_empty() { "#".into() } else { esc(&format!("https://{u}")) } }
pub(super) fn color(c: &str, fallback: &str) -> String { let c = c.trim(); let ok = c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit()); if ok { c.to_string() } else { fallback.to_string() } }
fn slug(s: &str) -> String { let r: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect(); let t = r.trim_matches('-').to_string(); if t.is_empty() { "game".into() } else { t } }
fn media_name(path: &str) -> String { let f = path.rsplit(['/', '\\']).next().unwrap_or(path); f.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' { c } else { '_' }).collect() }

fn palette(o: &WebOpts) -> (&'static str, &'static str, &'static str) { if o.theme == "light" { ("#1b1b1f", "rgba(0,0,0,.05)", "rgba(0,0,0,.12)") } else { ("#f2efe9", "rgba(255,255,255,.07)", "rgba(255,255,255,.14)") } }

fn bg_css(o: &WebOpts) -> String {
    match o.bg_mode.as_str() {
        "gradient" => format!("background-image:linear-gradient(160deg,{},{});background-attachment:fixed;", color(&o.bg, "#0d0f12"), color(&o.bg2, "#1c2230")),
        "image" if !o.bg_image.trim().is_empty() => format!("background-image:url('media/{}');background-size:cover;background-position:center;background-attachment:fixed;", media_name(&o.bg_image)),
        _ => String::new(),
    }
}

fn site_template(o: &WebOpts) -> bool { o.template == "framed" || o.template == "landing" }

pub(super) fn shell(o: &WebOpts) -> String {
    let (ink, panel, _) = palette(o); let site = site_template(o);
    let fit = if site { "fill" } else { o.fit.as_str() };
    let logo_img = match o.logo.as_str() { "icon" => "<img class=\"logo\" src=\"index.icon.png\" alt=\"\" onerror=\"this.remove()\">", "splash" => "<img class=\"logo\" src=\"$GODOT_SPLASH\" alt=\"\" onerror=\"this.remove()\">", _ => "" };
    let opts = serde_json::json!({"width": o.width.max(1), "height": o.height.max(1), "fit": fit, "sharpness": o.sharpness, "loader": o.loader, "loading_text": o.loading_text, "show_percent": o.show_percent, "gate": o.gate && !site, "fullscreen_button": o.fullscreen_button && !site, "orientation": o.orientation, "orientation_hint": o.orientation_hint});
    let opts_json = serde_json::to_string(&opts).unwrap_or_default().replace("</", "<\\/");
    let orient_word = match o.orientation.as_str() { "portrait" => "portrait", _ => "landscape" };
    SHELL.replace("{{LANG}}", &esc(&o.lang)).replace("{{TITLE}}", &esc(&o.title)).replace("{{BG}}", &color(&o.bg, "#0d0f12")).replace("{{ACCENT}}", &color(&o.accent, "#ff7a2e")).replace("{{INK}}", ink).replace("{{PANEL}}", panel)
        .replace("{{BG_CSS}}", &bg_css(o)).replace("{{OVERFLOW}}", if fit == "responsive" { "auto" } else { "hidden" }).replace("{{ALIGN}}", if fit == "responsive" { "flex-start" } else { "center" }).replace("{{CSS_EXTRA}}", "")
        .replace("{{HEAD}}", &o.head).replace("{{LOGO_IMG}}", logo_img).replace("{{GATE_TEXT}}", &esc(&o.gate_text)).replace("{{LOADING_TEXT}}", &esc(&o.loading_text)).replace("{{ORIENT_WORD}}", orient_word).replace("{{OPTS_JSON}}", &opts_json)
}

pub(super) fn site_index(o: &WebOpts, download_mb: Option<f64>) -> String {
    let (ink, panel, line) = palette(o); let landing = o.template == "landing"; let title = esc(&o.title);
    let nav_links: String = o.links.iter().filter(|l| !l.label.trim().is_empty()).map(|l| format!("<a class=\"link\" href=\"{}\" target=\"_blank\" rel=\"noopener\">{}</a>", safe_url(&l.url), esc(&l.label))).collect::<Vec<_>>().join("\n") + if landing && !o.description.trim().is_empty() { "\n<a class=\"link\" href=\"#about\">About</a>" } else { "" };
    let hero = if landing { format!("<header class=\"hero wrap\"><h1>{title}</h1>{}<a class=\"btn\" href=\"#player\" data-play>Play now</a></header>", if o.tagline.trim().is_empty() { String::new() } else { format!("<p class=\"tag\">{}</p>", esc(&o.tagline)) }) }
        else { format!("<header class=\"wrap\" style=\"text-align:center;padding:8px 0 22px\"><h1 style=\"margin:0;font-size:clamp(22px,4vw,38px)\">{title}</h1>{}</header>", if o.tagline.trim().is_empty() { String::new() } else { format!("<p style=\"margin:6px 0 0;opacity:.75\">{}</p>", esc(&o.tagline)) }) };
    let about = if landing && !o.description.trim().is_empty() { format!("<section id=\"about\"><h2>About</h2><div class=\"about\">{}</div></section>", esc(&o.description)) } else { String::new() };
    let features = if landing && o.features.iter().any(|f| !f.trim().is_empty()) { format!("<section><h2>Features</h2><ul class=\"features\">{}</ul></section>", o.features.iter().filter(|f| !f.trim().is_empty()).map(|f| format!("<li>{}</li>", esc(f))).collect::<String>()) } else { String::new() };
    let shots = if landing && !o.screenshots.is_empty() { format!("<section><h2>Screenshots</h2><div class=\"shots\">{}</div></section>", o.screenshots.iter().filter(|s| !s.trim().is_empty()).map(|s| format!("<img src=\"media/{}\" alt=\"Screenshot\" loading=\"lazy\">", esc(&media_name(s)))).collect::<String>()) } else { String::new() };
    let og = o.screenshots.first().filter(|s| !s.trim().is_empty()).map(|s| format!("<meta property=\"og:image\" content=\"media/{}\">", esc(&media_name(s)))).unwrap_or_default();
    let icon = |class: &str| if o.logo == "none" { String::new() } else { format!("<img{class} src=\"index.icon.png\" alt=\"\" onerror=\"this.remove()\">") };
    let layout = if landing { String::new() } else { "main{min-height:calc(100vh - 90px);display:flex;flex-direction:column;justify-content:center}footer{margin-top:24px}".to_string() };
    let size_note = download_mb.map(|m| format!("Downloads about {m:.0} MB the first time")).unwrap_or_default();
    let desc_short: String = o.description.chars().take(200).collect::<String>().replace('\n', " ");
    SITE.replace("{{LANG}}", &esc(&o.lang)).replace("{{TITLE_JSON}}", &js(&o.title)).replace("{{TITLE}}", &title).replace("{{DESC_ATTR}}", &esc(if desc_short.is_empty() { &o.tagline } else { &desc_short })).replace("{{OG_IMAGE}}", &og)
        .replace("{{BG}}", &color(&o.bg, "#0d0f12")).replace("{{ACCENT}}", &color(&o.accent, "#ff7a2e")).replace("{{INK}}", ink).replace("{{PANEL}}", panel).replace("{{LINE}}", line).replace("{{WIDTH}}", &o.width.max(1).to_string()).replace("{{HEIGHT}}", &o.height.max(1).to_string())
        .replace("{{BG_CSS}}", &bg_css(o)).replace("{{RADIUS}}", &o.radius.min(40).to_string()).replace("{{LAYOUT_CSS}}", &layout).replace("{{HEAD}}", &o.head)
        .replace("{{FAVICON}}", if o.logo == "none" { "" } else { "<link rel=\"icon\" href=\"index.icon.png\">" }).replace("{{LOGO_NAV}}", &icon("")).replace("{{NAV_LINKS}}", &nav_links).replace("{{HERO}}", &hero).replace("{{COVER_IMG}}", &icon("")).replace("{{PLAY_TEXT}}", &esc(if o.gate_text.trim().is_empty() { "Play" } else { &o.gate_text })).replace("{{SIZE_NOTE}}", &size_note)
        .replace("{{ABOUT}}", &about).replace("{{FEATURES}}", &features).replace("{{SHOTS}}", &shots).replace("{{FOOTER_LEFT}}", &format!("&copy; {title}")).replace("{{FOOTER_LINKS}}", &o.links.iter().filter(|l| !l.label.trim().is_empty()).map(|l| format!("<a href=\"{}\" target=\"_blank\" rel=\"noopener\">{}</a>", safe_url(&l.url), esc(&l.label))).collect::<Vec<_>>().join(" &middot; "))
}

pub(super) fn embed_snippet(o: &WebOpts) -> String {
    format!("<!-- Paste this where the game should appear. Upload every file of the export to the same folder as play/index.html and change the address below. -->\n<div style=\"position:relative;width:100%;max-width:{w}px;aspect-ratio:{w}/{h}\">\n  <iframe src=\"https://YOUR-SITE.example/game/index.html\" title=\"{t}\" style=\"position:absolute;inset:0;width:100%;height:100%;border:0\" allow=\"fullscreen; autoplay; gamepad; keyboard-map\" allowfullscreen loading=\"lazy\"></iframe>\n</div>\n", w = o.width.max(1), h = o.height.max(1), t = esc(&o.title))
}

pub(super) fn host_files(o: &WebOpts) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![]; let iso = o.threads;
    let hdr = |indent: &str, sep: &str| if iso { format!("{indent}Cross-Origin-Opener-Policy{sep} same-origin\n{indent}Cross-Origin-Embedder-Policy{sep} require-corp\n") } else { String::new() };
    for h in &o.hosts {
        match h.as_str() {
            "netlify" | "cloudflare" => if !out.iter().any(|f| f.0 == "_headers") { out.push(("_headers".into(), format!("/*\n{}  Cache-Control: public, max-age=0, must-revalidate\n/*.wasm\n  Content-Type: application/wasm\n  Cache-Control: public, max-age=31536000, immutable\n/*.pck\n  Cache-Control: public, max-age=3600\n", hdr("  ", ":")))); },
            "github" => out.push((".nojekyll".into(), String::new())),
            "vercel" => out.push(("vercel.json".into(), format!("{{\n  \"headers\": [\n    {{\n      \"source\": \"/(.*)\",\n      \"headers\": [{}]\n    }},\n    {{ \"source\": \"/(.*)\\\\.wasm\", \"headers\": [{{ \"key\": \"Content-Type\", \"value\": \"application/wasm\" }}] }}\n  ]\n}}\n", if iso { "{ \"key\": \"Cross-Origin-Opener-Policy\", \"value\": \"same-origin\" }, { \"key\": \"Cross-Origin-Embedder-Policy\", \"value\": \"require-corp\" }" } else { "" }))),
            "apache" => out.push((".htaccess".into(), format!("AddType application/wasm .wasm\nAddType application/octet-stream .pck\n<IfModule mod_deflate.c>\n  AddOutputFilterByType DEFLATE text/html text/css application/javascript application/wasm application/json\n</IfModule>\n{}", if iso { "<IfModule mod_headers.c>\n  Header set Cross-Origin-Opener-Policy \"same-origin\"\n  Header set Cross-Origin-Embedder-Policy \"require-corp\"\n</IfModule>\n" } else { "" }))),
            "nginx" => out.push(("nginx.conf.example".into(), format!("# Put this inside your server {{ }} block\ntypes {{ application/wasm wasm; }}\ngzip on;\ngzip_types application/wasm application/javascript application/json text/css;\n{}", if iso { "add_header Cross-Origin-Opener-Policy same-origin;\nadd_header Cross-Origin-Embedder-Policy require-corp;\n" } else { "" }))),
            _ => {}
        }
    }
    out
}

pub(super) fn deploy_notes(o: &WebOpts) -> String {
    let mut t = format!("{} on the web\n\nUpload the whole folder (every file) to a static host. The entry page is index.html.\n\n", o.title);
    if o.template == "landing" || o.template == "framed" { t.push_str("index.html is the website; play.html is the game page that the website shows. Keep both together with the other files.\n\n"); }
    if o.threads { t.push_str("This build uses threads. The host must send Cross-Origin-Opener-Policy: same-origin and Cross-Origin-Embedder-Policy: require-corp (the host files in this folder do it for the hosts you chose). Without them the page shows an error; re-export with threads off if your host cannot send them.\n\n"); } else { t.push_str("This build runs without threads, so it works on any static host and inside iframes without special headers.\n\n"); }
    for h in &o.hosts { t.push_str(match h.as_str() { "itch" => "itch.io: create a project, kind of project HTML, upload the zip, tick 'This file will be played in the browser', set the viewport size to the game size, and enable the fullscreen button.\n", "netlify" => "Netlify: drag the folder onto app.netlify.com/drop. The _headers file is picked up automatically.\n", "cloudflare" => "Cloudflare Pages: upload the folder as a direct upload. The _headers file is picked up automatically.\n", "github" => "GitHub Pages: commit the files to a branch and turn on Pages for it. .nojekyll is included. GitHub cannot send custom headers, so keep threads off.\n", "vercel" => "Vercel: deploy the folder as a static project; vercel.json sets the headers.\n", "apache" => "Apache: upload the folder; .htaccess sets the file types and compression.\n", "nginx" => "nginx: add the lines from nginx.conf.example to your server block.\n", _ => "" }); }
    t
}

pub(super) fn set_web_options(text: &str, kv: &[(&str, String)]) -> String {
    let mut out = text.to_string(); let cfg = super::pcfg::parse(text);
    let presets: Vec<String> = cfg.items.iter().filter(|i| i.name.ends_with("/platform") && i.section.starts_with("preset.") && !i.section.ends_with(".options") && super::pcfg::unquote(&i.value) == "Web").map(|i| i.section.clone()).collect();
    for sec in presets { for (k, v) in kv { out = super::pcfg::set(&out, &format!("{sec}.options/{k}"), v); } }
    out
}

pub(super) fn option_values(o: &WebOpts, has_icon: bool) -> Vec<(&'static str, String)> {
    let site = site_template(o); let isolate_sw = o.threads && !o.hosts.iter().any(|h| matches!(h.as_str(), "netlify" | "cloudflare" | "vercel" | "apache" | "nginx"));
    vec![("html/custom_html_shell", super::pcfg::quote("res://kiln/web/shell.html")), ("html/canvas_resize_policy", "0".into()), ("html/focus_canvas_on_start", "true".into()), ("html/experimental_virtual_keyboard", "true".into()), ("html/export_icon", (has_icon && (o.logo == "icon" || o.pwa || site || o.template == "game")).to_string()),
        ("variant/thread_support", o.threads.to_string()), ("variant/extensions_support", "false".into()), ("progressive_web_app/enabled", (o.pwa && !site).to_string()), ("progressive_web_app/ensure_cross_origin_isolation_headers", (isolate_sw || (o.pwa && o.threads)).to_string()),
        ("progressive_web_app/orientation", match o.orientation.as_str() { "landscape" => "1", "portrait" => "2", _ => "0" }.into()), ("progressive_web_app/background_color", format!("Color({})", { let c = color(&o.bg, "#0d0f12"); let n = |i: usize| u8::from_str_radix(&c[i..i + 2], 16).unwrap_or(0) as f32 / 255.0; format!("{:.3}, {:.3}, {:.3}, 1", n(1), n(3), n(5)) }))]
}

pub(super) fn prepare(project: &Path) -> Result<(), String> {
    let o = load(project); let dir = project.join("kiln").join("web"); std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("shell.html"), shell(&o)).map_err(|e| e.to_string())?;
    let f = project.join("export_presets.cfg"); if let Ok(t) = std::fs::read_to_string(&f) { let n = set_web_options(&t, &option_values(&o, project_info(project).has_icon)); if n != t { std::fs::write(&f, n).map_err(|e| e.to_string())?; } }
    Ok(())
}

fn dir_size(dir: &Path) -> u64 { std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| { let p = e.path(); if p.is_dir() { dir_size(&p) } else { e.metadata().map(|m| m.len()).unwrap_or(0) } }).sum() }

pub(super) fn estimated_download(dir: &Path) -> f64 {
    let mut total = 0u64;
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path(); if !p.is_file() { continue; } let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("");
        let size = e.metadata().map(|m| m.len()).unwrap_or(0);
        if matches!(ext, "wasm" | "js" | "html") { let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(6)); if let Ok(b) = std::fs::read(&p) { let _ = enc.write_all(&b); total += enc.finish().map(|v| v.len() as u64).unwrap_or(size); } else { total += size; } } else { total += size; }
    }
    total as f64 / 1_048_576.0
}

fn zip_dir(dir: &Path, target: &Path) -> Result<(), String> {
    let file = std::fs::File::create(target).map_err(|e| e.to_string())?; let mut z = zip::ZipWriter::new(file); let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    fn walk(root: &Path, d: &Path, z: &mut zip::ZipWriter<std::fs::File>, o: zip::write::SimpleFileOptions) -> Result<(), String> {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(d).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).collect(); entries.sort();
        for p in entries { if p.is_dir() { walk(root, &p, z, o)?; } else { let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/"); z.start_file(rel, o).map_err(|e| e.to_string())?; z.write_all(&std::fs::read(&p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?; } }
        Ok(())
    }
    walk(dir, dir, &mut z, opts)?; z.finish().map_err(|e| e.to_string())?; Ok(())
}

pub(super) fn finish(project: &Path, out: &Path, log: &(dyn Fn(String) + Sync)) -> Result<Vec<String>, String> {
    let o = load(project); let mut notes: Vec<String> = vec![];
    if !out.join("index.html").exists() { return Err("The export made no index.html".into()); }
    let mut media: Vec<String> = o.screenshots.clone(); if o.bg_mode == "image" && !o.bg_image.trim().is_empty() { media.push(o.bg_image.clone()); }
    if !media.is_empty() { let _ = std::fs::create_dir_all(out.join("media")); for m in &media { let src = project.join(m.trim_start_matches("res://")); if src.is_file() { let _ = std::fs::copy(&src, out.join("media").join(media_name(m))); } else { notes.push(format!("Picture not found: {m}")); } } }
    let mb = estimated_download(out);
    if site_template(&o) { std::fs::rename(out.join("index.html"), out.join("play.html")).map_err(|e| e.to_string())?; std::fs::write(out.join("index.html"), site_index(&o, Some(mb))).map_err(|e| e.to_string())?; log("Wrote the website (index.html) around the game page (play.html)".into()); }
    if o.template == "embed" { std::fs::write(out.join("embed-snippet.html"), embed_snippet(&o)).map_err(|e| e.to_string())?; log("Wrote embed-snippet.html".into()); }
    for (name, text) in host_files(&o) { std::fs::write(out.join(&name), text).map_err(|e| e.to_string())?; log(format!("Wrote {name}")); }
    std::fs::write(out.join("README-deploy.txt"), deploy_notes(&o)).map_err(|e| e.to_string())?;
    if o.zip { let target = out.parent().unwrap_or(out).join(format!("{}-web.zip", slug(&o.title))); zip_dir(out, &target)?; log(format!("Zip for upload: {}", target.display())); notes.push(format!("zip:{}", target.display())); }
    log(format!("Web export ready: {:.1} MB on disk, about {:.1} MB to download", dir_size(out) as f64 / 1_048_576.0, mb));
    Ok(notes)
}

fn mime(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() { "html" | "htm" => "text/html; charset=utf-8", "js" => "text/javascript; charset=utf-8", "wasm" => "application/wasm", "json" | "map" => "application/json", "css" => "text/css", "png" => "image/png", "jpg" | "jpeg" => "image/jpeg", "webp" => "image/webp", "svg" => "image/svg+xml", "ico" => "image/x-icon", "ogg" => "audio/ogg", "mp3" => "audio/mpeg", "wav" => "audio/wav", "txt" => "text/plain; charset=utf-8", _ => "application/octet-stream" }
}

pub(super) struct Preview { pub port: u16, server: Arc<tiny_http::Server>, thread: Option<std::thread::JoinHandle<()>> }
impl Preview { pub fn stop(mut self) { self.server.unblock(); if let Some(t) = self.thread.take() { let _ = t.join(); } } }

pub(super) fn serve(dir: PathBuf, isolate: bool) -> Result<Preview, String> {
    let server = Arc::new(tiny_http::Server::http("127.0.0.1:0").map_err(|e| e.to_string())?); let port = server.server_addr().to_ip().map_or(0, |a| a.port()); let srv = server.clone();
    let thread = std::thread::spawn(move || {
        for req in srv.incoming_requests() {
            let raw = req.url().split(['?', '#']).next().unwrap_or("/").to_string(); let rel = raw.trim_start_matches('/'); let rel = if rel.is_empty() || rel.ends_with('/') { format!("{rel}index.html") } else { rel.to_string() };
            let safe = !rel.split('/').any(|c| c == ".." || c.contains('\\')); let path = dir.join(&rel);
            let (code, body, ctype) = if safe && path.is_file() { (200u16, std::fs::read(&path).unwrap_or_default(), mime(&path)) } else { (404, b"Not found".to_vec(), "text/plain") };
            let mut r = tiny_http::Response::from_data(body).with_status_code(code);
            for (k, v) in [("Content-Type", ctype), ("Cache-Control", "no-store")] { if let Ok(h) = tiny_http::Header::from_bytes(k, v) { r = r.with_header(h); } }
            if isolate { for (k, v) in [("Cross-Origin-Opener-Policy", "same-origin"), ("Cross-Origin-Embedder-Policy", "require-corp")] { if let Ok(h) = tiny_http::Header::from_bytes(k, v) { r = r.with_header(h); } } }
            let _ = req.respond(r);
        }
    });
    Ok(Preview { port, server, thread: Some(thread) })
}

#[derive(Default)]
pub(super) struct WebUi { pub opts: Option<WebOpts>, pub root: PathBuf, pub msg: String, pub log: Vec<String>, pub job: Option<std::sync::mpsc::Receiver<String>>, pub preview: Option<Preview>, pub out: Option<PathBuf>, pub new_link: (String, String), pub new_feature: String, pub new_shot: String, pub folds: Option<[bool; 4]> }

fn text_row(ui: &mut egui::Ui, label: &str, tip: &str, value: &mut String, width: f32, hint: &str) -> bool { crate::forge_ui::field(ui, label, tip, |ui| ui.add(egui::TextEdit::singleline(value).desired_width(width).hint_text(hint)).changed()) }
fn color_row(ui: &mut egui::Ui, label: &str, tip: &str, value: &mut String) -> bool { crate::forge_ui::field(ui, label, tip, |ui| { let mut c = false; let mut rgb = { let h = color(value, "#808080"); let n = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(128); [n(1), n(3), n(5)] }; if ui.color_edit_button_srgb(&mut rgb).changed() { *value = format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]); c = true; } if ui.add(egui::TextEdit::singleline(value).desired_width(84.0)).changed() { c = true; } c }) }
fn choice(ui: &mut egui::Ui, label: &str, tip: &str, value: &mut String, items: &[(&str, &str, &str)]) { crate::forge_ui::field(ui, label, tip, |ui| { crate::forge_ui::pick(ui, value, items); }); }

pub(super) fn ui(ui: &mut egui::Ui, st: &mut WebUi, proj: &Path, ctx: &egui::Context) {
    use crate::forge_ui::{self as f, Brick, Tone};
    if st.opts.is_none() || st.root != proj { st.opts = Some(load(proj)); st.root = proj.to_path_buf(); }
    let mut o = st.opts.clone().unwrap(); let before = o.clone(); let site = site_template(&o); let mut folds = st.folds.unwrap_or([true, false, false, false]);
    let intent_of = |o: &WebOpts| -> usize { match (o.template.as_str(), o.zip) { ("game", true) => 3, ("game", false) => 0, ("framed", _) => 1, ("landing", _) => 2, _ => 4 } };
    f::slab(ui, "Web export", "Put the game online: a page, a whole website, or an upload for itch.io", "globe", |ui| {
        let looks: [(&str, Color32, &str); 5] = [("play", theme::EMBER, "Game fills the window"), ("frame", theme::TEAL, "Framed on a background"), ("globe", theme::GOLD, "Title, play button, screenshots"), ("export", theme::MOSS, "A zip ready to upload"), ("link", theme::TEAL, "Paste into your own page")];
        let items: Vec<Brick> = INTENTS.iter().enumerate().map(|(i, (_, label, hint))| Brick { title: label, tagline: looks[i].2, icon: looks[i].0, glaze: looks[i].1, tip_title: label, tip_body: hint }).collect();
        if let Some(i) = f::bricks(ui, 250.0, &items, Some(intent_of(&o))) { apply_intent(&mut o, INTENTS[i].0); }
    });
    f::slab(ui, "Size and scaling", "How the game fits whatever window it is opened in", "fit", |ui| {
        if site { f::callout(ui, Tone::Teal, "On a website the game fills its box and the box scales with the page."); }
        else {
            let fits: [(&str, &str, &str, &str, &str); 5] = [("contain", "Fit the window", "Keeps the game's shape", "fit", "The whole game is always visible and keeps its shape. The page background shows at the sides."), ("fill", "Fill the window", "Every pixel is used", "scale", "Stretches to every pixel. Your game's stretch settings decide how much of the world is shown on wide screens."), ("integer", "Pixel perfect", "Whole-number zoom", "pixels", "Zooms in whole steps so pixel art is never blurry. Falls back to fitting when the window is smaller than the game."), ("fixed", "Fixed size", "Centred, never bigger", "frame", "Never bigger than the game size, centred. Shrinks on small screens."), ("responsive", "Width of the page", "For scrolling pages", "layers2", "Height follows the width. Use it when the game sits inside a page that scrolls.")];
            let items: Vec<Brick> = fits.iter().map(|x| Brick { title: x.1, tagline: x.2, icon: x.3, glaze: theme::TEAL, tip_title: x.1, tip_body: x.4 }).collect();
            if let Some(i) = f::bricks(ui, 230.0, &items, fits.iter().position(|x| x.0 == o.fit)) { o.fit = fits[i].0.to_string(); }
            ui.add_space(4.0);
        }
        f::field(ui, "Game size", "The size your game is designed for. The page keeps this shape.", |ui| { let mut w = o.width as i32; let mut h = o.height as i32; ui.add(egui::DragValue::new(&mut w).range(160..=7680).suffix(" px")); ui.label("x"); ui.add(egui::DragValue::new(&mut h).range(120..=4320).suffix(" px")); o.width = w as u32; o.height = h as u32; if f::tip(ui.button("From project"), "Read the size from the project", "Uses the window size in Project > General.").clicked() { let i = project_info(proj); o.width = i.width; o.height = i.height; } });
        choice(ui, "Sharpness", "How many device pixels the game is drawn with. Balanced draws up to twice the page size; Light is fastest on phones; Full uses every device pixel.", &mut o.sharpness, &[("auto", "Balanced", "Up to 2x the page size"), ("low", "Light", "1x, fastest"), ("native", "Full", "Every device pixel")]);
    });
    if f::slab_fold(ui, &mut folds[0], "Look", "Colours, loading screen and logo", "paint3d", |ui| {
        text_row(ui, "Title", "The name on the page and in the browser tab.", &mut o.title, 260.0, "Name of the page"); if site { text_row(ui, "Tagline", "One line under the title.", &mut o.tagline, 340.0, "One line under the title"); }
        choice(ui, "Background", "What shows around the game and behind the loading screen.", &mut o.bg_mode, &[("color", "Colour", "One colour"), ("gradient", "Gradient", "Two colours"), ("image", "Picture", "A picture from your project")]);
        color_row(ui, "Colour", "The background colour.", &mut o.bg); if o.bg_mode == "gradient" { color_row(ui, "Second colour", "The colour the gradient fades to.", &mut o.bg2); } if o.bg_mode == "image" { text_row(ui, "Picture file", "A picture inside your project, such as res://art/background.png.", &mut o.bg_image, 260.0, "res://art/background.png"); }
        color_row(ui, "Accent colour", "Buttons and the loading bar.", &mut o.accent);
        choice(ui, "Text", "Light text on a dark page, or dark text on a light one.", &mut o.theme, &[("dark", "Light on dark", ""), ("light", "Dark on light", "")]);
        choice(ui, "Loading screen", "What the player sees while the game downloads.", &mut o.loader, &[("bar", "Bar", "A progress bar"), ("ring", "Spinner", "A spinning ring"), ("none", "Nothing", "Just the logo")]);
        f::field(ui, "Progress text", "Show the percentage and the megabytes loaded under the bar.", |ui| { f::toggle(ui, &mut o.show_percent, "Show percent and size", "Shows how much has downloaded, so a slow connection does not look frozen."); });
        choice(ui, "Logo", "The picture on the loading and play screens. Needs a project icon.", &mut o.logo, &[("icon", "Project icon", ""), ("splash", "Boot splash", ""), ("none", "None", "")]);
        text_row(ui, "Loading text", "The line shown while loading.", &mut o.loading_text, 200.0, "Loading");
        if !site { f::field(ui, "Play button", "Ask the player to press Play before anything downloads. Needed for sound on some browsers and saves data until the player is ready.", |ui| { f::toggle(ui, &mut o.gate, "Ask the player to press Play first", "Saves data and makes sure sound can start."); if o.gate { ui.add(egui::TextEdit::singleline(&mut o.gate_text).desired_width(120.0)); } }); }
        else { text_row(ui, "Play button text", "The words on the Play button.", &mut o.gate_text, 160.0, "Play"); }
    }).is_some() {}
    if o.template == "landing" { f::slab(ui, "Website content", "What the landing page says", "text", |ui| {
        ui.label(RichText::new("About").size(11.5).color(theme::BONE2)); ui.add(egui::TextEdit::multiline(&mut o.description).desired_rows(3).desired_width(f32::INFINITY));
        ui.label(RichText::new("Features (one per line)").size(11.5).color(theme::BONE2)); let mut feats = o.features.join("\n"); if ui.add(egui::TextEdit::multiline(&mut feats).desired_rows(3).desired_width(f32::INFINITY)).changed() { o.features = feats.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect(); }
        ui.label(RichText::new("Screenshots (project picture paths, one per line)").size(11.5).color(theme::BONE2)); let mut shots = o.screenshots.join("\n"); if ui.add(egui::TextEdit::multiline(&mut shots).desired_rows(2).desired_width(f32::INFINITY).hint_text("res://art/shot1.png")).changed() { o.screenshots = shots.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect(); }
    }); }
    if site { f::slab(ui, "Links", "Shown in the page header and footer", "link", |ui| {
        let mut del: Option<usize> = None; for (i, l) in o.links.iter_mut().enumerate() { ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(&mut l.label).desired_width(110.0)); ui.add(egui::TextEdit::singleline(&mut l.url).desired_width(260.0)); if f::tip(theme::sbtn(ui, "Remove"), "Remove this link", "").clicked() { del = Some(i); } }); } if let Some(i) = del { o.links.remove(i); }
        ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(&mut st.new_link.0).hint_text("Label").desired_width(110.0)); ui.add(egui::TextEdit::singleline(&mut st.new_link.1).hint_text("https://...").desired_width(260.0)); if f::tip(ui.button("+ Link"), "Add a link", "Itch page, Discord, press kit, anything with an address.").clicked() && !st.new_link.0.trim().is_empty() { o.links.push(Link { label: st.new_link.0.trim().into(), url: st.new_link.1.trim().into() }); st.new_link = Default::default(); } });
    }); }
    f::slab_fold(ui, &mut folds[1], "Behaviour", "Fullscreen, phones, threads, installable app", "setup", |ui| {
        if !site { f::toggle(ui, &mut o.fullscreen_button, "Fullscreen button", "A small button in the corner that makes the game fill the screen."); }
        choice(ui, "Phones", "Which way up the game is meant to be played. A hint asks the player to turn the device.", &mut o.orientation, &[("any", "Any way up", ""), ("landscape", "Landscape", ""), ("portrait", "Portrait", "")]);
        if o.orientation != "any" { f::toggle(ui, &mut o.orientation_hint, "Ask to turn the device", "Shows a message on phones held the wrong way."); }
        f::toggle(ui, &mut o.threads, "Use threads", "Faster for heavy games, but the page must be served with special headers that most free hosts cannot send. Leave off unless you know yours can.");
        if o.threads { f::callout(ui, Tone::Gold, "Most hosts cannot send the headers threads need. The hosting files below add them where possible."); }
        if !site { f::toggle(ui, &mut o.pwa, "Installable app", "Lets players add the game to their home screen; it also works offline."); }
        ui.label(RichText::new("Extra code for the page head (analytics, fonts)").size(11.5).color(theme::BONE2)); ui.add(egui::TextEdit::multiline(&mut o.head).desired_rows(2).desired_width(f32::INFINITY).code_editor());
    });
    f::slab_fold(ui, &mut folds[2], "Hosting files", "The small config file each host needs", "export", |ui| {
        crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Adds file types, compression and headers for the hosts you pick, and a README-deploy.txt.");
        ui.horizontal_wrapped(|ui| { for (id, label, tip) in [("itch", "itch.io", "Upload the zip as an HTML5 game."), ("netlify", "Netlify", "Drag the folder onto app.netlify.com/drop."), ("cloudflare", "Cloudflare Pages", "Direct upload of the folder."), ("github", "GitHub Pages", "Adds .nojekyll. Keep threads off: GitHub cannot send custom headers."), ("vercel", "Vercel", "Adds vercel.json."), ("apache", "Apache", "Adds .htaccess."), ("nginx", "nginx", "Adds an example config block.")] { let mut on = o.hosts.iter().any(|h| h == id); if f::toggle(ui, &mut on, label, tip) { if on { o.hosts.push(id.to_string()); } else { o.hosts.retain(|h| h != id); } } ui.add_space(8.0); } });
        f::toggle(ui, &mut o.zip, "Also make a .zip of the whole export", "One file to upload anywhere.");
    });
    folds[3] = true;
    f::slab(ui, "Build", "Exports the game and writes the page, the site and the hosting files", "export", |ui| {
        let building = st.job.is_some();
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!building, |ui| { if theme::primary_button(ui, "export", "Build the web export", "Exports the game for the web and writes the page, site and hosting files").clicked() {
                let _ = save(proj, &o); st.log.clear(); let (tx, rx) = std::sync::mpsc::channel(); st.job = Some(rx); let p = proj.to_path_buf(); let c = ctx.clone();
                std::thread::spawn(move || { let log = |l: String| { let _ = tx.send(l); c.request_repaint(); }; match build_web(&p, &log) { Ok(out) => log(format!("DONE {}", out.display())), Err(e) => log(format!("FAILED {e}")) } });
            } });
            if building { f::chip(ui, "Building...", Tone::Gold); }
            if let Some(out) = st.out.clone() {
                if theme::quiet_button(ui, "Open the folder", "Show the finished export in your file manager").clicked() { let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" }; let _ = std::process::Command::new(program).arg(&out).spawn(); }
                if st.preview.is_none() { if theme::quiet_button(ui, "Test in the browser", "Starts a small local web server for the export and opens it").clicked() { match serve(out.clone(), o.threads) { Ok(p) => { let url = format!("http://127.0.0.1:{}/", p.port); let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" }; let _ = std::process::Command::new(program).arg(&url).spawn(); st.msg = format!("Serving {} at {url}", out.display()); st.preview = Some(p); } Err(e) => st.msg = e } } }
                else if theme::quiet_button(ui, "Stop the test server", "Closes the local test server").clicked() { if let Some(p) = st.preview.take() { p.stop(); } st.msg = "Stopped".into(); }
            }
        });
        if let Some(rx) = &st.job { while let Ok(l) = rx.try_recv() { if let Some(p) = l.strip_prefix("DONE ") { st.out = Some(PathBuf::from(p)); } st.log.push(l); } }
        if st.log.last().is_some_and(|l| l.starts_with("DONE") || l.starts_with("FAILED")) { st.job = None; }
        if !st.msg.is_empty() { f::callout(ui, Tone::Teal, &st.msg); }
        if !st.log.is_empty() { egui::Frame::NONE.fill(theme::INK0).corner_radius(8).inner_margin(egui::Margin::same(8)).show(ui, |ui| { ui.set_width(ui.available_width()); egui::ScrollArea::vertical().id_salt("web_log").max_height(130.0).stick_to_bottom(true).show(ui, |ui| { for l in &st.log { ui.label(RichText::new(l).monospace().size(11.0).color(if l.starts_with("FAILED") { theme::DANGER } else { theme::BONE2 })); } }); }); }
    });
    if o != before { let _ = save(proj, &o); }
    st.folds = Some(folds); st.opts = Some(o);
}

pub(super) fn build_web(project: &Path, log: &(dyn Fn(String) + Sync)) -> Result<PathBuf, String> {
    crate::csharp::check_export(project, "Web", false)?;
    let presets = crate::tabs::projects::core::godot_presets(project);
    let preset = match presets.iter().find(|p| p.platform == "Web") { Some(p) => p.clone(), None => { super::export::add_preset(project, "Web")?; log("Added a Web export preset".into()); crate::tabs::projects::core::godot_presets(project).into_iter().find(|p| p.platform == "Web").ok_or("Could not add a Web preset")? } };
    super::export::build(project, &preset, &serde_json::json!({}), log)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn opts() -> WebOpts { WebOpts { title: "Moth <Garden>".into(), width: 1280, height: 720, links: vec![Link { label: "Discord".into(), url: "discord.gg/x".into() }, Link { label: "Bad".into(), url: "javascript:alert(1)".into() }], features: vec!["Cute".into()], screenshots: vec!["res://art/s 1.png".into()], description: "A game.\nWith <b>tags</b>.".into(), ..Default::default() } }
    #[test] fn the_shell_keeps_godots_placeholders_and_fills_ours() { for fit in ["contain", "fill", "integer", "fixed", "responsive"] { let mut o = opts(); o.fit = fit.into(); let s = shell(&o); for need in ["$GODOT_URL", "$GODOT_CONFIG", "$GODOT_THREADS_ENABLED", "$GODOT_HEAD_INCLUDE"] { assert!(s.contains(need), "{fit} {need}"); } assert!(!s.contains("{{"), "{fit} left a marker"); assert!(s.contains(&format!("\"fit\":\"{fit}\""))); assert!(s.contains("Moth &lt;Garden&gt;")); } }
    #[test] fn the_shell_takes_over_the_canvas_size() { let s = shell(&opts()); assert!(s.contains("GODOT_CONFIG['canvasResizePolicy'] = 0")); assert!(s.contains("function layout()") && s.contains("fullscreenchange") && s.contains("requestFullscreen")); }
    #[test] fn gate_and_orientation_options_reach_the_page() { let mut o = opts(); o.gate = true; o.orientation = "portrait".into(); let s = shell(&o); assert!(s.contains("\"gate\":true") && s.contains("\"orientation\":\"portrait\"") && s.contains("portrait mode")); o.template = "landing".into(); assert!(shell(&o).contains("\"gate\":false")); }
    #[test] fn backgrounds_come_out_as_css() { let mut o = opts(); o.bg_mode = "gradient".into(); assert!(shell(&o).contains("linear-gradient")); o.bg_mode = "image".into(); o.bg_image = "res://art/bg 1.png".into(); assert!(shell(&o).contains("media/bg_1.png")); o.bg = "not a colour".into(); assert!(shell(&o).contains("--bg:#0d0f12")); }
    #[test] fn the_site_is_safe_and_complete() {
        let mut o = opts(); o.template = "landing".into(); let s = site_index(&o, Some(41.7)); assert!(!s.contains("{{"));
        assert!(s.contains("Moth &lt;Garden&gt;") && s.contains("https://discord.gg/x") && s.contains("https://javascript:alert(1)") && !s.contains("href=\"javascript:"));
        assert!(s.contains("media/s_1.png") && s.contains("Downloads about 42 MB") && s.contains("src = 'play.html'") || s.contains("frame.src = 'play.html'")); assert!(s.contains("A game.\nWith &lt;b&gt;tags&lt;/b&gt;."));
        o.template = "framed".into(); let f = site_index(&o, None); assert!(!f.contains("Screenshots") && !f.contains("id=\"about\"") && f.contains("min-height:calc(100vh - 90px)"));
    }
    #[test] fn host_files_follow_the_threads_choice() {
        let mut o = opts(); o.hosts = vec!["netlify".into(), "github".into(), "apache".into(), "nginx".into(), "vercel".into()]; let names: Vec<String> = host_files(&o).into_iter().map(|f| f.0).collect(); for n in ["_headers", ".nojekyll", ".htaccess", "nginx.conf.example", "vercel.json"] { assert!(names.contains(&n.to_string()), "{n}"); }
        assert!(!host_files(&o).iter().any(|f| f.1.contains("Cross-Origin-Opener-Policy"))); o.threads = true; assert!(host_files(&o).iter().filter(|f| f.1.contains("Cross-Origin-Opener-Policy")).count() == 4);
        let v = host_files(&o).into_iter().find(|f| f.0 == "vercel.json").unwrap().1; assert!(serde_json::from_str::<serde_json::Value>(&v).is_ok(), "{v}");
        o.threads = false; let v2 = host_files(&o).into_iter().find(|f| f.0 == "vercel.json").unwrap().1; assert!(serde_json::from_str::<serde_json::Value>(&v2).is_ok(), "{v2}");
    }
    #[test] fn presets_get_the_web_options_only_for_web() {
        let t = "[preset.0]\n\nname=\"Linux\"\nplatform=\"Linux\"\n\n[preset.0.options]\n\nx=1\n\n[preset.1]\n\nname=\"Web\"\nplatform=\"Web\"\n\n[preset.1.options]\n\nhtml/custom_html_shell=\"\"\nvariant/thread_support=true\n";
        let n = set_web_options(t, &option_values(&opts(), true)); assert!(n.contains("html/custom_html_shell=\"res://kiln/web/shell.html\"") && n.contains("html/canvas_resize_policy=0") && n.contains("variant/thread_support=false"));
        assert_eq!(n.matches("variant/thread_support").count(), 1); assert!(n.contains("x=1") && !n.contains("[preset.0.options]\n\nhtml")); assert_eq!(set_web_options(&n, &option_values(&opts(), true)), n);
    }
    #[test] fn intents_pick_sensible_settings() { let mut o = opts(); apply_intent(&mut o, "itch"); assert!(o.zip && o.template == "game" && o.fit == "fill" && o.hosts == vec!["itch".to_string()] && !o.threads); apply_intent(&mut o, "landing"); assert!(!o.zip && o.template == "landing" && !o.hosts.contains(&"itch".to_string())); apply_intent(&mut o, "game"); assert_eq!(o.fit, "contain"); }
    #[test] fn project_defaults_come_from_project_godot_and_settings_persist() {
        let d = std::env::temp_dir().join(format!("kiln-web-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("project.godot"), "config_version=5\n[application]\nconfig/name=\"Moth\"\n[display]\nwindow/size/viewport_width=480\nwindow/size/viewport_height=270\nwindow/handheld/orientation=1\n").unwrap();
        let mut o = load(&d); assert_eq!((o.title.as_str(), o.width, o.height, o.orientation.as_str()), ("Moth", 480, 270, "portrait")); o.accent = "#00ff00".into(); save(&d, &o).unwrap(); assert_eq!(load(&d).accent, "#00ff00"); let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn finish_builds_the_site_hosting_files_and_zip() {
        let d = std::env::temp_dir().join(format!("kiln-webfin-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); let out = d.join("out"); std::fs::create_dir_all(&out).unwrap(); std::fs::create_dir_all(d.join("proj/art")).unwrap();
        std::fs::write(out.join("index.html"), "game").unwrap(); std::fs::write(out.join("index.js"), "x".repeat(2000)).unwrap(); std::fs::write(d.join("proj/art/s 1.png"), "png").unwrap();
        let mut o = opts(); o.template = "landing".into(); o.hosts = vec!["netlify".into()]; o.zip = true; save(&d.join("proj"), &o).unwrap();
        let notes = finish(&d.join("proj"), &out, &|_| {}).unwrap(); assert!(out.join("play.html").is_file() && std::fs::read_to_string(out.join("index.html")).unwrap().contains("play.html") && out.join("media/s_1.png").is_file() && out.join("_headers").is_file() && out.join("README-deploy.txt").is_file());
        let zip = d.join("moth--garden--web.zip"); assert!(zip.is_file() || notes.iter().any(|n| n.starts_with("zip:")), "{notes:?}");
        let z = zip::ZipArchive::new(std::fs::File::open(notes.iter().find_map(|n| n.strip_prefix("zip:")).unwrap()).unwrap()).unwrap(); let names: Vec<String> = z.file_names().filter_map(|n| n.ok().map(|c| c.to_string())).collect(); assert!(names.iter().any(|n| n == "index.html") && names.iter().any(|n| n == "media/s_1.png"), "{names:?}");
        let _ = std::fs::remove_dir_all(&d);
    }
    fn real_project(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kiln-webreal-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(d.join("scenes")).unwrap(); std::fs::create_dir_all(d.join("art")).unwrap();
        std::fs::write(d.join("project.godot"), "config_version=5\n\n[application]\nconfig/name=\"Probe\"\nrun/main_scene=\"res://scenes/main.tscn\"\n\n[display]\nwindow/size/viewport_width=640\nwindow/size/viewport_height=360\n").unwrap();
        std::fs::write(d.join("scenes/main.tscn"), "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node2D\"]\n").unwrap();
        let mut img = image::RgbaImage::new(64, 36); for p in img.pixels_mut() { *p = image::Rgba([200, 120, 40, 255]); } img.save(d.join("art/shot.png")).unwrap(); d
    }
    #[test] #[ignore] fn e2e_web_export_makes_a_page_a_site_and_a_zip() {
        let game = real_project("game"); let mut o = load(&game); o.template = "game".into(); o.title = "Probe game".into(); o.gate = true; save(&game, &o).unwrap();
        let out = build_web(&game, &|l| eprintln!("{l}")).unwrap();
        for f in ["index.html", "index.js", "index.wasm", "index.pck", "README-deploy.txt"] { assert!(out.join(f).is_file(), "missing {f}"); }
        let html = std::fs::read_to_string(out.join("index.html")).unwrap(); assert!(!html.contains("$GODOT_"), "placeholders left"); assert!(html.contains("const KILN = {") && html.contains("\"gate\":true") && html.contains("canvasResizePolicy"), "{}", &html[..400.min(html.len())]);
        assert!(std::fs::read_to_string(game.join("export_presets.cfg")).unwrap().contains("res://kiln/web/shell.html"));
        let pck = std::fs::read(out.join("index.pck")).unwrap(); assert!(!pck.windows(14).any(|w| w == b"web_export.jso") && !pck.windows(10).any(|w| w == b"shell.html"), "editor files leaked into the pack");
        let site = real_project("site"); let mut o = load(&site); apply_intent(&mut o, "landing"); o.title = "Probe site".into(); o.tagline = "A tiny test".into(); o.description = "About the game.".into(); o.features = vec!["One".into(), "Two".into()]; o.screenshots = vec!["res://art/shot.png".into()]; o.links = vec![Link { label: "Itch".into(), url: "https://example.itch.io/probe".into() }]; o.hosts = vec!["netlify".into()]; o.zip = true; save(&site, &o).unwrap();
        let out2 = build_web(&site, &|l| eprintln!("{l}")).unwrap();
        for f in ["index.html", "play.html", "index.wasm", "_headers", "media/shot.png"] { assert!(out2.join(f).is_file(), "missing {f}"); }
        assert!(std::fs::read_to_string(out2.join("index.html")).unwrap().contains("Probe site") && !std::fs::read_to_string(out2.join("play.html")).unwrap().contains("$GODOT_"));
        assert!(out2.parent().unwrap().join("probe-site-web.zip").is_file());
        if let Ok(keep) = std::env::var("KILN_WEB_OUT") { let k = PathBuf::from(keep); let _ = std::fs::remove_dir_all(&k); for (n, src) in [("game", &out), ("site", &out2)] { let dst = k.join(n); std::fs::create_dir_all(&dst).unwrap(); for e in std::fs::read_dir(src).unwrap().flatten() { let p = e.path(); if p.is_file() { std::fs::copy(&p, dst.join(e.file_name())).unwrap(); } } if src.join("media").is_dir() { std::fs::create_dir_all(dst.join("media")).unwrap(); for e in std::fs::read_dir(src.join("media")).unwrap().flatten() { std::fs::copy(e.path(), dst.join("media").join(e.file_name())).unwrap(); } } } }
    }
    #[test] fn the_preview_server_sends_the_right_types_and_headers() {
        use std::io::{Read, Write}; let d = std::env::temp_dir().join(format!("kiln-webserve-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); std::fs::write(d.join("index.html"), "hi").unwrap(); std::fs::write(d.join("a.wasm"), [0u8, 97, 115, 109]).unwrap();
        let s = serve(d.clone(), true).unwrap(); let get = |path: &str| { let mut c = std::net::TcpStream::connect(("127.0.0.1", s.port)).unwrap(); c.write_all(format!("GET {path} HTTP/1.0\r\n\r\n").as_bytes()).unwrap(); let mut r = Vec::new(); c.read_to_end(&mut r).unwrap(); String::from_utf8_lossy(&r).to_lowercase() };
        let root = get("/"); assert!(root.contains("200") && root.contains("text/html") && root.contains("cross-origin-opener-policy: same-origin") && root.ends_with("hi"), "{root}");
        assert!(get("/a.wasm").contains("application/wasm")); assert!(get("/../secret").contains("404")); assert!(get("/nope").contains("404")); s.stop(); let _ = std::fs::remove_dir_all(&d);
    }
}
