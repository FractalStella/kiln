use crate::{
    modules::{Level, Tab, TabCtx, mailbox, notify},
    theme,
    util::time::{civil, days},
};
use eframe::egui::{self, Color32, Rect, Stroke, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, OnceLock, mpsc},
};
mod browse;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Jam {
    id: u32,
    url: String,
    title: String,
    host: String,
    banner: u32,
    start: i64,
    end: i64,
    voting: i64,
    joined: u32,
    theme: String,
    theme_optional: bool,
    nsfw: u8,
    nsfw_hint: String,
    guessed: bool,
    priority: u8,
    status: u8,
    game: String,
    game_url: String,
    submitted: i64,
    result: String,
    team: String,
    engine: String,
    rules: String,
    notes: String,
    checks: Vec<(bool, String)>,
    fetched: i64,
}
impl Default for Jam {
    fn default() -> Self {
        Jam {
            id: 0,
            url: String::new(),
            title: "New jam".into(),
            host: String::new(),
            banner: 0,
            start: 0,
            end: 0,
            voting: 0,
            joined: 0,
            theme: String::new(),
            theme_optional: false,
            nsfw: 0,
            nsfw_hint: String::new(),
            guessed: false,
            priority: 2,
            status: 0,
            game: String::new(),
            game_url: String::new(),
            submitted: 0,
            result: String::new(),
            team: String::new(),
            engine: String::new(),
            rules: String::new(),
            notes: String::new(),
            checks: CHECKS.iter().map(|c| (false, c.to_string())).collect(),
            fetched: 0,
        }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
struct Doc {
    jams: Vec<Jam>,
    next: u32,
}

const STATUS: [&str; 7] = ["Interested", "Joined", "Working", "Submitted", "Rating", "Finished", "Dropped"];
// Interested, Joined, Working, Submitted, Rating, Finished, Dropped.
const STATUS_COL: [Color32; 7] = [
    crate::theme::TEXT_MUTED,
    crate::theme::GROUP_6,
    crate::theme::GROUP_2,
    crate::theme::GROUP_4,
    crate::theme::GROUP_7,
    crate::theme::GROUP_5,
    crate::theme::SEPARATOR,
];
const PRIORITY: [&str; 5] = ["None", "Low", "Medium", "High", "Top"];
const NSFW: [&str; 4] = ["Unknown", "Allowed", "Allowed if tagged", "Not allowed"];
const CHECKS: [&str; 8] = [
    "Join the jam on itch.io",
    "Read the rules",
    "Playable build",
    "Upload the build to itch.io",
    "Cover image and screenshots",
    "Page text and controls",
    "Content tagged correctly",
    "Submit to the jam",
];
#[derive(Clone, Copy, PartialEq)]
enum Show {
    Active,
    Upcoming,
    Past,
    All,
}

struct Img {
    png: Arc<Vec<u8>>,
    rgba: Arc<Vec<u8>>,
    w: u32,
    h: u32,
    tex: Option<egui::TextureHandle>,
}
#[derive(Default, Debug)]
struct Page {
    title: String,
    host: String,
    start: i64,
    end: i64,
    voting: i64,
    joined: u32,
    rules: String,
    theme: Option<String>,
    theme_optional: bool,
    nsfw: Option<(u8, String)>,
    banner: Option<(u32, u32, Vec<u8>, Vec<u8>)>,
}

pub struct Jams {
    page: u8,
    browse: browse::Browse,
    doc: Doc,
    seen: Doc,
    dirty_at: Option<std::time::Instant>,
    sel: Option<u32>,
    link: String,
    show: Show,
    sort: u8,
    imgs: HashMap<u32, Img>,
    busy: Vec<(u32, mpsc::Receiver<anyhow::Result<Page>>)>,
    adding: Option<(String, mpsc::Receiver<anyhow::Result<Page>>)>,
    buf: [String; 4],
    buf_for: Option<u32>,
    new_check: String,
    confirm: bool,
    todo: Vec<&'static str>,
}
pub fn new() -> Box<dyn Tab> {
    let mut j = Jams::fresh();
    j.load();
    Box::new(j)
}
fn store() -> Option<std::path::PathBuf> {
    crate::shell::data_dir(cfg!(test) || crate::dev_env("KILN_INPUT").is_ok() || crate::dev_env("KILN_SCENARIO").is_ok())
        .map(|d| d.join("jams"))
}

use crate::util::time::unix_now as now;
fn offset() -> i64 {
    static O: OnceLock<i64> = OnceLock::new();
    *O.get_or_init(|| {
        #[cfg(unix)]
        {
            if let Some(s) = crate::quiet_command::quiet_command("date")
                .arg("+%z")
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .filter(|s| s.len() == 5)
            {
                let sign = if s.starts_with('-') { -1 } else { 1 };
                let h: i64 = s[1..3].parse().unwrap_or(0);
                let m: i64 = s[3..5].parse().unwrap_or(0);
                return sign * (h * 3600 + m * 60);
            }
        }
        0
    })
}
fn parse_dt(s: &str) -> Option<i64> {
    let s = s.trim();
    let d = days(s.get(0..10)?)?;
    let rest = s.get(10..).unwrap_or("").trim().trim_start_matches('T');
    if rest.is_empty() {
        return Some(d * 86400);
    }
    let mut hms = rest.trim_end_matches('Z').split(':').map(|x| x.trim().parse::<i64>());
    let h = hms.next().map_or(Some(0), |x| x.ok())?;
    let m = hms.next().map_or(Some(0), |x| x.ok())?;
    let sec = hms.next().map_or(Some(0), |x| x.ok())?;
    if h > 23 || m > 59 || sec > 60 {
        return None;
    }
    Some(d * 86400 + h * 3600 + m * 60 + sec)
}
fn local_text(t: i64) -> String {
    if t == 0 {
        return String::new();
    }
    let l = t + offset();
    let (y, m, d) = civil(l.div_euclid(86400));
    let s = l.rem_euclid(86400);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", s / 3600, s / 60 % 60)
}
fn from_local(s: &str) -> Option<i64> {
    if s.trim().is_empty() {
        return Some(0);
    }
    parse_dt(s).map(|t| t - offset())
}
fn nice(t: i64) -> String {
    if t == 0 {
        return "not set".into();
    }
    let l = t + offset();
    let d = l.div_euclid(86400);
    let (y, m, dd) = civil(d);
    let s = l.rem_euclid(86400);
    let wd = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][(d + 3).rem_euclid(7) as usize];
    let mo = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(m as usize).clamp(1, 12) - 1];
    let (cy, _, _) = civil((now() + offset()).div_euclid(86400));
    if y == cy {
        format!("{wd} {dd} {mo}, {:02}:{:02}", s / 3600, s / 60 % 60)
    } else {
        format!("{wd} {dd} {mo} {y}, {:02}:{:02}", s / 3600, s / 60 % 60)
    }
}
fn span(s: i64) -> String {
    let s = s.max(0);
    let (d, h, m) = (s / 86400, s / 3600 % 24, s / 60 % 60);
    if d > 0 {
        format!("{d}d {h}h")
    } else if h > 0 {
        format!("{h}h {m}m")
    } else {
        format!("{m}m")
    }
}
fn phase(j: &Jam, t: i64) -> (String, Color32, u8) {
    if j.start > 0 && t < j.start {
        return (format!("Starts in {}", span(j.start - t)), theme::TEXT_SECONDARY, 0);
    }
    if j.end > 0 && t < j.end {
        let left = j.end - t;
        let done = j.submitted > 0 || j.status >= 3;
        return (
            if done { format!("Submitted · {} left", span(left)) } else { format!("{} left to submit", span(left)) },
            if done {
                theme::SUCCESS
            } else if left < 86400 {
                theme::DANGER
            } else if left < 3 * 86400 {
                theme::ACCENT
            } else {
                theme::DECORATION
            },
            if done {
                0
            } else if left < 86400 {
                3
            } else if left < 3 * 86400 {
                2
            } else {
                1
            },
        );
    }
    if j.voting > 0 && t < j.voting {
        return (format!("Voting · {} left", span(j.voting - t)), crate::theme::GROUP_7, 0);
    }
    if j.end == 0 {
        return ("No dates yet".into(), theme::TEXT_MUTED, 0);
    }
    ("Ended".into(), theme::TEXT_MUTED, 0)
}
fn running(j: &Jam, t: i64) -> bool {
    j.end > 0 && t < j.end && (j.start == 0 || t >= j.start)
}
fn past(j: &Jam, t: i64) -> bool {
    let last = j.voting.max(j.end);
    last > 0 && t >= last || j.status >= 5
}
fn hue(id: u32) -> Color32 {
    crate::theme::GROUPS[(id as usize).wrapping_sub(1) % crate::theme::GROUPS.len()]
}
fn elide(ui: &egui::Ui, t: &str, font: &egui::FontId, w: f32) -> String {
    let fits = |s: &str| ui.painter().layout_no_wrap(s.to_string(), font.clone(), crate::theme::TEXT).size().x <= w;
    if fits(t) {
        return t.to_string();
    }
    let cs: Vec<char> = t.chars().collect();
    let (mut lo, mut hi) = (0, cs.len());
    while lo < hi {
        let m = (lo + hi + 1) / 2;
        if fits(&(cs[..m].iter().collect::<String>() + "…")) {
            lo = m;
        } else {
            hi = m - 1;
        }
    }
    cs[..lo].iter().collect::<String>().trim_end().to_string() + "…"
}
fn pill(ui: &mut egui::Ui, text: &str, c: Color32, tip: &str) {
    let font = egui::FontId::proportional(crate::theme::text::SMALL);
    let t = elide(ui, text, &font, ui.max_rect().width() - 16.0);
    let g = ui.painter().layout_no_wrap(t.clone(), font, c);
    let (r, resp) = ui.allocate_exact_size(g.size() + vec2(14.0, 6.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 9.0, c.gamma_multiply(0.18));
    ui.painter().galley(r.min + vec2(7.0, 3.0), g, c);
    let tip = if t != text { format!("{text}\n{tip}") } else { tip.to_string() };
    resp.on_hover_text(tip);
}
fn focus(jams: &[Jam], t: i64) -> Option<&Jam> {
    jams.iter().filter(|j| running(j, t) && j.submitted == 0 && j.status < 3).max_by_key(|j| (j.priority, -j.end))
}

fn jam_url(s: &str) -> Option<String> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let slug = match s.find("/jam/") {
        Some(k) => &s[k + 5..],
        None if !s.contains('/') && !s.contains('.') => s,
        None => return None,
    };
    let slug: String = slug.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    if slug.is_empty() {
        return None;
    }
    Some(format!("https://itch.io/jam/{slug}"))
}
fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let i = s.find(a)? + a.len();
    let j = s[i..].find(b)? + i;
    Some(&s[i..j])
}
fn meta(html: &str, prop: &str) -> Option<String> {
    for tag in html.split("<meta").skip(1) {
        let tag = &tag[..tag.find('>').unwrap_or(tag.len())];
        if tag.contains(&format!("\"{prop}\"")) {
            return between(tag, "content=\"", "\"").map(unescape);
        }
    }
    None
}
fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}
fn text_of(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(k) = rest.find('<') {
        out.push_str(&rest[..k]);
        let Some(e) = rest[k..].find('>') else { break };
        let tag = rest[k + 1..k + e].to_lowercase();
        if ["br", "/p", "/li", "/h1", "/h2", "/h3", "/h4", "/div", "hr", "/tr"]
            .iter()
            .any(|t| tag == *t || tag.starts_with(&format!("{t} ")) || tag.starts_with(&format!("{t}/")))
        {
            out.push('\n');
        }
        if tag.starts_with("li") {
            out.push_str("• ");
        }
        rest = &rest[k + e + 1..];
    }
    out.push_str(rest);
    let t = unescape(&out);
    let mut lines: Vec<&str> = t.lines().map(|l| l.trim()).collect();
    lines.dedup_by(|a, b| a.is_empty() && b.is_empty());
    lines.join("\n").trim().to_string()
}
fn guess_theme(text: &str) -> Option<String> {
    for line in text.lines() {
        let l = line.to_lowercase();
        let Some(k) = l.find("theme") else { continue };
        let after = line[k + 5..].replacen("(optional)", "", 1).replacen("(Optional)", "", 1);
        let after = after.trim_start_matches(|c: char| c == 's' || c == ' ');
        let v = if let Some(r) = after.strip_prefix(':') {
            r
        } else if after.to_lowercase().starts_with("is ") {
            &after[3..]
        } else {
            continue;
        };
        let v = v.trim().trim_matches(|c: char| c == '"' || c == '“' || c == '”' || c == '*' || c == '.' || c == '!').trim();
        let lv = v.to_lowercase();
        if v.is_empty()
            || v.len() > 60
            || ["announced", "reveal", "tba", "secret", "will be", "optional", "?", "decided", "vote"].iter().any(|x| lv.contains(x))
        {
            continue;
        }
        return Some(v.to_string());
    }
    None
}
fn optional_theme(text: &str) -> bool {
    let l = text.to_lowercase();
    [
        "optional theme",
        "theme is optional",
        "theme (optional)",
        "theme: optional",
        "themes are optional",
        "theme is not mandatory",
        "theme isn't mandatory",
        "theme is not required",
        "theme isn't required",
        "don't have to follow the theme",
        "don't need to follow the theme",
        "do not have to follow the theme",
        "following the theme is optional",
    ]
    .iter()
    .any(|p| l.contains(p))
}
fn guess_nsfw(text: &str) -> Option<(u8, String)> {
    let low = text.to_lowercase();
    let sentence = |k: usize| -> String {
        let a = low[..k].rfind(['.', '\n', '!']).map_or(0, |x| x + 1);
        let b = low[k..].find(['.', '\n', '!']).map_or(low.len(), |x| k + x + 1);
        text.get(a..b).unwrap_or("").trim().chars().take(240).collect()
    };
    let no = [
        "no nsfw",
        "nsfw is not allowed",
        "nsfw content is not allowed",
        "nsfw games are not allowed",
        "nsfw is prohibited",
        "nsfw content will",
        "nsfw games will be",
        "not allowed: nsfw",
        "no adult",
        "no 18+",
        "no sexual",
        "no explicit",
        "sfw only",
        "keep it sfw",
        "keep it family",
        "family friendly",
        "family-friendly",
        "no pornographic",
        "no porn",
    ];
    let tagged = [
        "nsfw tag",
        "tagged as nsfw",
        "tag it as nsfw",
        "tag your game as nsfw",
        "mark it as nsfw",
        "marked as nsfw",
        "nsfw content must be",
        "must be tagged",
        "content warning",
    ];
    let yes = [
        "nsfw is allowed",
        "nsfw allowed",
        "nsfw games are allowed",
        "nsfw content is allowed",
        "nsfw is welcome",
        "nsfw welcome",
        "nsfw is fine",
        "nsfw is ok",
        "18+ allowed",
        "18+ games",
        "adult content is allowed",
        "adult games",
        "adult jam",
        "nsfw jam",
        "lewd",
        "hentai",
        "erotic",
        "smut",
        "porn jam",
    ];
    for (list, v) in [(&no[..], 3u8), (&tagged[..], 2), (&yes[..], 1)] {
        if let Some(k) = list.iter().filter_map(|p| low.find(p)).min() {
            return Some((v, sentence(k)));
        }
    }
    ["nsfw", "18+", "adult content", "mature content"].iter().filter_map(|p| low.find(p)).min().map(|k| (0, sentence(k)))
}
fn parse_page(html: &str) -> Page {
    let dates = between(html, "I.ViewJam(", "</script>").unwrap_or("");
    let field = |n: &str| between(dates, &format!("\"{n}\":\""), "\"").and_then(parse_dt).unwrap_or(0);
    let title = meta(html, "og:title")
        .or_else(|| between(html, "<title>", "<").map(|t| unescape(t.trim_end_matches(" - itch.io"))))
        .unwrap_or_default();
    let host = between(html, "class=\"jam_host_header\">", "</div>")
        .map(|h| text_of(h).trim_start_matches("Hosted by").trim().split(" · ").next().unwrap_or("").trim().to_string())
        .unwrap_or_default();
    let joined = html
        .split("<div class=\"stat_value\">")
        .skip(1)
        .find(|s| s.contains("stat_label\">Joined"))
        .and_then(|s| s.split('<').next())
        .map(|v| v.replace(',', ""))
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0);
    let body = html
        .find("class=\"jam_content")
        .map(|k| {
            let s = &html[k..];
            let s = &s[s.find('>').map_or(0, |x| x + 1)..];
            let end = ["class=\"jam_host_header", "<footer", "id=\"view_jam_footer", "class=\"jam_sidebar"]
                .iter()
                .filter_map(|m| s.find(m))
                .min()
                .unwrap_or(s.len());
            text_of(&s[..end])
        })
        .or_else(|| meta(html, "og:description"))
        .unwrap_or_default();
    let rules: String = body.chars().take(12000).collect();
    Page {
        title,
        host,
        start: field("start_date"),
        end: field("end_date"),
        voting: field("voting_end_date"),
        joined,
        theme: guess_theme(&rules),
        theme_optional: optional_theme(&rules),
        nsfw: guess_nsfw(&rules),
        rules,
        banner: None,
    }
}
fn get(url: &str) -> anyhow::Result<Vec<u8>> {
    static GATE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _g = GATE.lock();
    let mut wait = 4;
    for _ in 0..5 {
        let r = ureq::get(url)
            .header("User-Agent", "Mozilla/5.0 (X11; Linux x86_64) Kiln")
            .call()
            .and_then(|mut r| r.body_mut().with_config().limit(20 << 20).read_to_vec());
        std::thread::sleep(std::time::Duration::from_millis(1200));
        match r {
            Ok(b) => return Ok(b),
            Err(ureq::Error::StatusCode(429)) => {
                std::thread::sleep(std::time::Duration::from_secs(wait));
                wait *= 2;
            }
            Err(e) => return Err(anyhow::anyhow!("Couldn't read {url}: {e}")),
        }
    }
    Err(anyhow::anyhow!("itch.io is busy (too many requests); try Refresh on {url} in a minute"))
}
fn fetch(url: &str) -> anyhow::Result<Page> {
    let html = String::from_utf8_lossy(&get(url)?).into_owned();
    if !html.contains("I.ViewJam") && !html.contains("view_jam") {
        return Err(anyhow::anyhow!("{url} doesn't look like an itch.io jam page"));
    }
    let mut p = parse_page(&html);
    if let Some(img) = meta(&html, "og:image").filter(|u| u.starts_with("https://")) {
        if let Ok(b) = get(&img) {
            if let Ok(im) = crate::imgfmt::load(&b) {
                let im = if im.width() > 640 { im.thumbnail(640, 640 * im.height() / im.width().max(1)) } else { im };
                let r = im.to_rgba8();
                let (w, h) = (r.width(), r.height());
                let px = r.into_raw();
                let png = crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8).unwrap_or_default();
                p.banner = Some((w, h, px, png));
            }
        }
    }
    Ok(p)
}
fn open_url(u: &str) {
    if crate::open_target::open_target(u).is_err() {
        notify(Level::Warn, format!("Couldn't open {u}"));
    }
}
fn ics_time(t: i64) -> String {
    let (y, m, d) = civil(t.div_euclid(86400));
    let s = t.rem_euclid(86400);
    format!("{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

impl Jams {
    fn fresh() -> Jams {
        Jams {
            page: 0,
            browse: browse::Browse::default(),
            doc: Doc::default(),
            seen: Doc::default(),
            dirty_at: None,
            sel: None,
            link: String::new(),
            show: Show::Active,
            sort: 0,
            imgs: HashMap::new(),
            busy: vec![],
            adding: None,
            buf: Default::default(),
            buf_for: None,
            new_check: String::new(),
            confirm: false,
            todo: vec![],
        }
    }
    fn load(&mut self) {
        let Some(dir) = store() else { return };
        let Some(doc) = std::fs::read(dir.join("jams.json")).ok().and_then(|b| crate::project::parse::<Doc>(&b)) else { return };
        for j in &doc.jams {
            if j.banner == 0 {
                continue;
            }
            if let Some(png) = std::fs::read(dir.join(format!("img/{}.png", j.banner))).ok() {
                if let Some((w, h, px)) = crate::imgfmt::decode_rgba(&png) {
                    self.imgs.insert(j.banner, Img { png: Arc::new(png), rgba: Arc::new(px), w, h, tex: None });
                }
            }
        }
        self.doc = doc;
        self.seen = self.doc.clone();
    }
    fn save(&self) {
        let Some(dir) = store() else { return };
        let img = dir.join("img");
        if std::fs::create_dir_all(&img).is_err() {
            notify(Level::Error, format!("Couldn't create {}", img.display()));
            return;
        }
        let keep: std::collections::HashSet<String> =
            self.doc.jams.iter().filter(|j| j.banner > 0).map(|j| format!("{}.png", j.banner)).collect();
        for j in &self.doc.jams {
            if let Some(m) = self.imgs.get(&j.banner) {
                let p = img.join(format!("{}.png", j.banner));
                if !p.exists() {
                    let _ = std::fs::write(&p, &*m.png);
                }
            }
        }
        if let Ok(rd) = std::fs::read_dir(&img) {
            for e in rd.flatten() {
                if !keep.contains(&e.file_name().to_string_lossy().to_string()) {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        let tmp = dir.join("jams.json.tmp");
        let ok = std::fs::write(&tmp, serde_json::to_vec_pretty(&self.doc).unwrap_or_default())
            .and_then(|_| std::fs::rename(&tmp, dir.join("jams.json")));
        if let Err(e) = ok {
            notify(Level::Error, format!("Couldn't save the jams: {e}"));
        }
    }
    fn autosave(&mut self, ctx: &egui::Context) {
        if self.doc != self.seen {
            self.seen = self.doc.clone();
            self.dirty_at = Some(std::time::Instant::now());
        }
        if let Some(at) = self.dirty_at {
            let typing = ctx.memory(|m| m.focused().is_some());
            if at.elapsed().as_secs_f32() > if typing { 2.0 } else { 0.4 } {
                self.save();
                self.dirty_at = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(400));
            }
        }
    }
    fn add_pick(&mut self, p: browse::Pick) {
        if self.doc.jams.iter().any(|j| j.url == p.l.url) {
            return;
        }
        self.doc.next += 1;
        let id = self.doc.next;
        let mut j = Jam {
            id,
            url: p.l.url.clone(),
            title: p.l.title.clone(),
            start: p.l.start,
            end: p.l.end,
            voting: p.l.voting,
            joined: p.l.joined,
            ..Jam::default()
        };
        if let Some(i) = p.info {
            j.host = i.host;
            j.theme = i.theme;
            j.theme_optional = i.theme_optional;
            j.nsfw = i.nsfw;
            j.nsfw_hint = i.nsfw_hint;
            j.rules = i.rules;
            j.guessed = j.nsfw != 0 || !j.theme.is_empty();
            j.fetched = i.checked;
        }
        if let Some((w, h, rgba, png)) = p.banner {
            self.doc.next += 1;
            let k = self.doc.next;
            self.imgs.insert(k, Img { png, rgba, w, h, tex: None });
            j.banner = k;
        }
        let t = j.title.clone();
        self.doc.jams.push(j);
        notify(Level::Success, format!("Added {t} to My jams"));
        self.refresh(id);
    }
    fn jam(&mut self, id: u32) -> Option<&mut Jam> {
        self.doc.jams.iter_mut().find(|j| j.id == id)
    }
    fn add(&mut self, link: &str) {
        let Some(url) = jam_url(link) else {
            notify(Level::Warn, "Paste an itch.io jam link, like https://itch.io/jam/some-jam");
            return;
        };
        if let Some(j) = self.doc.jams.iter().find(|j| j.url == url) {
            self.sel = Some(j.id);
            notify(Level::Info, "That jam is already here");
            return;
        }
        if self.adding.is_some() {
            notify(Level::Info, "Still reading the last link: one moment");
            self.link = link.to_string();
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = crate::ui::files::ctx();
        let ask = url.clone();
        std::thread::spawn(move || {
            let _ = tx.send(fetch(&ask));
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
        self.adding = Some((url, rx));
        notify(Level::Info, "Reading the jam page…");
    }
    fn finish_adding(&mut self, url: String, page: anyhow::Result<Page>, link: String) {
        match page {
            Err(e) => {
                self.link = link;
                notify(Level::Error, format!("No jam was added. {e}"));
            }
            Ok(p) => {
                self.doc.next += 1;
                let id = self.doc.next;
                self.doc.jams.push(Jam {
                    id,
                    url: url.clone(),
                    title: url.trim_start_matches("https://itch.io/jam/").replace('-', " "),
                    ..Jam::default()
                });
                self.sel = Some(id);
                let (tx, rx) = mpsc::channel();
                let _ = tx.send(Ok(p));
                self.busy.push((id, rx));
            }
        }
    }
    fn refresh(&mut self, id: u32) {
        let Some(url) = self.doc.jams.iter().find(|j| j.id == id).map(|j| j.url.clone()).filter(|u| !u.is_empty()) else { return };
        if self.busy.iter().any(|b| b.0 == id) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = crate::ui::files::ctx();
        std::thread::spawn(move || {
            let _ = tx.send(fetch(&url));
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
        self.busy.push((id, rx));
    }
    fn receive(&mut self) {
        if let Some((url, rx)) = &self.adding {
            match rx.try_recv() {
                Ok(page) => {
                    let url = url.clone();
                    self.adding = None;
                    self.finish_adding(url.clone(), page, url);
                }
                Err(mpsc::TryRecvError::Disconnected) => self.adding = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let mut done = vec![];
        self.busy.retain(|(id, rx)| match rx.try_recv() {
            Ok(r) => {
                done.push((*id, r));
                false
            }
            Err(mpsc::TryRecvError::Empty) => true,
            Err(_) => false,
        });
        for (id, r) in done {
            match r {
                Err(e) => notify(Level::Error, format!("{e:#}")),
                Ok(p) => {
                    let mut pic = None;
                    if let Some((w, h, px, png)) = p.banner {
                        self.doc.next += 1;
                        let k = self.doc.next;
                        self.imgs.insert(k, Img { png: Arc::new(png), rgba: Arc::new(px), w, h, tex: None });
                        pic = Some(k);
                    }
                    let mut old = None;
                    let Some(j) = self.jam(id) else { continue };
                    if !p.title.is_empty() {
                        j.title = p.title;
                    }
                    j.host = p.host;
                    if p.end > 0 {
                        j.start = p.start;
                        j.end = p.end;
                        j.voting = p.voting;
                    }
                    if p.joined > 0 {
                        j.joined = p.joined;
                    }
                    if !p.rules.is_empty() {
                        j.rules = p.rules;
                    }
                    j.fetched = now();
                    if let Some(t) = p.theme {
                        if j.theme.is_empty() || j.guessed {
                            j.theme = t;
                            j.guessed = true;
                        }
                    }
                    if p.theme_optional {
                        j.theme_optional = true;
                    }
                    if let Some((v, s)) = p.nsfw {
                        j.nsfw_hint = s;
                        if j.nsfw == 0 || j.guessed {
                            j.nsfw = v;
                            j.guessed = true;
                        }
                    }
                    if let Some(k) = pic {
                        old = Some(j.banner);
                        j.banner = k;
                    }
                    let t = j.title.clone();
                    if let Some(o) = old {
                        self.imgs.remove(&o);
                    }
                    self.buf_for = None;
                    notify(Level::Success, format!("Read {t} from itch.io"));
                }
            }
        }
    }
    fn ics(&self) -> String {
        let mut s = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Kiln//Jams//EN\r\n");
        let stamp = ics_time(now());
        let esc = |t: &str| t.replace('\\', "\\\\").replace(',', "\\,").replace(';', "\\;").replace('\n', "\\n");
        for j in &self.doc.jams {
            if j.end == 0 {
                continue;
            }
            let st = if j.start > 0 { j.start } else { j.end - 3600 };
            s += &format!(
                "BEGIN:VEVENT\r\nUID:kiln-jam-{}-run\r\nDTSTAMP:{stamp}\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:{} (jam)\r\nURL:{}\r\nDESCRIPTION:{}\r\nBEGIN:VALARM\r\nTRIGGER;RELATED=END:-PT24H\r\nACTION:DISPLAY\r\nDESCRIPTION:24 hours left to submit\r\nEND:VALARM\r\nEND:VEVENT\r\n",
                j.id,
                ics_time(st),
                ics_time(j.end),
                esc(&j.title),
                j.url,
                esc(&format!("Theme: {}\nSubmissions close {}", if j.theme.is_empty() { "?" } else { &j.theme }, nice(j.end)))
            );
            if j.voting > j.end {
                s += &format!(
                    "BEGIN:VEVENT\r\nUID:kiln-jam-{}-vote\r\nDTSTAMP:{stamp}\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:{} voting\r\nURL:{}\r\nEND:VEVENT\r\n",
                    j.id,
                    ics_time(j.end),
                    ics_time(j.voting),
                    esc(&j.title),
                    j.url
                );
            }
        }
        s + "END:VCALENDAR\r\n"
    }
    fn visible(&self, t: i64) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.doc.jams.len())
            .filter(|k| {
                let j = &self.doc.jams[*k];
                match self.show {
                    Show::All => true,
                    Show::Past => past(j, t),
                    Show::Upcoming => j.start > t,
                    Show::Active => !past(j, t) && j.status != 6,
                }
            })
            .collect();
        let key = |j: &Jam| -> (i64, i64) {
            let end = if j.end == 0 { i64::MAX } else { j.end };
            match self.sort {
                1 => (-(j.priority as i64), end),
                2 => (if j.start == 0 { i64::MAX } else { j.start }, 0),
                _ => (if j.end > 0 && j.end < t { i64::MAX - 1 } else { end }, -(j.priority as i64)),
            }
        };
        v.sort_by_key(|k| key(&self.doc.jams[*k]));
        v
    }
    fn timeline(&mut self, ui: &mut egui::Ui, rows: &[usize], t: i64) {
        let list: Vec<&Jam> = rows.iter().map(|k| &self.doc.jams[*k]).filter(|j| j.end > 0).collect();
        if list.is_empty() {
            return;
        }
        let lo = list.iter().map(|j| if j.start > 0 { j.start } else { j.end }).min().unwrap_or(t).min(t) - 86400;
        let hi = list.iter().map(|j| j.voting.max(j.end)).max().unwrap_or(t).max(t + 3 * 86400) + 86400;
        let (lo, hi) = (lo.max(t - 20 * 86400), hi.min(t + 90 * 86400));
        let w = ui.available_width();
        let rh = 22.0;
        let name_w = 170.0f32.min(w * 0.3);
        let (r, _) = ui.allocate_exact_size(vec2(w, 36.0 + rh * list.len() as f32), egui::Sense::hover());
        let p = ui.painter_at(r);
        p.rect_filled(r, 8.0, theme::BAR);
        let x = |s: i64| r.min.x + name_w + (s - lo) as f32 / (hi - lo).max(1) as f32 * (r.width() - name_w - 10.0);
        let first = (lo + offset()).div_euclid(86400) + 1;
        for d in first..=(hi + offset()).div_euclid(86400) {
            let s = d * 86400 - offset();
            let xx = x(s);
            let monday = (d + 3).rem_euclid(7) == 0;
            p.line_segment(
                [pos2(xx, r.min.y + (if monday { 16.0 } else { 19.0 })), pos2(xx, r.max.y - 4.0)],
                Stroke::new(1.0, if monday { theme::CONTROL } else { theme::DOCK }),
            );
            if monday {
                let (_, m, dd) = civil(d);
                p.text(
                    pos2(xx + 3.0, r.min.y + 4.0),
                    egui::Align2::LEFT_TOP,
                    format!("{dd}/{m}"),
                    egui::FontId::proportional(crate::theme::text::SMALL),
                    theme::TEXT_MUTED,
                );
            }
        }
        let mut pick = None;
        for (k, j) in list.iter().enumerate() {
            let y = r.min.y + 20.0 + k as f32 * rh;
            let row = Rect::from_min_size(pos2(r.min.x, y), vec2(r.width(), rh));
            let on = self.sel == Some(j.id);
            if on {
                p.rect_filled(row, 0.0, theme::DOCK);
            }
            p.circle_filled(pos2(r.min.x + 12.0, y + rh / 2.0), 3.5, hue(j.id));
            let name = elide(ui, &j.title, &egui::FontId::proportional(crate::theme::text::BODY), name_w - 30.0);
            p.text(
                pos2(r.min.x + 22.0, y + rh / 2.0),
                egui::Align2::LEFT_CENTER,
                name,
                egui::FontId::proportional(crate::theme::text::BODY),
                if on { theme::TEXT } else { theme::TEXT_SECONDARY },
            );
            let col = hue(j.id);
            let s = if j.start > 0 { j.start } else { j.end - 3600 };
            let run =
                Rect::from_min_max(pos2(x(s).max(r.min.x + name_w), y + 4.0), pos2(x(j.end).max(r.min.x + name_w + 2.0), y + rh - 4.0));
            p.rect_filled(run, 4.0, col.gamma_multiply(if j.status == 6 { 0.35 } else { 0.85 }));
            if j.voting > j.end {
                p.rect_filled(
                    Rect::from_min_max(pos2(x(j.end), y + 8.0), pos2(x(j.voting), y + rh - 8.0)),
                    3.0,
                    crate::theme::GROUP_7.gamma_multiply(0.45),
                );
            }
            let dx = x(j.end);
            p.add(egui::Shape::convex_polygon(
                vec![pos2(dx, y + 3.0), pos2(dx + 5.0, y + rh / 2.0), pos2(dx, y + rh - 3.0), pos2(dx - 5.0, y + rh / 2.0)],
                if j.submitted > 0 { theme::SUCCESS } else { theme::TEXT },
                Stroke::NONE,
            ));
            if j.submitted > 0 {
                let sx = x(j.submitted);
                p.circle_filled(pos2(sx, y + rh / 2.0), 3.0, theme::SUCCESS);
            }
            if crate::theme::kit::name(ui, ui.interact(row, egui::Id::unique(("jam_tl", j.id)), egui::Sense::click()), "Jam")
                .on_hover_text(format!(
                    "{}\nStarts {}\nSubmissions close {}\nVoting ends {}",
                    j.title,
                    nice(j.start),
                    nice(j.end),
                    nice(j.voting)
                ))
                .clicked()
            {
                pick = Some(j.id);
            }
        }
        let nx = x(t);
        p.line_segment([pos2(nx, r.min.y + 14.0), pos2(nx, r.max.y)], Stroke::new(2.0, theme::ACCENT));
        p.text(
            pos2(nx, r.max.y - 1.0),
            egui::Align2::CENTER_BOTTOM,
            "now",
            egui::FontId::proportional(crate::theme::text::SMALL),
            theme::ACCENT,
        );
        if let Some(id) = pick {
            self.sel = Some(id);
        }
    }
    fn card(&mut self, ui: &mut egui::Ui, k: usize, t: i64) {
        let j = &self.doc.jams[k];
        let on = self.sel == Some(j.id);
        let id = j.id;
        let (ph, pc, urg) = phase(j, t);
        let loading = self.busy.iter().any(|b| b.0 == id);
        let r = ui
            .scope_builder(egui::UiBuilder::new().sense(egui::Sense::click()).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
                egui::Frame::new()
                    .fill(if on { theme::SELECTED } else { theme::BAR })
                    .corner_radius(8.0)
                    .stroke(Stroke::new(
                        1.0,
                        if urg >= 3 {
                            theme::DANGER
                        } else if on {
                            theme::SELECTED_EDGE
                        } else {
                            theme::CONTROL
                        },
                    ))
                    .inner_margin(egui::Margin::same(0))
                    .show(ui, |ui| {
                        ui.set_width(290.0);
                        ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                        let (br, _) = ui.allocate_exact_size(vec2(290.0, 96.0), egui::Sense::hover());
                        let p = ui.painter();
                        if let Some(tex) = self.imgs.get(&j.banner).and_then(|m| m.tex.as_ref()) {
                            let sz = tex.size_vec2();
                            let a = sz.x / sz.y.max(1.0);
                            let uv = if a > br.width() / br.height() {
                                let f = (br.width() / br.height()) / a;
                                Rect::from_min_max(pos2(0.5 - f / 2.0, 0.0), pos2(0.5 + f / 2.0, 1.0))
                            } else {
                                let f = a / (br.width() / br.height());
                                Rect::from_min_max(pos2(0.0, 0.5 - f / 2.0), pos2(1.0, 0.5 + f / 2.0))
                            };
                            p.image(tex.id(), br, uv, crate::theme::NO_TINT);
                        } else {
                            p.rect_filled(br, egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, theme::DOCK);
                            p.text(
                                br.center(),
                                egui::Align2::CENTER_CENTER,
                                if loading { "Reading itch.io…" } else { "🎮" },
                                egui::FontId::proportional(if loading { 13.0 } else { 26.0 }),
                                theme::TEXT_MUTED,
                            );
                        }
                        let st = STATUS[j.status as usize % 7];
                        let g = p.layout_no_wrap(
                            st.to_string(),
                            egui::FontId::new(crate::theme::text::SMALL, theme::semibold()),
                            crate::theme::TEXT,
                        );
                        let rr = Rect::from_min_size(br.min + vec2(8.0, 8.0), g.size() + vec2(12.0, 6.0));
                        p.rect_filled(rr, 5.0, STATUS_COL[j.status as usize % 7]);
                        p.galley(rr.min + vec2(6.0, 3.0), g, crate::theme::TEXT);
                        if j.priority >= 3 {
                            let ink = if j.priority == 4 { theme::DANGER } else { theme::TEXT };
                            let g = p.layout_no_wrap(
                                PRIORITY[j.priority as usize].to_string(),
                                egui::FontId::new(crate::theme::text::SMALL, theme::semibold()),
                                ink,
                            );
                            let rr = Rect::from_min_size(pos2(br.max.x - g.size().x - 20.0, br.min.y + 8.0), g.size() + vec2(12.0, 6.0));
                            p.rect_filled(rr, 5.0, theme::BAR);
                            p.galley(rr.min + vec2(6.0, 3.0), g, ink);
                        }
                        egui::Frame::new().inner_margin(egui::Margin { left: 10, right: 10, top: 2, bottom: 9 }).show(ui, |ui| {
                            ui.set_width(270.0);
                            ui.label(
                                egui::RichText::new(&j.title)
                                    .font(egui::FontId::new(crate::theme::text::HEADING, theme::semibold()))
                                    .color(theme::TEXT),
                            );
                            if !j.host.is_empty() {
                                ui.label(egui::RichText::new(format!("by {}", j.host)).small().color(theme::TEXT_MUTED));
                            }
                            ui.label(
                                egui::RichText::new(&ph).font(egui::FontId::new(crate::theme::text::BODY, theme::semibold())).color(pc),
                            );
                            if j.end > 0 {
                                ui.label(egui::RichText::new(format!("Deadline {}", nice(j.end))).small().color(theme::TEXT_SECONDARY));
                            }
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
                                pill(
                                    ui,
                                    &match (j.theme.is_empty(), j.theme_optional) {
                                        (true, false) => "Theme not out yet".to_string(),
                                        (true, true) => "Optional theme".to_string(),
                                        (false, false) => format!("Theme: {}", j.theme),
                                        (false, true) => format!("Optional theme: {}", j.theme),
                                    },
                                    if j.theme.is_empty() && !j.theme_optional { theme::TEXT_MUTED } else { theme::INFO },
                                    if j.guessed { "Read from the rules, check it" } else { "Theme" },
                                );
                                let nc = match j.nsfw {
                                    1 => theme::SUCCESS,
                                    2 => theme::DECORATION,
                                    3 => theme::DANGER,
                                    _ => theme::TEXT_MUTED,
                                };
                                pill(
                                    ui,
                                    &format!("NSFW: {}", NSFW[j.nsfw as usize % 4]),
                                    nc,
                                    if j.guessed && j.nsfw != 0 { "Guessed from the rules, check it" } else { "Adult content" },
                                );
                                if j.joined > 0 {
                                    pill(ui, &format!("{} joined", j.joined), theme::TEXT_SECONDARY, "People in the jam");
                                }
                            });
                            let dn = j.checks.iter().filter(|c| c.0).count();
                            if dn > 0 {
                                ui.horizontal(|ui| {
                                    ui.add(
                                        crate::theme::look::progress(dn as f32 / j.checks.len() as f32)
                                            .desired_width(200.0)
                                            .desired_height(4.0)
                                            .fill(theme::SUCCESS),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!("{dn}/{} done", j.checks.len()))
                                            .size(crate::theme::text::SMALL)
                                            .color(theme::TEXT_MUTED),
                                    );
                                });
                            }
                        });
                    });
            })
            .response;
        let er = r.rect;
        ui.painter().rect_filled(Rect::from_min_max(pos2(er.min.x, er.min.y + 96.0), pos2(er.min.x + 3.0, er.max.y - 6.0)), 1.5, hue(id));
        if r.clicked() {
            self.sel = Some(id);
        }
    }
    fn detail(&mut self, ui: &mut egui::Ui, id: u32, t: i64) {
        let Some(k) = self.doc.jams.iter().position(|j| j.id == id) else {
            self.sel = None;
            return;
        };
        if self.buf_for != Some(id) {
            let j = &self.doc.jams[k];
            self.buf = [local_text(j.start), local_text(j.end), local_text(j.voting), local_text(j.submitted)];
            self.buf_for = Some(id);
        }
        let loading = self.busy.iter().any(|b| b.0 == id);
        let mut act: Option<&'static str> = None;
        egui::Panel::right("jams_detail").default_size(420.0).size_range(380.0..=560.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let j = &mut self.doc.jams[k]; let soft = |s: &str| egui::RichText::new(s).color(theme::TEXT_SECONDARY); let head = |s: &str| egui::RichText::new(s).font(egui::FontId::new(crate::theme::text::SMALL, theme::semibold())).color(theme::TEXT_MUTED);
            if let Some(tex) = self.imgs.get(&j.banner).and_then(|m| m.tex.clone()) { let w = ui.available_width(); let sz = tex.size_vec2(); ui.add(egui::Image::new(&tex).fit_to_exact_size(vec2(w, (w * sz.y / sz.x.max(1.0)).min(170.0))).maintain_aspect_ratio(true).corner_radius(6.0)); }
            ui.horizontal(|ui| { ui.add(crate::theme::kit::TextEdit::singleline(&mut j.title).id(egui::Id::unique("jams_name")).desired_width(ui.available_width() - 34.0).font(egui::FontId::new(crate::theme::text::HEADING, theme::semibold()))); if crate::theme::icon_btn(ui, "close", "").on_hover_text("Close (Esc)").clicked() { act = Some("close"); } });
            ui.horizontal_wrapped(|ui| { if !j.url.is_empty() { if crate::theme::btn(ui, "Open on itch.io").clicked() { open_url(&j.url); } if ui.add_enabled(!loading, crate::theme::kit::Button::new(if loading { "Reading…" } else { "Refresh" })).on_disabled_hover_text("Already reading it").on_hover_text("Read the jam page again (dates and rules change)").clicked() { act = Some("refresh"); } }
                if crate::theme::btn(ui, "Make it a project").on_hover_text("A project folder for this jam's game, with its boards, art, sound and story together. If it already has one, this opens it").clicked() { mailbox::post("workspace", "jam", serde_json::json!({ "name": j.title, "url": j.url }).to_string()); }
                if j.end > 0 && crate::theme::btn(ui, "Deadline to Board").on_hover_text("Send a \"Submit\" card with this deadline to Board").clicked() { act = Some("board"); } });
            if !j.host.is_empty() || j.fetched > 0 { ui.label(egui::RichText::new(format!("{}{}", if j.host.is_empty() { String::new() } else { format!("Hosted by {}  ·  ", j.host) }, if j.fetched > 0 { format!("read {}", nice(j.fetched)) } else { String::new() })).small().color(theme::TEXT_MUTED)); }
            let (ph, pc, _) = phase(j, t); ui.label(egui::RichText::new(ph).font(egui::FontId::new(crate::theme::text::HEADING, theme::semibold())).color(pc));
            ui.add_space(4.0);
            egui::Grid::new("jam_props").num_columns(2).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
                ui.label(soft("Status")); crate::theme::kit::ComboBox::from_id_salt("jam_status").selected_text(STATUS[j.status as usize % 7]).width(160.0).show_ui(ui, |ui| { for (n, s) in STATUS.iter().enumerate() { crate::theme::kit::selectable_value(ui, &mut j.status, n as u8, *s); } }); ui.end_row();
                ui.label(soft("Priority")); ui.horizontal(|ui| { for (n, p) in PRIORITY.iter().enumerate() { crate::theme::kit::selectable_value(ui, &mut j.priority, n as u8, *p); } }); ui.end_row();
                ui.label(soft("Theme")); ui.horizontal(|ui| { if ui.add(crate::theme::kit::TextEdit::singleline(&mut j.theme).hint_text("Not announced yet").desired_width(190.0)).changed() { j.guessed = false; } if j.guessed && !j.theme.is_empty() { ui.label(egui::RichText::new("guess").small().color(theme::DECORATION)).on_hover_text("Read from the rules text; edit it to confirm"); } }); ui.end_row();
                ui.label(""); crate::forge_ui::toggle(ui, &mut j.theme_optional, "Optional theme", "The jam lets you ignore the theme"); ui.end_row();
                ui.label(soft("NSFW")); ui.vertical(|ui| { ui.set_max_width(250.0); crate::theme::kit::ComboBox::from_id_salt("jam_nsfw").selected_text(NSFW[(j.nsfw as usize).min(NSFW.len() - 1)]).width(160.0).show_ui(ui, |ui| { for (n, s) in NSFW.iter().enumerate() { if crate::theme::kit::selectable_label(ui, j.nsfw == n as u8, *s).clicked() { j.nsfw = n as u8; j.guessed = false; } } });
                    if j.guessed && j.nsfw != 0 { ui.label(egui::RichText::new("Guessed from the rules, check them").small().color(theme::DECORATION)); }
                    if !j.nsfw_hint.is_empty() { ui.label(egui::RichText::new(format!("“{}”", j.nsfw_hint)).small().italics().color(theme::TEXT_MUTED)); } }); ui.end_row();
            });
            ui.add_space(6.0); ui.label(head(&format!("DATES  (your time, UTC{}{:02}:{:02})", if offset() < 0 { "-" } else { "+" }, offset().abs() / 3600, offset().abs() / 60 % 60)));
            for (n, (lab, fld)) in [("Starts", 0usize), ("Submissions close", 1), ("Voting ends", 2)].iter().enumerate() { ui.horizontal(|ui| { ui.allocate_ui_with_layout(vec2(124.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| { ui.set_min_width(124.0); ui.add(egui::Label::new(soft(lab)).truncate()); }); let ok = from_local(&self.buf[*fld]).is_some();
                let e = ui.add_sized(vec2(140.0, 22.0), crate::theme::kit::TextEdit::singleline(&mut self.buf[*fld]).hint_text("YYYY-MM-DD HH:MM").text_color(if ok { theme::TEXT } else { theme::ACCENT }));
                if e.lost_focus() { if let Some(v) = from_local(&self.buf[*fld]) { match n { 0 => j.start = v, 1 => j.end = v, _ => j.voting = v } } }
                let v = match n { 0 => j.start, 1 => j.end, _ => j.voting }; if v != 0 { ui.add(egui::Label::new(egui::RichText::new(nice(v)).small().color(theme::TEXT_MUTED)).truncate()); } }); }
            ui.add_space(6.0); ui.label(head("Your entry"));
            egui::Grid::new("jam_entry").num_columns(2).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
                ui.label(soft("Game")); ui.add(crate::theme::kit::TextEdit::singleline(&mut j.game).hint_text("Working title").desired_width(220.0)); ui.end_row();
                ui.label(soft("Page")); ui.horizontal(|ui| { ui.add(crate::theme::kit::TextEdit::singleline(&mut j.game_url).hint_text("https://you.itch.io/game").desired_width(190.0)); if !j.game_url.is_empty() && crate::theme::small(ui, "↗").on_hover_text("Open").clicked() { open_url(&j.game_url); } }); ui.end_row();
                ui.label(soft("Team")); ui.add(crate::theme::kit::TextEdit::singleline(&mut j.team).hint_text("Solo").desired_width(220.0)); ui.end_row();
                ui.label(soft("Engine")); ui.add(crate::theme::kit::TextEdit::singleline(&mut j.engine).hint_text("Godot").desired_width(220.0)); ui.end_row();
                ui.label(soft("Submitted")); ui.horizontal(|ui| { if j.submitted == 0 { if crate::theme::btn(ui, "Mark submitted now").clicked() { j.submitted = now(); j.status = j.status.max(3); if let Some(c) = j.checks.iter_mut().find(|c| c.1 == "Submit to the jam") { c.0 = true; } self.buf[3] = local_text(j.submitted); } }
                    else { ui.label(egui::RichText::new(nice(j.submitted)).color(if j.end > 0 && j.submitted > j.end { theme::DANGER } else { theme::SUCCESS })); if j.end > 0 { ui.label(egui::RichText::new(if j.submitted <= j.end { format!("{} early", span(j.end - j.submitted)) } else { "late".into() }).small().color(theme::TEXT_MUTED)); } if crate::theme::icon_btn(ui, "close", "").on_hover_text("Not submitted").clicked() { j.submitted = 0; } } }); ui.end_row();
                ui.label(soft("Result")); ui.add(crate::theme::kit::TextEdit::singleline(&mut j.result).hint_text("#12 overall, 4th in Fun…").desired_width(220.0)); ui.end_row();
            });
            ui.add_space(6.0); let dn = j.checks.iter().filter(|c| c.0).count(); ui.label(head(&format!("CHECKLIST  {dn}/{}", j.checks.len()))); let mut drop = None;
            for (n, (d, s)) in j.checks.iter_mut().enumerate() { ui.horizontal(|ui| { crate::theme::kit::checkbox(ui, d, ""); if crate::theme::icon_btn(ui, "close", "Remove").clicked() { drop = Some(n); } ui.add(crate::theme::kit::TextEdit::singleline(s).desired_width((ui.available_width() - 10.0).max(60.0))); }); } if let Some(n) = drop { j.checks.remove(n); }
            let e = ui.add(crate::theme::kit::TextEdit::singleline(&mut self.new_check).hint_text("Add a step, then Enter").desired_width((ui.available_width() - 10.0).max(60.0))); if e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.new_check.trim().is_empty() { j.checks.push((false, std::mem::take(&mut self.new_check).trim().to_string())); e.request_focus(); }
            ui.add_space(6.0); ui.label(head("NOTES")); ui.add(crate::theme::kit::TextEdit::multiline(&mut j.notes).hint_text("Ideas, scope, links…").desired_rows(4).desired_width((ui.available_width() - 10.0).max(60.0)));
            if !j.rules.is_empty() { ui.add_space(4.0); crate::theme::kit::Fold::new(head("Rules from the jam page")).id_salt("jam_rules").show(ui, |ui| { egui::Frame::new().fill(theme::BACKGROUND).corner_radius(6.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| { ui.set_width(ui.available_width()); ui.label(egui::RichText::new(&j.rules).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY)); }); }); }
            ui.add_space(10.0); if self.confirm { ui.horizontal(|ui| { if crate::theme::btn_any(ui, egui::RichText::new("Really remove this jam?").color(theme::DANGER)).clicked() { act = Some("delete"); } if crate::theme::btn(ui, "Keep").clicked() { self.confirm = false; } }); } else if crate::theme::btn_any(ui, egui::RichText::new("Remove jam").color(theme::DANGER)).clicked() { self.confirm = true; }
        }); }));
        match act {
            Some("close") => self.sel = None,
            Some("refresh") => self.refresh(id),
            Some("delete") => {
                let j = self.doc.jams.remove(k);
                self.imgs.remove(&j.banner);
                self.sel = None;
                self.confirm = false;
            }
            Some("board") => {
                let j = &self.doc.jams[k];
                let (y, m, d) = civil((j.end + offset()).div_euclid(86400));
                mailbox::post("board", "card", serde_json::json!({ "title": format!("Submit to {}", j.title), "text": format!("{}\n\nSubmissions close {}{}", j.url, nice(j.end), if j.theme.is_empty() { String::new() } else { format!("\n\nTheme: {}", j.theme) }), "priority": if j.priority >= 3 { 2 } else { 1 }, "due": format!("{y:04}-{m:02}-{d:02}"), "from": "Jams" }).to_string());
                notify(Level::Success, "Sent to Board: it shows up when you next open Board");
            }
            _ => {}
        }
    }
}

impl Tab for Jams {
    fn shell_undo(&self) -> bool {
        true
    }
    fn undo_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        vec![("jams-undo.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())]
    }
    fn undo_restore(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let Some(doc) = e.get("jams-undo.json").and_then(|b| serde_json::from_slice::<Doc>(b).ok()) else { return };
        self.doc = doc;
        self.sel = self.sel.filter(|id| self.doc.jams.iter().any(|j| j.id == *id));
        self.buf_for = None;
        self.seen = self.doc.clone();
        self.save();
    }
    fn id(&self) -> &'static str {
        "jams"
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let t = now();
        let d = 86400;
        self.doc.jams = vec![
            Jam {
                id: 1,
                title: "Godot Wild Jam #99".into(),
                host: "Godot Wild Jam".into(),
                url: "https://itch.io/jam/godot-wild-jam-99".into(),
                start: t - 3 * d,
                end: t + 6 * d,
                voting: t + 13 * d,
                joined: 1187,
                theme: "Roots".into(),
                nsfw: 3,
                priority: 3,
                status: 2,
                ..Jam::default()
            },
            Jam {
                id: 2,
                title: "Lewd Jam".into(),
                host: "Someone".into(),
                start: t - d,
                end: t + 20 * d,
                voting: t + 27 * d,
                nsfw: 1,
                priority: 2,
                status: 1,
                ..Jam::default()
            },
            Jam { id: 3, title: "Weekend Jam".into(), start: t + 2 * d, end: t + 4 * d, voting: t + 7 * d, priority: 1, ..Jam::default() },
        ];
        self.doc.next = 3;
        self.sel = Some(1);
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        {
            let (delete, rename) = crate::theme::list_keys(ui.ctx());
            if delete && self.sel.is_some() {
                self.confirm = true;
            }
            if rename {
                crate::theme::focus_field(ui.ctx(), "jams_name");
            }
        }
        let ctx = ui.ctx().clone();
        self.receive();
        let t = now();
        ctx.request_repaint_after(std::time::Duration::from_secs(30));
        for (k, m) in self.imgs.iter_mut() {
            if m.tex.is_none() {
                m.tex = Some(crate::ui::texture::upload(
                    &ctx,
                    format!("jam_{k}"),
                    [m.w as usize, m.h as usize],
                    &m.rgba,
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
        if !ctx.text_edit_focused() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.sel = None;
            self.browse.sel = None;
        }
        let mine_n = self.doc.jams.iter().filter(|j| !past(j, t)).count();
        let mut add: Option<String> = None;
        let mut more: Option<&'static str> = None;
        let has = !self.doc.jams.is_empty();
        let browse = self.page == 1;
        theme::top_bar(
            ui,
            "jams",
            |ui| {
                let m = format!("My jams ({mine_n})");
                theme::segmented(
                    ui,
                    &mut self.page,
                    &[
                        (0, m.as_str(), "The jams you follow, with deadlines and your entry"),
                        (1, "Browse jams", "Every jam on itch.io's calendar"),
                    ],
                );
                if browse {
                    crate::forge_ui::empty(ui, "select", "Click a jam to read its rules; double-click or Add to put it in My jams", "");
                } else {
                    ui.add_space(8.0);
                    theme::segmented(
                        ui,
                        &mut self.show,
                        &[
                            (Show::Active, "Active", "Running now or about to"),
                            (Show::Upcoming, "Upcoming", "Not started yet"),
                            (Show::Past, "Past", "Over, or submitted and done"),
                            (Show::All, "All", "Every jam"),
                        ],
                    );
                    crate::theme::kit::ComboBox::from_id_salt("jams_sort")
                        .selected_text(["By deadline", "By priority", "By start"][self.sort as usize % 3])
                        .width(110.0)
                        .show_ui(ui, |ui| {
                            for (n, s) in ["By deadline", "By priority", "By start"].iter().enumerate() {
                                crate::theme::kit::selectable_value(ui, &mut self.sort, n as u8, *s);
                            }
                        });
                }
            },
            |ui| {
                if browse {
                    return;
                }
                let enter =
                    ui.ctx().memory(|m| m.has_focus(egui::Id::unique("jams_link"))) && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if theme::primary_button(
                    ui,
                    "plus",
                    "Add jam",
                    "Add the jam whose itch.io link is in the box (Kiln reads its dates, host, banner and rules)",
                )
                .clicked()
                    || enter
                {
                    add = Some(std::mem::take(&mut self.link));
                }
                theme::more_menu(ui, "More", |ui| {
                    if crate::theme::btn(ui, "Add a jam by hand").on_hover_text("A jam that isn't on itch.io").clicked() {
                        more = Some("hand");
                        ui.close();
                    }
                    if ui
                        .add_enabled(has, crate::theme::kit::Button::new("Refresh every jam from itch.io"))
                        .on_disabled_hover_text("Add a jam first")
                        .clicked()
                    {
                        more = Some("refreshall");
                        ui.close();
                    }
                    ui.separator();
                    if crate::theme::btn(ui, "Export calendar (.ics)…").on_hover_text("Every jam's dates, with a reminder 24 hours before each deadline, for Google Calendar, Thunderbird and the rest").clicked() { more = Some("ics"); ui.close(); }
                });
                ui.add(
                    crate::theme::kit::TextEdit::singleline(&mut self.link)
                        .id(egui::Id::unique("jams_link"))
                        .hint_text("Paste an itch.io jam link")
                        .desired_width((ui.available_width() - 20.0).clamp(140.0, 300.0)),
                );
            },
        );
        if let Some(l) = add {
            self.add(&l);
        }
        match more {
            Some("hand") => {
                self.doc.next += 1;
                let id = self.doc.next;
                self.doc.jams.push(Jam { id, ..Jam::default() });
                self.sel = Some(id);
            }
            Some(m @ ("refreshall" | "ics")) => self.todo.push(m),
            _ => {}
        }
        if self.page == 1 {
            let mine: Vec<String> = self.doc.jams.iter().map(|j| j.url.clone()).collect();
            if let Some(p) = self.browse.ui(ui, &mine) {
                self.add_pick(p);
            }
            self.autosave(&ctx);
            return;
        }
        if let Some(id) = self.sel {
            self.detail(ui, id, t);
        }
        let rows = self.visible(t);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(egui::Margin::same(12))).show(
            ui,
            |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    if self.doc.jams.is_empty() {
                        ui.add_space(60.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                egui::RichText::new("No jams yet")
                                    .font(egui::FontId::new(crate::theme::text::HEADING, theme::semibold()))
                                    .color(theme::TEXT_SECONDARY),
                            );
                            crate::forge_ui::callout(
                                ui,
                                crate::forge_ui::Tone::Teal,
                                "Paste an itch.io jam link at the top right, or pick one in Browse jams.",
                            );
                        });
                        return;
                    }
                    let live: Vec<&Jam> = self.doc.jams.iter().filter(|j| running(j, t) && j.submitted == 0 && j.status < 3).collect();
                    if let Some(f) = focus(&self.doc.jams, t) {
                        let (fid, title, left, pr) = (f.id, f.title.clone(), f.end - t, f.priority);
                        let others = live.len() - 1;
                        let r = egui::Frame::new()
                            .fill(theme::BAR)
                            .corner_radius(8.0)
                            .stroke(Stroke::new(1.0, theme::SEPARATOR))
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new("Focus")
                                            .font(egui::FontId::new(crate::theme::text::SMALL, theme::semibold()))
                                            .color(theme::ACCENT),
                                    );
                                    ui.label(
                                        egui::RichText::new(&title)
                                            .font(egui::FontId::new(crate::theme::text::HEADING, theme::semibold()))
                                            .color(theme::TEXT),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} priority · {} left{}",
                                            PRIORITY[pr as usize % 5],
                                            span(left),
                                            if others > 0 {
                                                format!(" · {others} other running jam{} not submitted", if others == 1 { "" } else { "s" })
                                            } else {
                                                String::new()
                                            }
                                        ))
                                        .color(theme::TEXT_SECONDARY),
                                    );
                                });
                            });
                        if crate::theme::kit::name(
                            ui,
                            ui.interact(r.response.rect, egui::Id::unique("jam_focus"), egui::Sense::click()),
                            "Focus jam",
                        )
                        .clicked()
                        {
                            self.sel = Some(fid);
                        }
                        ui.add_space(8.0);
                    }
                    self.timeline(ui, &rows, t);
                    ui.add_space(10.0);
                    if rows.is_empty() {
                        crate::forge_ui::empty(ui, "plus", "Nothing here: try All", "");
                    }
                    ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
                    let per = ((ui.available_width() + 12.0) / 302.0).floor().max(1.0) as usize;
                    for row in rows.chunks(per) {
                        ui.horizontal_top(|ui| {
                            for &k in row {
                                self.card(ui, k, t);
                            }
                        });
                    }
                });
            },
        );
        for a in std::mem::take(&mut self.todo) {
            match a {
                "ics" => {
                    let b = self.ics().into_bytes();
                    crate::ui::files::save_bytes(
                        || {
                            crate::ui::files::Dialog::new()
                                .set_title("Save the jam calendar")
                                .add_filter("Calendar", &["ics"])
                                .set_file_name("jams.ics")
                        },
                        b,
                    );
                }
                "refreshall" => {
                    let ids: Vec<u32> = self.doc.jams.iter().filter(|j| !j.url.is_empty()).map(|j| j.id).collect();
                    for id in ids {
                        self.refresh(id);
                    }
                }
                _ => {}
            }
        }
        self.autosave(&ctx);
    }
    fn help(&self) -> &'static str {
        "Browse jams lists every jam on itch.io's calendar: filter by when, length, NSFW, ranked and no-AI; click one to read its rules (NSFW, theme, host), Check shown reads the pages of the jams showing; double-click or Add to put it in My jams\nPaste an itch.io jam link and press Add jam: the title, host, banner, dates, people joined and rules are read from the page\nTheme and NSFW are guessed from the rules (marked \"guess\"); set them yourself to confirm\nFOCUS names the running, unsubmitted jam with the highest priority and the nearest deadline\nThe timeline shows every jam: bar = jam running, diamond = submission deadline (green once submitted), purple = voting, orange line = now\nTimes are shown in your computer's time zone\nMark submitted now records when you submitted; the checklist tracks the steps\nCalendar (.ics) exports every deadline with a 24-hour reminder; Deadline to Board sends a card to Board\nRefresh reads the jam page again (hosts often extend deadlines)"
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        vec![]
    }
    fn revision(&self) -> Option<u64> {
        Some(0)
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let Some(doc) = e.get("jams.json").and_then(|b| crate::project::parse::<Doc>(b)) else { return };
        let mut added = 0;
        for mut j in doc.jams {
            if self.doc.jams.iter().any(|x| !j.url.is_empty() && x.url == j.url || x.title == j.title && x.end == j.end) {
                continue;
            }
            if let Some((w, h, px)) = e
                .get(&format!("img/{}.png", j.banner))
                .and_then(|b| crate::imgfmt::decode_rgba(b).map(|d| (d, b.clone())))
                .map(|((w, h, px), png)| (w, h, (px, png)))
            {
                self.doc.next += 1;
                let k = self.doc.next;
                self.imgs.insert(k, Img { png: Arc::new(px.1), rgba: Arc::new(px.0), w, h, tex: None });
                j.banner = k;
            } else {
                j.banner = 0;
            }
            self.doc.next += 1;
            j.id = self.doc.next;
            self.doc.jams.push(j);
            added += 1;
        }
        if added > 0 {
            self.save();
            self.seen = self.doc.clone();
        }
    }
    fn commands(&self) -> Vec<(String, String)> {
        vec![("Export jam calendar (.ics)".into(), "ics".into()), ("Refresh every jam from itch.io".into(), "refreshall".into())]
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) = ["ics", "refreshall"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
}

impl Drop for Jams {
    fn drop(&mut self) {
        if self.dirty_at.is_some() {
            self.save();
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/jams/tabs/jams/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/modules/jams/tabs/jams/adding_tests.rs"]
mod adding_tests;
