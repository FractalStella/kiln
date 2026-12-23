use super::*;
use anyhow::Context as _;
use eframe::egui::{Color32, RichText};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::sync::Arc;

const SHELL: &str = include_str!("../../../../../../godot/export/web/fullscreen.html");
const SITE: &str = include_str!("../../../../../../godot/export/web/landing.html");

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct Link {
    pub label: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct WebOpts {
    pub template: String,
    pub title: String,
    pub tagline: String,
    pub description: String,
    pub lang: String,
    pub width: u32,
    pub height: u32,
    pub fit: String,
    pub sharpness: String,
    pub bg_mode: String,
    pub bg: String,
    pub bg2: String,
    pub bg_image: String,
    pub accent: String,
    pub theme: String,
    pub radius: u32,
    pub loader: String,
    pub logo: String,
    pub loading_text: String,
    pub show_percent: bool,
    pub gate: bool,
    pub gate_text: String,
    pub fullscreen_button: bool,
    pub orientation: String,
    pub orientation_hint: bool,
    pub threads: bool,
    pub pwa: bool,
    pub head: String,
    pub links: Vec<Link>,
    pub features: Vec<String>,
    pub screenshots: Vec<String>,
    pub hosts: Vec<String>,
    pub zip: bool,
    pub precompress: bool,
    pub font: String,
    pub fallback_image: String,
    pub fallback_text: String,
}

impl Default for WebOpts {
    fn default() -> Self {
        WebOpts {
            template: "game".into(),
            title: "My game".into(),
            tagline: String::new(),
            description: String::new(),
            lang: "en".into(),
            width: 1152,
            height: 648,
            fit: "contain".into(),
            sharpness: "auto".into(),
            bg_mode: "color".into(),
            bg: "#0d0f12".into(),
            bg2: "#1c2230".into(),
            bg_image: String::new(),
            accent: "#ff7a2e".into(),
            theme: "dark".into(),
            radius: 14,
            loader: "bar".into(),
            logo: "icon".into(),
            loading_text: "Loading".into(),
            show_percent: true,
            gate: false,
            gate_text: "Play".into(),
            fullscreen_button: true,
            orientation: "any".into(),
            orientation_hint: true,
            threads: false,
            pwa: false,
            head: String::new(),
            links: vec![],
            features: vec![],
            screenshots: vec![],
            hosts: vec![],
            zip: false,
            precompress: true,
            font: String::new(),
            fallback_image: String::new(),
            fallback_text: "This game needs a browser with WebGL 2.".into(),
        }
    }
}

pub(super) const INTENTS: &[(&str, &str, &str)] = &[
    ("game", "A game page", "One page with the game filling the window. The simplest thing to upload anywhere."),
    ("framed", "A page with a frame", "The game in a framed box on a background you choose, with a title and your links."),
    ("landing", "A full website", "Landing page with play button, description, screenshots and links."),
    ("itch", "itch.io", "A zip with the game page at the root, ready for an HTML5 upload."),
    ("embed", "Embed in my own site", "The game page plus a snippet to paste into your own page."),
];

pub(super) fn apply_intent(o: &mut WebOpts, intent: &str) {
    o.template = match intent {
        "framed" => "framed",
        "landing" => "landing",
        "embed" => "embed",
        _ => "game",
    }
    .into();
    o.zip = intent == "itch";
    o.hosts.retain(|h| h != "itch");
    if intent == "itch" {
        o.hosts.push("itch".into());
    }
    o.fit = match intent {
        "itch" | "embed" => "fill",
        "framed" | "landing" => "fill",
        _ => "contain",
    }
    .into();
    o.gate = intent == "landing" && false;
    o.fullscreen_button = true;
    o.threads = false;
    o.pwa = false;
    if intent == "game" {
        o.gate = false;
    }
}

pub(super) struct Info {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub orientation: String,
    pub has_icon: bool,
}

pub(super) fn project_info(project: &Path) -> Info {
    let t = std::fs::read_to_string(project.join(crate::project::godot::GAME_FILE)).unwrap_or_default();
    let num = |k: &str, d: u32| super::refs::ini_get(&t, "display", k).and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(d);
    let name = super::refs::ini_get(&t, "application", "config/name")
        .map(|v| v.trim().trim_matches('"').to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| project.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "My game".into()));
    let orientation = match super::refs::ini_get(&t, "display", "window/handheld/orientation").and_then(|v| v.trim().parse::<u32>().ok()) {
        Some(0) | Some(4) if false => "landscape",
        Some(0) => "landscape",
        Some(1) => "portrait",
        _ => "any",
    }
    .to_string();
    let has_icon = super::refs::ini_get(&t, "application", "config/icon").is_some_and(|v| v.trim().trim_matches('"').len() > 6);
    Info { name, width: num("window/size/viewport_width", 1152), height: num("window/size/viewport_height", 648), orientation, has_icon }
}

pub(super) fn config_path(project: &Path) -> PathBuf {
    project.join("kiln").join("web_export.json")
}

pub(super) fn load(project: &Path) -> WebOpts {
    let info = project_info(project);
    let mut o: WebOpts =
        std::fs::read_to_string(config_path(project)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| WebOpts {
            title: info.name.clone(),
            width: info.width,
            height: info.height,
            orientation: info.orientation.clone(),
            ..Default::default()
        });
    if !info.has_icon && o.logo == "icon" {
        o.logo = "none".into();
    }
    if o.width == 0 {
        o.width = info.width;
    }
    if o.height == 0 {
        o.height = info.height;
    }
    if o.title.trim().is_empty() {
        o.title = info.name;
    }
    o
}

pub(super) fn save(project: &Path, o: &WebOpts) -> anyhow::Result<()> {
    let _ = std::fs::create_dir_all(project.join("kiln"));
    crate::util::files::save_file(config_path(project), serde_json::to_string_pretty(o)? + "\n").map_err(anyhow::Error::from)
}

pub(super) use crate::util::text::xml_attr as esc;
fn js(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()).replace("</", "<\\/")
}
fn safe_url(u: &str) -> String {
    let u = u.trim();
    if u.starts_with("http://") || u.starts_with("https://") || u.starts_with("mailto:") || u.starts_with('#') {
        esc(u)
    } else if u.is_empty() {
        "#".into()
    } else {
        esc(&format!("https://{u}"))
    }
}
pub(super) fn color(c: &str, fallback: &str) -> String {
    let c = c.trim();
    let ok = c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit());
    if ok { c.to_string() } else { fallback.to_string() }
}
fn slug(s: &str) -> String {
    let r: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let t = r.trim_matches('-').to_string();
    if t.is_empty() { "game".into() } else { t }
}
fn media_name(path: &str) -> String {
    let f = path.rsplit(['/', '\\']).next().unwrap_or(path);
    f.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' { c } else { '_' }).collect()
}

fn palette(o: &WebOpts) -> (&'static str, &'static str, &'static str) {
    if o.theme == "light" {
        ("#1b1b1f", "rgba(0,0,0,.05)", "rgba(0,0,0,.12)")
    } else {
        ("#f2efe9", "rgba(255,255,255,.07)", "rgba(255,255,255,.14)")
    }
}

fn bg_css(o: &WebOpts) -> String {
    match o.bg_mode.as_str() {
        "gradient" => format!(
            "background-image:linear-gradient(160deg,{},{});background-attachment:fixed;",
            color(&o.bg, "#0d0f12"),
            color(&o.bg2, "#1c2230")
        ),
        "image" if !o.bg_image.trim().is_empty() => format!(
            "background-image:url('media/{}');background-size:cover;background-position:center;background-attachment:fixed;",
            media_name(&o.bg_image)
        ),
        _ => String::new(),
    }
}

fn site_template(o: &WebOpts) -> bool {
    o.template == "framed" || o.template == "landing"
}

pub(super) fn font_css(o: &WebOpts) -> String {
    if o.font.trim().is_empty() {
        return String::new();
    }
    format!(
        "@font-face{{font-family:KilnPage;src:url(media/{});font-display:swap}}html,body,.btn{{font-family:KilnPage,system-ui,sans-serif}}",
        media_name(&o.font)
    )
}

/// A check before the engine starts: without WebGL 2 the page shows the fallback picture and text instead.
pub(super) fn fallback_head(o: &WebOpts) -> String {
    let picture = if o.fallback_image.trim().is_empty() { String::new() } else { format!("media/{}", media_name(&o.fallback_image)) };
    format!(
        "<script>(function(){{var c=document.createElement('canvas');if(c.getContext&&c.getContext('webgl2'))return;window.KILN_NO_WEBGL2=true;document.addEventListener('DOMContentLoaded',function(){{var d=document.createElement('div');d.id='kiln-fallback';d.style.cssText='position:fixed;inset:0;z-index:99;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:16px;background:inherit;text-align:center;padding:24px';var p={};if(p){{var i=document.createElement('img');i.src=p;i.style.cssText='max-width:90vw;max-height:60vh;border-radius:12px';d.appendChild(i);}}var t=document.createElement('div');t.textContent={};t.style.cssText='font-size:18px;max-width:30em';d.appendChild(t);document.body.appendChild(d);}});}})();</script>",
        js(&picture),
        js(&o.fallback_text)
    )
}

pub(super) fn shell(o: &WebOpts) -> String {
    let (ink, panel, _) = palette(o);
    let site = site_template(o);
    let fit = if site { "fill" } else { o.fit.as_str() };
    let logo_img = match o.logo.as_str() {
        "icon" => "<img class=\"logo\" src=\"index.icon.png\" alt=\"\" onerror=\"this.remove()\">",
        "splash" => "<img class=\"logo\" src=\"$GODOT_SPLASH\" alt=\"\" onerror=\"this.remove()\">",
        _ => "",
    };
    let opts = serde_json::json!({"width": o.width.max(1), "height": o.height.max(1), "fit": fit, "sharpness": o.sharpness, "loader": o.loader, "loading_text": o.loading_text, "show_percent": o.show_percent, "gate": o.gate && !site, "fullscreen_button": o.fullscreen_button && !site, "orientation": o.orientation, "orientation_hint": o.orientation_hint});
    let opts_json = serde_json::to_string(&opts).unwrap_or_default().replace("</", "<\\/");
    let orient_word = match o.orientation.as_str() {
        "portrait" => "portrait",
        _ => "landscape",
    };
    SHELL
        .replace("{{LANG}}", &esc(&o.lang))
        .replace("{{TITLE}}", &esc(&o.title))
        .replace("{{BG}}", &color(&o.bg, "#0d0f12"))
        .replace("{{ACCENT}}", &color(&o.accent, "#ff7a2e"))
        .replace("{{INK}}", ink)
        .replace("{{PANEL}}", panel)
        .replace("{{BG_CSS}}", &bg_css(o))
        .replace("{{OVERFLOW}}", if fit == "responsive" { "auto" } else { "hidden" })
        .replace("{{ALIGN}}", if fit == "responsive" { "flex-start" } else { "center" })
        .replace("{{CSS_EXTRA}}", &font_css(o))
        .replace("{{HEAD}}", &(fallback_head(o) + &o.head))
        .replace("{{LOGO_IMG}}", logo_img)
        .replace("{{GATE_TEXT}}", &esc(&o.gate_text))
        .replace("{{LOADING_TEXT}}", &esc(&o.loading_text))
        .replace("{{ORIENT_WORD}}", orient_word)
        .replace("{{OPTS_JSON}}", &opts_json)
}

pub(super) fn site_index(o: &WebOpts, download_mb: Option<f64>) -> String {
    let (ink, panel, line) = palette(o);
    let landing = o.template == "landing";
    let title = esc(&o.title);
    let nav_links: String = o
        .links
        .iter()
        .filter(|l| !l.label.trim().is_empty())
        .map(|l| format!("<a class=\"link\" href=\"{}\" target=\"_blank\" rel=\"noopener\">{}</a>", safe_url(&l.url), esc(&l.label)))
        .collect::<Vec<_>>()
        .join("\n")
        + if landing && !o.description.trim().is_empty() { "\n<a class=\"link\" href=\"#about\">About</a>" } else { "" };
    let hero = if landing {
        format!(
            "<header class=\"hero wrap\"><h1>{title}</h1>{}<a class=\"btn\" href=\"#player\" data-play>Play now</a></header>",
            if o.tagline.trim().is_empty() { String::new() } else { format!("<p class=\"tag\">{}</p>", esc(&o.tagline)) }
        )
    } else {
        format!(
            "<header class=\"wrap\" style=\"text-align:center;padding:8px 0 22px\"><h1 style=\"margin:0;font-size:clamp(22px,4vw,38px)\">{title}</h1>{}</header>",
            if o.tagline.trim().is_empty() {
                String::new()
            } else {
                format!("<p style=\"margin:6px 0 0;opacity:.75\">{}</p>", esc(&o.tagline))
            }
        )
    };
    let about = if landing && !o.description.trim().is_empty() {
        format!("<section id=\"about\"><h2>About</h2><div class=\"about\">{}</div></section>", esc(&o.description))
    } else {
        String::new()
    };
    let features = if landing && o.features.iter().any(|f| !f.trim().is_empty()) {
        format!(
            "<section><h2>Features</h2><ul class=\"features\">{}</ul></section>",
            o.features.iter().filter(|f| !f.trim().is_empty()).map(|f| format!("<li>{}</li>", esc(f))).collect::<String>()
        )
    } else {
        String::new()
    };
    let shots = if landing && !o.screenshots.is_empty() {
        format!(
            "<section><h2>Screenshots</h2><div class=\"shots\">{}</div></section>",
            o.screenshots
                .iter()
                .filter(|s| !s.trim().is_empty())
                .map(|s| format!("<img src=\"media/{}\" alt=\"Screenshot\" loading=\"lazy\">", esc(&media_name(s))))
                .collect::<String>()
        )
    } else {
        String::new()
    };
    let og = o
        .screenshots
        .first()
        .filter(|s| !s.trim().is_empty())
        .map(|s| format!("<meta property=\"og:image\" content=\"media/{}\">", esc(&media_name(s))))
        .unwrap_or_default();
    let icon = |class: &str| {
        if o.logo == "none" { String::new() } else { format!("<img{class} src=\"index.icon.png\" alt=\"\" onerror=\"this.remove()\">") }
    };
    let layout = if landing {
        String::new()
    } else {
        "main{min-height:calc(100vh - 90px);display:flex;flex-direction:column;justify-content:center}footer{margin-top:24px}".to_string()
    };
    let size_note = download_mb.map(|m| format!("Downloads about {m:.0} MB the first time")).unwrap_or_default();
    let desc_short: String = o.description.chars().take(200).collect::<String>().replace('\n', " ");
    SITE.replace("{{LANG}}", &esc(&o.lang))
        .replace("{{TITLE_JSON}}", &js(&o.title))
        .replace("{{TITLE}}", &title)
        .replace("{{DESC_ATTR}}", &esc(if desc_short.is_empty() { &o.tagline } else { &desc_short }))
        .replace("{{OG_IMAGE}}", &og)
        .replace("{{BG}}", &color(&o.bg, "#0d0f12"))
        .replace("{{ACCENT}}", &color(&o.accent, "#ff7a2e"))
        .replace("{{INK}}", ink)
        .replace("{{PANEL}}", panel)
        .replace("{{LINE}}", line)
        .replace("{{WIDTH}}", &o.width.max(1).to_string())
        .replace("{{HEIGHT}}", &o.height.max(1).to_string())
        .replace("{{BG_CSS}}", &bg_css(o))
        .replace("{{RADIUS}}", &o.radius.min(40).to_string())
        .replace("{{LAYOUT_CSS}}", &layout)
        .replace("{{HEAD}}", &o.head)
        .replace("{{FAVICON}}", if o.logo == "none" { "" } else { "<link rel=\"icon\" href=\"index.icon.png\">" })
        .replace("{{LOGO_NAV}}", &icon(""))
        .replace("{{NAV_LINKS}}", &nav_links)
        .replace("{{HERO}}", &hero)
        .replace("{{COVER_IMG}}", &icon(""))
        .replace("{{PLAY_TEXT}}", &esc(if o.gate_text.trim().is_empty() { "Play" } else { &o.gate_text }))
        .replace("{{SIZE_NOTE}}", &size_note)
        .replace("{{ABOUT}}", &about)
        .replace("{{FEATURES}}", &features)
        .replace("{{SHOTS}}", &shots)
        .replace("{{FOOTER_LEFT}}", &format!("&copy; {title}"))
        .replace(
            "{{FOOTER_LINKS}}",
            &o.links
                .iter()
                .filter(|l| !l.label.trim().is_empty())
                .map(|l| format!("<a href=\"{}\" target=\"_blank\" rel=\"noopener\">{}</a>", safe_url(&l.url), esc(&l.label)))
                .collect::<Vec<_>>()
                .join(" &middot; "),
        )
}

pub(super) fn embed_snippet(o: &WebOpts) -> String {
    format!(
        "<!-- Paste this where the game should appear. Upload every file of the export to the same folder as play/index.html and change the address below. -->\n<div style=\"position:relative;width:100%;max-width:{w}px;aspect-ratio:{w}/{h}\">\n  <iframe src=\"https://YOUR-SITE.example/game/index.html\" title=\"{t}\" style=\"position:absolute;inset:0;width:100%;height:100%;border:0\" allow=\"fullscreen; autoplay; gamepad; keyboard-map\" allowfullscreen loading=\"lazy\"></iframe>\n</div>\n",
        w = o.width.max(1),
        h = o.height.max(1),
        t = esc(&o.title)
    )
}

pub(super) fn host_files(o: &WebOpts) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    let iso = o.threads;
    let hdr = |indent: &str, sep: &str| {
        if iso {
            format!("{indent}Cross-Origin-Opener-Policy{sep} same-origin\n{indent}Cross-Origin-Embedder-Policy{sep} require-corp\n")
        } else {
            String::new()
        }
    };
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
    let mut t =
        format!("{} on the web\n\nUpload the whole folder (every file) to a static host. The entry page is index.html.\n\n", o.title);
    if o.template == "landing" || o.template == "framed" {
        t.push_str(
            "index.html is the website; play.html is the game page that the website shows. Keep both together with the other files.\n\n",
        );
    }
    if o.threads {
        t.push_str("This build uses threads. The host must send Cross-Origin-Opener-Policy: same-origin and Cross-Origin-Embedder-Policy: require-corp (the host files in this folder do it for the hosts you chose). Without them the page shows an error; re-export with threads off if your host cannot send them.\n\n");
    } else {
        t.push_str("This build runs without threads, so it works on any static host and inside iframes without special headers.\n\n");
    }
    for h in &o.hosts {
        t.push_str(match h.as_str() { "itch" => "itch.io: create a project, kind of project HTML, upload the zip, tick 'This file will be played in the browser', set the viewport size to the game size, and enable the fullscreen button.\n", "netlify" => "Netlify: drag the folder onto app.netlify.com/drop. The _headers file is picked up automatically.\n", "cloudflare" => "Cloudflare Pages: upload the folder as a direct upload. The _headers file is picked up automatically.\n", "github" => "GitHub Pages: commit the files to a branch and turn on Pages for it. .nojekyll is included. GitHub cannot send custom headers, so keep threads off.\n", "vercel" => "Vercel: deploy the folder as a static project; vercel.json sets the headers.\n", "apache" => "Apache: upload the folder; .htaccess sets the file types and compression.\n", "nginx" => "nginx: add the lines from nginx.conf.example to your server block.\n", _ => "" });
    }
    t
}

pub(super) fn set_web_options(text: &str, kv: &[(&str, String)]) -> String {
    let mut out = text.to_string();
    let cfg = super::pcfg::parse(text);
    let presets: Vec<String> = cfg
        .items
        .iter()
        .filter(|i| {
            i.name.ends_with("/platform")
                && i.section.starts_with("preset.")
                && !i.section.ends_with(".options")
                && super::pcfg::unquote(&i.value) == "Web"
        })
        .map(|i| i.section.clone())
        .collect();
    for sec in presets {
        for (k, v) in kv {
            out = super::pcfg::set(&out, &format!("{sec}.options/{k}"), v);
        }
    }
    out
}

pub(super) fn option_values(o: &WebOpts, has_icon: bool) -> Vec<(&'static str, String)> {
    let site = site_template(o);
    let isolate_sw = o.threads && !o.hosts.iter().any(|h| matches!(h.as_str(), "netlify" | "cloudflare" | "vercel" | "apache" | "nginx"));
    vec![
        ("html/custom_html_shell", super::pcfg::quote("res://kiln/web/shell.html")),
        ("html/canvas_resize_policy", "0".into()),
        ("html/focus_canvas_on_start", "true".into()),
        ("html/experimental_virtual_keyboard", "true".into()),
        ("html/export_icon", (has_icon && (o.logo == "icon" || o.pwa || site || o.template == "game")).to_string()),
        ("variant/thread_support", o.threads.to_string()),
        ("variant/extensions_support", "false".into()),
        ("progressive_web_app/enabled", (o.pwa && !site).to_string()),
        ("progressive_web_app/ensure_cross_origin_isolation_headers", (isolate_sw || (o.pwa && o.threads)).to_string()),
        (
            "progressive_web_app/orientation",
            match o.orientation.as_str() {
                "landscape" => "1",
                "portrait" => "2",
                _ => "0",
            }
            .into(),
        ),
        (
            "progressive_web_app/background_color",
            format!("Color({})", {
                let c = color(&o.bg, "#0d0f12");
                let n = |i: usize| u8::from_str_radix(&c[i..i + 2], 16).unwrap_or(0) as f32 / 255.0;
                format!("{:.3}, {:.3}, {:.3}, 1", n(1), n(3), n(5))
            }),
        ),
    ]
}

pub(super) fn prepare(project: &Path) -> anyhow::Result<()> {
    let o = load(project);
    let dir = project.join("kiln").join("web");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("shell.html"), shell(&o))?;
    let f = project.join("export_presets.cfg");
    if let Ok(t) = std::fs::read_to_string(&f) {
        let n = set_web_options(&t, &option_values(&o, project_info(project).has_icon));
        if n != t {
            crate::util::files::save_file(&f, n)?;
        }
    }
    Ok(())
}

fn dir_size(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| {
            let p = e.path();
            if p.is_dir() { dir_size(&p) } else { e.metadata().map(|m| m.len()).unwrap_or(0) }
        })
        .sum()
}

pub(super) fn estimated_download(dir: &Path) -> f64 {
    let mut total = 0u64;
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if !p.is_file() {
            continue;
        }
        let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("");
        let size = e.metadata().map(|m| m.len()).unwrap_or(0);
        if matches!(ext, "wasm" | "js" | "html") {
            let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(6));
            if let Ok(b) = std::fs::read(&p) {
                let _ = enc.write_all(&b);
                total += enc.finish().map(|v| v.len() as u64).unwrap_or(size);
            } else {
                total += size;
            }
        } else {
            total += size;
        }
    }
    total as f64 / 1_048_576.0
}

fn zip_dir(dir: &Path, target: &Path) -> anyhow::Result<()> {
    let file = std::fs::File::create(target)?;
    let mut z = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    fn walk(root: &Path, d: &Path, z: &mut zip::ZipWriter<std::fs::File>, o: zip::write::SimpleFileOptions) -> anyhow::Result<()> {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(d)?.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                walk(root, &p, z, o)?;
            } else {
                let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
                z.start_file(rel, o)?;
                z.write_all(&std::fs::read(&p)?)?;
            }
        }
        Ok(())
    }
    walk(dir, dir, &mut z, opts)?;
    z.finish()?;
    Ok(())
}

pub(super) fn finish(project: &Path, out: &Path, log: &(dyn Fn(String) + Sync)) -> anyhow::Result<Vec<String>> {
    let o = load(project);
    let mut notes: Vec<String> = vec![];
    if !out.join("index.html").exists() {
        return Err(anyhow::anyhow!("The export made no index.html"));
    }
    let mut media: Vec<String> = o.screenshots.clone();
    if o.bg_mode == "image" && !o.bg_image.trim().is_empty() {
        media.push(o.bg_image.clone());
    }
    for extra in [&o.font, &o.fallback_image] {
        if !extra.trim().is_empty() {
            media.push(extra.clone());
        }
    }
    if !media.is_empty() {
        let _ = std::fs::create_dir_all(out.join("media"));
        for m in &media {
            let src = project.join(m.trim_start_matches("res://"));
            if src.is_file() {
                let _ = std::fs::copy(&src, out.join("media").join(media_name(m)));
            } else {
                notes.push(format!("Picture not found: {m}"));
            }
        }
    }
    let mb = estimated_download(out);
    if site_template(&o) {
        std::fs::rename(out.join("index.html"), out.join("play.html"))?;
        std::fs::write(out.join("index.html"), site_index(&o, Some(mb)))?;
        log("Wrote the website (index.html) around the game page (play.html)".into());
    }
    if o.template == "embed" {
        std::fs::write(out.join("embed-snippet.html"), embed_snippet(&o))?;
        log("Wrote embed-snippet.html".into());
    }
    for (name, text) in host_files(&o) {
        std::fs::write(out.join(&name), text)?;
        log(format!("Wrote {name}"));
    }
    if o.pwa && site_template(&o) {
        let (sw, manifest) = site_pwa(&o, out);
        std::fs::write(out.join("sw.js"), sw)?;
        std::fs::write(out.join("manifest.webmanifest"), manifest)?;
        let index = std::fs::read_to_string(out.join("index.html")).unwrap_or_default();
        std::fs::write(out.join("index.html"), with_pwa_tags(&index, &cache_version(out)))?;
        log("Wrote sw.js and manifest.webmanifest: the site installs and works offline".into());
    }
    if o.precompress {
        let n = precompress(out)?;
        log(format!("Wrote .gz and .br copies of {n} file(s) for servers that send them"));
    }
    std::fs::write(out.join("README-deploy.txt"), deploy_notes(&o))?;
    if o.zip {
        let target = out.parent().unwrap_or(out).join(format!("{}-web.zip", slug(&o.title)));
        zip_dir(out, &target)?;
        log(format!("Zip for upload: {}", target.display()));
        notes.push(format!("zip:{}", target.display()));
    }
    log(format!("Web export ready: {:.1} MB on disk, about {:.1} MB to download", dir_size(out) as f64 / 1_048_576.0, mb));
    Ok(notes)
}

fn files_under(root: &Path, dir: &Path, out: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            files_under(root, &p, out);
        } else if let Ok(rel) = p.strip_prefix(root) {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

/// A short hash of every file's name, size and change time: a new export gets a new cache name.
pub(super) fn cache_version(out: &Path) -> String {
    let mut names = vec![];
    files_under(out, out, &mut names);
    names.sort();
    let mut text = String::new();
    for n in names.iter().filter(|n| !n.ends_with(".gz") && !n.ends_with(".br") && *n != "sw.js") {
        let meta = std::fs::metadata(out.join(n)).ok();
        let stamp = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        text.push_str(&format!("{n}:{}:{stamp};", meta.map(|m| m.len()).unwrap_or(0)));
    }
    crate::util::text::sha256_hex(text.as_bytes())[..10].to_string()
}

pub(super) fn site_pwa(o: &WebOpts, out: &Path) -> (String, String) {
    let mut names = vec![];
    files_under(out, out, &mut names);
    names.sort();
    let list: Vec<String> = names
        .iter()
        .filter(|n| {
            !n.ends_with(".gz")
                && !n.ends_with(".br")
                && *n != "sw.js"
                && !n.ends_with(".txt")
                && !n.starts_with('_')
                && !n.starts_with('.')
        })
        .map(|n| format!("'./{n}'"))
        .collect();
    let version = cache_version(out);
    let sw = format!(
        "const CACHE = 'kiln-{version}';\nconst FILES = ['./', {}];\nself.addEventListener('install', e => {{ self.skipWaiting(); e.waitUntil(caches.open(CACHE).then(c => c.addAll(FILES))); }});\nself.addEventListener('activate', e => {{ e.waitUntil(caches.keys().then(keys => Promise.all(keys.filter(k => k.startsWith('kiln-') && k !== CACHE).map(k => caches.delete(k)))).then(() => self.clients.claim())); }});\nself.addEventListener('fetch', e => {{ if (e.request.method !== 'GET') return; e.respondWith(caches.match(e.request).then(hit => hit || fetch(e.request))); }});\n",
        list.join(", ")
    );
    let icon = if out.join("index.icon.png").is_file() || out.join("play.icon.png").is_file() {
        let name = if out.join("index.icon.png").is_file() { "index.icon.png" } else { "play.icon.png" };
        format!(",\"icons\":[{{\"src\":\"{name}\",\"sizes\":\"256x256\",\"type\":\"image/png\"}}]")
    } else {
        String::new()
    };
    let manifest = format!(
        "{{\"name\":{},\"short_name\":{},\"start_url\":\"./\",\"display\":\"standalone\",\"background_color\":{},\"theme_color\":{}{icon}}}\n",
        serde_json::to_string(&o.title).unwrap_or_default(),
        serde_json::to_string(&o.title.chars().take(12).collect::<String>()).unwrap_or_default(),
        serde_json::to_string(&color(&o.bg, "#0d0f12")).unwrap_or_default(),
        serde_json::to_string(&color(&o.accent, "#ff7a2e")).unwrap_or_default()
    );
    (sw, manifest)
}

pub(super) fn with_pwa_tags(index: &str, version: &str) -> String {
    let tags = format!(
        "<link rel=\"manifest\" href=\"manifest.webmanifest\"><script>if('serviceWorker' in navigator)navigator.serviceWorker.register('sw.js?v={version}');</script>"
    );
    match index.find("</head>") {
        Some(at) => format!("{}{tags}{}", &index[..at], &index[at..]),
        None => format!("{tags}{index}"),
    }
}

/// Writes name.gz and name.br next to the big text and binary files (wasm, pck, js, html, json, css, svg).
pub(super) fn precompress(out: &Path) -> anyhow::Result<usize> {
    let mut names = vec![];
    files_under(out, out, &mut names);
    let mut made = 0;
    for n in names {
        let ext = n.rsplit('.').next().unwrap_or("").to_lowercase();
        if !matches!(ext.as_str(), "wasm" | "pck" | "js" | "html" | "json" | "css" | "svg") {
            continue;
        }
        let path = out.join(&n);
        let bytes = std::fs::read(&path)?;
        if bytes.len() < 1024 {
            continue;
        }
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        std::io::Write::write_all(&mut gz, &bytes)?;
        std::fs::write(format!("{}.gz", path.display()), gz.finish()?)?;
        let mut br = Vec::new();
        {
            let mut w = brotli::CompressorWriter::new(&mut br, 4096, 9, 22);
            std::io::Write::write_all(&mut w, &bytes)?;
        }
        std::fs::write(format!("{}.br", path.display()), br)?;
        made += 1;
    }
    Ok(made)
}

/// A picture of the page, taken by a headless browser if one is installed (Firefox, Chromium or Chrome).
pub(super) fn page_picture(url: &str, width: u32, height: u32, target: &Path) -> anyhow::Result<()> {
    let size = format!("{width},{height}");
    let tries: [(&str, Vec<String>); 4] = [
        (
            "firefox",
            vec![
                "--headless".into(),
                "--window-size".into(),
                size.clone(),
                "--screenshot".into(),
                target.display().to_string(),
                url.into(),
            ],
        ),
        (
            "chromium",
            vec![
                "--headless".into(),
                format!("--window-size={size}"),
                format!("--screenshot={}", target.display()),
                "--virtual-time-budget=8000".into(),
                url.into(),
            ],
        ),
        (
            "chromium-browser",
            vec![
                "--headless".into(),
                format!("--window-size={size}"),
                format!("--screenshot={}", target.display()),
                "--virtual-time-budget=8000".into(),
                url.into(),
            ],
        ),
        (
            "google-chrome",
            vec![
                "--headless".into(),
                format!("--window-size={size}"),
                format!("--screenshot={}", target.display()),
                "--virtual-time-budget=8000".into(),
                url.into(),
            ],
        ),
    ];
    for (program, args) in tries {
        if crate::quiet_command::quiet_command(program).args(&args).output().is_ok() && target.is_file() {
            return Ok(());
        }
    }
    Err(anyhow::anyhow!("No headless browser found (Firefox, Chromium or Chrome)"))
}

fn mime(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "wasm" => "application/wasm",
        "json" | "map" => "application/json",
        "css" => "text/css",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "ogg" => "audio/ogg",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "txt" => "text/plain; charset=utf-8",
        "webmanifest" => "application/manifest+json",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        _ => "application/octet-stream",
    }
}

pub(crate) struct Preview {
    pub port: u16,
    server: Arc<tiny_http::Server>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Preview {
    pub fn stop(mut self) {
        self.server.unblock();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

pub(super) fn serve(dir: PathBuf, isolate: bool) -> anyhow::Result<Preview> {
    let server = Arc::new(tiny_http::Server::http("127.0.0.1:0").map_err(|e| anyhow::anyhow!("{e}"))?);
    let port = server.server_addr().to_ip().map_or(0, |a| a.port());
    let srv = server.clone();
    let thread = std::thread::spawn(move || {
        for req in srv.incoming_requests() {
            let raw = req.url().split(['?', '#']).next().unwrap_or("/").to_string();
            let rel = raw.trim_start_matches('/');
            let rel = if rel.is_empty() || rel.ends_with('/') { format!("{rel}index.html") } else { rel.to_string() };
            let safe = !rel.split('/').any(|c| c == ".." || c.contains('\\'));
            let path = dir.join(&rel);
            let (code, body, ctype) = if safe && path.is_file() {
                (200u16, std::fs::read(&path).unwrap_or_default(), mime(&path))
            } else {
                (404, b"Not found".to_vec(), "text/plain")
            };
            let mut r = tiny_http::Response::from_data(body).with_status_code(code);
            for (k, v) in [("Content-Type", ctype), ("Cache-Control", "no-store")] {
                if let Ok(h) = tiny_http::Header::from_bytes(k, v) {
                    r = r.with_header(h);
                }
            }
            if isolate {
                for (k, v) in [("Cross-Origin-Opener-Policy", "same-origin"), ("Cross-Origin-Embedder-Policy", "require-corp")] {
                    if let Ok(h) = tiny_http::Header::from_bytes(k, v) {
                        r = r.with_header(h);
                    }
                }
            }
            let _ = req.respond(r);
        }
    });
    Ok(Preview { port, server, thread: Some(thread) })
}

#[derive(Default)]
pub(crate) struct WebUi {
    pub opts: Option<WebOpts>,
    pub root: PathBuf,
    pub msg: String,
    pub log: Vec<String>,
    pub job: Option<std::sync::mpsc::Receiver<String>>,
    pub preview: Option<Preview>,
    pub out: Option<PathBuf>,
    pub new_link: (String, String),
    pub folds: Option<[bool; 4]>,
    pub picture: Option<egui::TextureHandle>,
    pub https: Option<u16>,
    pub picture_job: Option<std::sync::mpsc::Receiver<anyhow::Result<PathBuf>>>,
}

fn text_row(ui: &mut egui::Ui, label: &str, tip: &str, value: &mut String, width: f32, hint: &str) -> bool {
    crate::theme::kit::form_row(ui, label, tip, |ui| {
        ui.add(crate::theme::kit::TextEdit::singleline(value).desired_width(width).hint_text(hint)).changed()
    })
}
fn color_row(ui: &mut egui::Ui, label: &str, tip: &str, value: &mut String) -> bool {
    crate::theme::kit::form_row(ui, label, tip, |ui| {
        let mut c = false;
        let mut rgb = {
            let h = color(value, "#808080");
            let n = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(128);
            [n(1), n(3), n(5)]
        };
        if crate::theme::kit::color_edit_button_srgb(ui, &mut rgb).changed() {
            *value = format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]);
            c = true;
        }
        if ui.add(crate::theme::kit::TextEdit::singleline(value).desired_width(84.0)).changed() {
            c = true;
        }
        c
    })
}
fn choice(ui: &mut egui::Ui, label: &str, tip: &str, value: &mut String, items: &[(&str, &str, &str)]) {
    crate::theme::kit::form_row(ui, label, tip, |ui| {
        crate::theme::segmented_str(ui, value, items);
    });
}

pub(super) fn ui(ui: &mut egui::Ui, st: &mut WebUi, proj: &Path, ctx: &egui::Context) {
    use crate::forge_ui as f;
    use crate::theme::Tone;
    use crate::theme::kit::Tile;
    if st.opts.is_none() || st.root != proj {
        st.opts = Some(load(proj));
        st.root = proj.to_path_buf();
    }
    let mut o = st.opts.clone().unwrap();
    let before = o.clone();
    let site = site_template(&o);
    let mut folds = st.folds.unwrap_or([true, false, false, false]);
    let intent_of = |o: &WebOpts| -> usize {
        match (o.template.as_str(), o.zip) {
            ("game", true) => 3,
            ("game", false) => 0,
            ("framed", _) => 1,
            ("landing", _) => 2,
            _ => 4,
        }
    };
    crate::theme::kit::section_card(
        ui,
        "Web export",
        "Put the game online: a page, a whole website, or an upload for itch.io",
        "globe",
        |ui| {
            let looks: [(&str, Color32, &str); 5] = [
                ("play", theme::ACCENT, "Game fills the window"),
                ("frame", theme::INFO, "Framed on a background"),
                ("globe", theme::DECORATION, "Title, play button, screenshots"),
                ("export", theme::SUCCESS, "A zip ready to upload"),
                ("link", theme::INFO, "Paste into your own page"),
            ];
            let items: Vec<Tile> = INTENTS
                .iter()
                .enumerate()
                .map(|(i, (_, label, hint))| Tile { title: label, about: looks[i].2, icon: looks[i].0, ink: looks[i].1, tip: hint })
                .collect();
            if let Some(i) = crate::theme::kit::tiles(ui, 250.0, &items, Some(intent_of(&o))) {
                apply_intent(&mut o, INTENTS[i].0);
            }
        },
    );
    crate::theme::kit::section_card(ui, "Size and scaling", "How the game fits whatever window it is opened in", "fit", |ui| {
        if site {
            crate::theme::note(ui, Tone::Teal, "On a website the game fills its box and the box scales with the page.");
        } else {
            let fits: [(&str, &str, &str, &str, &str); 5] = [
                (
                    "contain",
                    "Fit the window",
                    "Keeps the game's shape",
                    "fit",
                    "The whole game is always visible and keeps its shape. The page background shows at the sides.",
                ),
                (
                    "fill",
                    "Fill the window",
                    "Every pixel is used",
                    "scale",
                    "Stretches to every pixel. Your game's stretch settings decide how much of the world is shown on wide screens.",
                ),
                ("integer", "Pixel perfect", "Whole-number zoom", "pixels", "Whole-number zoom for sharp pixel art."),
                (
                    "fixed",
                    "Fixed size",
                    "Centred, never bigger",
                    "frame",
                    "Never bigger than the game size, centred. Shrinks on small screens.",
                ),
                (
                    "responsive",
                    "Width of the page",
                    "For scrolling pages",
                    "layers2",
                    "Height follows the width. Use it when the game sits inside a page that scrolls.",
                ),
            ];
            let items: Vec<Tile> = fits.iter().map(|x| Tile { title: x.1, about: x.2, icon: x.3, ink: theme::INFO, tip: x.4 }).collect();
            if let Some(i) = crate::theme::kit::tiles(ui, 230.0, &items, fits.iter().position(|x| x.0 == o.fit)) {
                o.fit = fits[i].0.to_string();
            }
            ui.add_space(4.0);
        }
        crate::theme::kit::form_row(ui, "Game size", "The size your game is designed for. The page keeps this shape.", |ui| {
            let mut w = o.width as i32;
            let mut h = o.height as i32;
            ui.add(crate::theme::kit::DragValue::new(&mut w).range(160..=7680).suffix(" px"));
            ui.label("x");
            ui.add(crate::theme::kit::DragValue::new(&mut h).range(120..=4320).suffix(" px"));
            o.width = w as u32;
            o.height = h as u32;
            if crate::ui::tip::titled(
                crate::theme::btn(ui, "From project"),
                "Read the size from the project",
                "Uses the window size in Project > General.",
            )
            .clicked()
            {
                let i = project_info(proj);
                o.width = i.width;
                o.height = i.height;
            }
        });
        choice(
            ui,
            "Sharpness",
            "How many device pixels the game is drawn with. Balanced draws up to twice the page size; Light is fastest on phones; Full uses every device pixel.",
            &mut o.sharpness,
            &[("auto", "Balanced", "Up to 2x the page size"), ("low", "Light", "1x, fastest"), ("native", "Full", "Every device pixel")],
        );
    });
    if crate::theme::kit::section_card_fold(ui, &mut folds[0], "Look", "Colours, loading screen and logo", "paint3d", |ui| {
        text_row(ui, "Title", "The name on the page and in the browser tab.", &mut o.title, 260.0, "Name of the page"); if site { text_row(ui, "Tagline", "One line under the title.", &mut o.tagline, 340.0, "One line under the title"); }
        choice(ui, "Background", "What shows around the game and behind the loading screen.", &mut o.bg_mode, &[("color", "Colour", "One colour"), ("gradient", "Gradient", "Two colours"), ("image", "Picture", "A picture from your project")]);
        color_row(ui, "Colour", "The background colour.", &mut o.bg); if o.bg_mode == "gradient" { color_row(ui, "Second colour", "The colour the gradient fades to.", &mut o.bg2); } if o.bg_mode == "image" { text_row(ui, "Picture file", "A picture inside your project, such as res://art/background.png.", &mut o.bg_image, 260.0, "res://art/background.png"); }
        color_row(ui, "Accent colour", "Buttons and the loading bar.", &mut o.accent);
        choice(ui, "Text", "Light text on a dark page, or dark text on a light one.", &mut o.theme, &[("dark", "Light on dark", ""), ("light", "Dark on light", "")]);
        choice(ui, "Loading screen", "What the player sees while the game downloads.", &mut o.loader, &[("bar", "Bar", "A progress bar"), ("ring", "Spinner", "A spinning ring"), ("none", "Nothing", "Just the logo")]);
        crate::theme::kit::form_row(ui, "Progress text", "Show the percentage and the megabytes loaded under the bar.", |ui| { f::toggle(ui, &mut o.show_percent, "Show percent and size", "Shows how much has downloaded, so a slow connection does not look frozen."); });
        choice(ui, "Logo", "The picture on the loading and play screens. Needs a project icon.", &mut o.logo, &[("icon", "Project icon", ""), ("splash", "Boot splash", ""), ("none", "None", "")]);
        text_row(ui, "Loading text", "The line shown while loading.", &mut o.loading_text, 200.0, "Loading");
        if !site { crate::theme::kit::form_row(ui, "Play button", "Ask the player to press Play before anything downloads. Needed for sound on some browsers and saves data until the player is ready.", |ui| { f::toggle(ui, &mut o.gate, "Ask the player to press Play first", "Saves data and makes sure sound can start."); if o.gate { ui.add(crate::theme::kit::TextEdit::singleline(&mut o.gate_text).desired_width(120.0)); } }); }
        else { text_row(ui, "Play button text", "The words on the Play button.", &mut o.gate_text, 160.0, "Play"); }
    }).is_some() {}
    if o.template == "landing" {
        crate::theme::kit::section_card(ui, "Website content", "What the landing page says", "text", |ui| {
            ui.label(RichText::new("About").size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
            ui.add(crate::theme::kit::TextEdit::multiline(&mut o.description).desired_rows(3).desired_width(f32::INFINITY));
            ui.label(RichText::new("Features (one per line)").size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
            let mut feats = o.features.join("\n");
            if ui.add(crate::theme::kit::TextEdit::multiline(&mut feats).desired_rows(3).desired_width(f32::INFINITY)).changed() {
                o.features = feats.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
            }
            ui.label(
                RichText::new("Screenshots (project picture paths, one per line)")
                    .size(crate::theme::text::BODY)
                    .color(theme::TEXT_SECONDARY),
            );
            let mut shots = o.screenshots.join("\n");
            if ui
                .add(
                    crate::theme::kit::TextEdit::multiline(&mut shots)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY)
                        .hint_text("res://art/shot1.png"),
                )
                .changed()
            {
                o.screenshots = shots.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
            }
        });
    }
    if site {
        crate::theme::kit::section_card(ui, "Links", "Shown in the page header and footer", "link", |ui| {
            let mut del: Option<usize> = None;
            for (i, l) in o.links.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut l.label).desired_width(110.0));
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut l.url).desired_width(260.0));
                    if crate::ui::tip::titled(theme::sbtn(ui, "Remove"), "Remove this link", "").clicked() {
                        del = Some(i);
                    }
                });
            }
            if let Some(i) = del {
                o.links.remove(i);
            }
            ui.horizontal(|ui| {
                ui.add(crate::theme::kit::TextEdit::singleline(&mut st.new_link.0).hint_text("Label").desired_width(110.0));
                ui.add(crate::theme::kit::TextEdit::singleline(&mut st.new_link.1).hint_text("https://...").desired_width(260.0));
                if crate::ui::tip::titled(
                    crate::theme::btn(ui, "+ Link"),
                    "Add a link",
                    "Itch page, Discord, press kit, anything with an address.",
                )
                .clicked()
                    && !st.new_link.0.trim().is_empty()
                {
                    o.links.push(Link { label: st.new_link.0.trim().into(), url: st.new_link.1.trim().into() });
                    st.new_link = Default::default();
                }
            });
        });
    }
    crate::theme::kit::section_card_fold(ui, &mut folds[1], "Behaviour", "Fullscreen, phones, threads, installable app", "setup", |ui| {
        if !site {
            f::toggle(
                ui,
                &mut o.fullscreen_button,
                "Fullscreen button",
                "A small button in the corner that makes the game fill the screen.",
            );
        }
        choice(
            ui,
            "Phones",
            "Which way up the game is meant to be played. A hint asks the player to turn the device.",
            &mut o.orientation,
            &[("any", "Any way up", ""), ("landscape", "Landscape", ""), ("portrait", "Portrait", "")],
        );
        if o.orientation != "any" {
            f::toggle(ui, &mut o.orientation_hint, "Ask to turn the device", "Shows a message on phones held the wrong way.");
        }
        f::toggle(
            ui,
            &mut o.threads,
            "Use threads",
            "Faster for heavy games, but the page must be served with special headers that most free hosts cannot send. Leave off unless you know yours can.",
        );
        if o.threads {
            crate::theme::note(
                ui,
                Tone::Gold,
                "Most hosts cannot send the headers threads need. The hosting files below add them where possible.",
            );
        }
        if !site {
            f::toggle(ui, &mut o.pwa, "Installable app", "Lets players add the game to their home screen; it also works offline.");
            f::toggle(
                ui,
                &mut o.precompress,
                "Compressed copies (.gz, .br)",
                "Smaller downloads on servers that send precompressed files (nginx gzip_static/brotli_static, Netlify, Cloudflare)",
            );
            text_row(
                ui,
                "Page font",
                "A .ttf/.otf/.woff2 file in your project for the page's own text (loading screen, website)",
                &mut o.font,
                220.0,
                "res://fonts/page.woff2",
            );
            text_row(
                ui,
                "No-WebGL picture",
                "Shown with the message below on browsers without WebGL 2",
                &mut o.fallback_image,
                220.0,
                "res://art/trailer.png",
            );
            text_row(ui, "No-WebGL message", "", &mut o.fallback_text, 260.0, "");
        }
        ui.label(
            RichText::new("Extra code for the page head (analytics, fonts)").size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY),
        );
        ui.add(crate::theme::kit::TextEdit::multiline(&mut o.head).desired_rows(2).desired_width(f32::INFINITY).code_editor());
    });
    crate::theme::kit::section_card_fold(ui, &mut folds[2], "Hosting files", "The small config file each host needs", "export", |ui| {
        ui.horizontal_wrapped(|ui| {
            for (id, label, tip) in [
                ("itch", "itch.io", "Upload the zip as an HTML5 game."),
                ("netlify", "Netlify", "Drag the folder onto app.netlify.com/drop."),
                ("cloudflare", "Cloudflare Pages", "Direct upload of the folder."),
                ("github", "GitHub Pages", "Adds .nojekyll. Keep threads off: GitHub cannot send custom headers."),
                ("vercel", "Vercel", "Adds vercel.json."),
                ("apache", "Apache", "Adds .htaccess."),
                ("nginx", "nginx", "Adds an example config block."),
            ] {
                let mut on = o.hosts.iter().any(|h| h == id);
                if f::toggle(ui, &mut on, label, tip) {
                    if on {
                        o.hosts.push(id.to_string());
                    } else {
                        o.hosts.retain(|h| h != id);
                    }
                }
                ui.add_space(8.0);
            }
        });
        f::toggle(ui, &mut o.zip, "Also make a .zip of the whole export", "One file to upload anywhere.");
    });
    folds[3] = true;
    crate::theme::kit::section_card(ui, "Build", "Exports the game and writes the page, the site and the hosting files", "export", |ui| {
        let building = st.job.is_some();
        ui.horizontal(|ui| {
            crate::theme::enabled_group(ui, !building, "A build is running", |ui| {
                if theme::primary_button(
                    ui,
                    "export",
                    "Build the web export",
                    "Exports the game for the web and writes the page, site and hosting files",
                )
                .clicked()
                {
                    let _ = save(proj, &o);
                    st.log.clear();
                    let (tx, rx) = std::sync::mpsc::channel();
                    st.job = Some(rx);
                    let p = proj.to_path_buf();
                    let c = ctx.clone();
                    std::thread::spawn(move || {
                        let _working = crate::modules::working("Building the web export");
                        let log = |l: String| {
                            let _ = tx.send(l);
                            c.request_repaint();
                        };
                        match build_web(&p, &log) {
                            Ok(out) => log(format!("DONE {}", out.display())),
                            Err(e) => log(format!("FAILED {e}")),
                        }
                    });
                }
            });
            if building {
                crate::theme::kit::chip(ui, "Building...", Tone::Gold);
            }
            if let Some(out) = st.out.clone() {
                if theme::quiet_button(ui, "Open the folder", "Show the finished export in your file manager").clicked() {
                    let program = if cfg!(windows) {
                        "explorer"
                    } else if cfg!(target_os = "macos") {
                        "open"
                    } else {
                        "xdg-open"
                    };
                    let _ = crate::quiet_command::quiet_command(program).arg(&out).spawn();
                }
                if st.preview.is_none() {
                    if theme::quiet_button(ui, "Test in the browser", "Starts a small local web server for the export and opens it")
                        .clicked()
                    {
                        match serve(out.clone(), o.threads) {
                            Ok(p) => {
                                let url = format!("http://127.0.0.1:{}/", p.port);
                                let program = if cfg!(windows) {
                                    "explorer"
                                } else if cfg!(target_os = "macos") {
                                    "open"
                                } else {
                                    "xdg-open"
                                };
                                let _ = crate::quiet_command::quiet_command(program).arg(&url).spawn();
                                st.msg = format!("Serving {} at {url}", out.display());
                                st.preview = Some(p);
                            }
                            Err(e) => st.msg = format!("{e:#}"),
                        }
                    }
                } else if st.picture_job.is_none()
                    && theme::quiet_button(ui, "Preview here", "Takes a picture of the page with a headless browser and shows it in Kiln")
                        .clicked()
                {
                    if let Some(p) = &st.preview {
                        let url = format!("http://127.0.0.1:{}/", p.port);
                        let target = std::env::temp_dir().join(format!("kiln-web-preview-{}.png", std::process::id()));
                        let _ = std::fs::remove_file(&target);
                        let (w, h) = (o.width.max(320), o.height.max(240));
                        let (tx, rx) = std::sync::mpsc::channel();
                        std::thread::spawn(move || {
                            let _ = tx.send(page_picture(&url, w, h, &target).map(|_| target));
                        });
                        st.picture_job = Some(rx);
                    }
                }
                if let (Some(p), None) = (&st.preview, st.https) {
                    if theme::quiet_button(ui, "Also over HTTPS", "For phones on the same network: installable apps, threads and the camera need HTTPS. Uses a self-signed certificate (the phone asks you to trust it once)").clicked() {
                        let dir = crate::shell::data_dir(false).unwrap_or_else(std::env::temp_dir).join("web-test");
                        st.msg = match super::web_https::self_signed(&dir).and_then(|(c, k)| super::web_https::https_front(&c, &k, "0.0.0.0:0", p.port)) {
                            Ok(port) => {
                                st.https = Some(port);
                                format!("HTTPS on port {port}: open https://<this computer's address>:{port}/ on the phone")
                            }
                            Err(e) => e,
                        };
                    }
                }
                if st.preview.is_some() && theme::quiet_button(ui, "Stop the test server", "Closes the local test server").clicked() {
                    if let Some(p) = st.preview.take() {
                        p.stop();
                    }
                    st.https = None;
                    st.msg = "Stopped".into();
                }
            }
        });
        if let Some(Ok(result)) = st.picture_job.as_ref().map(|rx| rx.try_recv()) {
            st.picture_job = None;
            match result.and_then(|path| crate::imgfmt::open(&path).map_err(anyhow::Error::from)) {
                Ok(img) => {
                    let rgba = img.to_rgba8();
                    let image = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw());
                    st.picture = Some(ctx.load_texture("web_preview", image, egui::TextureOptions::LINEAR));
                }
                Err(e) => st.msg = format!("{e:#}"),
            }
        }
        if let Some(tex) = &st.picture {
            let size = tex.size_vec2();
            let scale = (ui.available_width() / size.x).min(1.0);
            ui.image((tex.id(), size * scale));
        }
        if let Some(rx) = &st.job {
            while let Ok(l) = rx.try_recv() {
                if let Some(p) = l.strip_prefix("DONE ") {
                    st.out = Some(PathBuf::from(p));
                }
                st.log.push(l);
            }
        }
        if st.log.last().is_some_and(|l| l.starts_with("DONE") || l.starts_with("FAILED")) {
            st.job = None;
        }
        if !st.msg.is_empty() {
            crate::theme::note(ui, Tone::Teal, &st.msg);
        }
        if !st.log.is_empty() {
            egui::Frame::NONE.fill(theme::BACKGROUND).corner_radius(8).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical().id_salt("web_log").max_height(130.0).stick_to_bottom(true).show(ui, |ui| {
                    for l in &st.log {
                        ui.label(RichText::new(l).monospace().size(crate::theme::text::SMALL).color(if l.starts_with("FAILED") {
                            theme::DANGER
                        } else {
                            theme::TEXT_SECONDARY
                        }));
                    }
                });
            });
        }
    });
    if o != before {
        let _ = save(proj, &o);
    }
    st.folds = Some(folds);
    st.opts = Some(o);
}

pub(super) fn build_web(project: &Path, log: &(dyn Fn(String) + Sync)) -> anyhow::Result<PathBuf> {
    crate::csharp::check_export(project, "Web", false)?;
    let presets = crate::modules::git::tabs::projects::core::godot_presets(project);
    let preset = match presets.iter().find(|p| p.platform == "Web") {
        Some(p) => p.clone(),
        None => {
            super::export::add_preset(project, "Web")?;
            log("Added a Web export preset".into());
            crate::modules::git::tabs::projects::core::godot_presets(project)
                .into_iter()
                .find(|p| p.platform == "Web")
                .context("Could not add a Web preset")?
        }
    };
    super::export::build(project, &preset, &serde_json::json!({}), log)
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/project/web/tests.rs"]
mod tests;
