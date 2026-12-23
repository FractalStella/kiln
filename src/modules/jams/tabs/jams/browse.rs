use super::{Img, NSFW, Page, elide, fetch, get, guess_nsfw, nice, now, open_url, parse_dt, span, store};
use crate::{
    modules::{Level, notify},
    theme,
};
use anyhow::Context as _;
use eframe::egui::{self, Color32, Rect, Stroke, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub(super) struct Listed {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub short: String,
    pub start: i64,
    pub end: i64,
    pub voting: i64,
    pub joined: u32,
    pub ranked: bool,
    pub no_ai: bool,
    pub featured: bool,
    pub hue: f32,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub(super) struct Info {
    pub host: String,
    pub nsfw: u8,
    pub nsfw_hint: String,
    pub theme: String,
    pub theme_optional: bool,
    pub rules: String,
    pub banner: bool,
    pub checked: i64,
}
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Cache {
    list: Vec<Listed>,
    listed_at: i64,
    info: HashMap<String, Info>,
}
pub(super) struct Pick {
    pub l: Listed,
    pub info: Option<Info>,
    pub banner: Option<(u32, u32, Arc<Vec<u8>>, Arc<Vec<u8>>)>,
}

const WHEN: [&str; 4] = ["Open to join", "Running now", "Starting this week", "Starting later"];
const LOOK: [&str; 2] = ["List", "Calendar"];
const NSFW_F: [&str; 4] = ["Any", "NSFW allowed", "No NSFW", "Not checked / not mentioned"];
const SORT: [&str; 6] = ["Starting soonest", "Ending soonest", "Most joined", "Shortest", "Longest", "Already started"];

pub(super) struct Browse {
    cache: Cache,
    loaded: bool,
    thumbs: HashMap<String, Img>,
    q: String,
    when: u8,
    min_days: f32,
    max_days: f32,
    look: u8,
    nsfw: u8,
    ranked: bool,
    no_ai: bool,
    hide_mine: bool,
    sort: u8,
    pub sel: Option<String>,
    list_rx: Option<mpsc::Receiver<anyhow::Result<Vec<Listed>>>>,
    // Why the last reading of the calendar failed.
    list_err: Option<String>,
    check_rx: Option<mpsc::Receiver<(String, anyhow::Result<Page>)>>,
    stop: Arc<AtomicBool>,
    checking: (usize, usize),
    queue_one: Vec<String>,
}
impl Default for Browse {
    fn default() -> Self {
        Browse {
            cache: Cache::default(),
            loaded: false,
            thumbs: HashMap::new(),
            q: String::new(),
            when: 0,
            min_days: 0.0,
            max_days: 0.0,
            look: 0,
            nsfw: 0,
            ranked: false,
            no_ai: false,
            hide_mine: false,
            sort: 0,
            sel: None,
            list_rx: None,
            list_err: None,
            check_rx: None,
            stop: Arc::new(AtomicBool::new(false)),
            checking: (0, 0),
            queue_one: vec![],
        }
    }
}

fn parse_list(html: &str) -> anyhow::Result<Vec<Listed>> {
    let k = html.find("FilteredJamCalendar(").context("itch.io changed its jams page: no calendar found")? + "FilteredJamCalendar(".len();
    let v: serde_json::Value = serde_json::Deserializer::from_str(&html[k..])
        .into_iter::<serde_json::Value>()
        .next()
        .context("empty calendar")?
        .map_err(|e| anyhow::anyhow!("couldn't read the calendar: {e}"))?;
    let s = |j: &serde_json::Value, k: &str| j[k].as_str().unwrap_or("").to_string();
    let d = |j: &serde_json::Value, k: &str| j[k].as_str().and_then(parse_dt).unwrap_or(0);
    Ok(v["jams"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|j| Listed {
                    id: j["id"].as_u64().unwrap_or(0),
                    url: format!("https://itch.io{}", s(j, "url")),
                    title: s(j, "title"),
                    short: s(j, "short_text"),
                    start: d(j, "start_date"),
                    end: d(j, "end_date"),
                    voting: d(j, "voting_end_date"),
                    joined: j["joined"].as_u64().unwrap_or(0) as u32,
                    ranked: j["ranked"].as_bool().unwrap_or(false),
                    no_ai: j["no_ai"].as_bool().unwrap_or(false),
                    featured: j["featured"].as_u64().unwrap_or(0) > 0,
                    hue: j["hue"].as_f64().unwrap_or(20.0) as f32,
                })
                .collect()
        })
        .unwrap_or_default())
}
fn hue_col(h: f32) -> Color32 {
    // The groups run around the colour wheel, so a hue picks the group nearest to it.
    crate::theme::GROUPS[((h / 360.0).rem_euclid(1.0) * 8.0).round() as usize % 8]
}
fn length(l: &Listed) -> i64 {
    if l.start > 0 && l.end > l.start { l.end - l.start } else { 0 }
}
fn length_text(s: i64) -> String {
    if s == 0 {
        "?".into()
    } else if s <= 4 * 86400 {
        format!("{}h", (s + 1800) / 3600)
    } else {
        format!("{} days", (s + 43200) / 86400)
    }
}
fn fits_length(secs: i64, min_days: f32, max_days: f32) -> bool {
    (min_days <= 0.0 || secs as f32 >= min_days.round() * 86400.0)
        && (max_days <= 0.0 || (secs > 0 && secs as f32 <= max_days.round() * 86400.0 + 3600.0))
}
fn nsfw_badge(l: &Listed, info: Option<&Info>) -> (String, Color32, u8) {
    let col = |v: u8| match v {
        1 => theme::SUCCESS,
        2 => theme::DECORATION,
        3 => theme::DANGER,
        _ => theme::TEXT_MUTED,
    };
    match info.filter(|i| i.checked > 0) {
        Some(i) if i.nsfw != 0 => (format!("NSFW: {}", NSFW[i.nsfw as usize % 4]), col(i.nsfw), if i.nsfw == 3 { 3 } else { 1 }),
        Some(_) => ("NSFW: not mentioned".into(), theme::TEXT_MUTED, 0),
        None => match guess_nsfw(&format!("{}. {}", l.title, l.short)) {
            Some((v, _)) if v != 0 => (format!("NSFW: {} (from title)", NSFW[v as usize % 4]), col(v), if v == 3 { 3 } else { 1 }),
            _ => ("NSFW: not checked".into(), theme::TEXT_MUTED, 0),
        },
    }
}
impl Browse {
    fn path() -> Option<std::path::PathBuf> {
        store().map(|d| d.join("browse.json"))
    }
    fn ensure_loaded(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if let Some(c) = Self::path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice::<Cache>(&b).ok()) {
            self.cache = c;
        }
        if let Some(dir) = store().map(|d| d.join("browse_img")) {
            for (url, i) in &self.cache.info {
                if !i.banner {
                    continue;
                }
                let Some(l) = self.cache.list.iter().find(|l| l.url == *url) else { continue };
                if let Some(png) = std::fs::read(dir.join(format!("{}.png", l.id))).ok() {
                    if let Some((w, h, px)) = crate::imgfmt::decode_rgba(&png) {
                        self.thumbs.insert(url.clone(), Img { png: Arc::new(png), rgba: Arc::new(px), w, h, tex: None });
                    }
                }
            }
        }
        if now() - self.cache.listed_at > 3 * 3600 {
            self.reload();
        }
    }
    fn save(&self) {
        let Some(p) = Self::path() else { return };
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        let _ = std::fs::write(&p, serde_json::to_vec(&self.cache).unwrap_or_default());
    }
    fn reload(&mut self) {
        if self.list_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = crate::ui::files::ctx();
        std::thread::spawn(move || {
            let r = get("https://itch.io/jams").and_then(|b| parse_list(&String::from_utf8_lossy(&b)));
            let _ = tx.send(r);
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
        self.list_rx = Some(rx);
    }
    fn check(&mut self, urls: Vec<String>) {
        if urls.is_empty() {
            return;
        }
        if self.check_rx.is_some() {
            self.queue_one.extend(urls);
            return;
        }
        self.stop = Arc::new(AtomicBool::new(false));
        let stop = self.stop.clone();
        let (tx, rx) = mpsc::channel();
        let ctx = crate::ui::files::ctx();
        self.checking = (0, urls.len());
        std::thread::spawn(move || {
            for u in urls {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let r = fetch(&u);
                if tx.send((u, r)).is_err() {
                    break;
                }
                if let Some(c) = &ctx {
                    c.request_repaint();
                }
            }
        });
        self.check_rx = Some(rx);
    }
    fn receive(&mut self) {
        if let Some(rx) = &self.list_rx {
            match rx.try_recv() {
                Ok(Ok(v)) => {
                    self.list_err = None;
                    self.cache.list = v;
                    self.cache.listed_at = now();
                    self.list_rx = None;
                    self.save();
                }
                Ok(Err(e)) => {
                    let raw = format!("{e:#}");
                    // With nothing to show, the page itself says it; otherwise a notice does.
                    if !self.cache.list.is_empty() {
                        let what = format!("Couldn't reach itch.io. {}", crate::util::text::network_advice(&raw));
                        crate::modules::notify_detail(Level::Error, what, Some(raw.clone()));
                    }
                    self.list_err = Some(raw);
                    self.list_rx = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.list_rx = None,
                _ => {}
            }
        }
        let mut got = vec![];
        let mut ended = false;
        if let Some(rx) = &self.check_rx {
            loop {
                match rx.try_recv() {
                    Ok(x) => got.push(x),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(_) => {
                        ended = true;
                        break;
                    }
                }
            }
        }
        for (url, r) in got {
            self.checking.0 += 1;
            match r {
                Ok(p) => {
                    let id = self.cache.list.iter().find(|l| l.url == url).map(|l| l.id);
                    let mut banner = false;
                    if let (Some((w, h, px, _)), Some(id)) = (p.banner, id) {
                        if let Some(img) = image::RgbaImage::from_raw(w, h, px) {
                            let im = image::DynamicImage::ImageRgba8(img);
                            let im = if w > 360 { im.thumbnail(360, 360 * h / w.max(1)) } else { im };
                            let r = im.to_rgba8();
                            let (w, h) = (r.width(), r.height());
                            let px = r.into_raw();
                            let png = crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8).unwrap_or_default();
                            if let Some(dir) = store().map(|d| d.join("browse_img")) {
                                let _ = std::fs::create_dir_all(&dir);
                                let _ = std::fs::write(dir.join(format!("{id}.png")), &png);
                            }
                            self.thumbs.insert(url.clone(), Img { png: Arc::new(png), rgba: Arc::new(px), w, h, tex: None });
                            banner = true;
                        }
                    }
                    let (nsfw, hint) = p.nsfw.unwrap_or((0, String::new()));
                    self.cache.info.insert(
                        url,
                        Info {
                            host: p.host,
                            nsfw,
                            nsfw_hint: hint,
                            theme: p.theme.unwrap_or_default(),
                            theme_optional: p.theme_optional,
                            rules: p.rules.chars().take(6000).collect(),
                            banner,
                            checked: now(),
                        },
                    );
                }
                Err(e) => {
                    if self.checking.1 <= 1 {
                        notify(Level::Warn, format!("{e:#}"))
                    }
                }
            }
        }
        if ended {
            self.check_rx = None;
            self.save();
            let q = std::mem::take(&mut self.queue_one);
            self.check(q);
        }
    }
    fn shown(&self, t: i64, mine: &[String]) -> Vec<usize> {
        let q = self.q.trim().to_lowercase();
        let mut v: Vec<usize> = (0..self.cache.list.len())
            .filter(|k| {
                let l = &self.cache.list[*k];
                let info = self.cache.info.get(&l.url);
                if l.end <= t {
                    return false;
                }
                let when = match self.when {
                    1 => l.start <= t,
                    2 => l.start > t && l.start <= t + 7 * 86400,
                    3 => l.start > t + 7 * 86400,
                    _ => true,
                };
                let len_ok = fits_length(length(l), self.min_days, self.max_days);
                let started_ok = match self.sort {
                    0 => l.start > t,
                    5 => l.start <= t,
                    _ => true,
                };
                let nv = nsfw_badge(l, info).2;
                let n_ok = match self.nsfw {
                    1 => nv == 1,
                    2 => nv == 3,
                    3 => nv == 0,
                    _ => true,
                };
                let text = q.is_empty()
                    || l.title.to_lowercase().contains(&q)
                    || l.short.to_lowercase().contains(&q)
                    || info.is_some_and(|i| i.theme.to_lowercase().contains(&q) || i.host.to_lowercase().contains(&q));
                when && started_ok
                    && len_ok
                    && n_ok
                    && text
                    && (!self.ranked || l.ranked)
                    && (!self.no_ai || l.no_ai)
                    && (!self.hide_mine || !mine.contains(&l.url))
            })
            .collect();
        let l = &self.cache.list;
        match self.sort {
            1 => v.sort_by_key(|k| l[*k].end),
            2 => v.sort_by_key(|k| std::cmp::Reverse(l[*k].joined)),
            3 => v.sort_by_key(|k| length(&l[*k])),
            4 => v.sort_by_key(|k| std::cmp::Reverse(length(&l[*k]))),
            5 => v.sort_by_key(|k| (std::cmp::Reverse(l[*k].start), l[*k].end)),
            _ => v.sort_by_key(|k| (l[*k].start, l[*k].end)),
        }
        v
    }

    fn calendar(&mut self, ui: &mut egui::Ui, rows: &[usize], now_at: i64, mine: &[String]) {
        const DAY: f32 = 30.0;
        const LANE: f32 = 26.0;
        const HEAD: f32 = 36.0;
        const BACK: i64 = 7;
        const AHEAD: i64 = 75;
        let today = (now_at + super::offset()).div_euclid(86400);
        let first = today - BACK;
        let at = |s: i64| ((s + super::offset()) as f64 / 86400.0 - first as f64) as f32 * DAY;
        let mut order: Vec<usize> = rows.iter().copied().filter(|k| self.cache.list[*k].end > 0).take(400).collect();
        order.sort_by_key(|k| (self.cache.list[*k].start, self.cache.list[*k].end));
        let mut lanes: Vec<f32> = vec![];
        let width = (BACK + AHEAD) as f32 * DAY;
        let placed: Vec<(usize, usize, f32, f32)> = order
            .into_iter()
            .map(|k| {
                let l = &self.cache.list[k];
                let a = at(l.start).clamp(0.0, width - 20.0);
                let z = at(l.end).clamp(a + 18.0, width);
                let lane = lanes.iter().position(|used| *used + 4.0 <= a).unwrap_or_else(|| {
                    lanes.push(0.0);
                    lanes.len() - 1
                });
                lanes[lane] = z.max(a + 90.0);
                (k, lane, a, z)
            })
            .collect();
        egui::ScrollArea::both().id_salt("br_calendar").auto_shrink([false, false]).show_viewport(ui, |ui, seen| {
            let size = vec2(width, HEAD + lanes.len().max(1) as f32 * LANE + 8.0);
            let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            let p = ui.painter_at(ui.clip_rect());
            let head_y = r.min.y + seen.min.y.max(0.0);
            for d in 0..(BACK + AHEAD) {
                let x = r.min.x + d as f32 * DAY;
                let day = first + d;
                let (_, m, dd) = crate::util::time::civil(day);
                let weekend = (day + 3).rem_euclid(7) >= 5;
                if weekend {
                    p.rect_filled(Rect::from_min_size(pos2(x, r.min.y), vec2(DAY, size.y)), 0.0, theme::BAR);
                }
                p.line_segment([pos2(x, r.min.y), pos2(x, r.max.y)], Stroke::new(1.0, theme::SEPARATOR.gamma_multiply(0.5)));
                let _ = (m, dd);
            }
            for (k, lane, a, z) in &placed {
                let l = &self.cache.list[*k];
                let bar = Rect::from_min_max(
                    pos2(r.min.x + a, r.min.y + HEAD + *lane as f32 * LANE),
                    pos2(r.min.x + z, r.min.y + HEAD + *lane as f32 * LANE + LANE - 5.0),
                );
                if !ui.is_rect_visible(bar.expand2(vec2(100.0, 0.0))) {
                    continue;
                }
                let resp =
                    crate::theme::kit::name(ui, ui.interact(bar, ui.scope_id().with(("br_bar", l.id)), egui::Sense::click()), "Jam bar");
                let on = self.sel.as_deref() == Some(&l.url);
                let col = hue_col(l.hue);
                p.rect_filled(bar, 5.0, col.gamma_multiply(if resp.hovered() || on { 0.75 } else { 0.45 }));
                if on || mine.contains(&l.url) {
                    p.rect_stroke(bar, 5.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
                }
                let label_from = bar.left().max(ui.clip_rect().left()) + 6.0;
                p.with_clip_rect(bar.intersect(ui.clip_rect())).text(
                    pos2(label_from, bar.center().y),
                    egui::Align2::LEFT_CENTER,
                    &l.title,
                    egui::FontId::proportional(crate::theme::text::BODY),
                    crate::theme::TEXT,
                );
                if resp
                    .on_hover_text(format!(
                        "{}\nStarts {}\nSubmissions close {}\n{} · {} joined",
                        l.title,
                        nice(l.start),
                        nice(l.end),
                        length_text(length(l)),
                        l.joined
                    ))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    self.sel = Some(l.url.clone());
                }
            }
            let nx = r.min.x + at(now_at);
            p.line_segment([pos2(nx, r.min.y), pos2(nx, r.max.y)], Stroke::new(2.0, theme::ACCENT));
            p.rect_filled(Rect::from_min_size(pos2(r.min.x, head_y), vec2(width, HEAD - 6.0)), 0.0, theme::BACKGROUND);
            for d in 0..(BACK + AHEAD) {
                let x = r.min.x + d as f32 * DAY + DAY * 0.5;
                let day = first + d;
                let (_, m, dd) = crate::util::time::civil(day);
                if dd == 1 || d == 0 {
                    p.text(
                        pos2(x - DAY * 0.4, head_y + 2.0),
                        egui::Align2::LEFT_TOP,
                        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(m as usize).clamp(1, 12) - 1],
                        egui::FontId::new(crate::theme::text::SMALL, theme::semibold()),
                        theme::TEXT_SECONDARY,
                    );
                }
                p.text(
                    pos2(x, head_y + 16.0),
                    egui::Align2::CENTER_TOP,
                    dd.to_string(),
                    egui::FontId::proportional(crate::theme::text::SMALL),
                    if day == today { theme::ACCENT } else { theme::TEXT_MUTED },
                );
            }
        });
    }

    pub(super) fn ui(&mut self, ui: &mut egui::Ui, mine: &[String]) -> Option<Pick> {
        self.ensure_loaded();
        self.receive();
        let ctx = ui.ctx().clone();
        let t = now();
        let mut pick = None;
        if let Some(u) = self.sel.clone() {
            if !self.cache.info.contains_key(&u) && self.check_rx.is_none() {
                self.check(vec![u]);
            }
        }
        for (k, m) in self.thumbs.iter_mut() {
            if m.tex.is_none() {
                m.tex = Some(crate::ui::texture::upload(
                    &ctx,
                    format!("browse_{k}"),
                    [m.w as usize, m.h as usize],
                    &m.rgba,
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
        let rows = self.shown(t, mine);
        egui::Panel::top("browse_top").frame(theme::bar_card()).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(crate::theme::kit::TextEdit::singleline(&mut self.q).hint_text("Search titles, themes, hosts").desired_width(220.0));
                let combo = |ui: &mut egui::Ui, id: &str, v: &mut u8, opts: &[&str], w: f32| {
                    crate::theme::kit::ComboBox::from_id_salt(id).selected_text(opts[*v as usize % opts.len()]).width(w).show_ui(
                        ui,
                        |ui| {
                            for (n, o) in opts.iter().enumerate() {
                                crate::theme::kit::selectable_value(ui, v, n as u8, *o);
                            }
                        },
                    );
                };
                combo(ui, "br_when", &mut self.when, &WHEN, 140.0);
                ui.add(
                    crate::theme::kit::DragValue::new(&mut self.min_days)
                        .range(0.0..=365.0)
                        .speed(0.2)
                        .max_decimals(0)
                        .prefix("min ")
                        .suffix(" d"),
                )
                .on_hover_text("Shortest jam to show, in days (0 = no limit)");
                ui.add(
                    crate::theme::kit::DragValue::new(&mut self.max_days)
                        .range(0.0..=365.0)
                        .speed(0.2)
                        .max_decimals(0)
                        .prefix("max ")
                        .suffix(" d"),
                )
                .on_hover_text("Longest jam to show, in days (0 = no limit)");
                combo(ui, "br_nsfw", &mut self.nsfw, &NSFW_F, 150.0);
                combo(ui, "br_sort", &mut self.sort, &SORT, 130.0);
                theme::segmented(
                    ui,
                    &mut self.look,
                    &[(0u8, LOOK[0], "One row per jam"), (1, LOOK[1], "Jams as bars over the coming weeks, like the itch.io calendar")],
                );
                crate::theme::kit::toggle_value(ui, &mut self.ranked, "Ranked").on_hover_text("Entries are rated and ranked");
                crate::theme::kit::toggle_value(ui, &mut self.no_ai, "No AI").on_hover_text("The host bans generative AI");
                crate::theme::kit::toggle_value(ui, &mut self.hide_mine, "Hide mine").on_hover_text("Hide jams already in My jams");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            self.list_rx.is_none(),
                            crate::theme::kit::Button::new(if self.list_rx.is_some() { "Loading…" } else { "Reload" }),
                        )
                        .on_disabled_hover_text("Already loading")
                        .on_hover_text(if self.cache.listed_at > 0 {
                            format!("List read {}", nice(self.cache.listed_at))
                        } else {
                            String::new()
                        })
                        .clicked()
                    {
                        self.reload();
                    }
                    if self.check_rx.is_some() {
                        if crate::theme::btn(ui, "Stop").clicked() {
                            self.stop.store(true, Ordering::Relaxed);
                            self.queue_one.clear();
                        }
                        ui.add(
                            crate::theme::look::progress(self.checking.0 as f32 / self.checking.1.max(1) as f32)
                                .desired_width(110.0)
                                .text(format!("Checking {}/{}", self.checking.0, self.checking.1)),
                        );
                    } else {
                        let todo: Vec<String> = rows
                            .iter()
                            .map(|k| self.cache.list[*k].url.clone())
                            .filter(|u| !self.cache.info.contains_key(u))
                            .take(40)
                            .collect();
                        if ui
                            .add_enabled(!todo.is_empty(), crate::theme::kit::Button::new(format!("Check shown ({})", todo.len())))
                            .on_disabled_hover_text("Every jam shown is already checked")
                            .on_hover_text("Reads rules, theme, host and banner for up to 40 jams. A few seconds each.")
                            .clicked()
                        {
                            self.check(todo);
                        }
                    }
                });
            });
        });
        if let Some(u) = self.sel.clone() {
            if let Some(l) = self.cache.list.iter().find(|l| l.url == u).cloned() {
                let info = self.cache.info.get(&u).cloned();
                let have = mine.contains(&u);
                let loading = info.is_none();
                egui::Panel::right("browse_detail").default_size(360.0).size_range(300.0..=520.0).frame(theme::card()).show(ui, |ui| {
                    theme::fixed_panel(ui, |ui| {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                            let head = |s: &str| {
                                egui::RichText::new(s)
                                    .font(egui::FontId::new(crate::theme::text::SMALL, theme::semibold()))
                                    .color(theme::TEXT_MUTED)
                            };
                            if let Some(tex) = self.thumbs.get(&u).and_then(|m| m.tex.clone()) {
                                let w = ui.available_width();
                                let sz = tex.size_vec2();
                                ui.add(
                                    egui::Image::new(&tex)
                                        .fit_to_exact_size(vec2(w, (w * sz.y / sz.x.max(1.0)).min(170.0)))
                                        .maintain_aspect_ratio(true)
                                        .corner_radius(6.0),
                                );
                            }
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(&l.title)
                                        .font(egui::FontId::new(crate::theme::text::HEADING, theme::semibold()))
                                        .color(theme::TEXT),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                                    if crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                                        self.sel = None;
                                    }
                                });
                            });
                            if let Some(i) = &info {
                                if !i.host.is_empty() {
                                    ui.label(egui::RichText::new(format!("Hosted by {}", i.host)).small().color(theme::TEXT_MUTED));
                                }
                            }
                            if !l.short.is_empty() {
                                ui.label(egui::RichText::new(&l.short).color(theme::TEXT_SECONDARY));
                            }
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if have {
                                    ui.add_enabled(false, crate::theme::kit::Button::new("In My jams ✓"))
                                        .on_disabled_hover_text("It is already in My jams");
                                } else if crate::theme::btn(ui, "Add to My jams").clicked() {
                                    pick = Some(Pick {
                                        banner: self.thumbs.get(&u).map(|m| (m.w, m.h, m.rgba.clone(), m.png.clone())),
                                        info: info.clone(),
                                        l: l.clone(),
                                    });
                                }
                                if crate::theme::btn(ui, "Open on itch.io").clicked() {
                                    open_url(&l.url);
                                }
                            });
                            ui.add_space(6.0);
                            ui.label(head("WHEN"));
                            egui::Grid::new("br_dates").num_columns(2).spacing(vec2(10.0, 4.0)).show(ui, |ui| {
                                for (k, v) in [("Starts", l.start), ("Submissions close", l.end), ("Voting ends", l.voting)] {
                                    if v > 0 {
                                        ui.label(egui::RichText::new(k).color(theme::TEXT_SECONDARY));
                                        ui.label(nice(v));
                                        ui.end_row();
                                    }
                                }
                                ui.label(egui::RichText::new("Length").color(theme::TEXT_SECONDARY));
                                ui.label(length_text(length(&l)));
                                ui.end_row();
                                ui.label(egui::RichText::new("Joined").color(theme::TEXT_SECONDARY));
                                ui.label(l.joined.to_string());
                                ui.end_row();
                            });
                            ui.add_space(6.0);
                            ui.label(head("Rules at a glance"));
                            let (nt, nc, _) = nsfw_badge(&l, info.as_ref());
                            ui.label(egui::RichText::new(&nt).color(nc));
                            if loading {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(egui::RichText::new("Reading the jam page…").small().color(theme::TEXT_MUTED));
                                });
                            }
                            if let Some(i) = &info {
                                if !i.nsfw_hint.is_empty() {
                                    ui.label(egui::RichText::new(format!("“{}”", i.nsfw_hint)).small().italics().color(theme::TEXT_MUTED));
                                }
                                let th = match (i.theme.is_empty(), i.theme_optional) {
                                    (true, false) => "Theme: not out yet / not found".to_string(),
                                    (true, true) => "Optional theme".into(),
                                    (false, false) => format!("Theme: {}", i.theme),
                                    (false, true) => format!("Optional theme: {}", i.theme),
                                };
                                ui.label(egui::RichText::new(th).color(theme::INFO));
                            }
                            ui.horizontal_wrapped(|ui| {
                                if l.ranked {
                                    ui.label(egui::RichText::new("Ranked").small().color(theme::DECORATION));
                                }
                                if l.no_ai {
                                    ui.label(egui::RichText::new("No generative AI").small().color(theme::TEXT_SECONDARY));
                                }
                                if l.featured {
                                    ui.label(egui::RichText::new("Featured").small().color(theme::ACCENT));
                                }
                            });
                            ui.label(
                                egui::RichText::new("NSFW and theme are read from the rules text; check the page before you submit")
                                    .small()
                                    .color(theme::TEXT_MUTED),
                            );
                            if let Some(i) = &info {
                                if crate::theme::small(ui, "Read the page again").clicked() {
                                    self.cache.info.remove(&u);
                                }
                                if !i.rules.is_empty() {
                                    egui::CollapsingHeader::new(head("Rules from the jam page"))
                                        .id_salt("br_rules")
                                        .default_open(true)
                                        .show(ui, |ui| {
                                            egui::Frame::new()
                                                .fill(theme::BACKGROUND)
                                                .corner_radius(6.0)
                                                .inner_margin(egui::Margin::same(8))
                                                .show(ui, |ui| {
                                                    ui.set_width(ui.available_width());
                                                    ui.label(
                                                        egui::RichText::new(&i.rules)
                                                            .size(crate::theme::text::BODY)
                                                            .color(theme::TEXT_SECONDARY),
                                                    );
                                                });
                                        });
                                }
                            }
                        });
                    })
                });
            }
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(egui::Margin::same(12))).show(
            ui,
            |ui| {
                if self.cache.list.is_empty() {
                    let mut retry = false;
                    if let Some(raw) = self.list_err.as_ref().filter(|_| self.list_rx.is_none()) {
                        let advice = crate::util::text::network_advice(raw);
                        let rect = ui.available_rect_before_wrap();
                        retry = theme::error_state(ui, rect, "Couldn't reach itch.io", advice, raw) == Some(0);
                    } else {
                        ui.add_space(60.0);
                        ui.vertical_centered(|ui| {
                            if self.list_rx.is_some() {
                                ui.spinner();
                                ui.label("Reading the jam calendar from itch.io…");
                            } else {
                                crate::theme::empty_note(ui, "star", "No jams loaded", "Press Reload.");
                            }
                        });
                    }
                    if retry {
                        self.list_err = None;
                        self.reload();
                    }
                    return;
                }
                if self.look == 1 {
                    ui.label(egui::RichText::new(format!("{} jams", rows.len())).small().color(theme::TEXT_MUTED));
                    ui.add_space(4.0);
                    self.calendar(ui, &rows, t, mine);
                    return;
                }
                ui.label(
                    egui::RichText::new(format!("{} jams  ·  bar = the next 4 weeks, orange line = now", rows.len()))
                        .small()
                        .color(theme::TEXT_MUTED),
                );
                ui.add_space(4.0);
                let rh = 70.0;
                let span_w = 200.0f32;
                let horizon = 28 * 86400;
                egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, rh, rows.len(), |ui, range| {
                    for k in &rows[range] {
                        let l = &self.cache.list[*k];
                        let info = self.cache.info.get(&l.url);
                        let w = ui.available_width();
                        let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(w, rh - 6.0), egui::Sense::click(), "Jam");
                        let on = self.sel.as_deref() == Some(&l.url);
                        let p = ui.painter_at(r);
                        crate::theme::look::tile(&p, r, crate::theme::look::State::row(on, resp.hovered()), theme::BAR);
                        p.rect_filled(
                            Rect::from_min_size(r.min, vec2(4.0, r.height())),
                            egui::CornerRadius { nw: 8, sw: 8, ne: 0, se: 0 },
                            hue_col(l.hue),
                        );
                        let x0 = r.min.x + 14.0;
                        let text_w = (w - span_w - 40.0 - 120.0).max(120.0);
                        let mut tx = x0;
                        if let Some(tex) = self.thumbs.get(&l.url).and_then(|m| m.tex.as_ref()) {
                            let tr = Rect::from_min_size(pos2(x0, r.min.y + 7.0), vec2(88.0, rh - 20.0));
                            let sz = tex.size_vec2();
                            let a = sz.x / sz.y.max(1.0);
                            let ta = tr.width() / tr.height();
                            let uv = if a > ta {
                                let f = ta / a;
                                Rect::from_min_max(pos2(0.5 - f / 2.0, 0.0), pos2(0.5 + f / 2.0, 1.0))
                            } else {
                                let f = a / ta;
                                Rect::from_min_max(pos2(0.0, 0.5 - f / 2.0), pos2(1.0, 0.5 + f / 2.0))
                            };
                            p.image(tex.id(), tr, uv, crate::theme::NO_TINT);
                            tx += 98.0;
                        }
                        let tw = text_w - (tx - x0);
                        let tf = egui::FontId::new(crate::theme::text::BODY, theme::semibold());
                        p.text(pos2(tx, r.min.y + 8.0), egui::Align2::LEFT_TOP, elide(ui, &l.title, &tf, tw), tf, theme::TEXT);
                        let sf = egui::FontId::proportional(crate::theme::text::BODY);
                        let host =
                            info.map(|i| i.host.as_str()).filter(|h| !h.is_empty()).map(|h| format!("by {h}  ·  ")).unwrap_or_default();
                        p.text(
                            pos2(tx, r.min.y + 27.0),
                            egui::Align2::LEFT_TOP,
                            elide(ui, &format!("{host}{}", l.short), &sf, tw),
                            sf,
                            theme::TEXT_MUTED,
                        );
                        let mut cx = tx;
                        let cy = r.min.y + 45.0;
                        cx += crate::theme::kit::chip_at(&p, pos2(cx, cy), &length_text(length(l)), theme::TEXT_SECONDARY).width()
                            + theme::SPACE_S;
                        cx += crate::theme::kit::chip_at(&p, pos2(cx, cy), &format!("{} joined", l.joined), theme::TEXT_SECONDARY).width()
                            + theme::SPACE_S;
                        let (nt, nc, _) = nsfw_badge(l, info);
                        cx += crate::theme::kit::chip_at(&p, pos2(cx, cy), &nt, nc).width() + theme::SPACE_S;
                        if let Some(i) = info {
                            if !i.theme.is_empty() || i.theme_optional {
                                let th = if i.theme.is_empty() {
                                    "Optional theme".to_string()
                                } else {
                                    format!(
                                        "{}{}",
                                        if i.theme_optional { "Optional: " } else { "Theme: " },
                                        i.theme.chars().take(24).collect::<String>()
                                    )
                                };
                                cx += crate::theme::kit::chip_at(&p, pos2(cx, cy), &th, theme::INFO).width() + theme::SPACE_S;
                            }
                        }
                        if l.ranked {
                            cx += crate::theme::kit::chip_at(&p, pos2(cx, cy), "Ranked", theme::DECORATION).width() + theme::SPACE_S;
                        }
                        if l.no_ai {
                            cx += crate::theme::kit::chip_at(&p, pos2(cx, cy), "No AI", theme::TEXT_SECONDARY).width() + theme::SPACE_S;
                        }
                        if mine.contains(&l.url) {
                            crate::theme::kit::chip_at(&p, pos2(cx, cy), "In My jams ✓", theme::ACCENT);
                        }
                        let sx = r.max.x - span_w - 14.0;
                        let (st, sc) = if l.start > t {
                            (format!("Starts in {}", span(l.start - t)), theme::TEXT_SECONDARY)
                        } else {
                            let left = l.end - t;
                            (
                                format!("{} left", span(left)),
                                if left < 86400 {
                                    theme::DANGER
                                } else if left < 3 * 86400 {
                                    theme::ACCENT
                                } else {
                                    theme::DECORATION
                                },
                            )
                        };
                        p.text(
                            pos2(r.max.x - 14.0, r.min.y + 9.0),
                            egui::Align2::RIGHT_TOP,
                            &st,
                            egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
                            sc,
                        );
                        p.text(
                            pos2(r.max.x - 14.0, r.min.y + 27.0),
                            egui::Align2::RIGHT_TOP,
                            format!("ends {}", nice(l.end)),
                            egui::FontId::proportional(crate::theme::text::SMALL),
                            theme::TEXT_MUTED,
                        );
                        let br = Rect::from_min_size(pos2(sx, r.min.y + 48.0), vec2(span_w, 8.0));
                        p.rect_filled(br, 4.0, theme::BACKGROUND);
                        let fx = |s: i64| br.min.x + ((s - t) as f32 / horizon as f32).clamp(0.0, 1.0) * br.width();
                        let a = fx(l.start.max(t));
                        let b = fx(l.end);
                        if b > a {
                            p.rect_filled(Rect::from_min_max(pos2(a, br.min.y), pos2(b.max(a + 2.0), br.max.y)), 4.0, hue_col(l.hue));
                        }
                        if l.voting > l.end {
                            let c = fx(l.voting);
                            if c > b {
                                p.rect_filled(
                                    Rect::from_min_max(pos2(b, br.min.y + 2.0), pos2(c, br.max.y - 2.0)),
                                    3.0,
                                    crate::theme::GROUP_7.gamma_multiply(0.5),
                                );
                            }
                        }
                        p.line_segment([pos2(br.min.x, br.min.y - 3.0), pos2(br.min.x, br.max.y + 3.0)], Stroke::new(2.0, theme::ACCENT));
                        let resp = resp.on_hover_text(format!(
                            "{}\nStarts {}\nSubmissions close {}\nVoting ends {}",
                            l.title,
                            nice(l.start),
                            nice(l.end),
                            nice(l.voting)
                        ));
                        if resp.clicked() {
                            self.sel = Some(l.url.clone());
                        }
                        if resp.double_clicked() && !mine.contains(&l.url) {
                            pick = Some(Pick {
                                banner: self.thumbs.get(&l.url).map(|m| (m.w, m.h, m.rgba.clone(), m.png.clone())),
                                info: info.cloned(),
                                l: l.clone(),
                            });
                        }
                        ui.add_space(6.0);
                    }
                });
            },
        );
        if self.list_rx.is_some() || self.check_rx.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(300));
        }
        pick
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/jams/tabs/jams/browse/tests.rs"]
mod tests;
