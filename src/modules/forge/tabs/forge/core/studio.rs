use super::*;
use eframe::egui::RichText;
use std::collections::BTreeMap;

pub(super) struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1)
    }
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    pub fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[derive(Default, Clone)]
pub(super) struct Sim {
    pub pulls: u64,
    pub top: u64,
    pub mid: u64,
    pub featured: u64,
    pub lost_5050: u64,
    pub avg_gap: f64,
    pub max_gap: u64,
    pub counts: Vec<(String, u64)>,
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

pub(super) fn simulate(b: &Value, n: u64, seed: u64) -> Sim {
    let mut r = Rng::new(seed);
    let rates: Vec<(String, f64)> = b["rates"]
        .as_object()
        .map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_f64().unwrap_or(0.0))).collect())
        .unwrap_or_else(|| vec![("5".into(), 0.006), ("4".into(), 0.051), ("3".into(), 0.943)]);
    let top = b["top"].as_str().unwrap_or("5").to_string();
    let mid = b["mid"].as_str().unwrap_or("4").to_string();
    let p = &b["pity"];
    let hard = p["hard"].as_i64().unwrap_or(90);
    let soft = p["soft_start"].as_i64().unwrap_or(74);
    let step = p["soft_step"].as_f64().unwrap_or(0.06);
    let gmid = p["guarantee_mid_in"].as_i64().unwrap_or(10);
    let base_top = rates.iter().find(|x| x.0 == top).map(|x| x.1).unwrap_or(0.006);
    let featured_rate = b["featured_rate"].as_f64().unwrap_or(0.5);
    let feat = strs(&b["featured"][top.as_str()]);
    let pool_top = strs(&b["pool"][top.as_str()]);
    let (mut since_top, mut since_mid, mut lost) = (0i64, 0i64, false);
    let mut s = Sim::default();
    let mut gaps: Vec<u64> = vec![];
    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut gap = 0u64;
    for _ in 0..n {
        let k = since_top + 1;
        let mut rt = base_top;
        if soft > 0 && k >= soft {
            rt += (k - soft + 1) as f64 * step;
        }
        if hard > 0 && k >= hard {
            rt = 1.0;
        }
        let rarity = if r.f() < rt {
            top.clone()
        } else if gmid > 0 && since_mid + 1 >= gmid {
            mid.clone()
        } else {
            let rest: f64 = rates.iter().filter(|x| x.0 != top).map(|x| x.1).sum();
            let mut y = r.f() * rest;
            let mut pick = rates.last().map(|x| x.0.clone()).unwrap_or_default();
            for (kk, v) in rates.iter().filter(|x| x.0 != top) {
                y -= v;
                if y <= 0.0 {
                    pick = kk.clone();
                    break;
                }
            }
            pick
        };
        s.pulls += 1;
        gap += 1;
        since_top = if rarity == top { 0 } else { k };
        since_mid = if rarity == mid || rarity == top { 0 } else { since_mid + 1 };
        *counts.entry(rarity.clone()).or_insert(0) += 1;
        if rarity == mid {
            s.mid += 1;
        }
        if rarity == top {
            s.top += 1;
            gaps.push(gap);
            gap = 0;
            if !feat.is_empty() {
                if lost || r.f() < featured_rate {
                    s.featured += 1;
                    lost = false;
                } else if pool_top.iter().any(|i| !feat.contains(i)) {
                    lost = true;
                    s.lost_5050 += 1;
                } else {
                    s.featured += 1;
                }
            }
        }
    }
    s.max_gap = gaps.iter().copied().max().unwrap_or(0);
    s.avg_gap = if gaps.is_empty() { 0.0 } else { gaps.iter().sum::<u64>() as f64 / gaps.len() as f64 };
    s.counts = counts.into_iter().collect();
    s
}

pub(super) fn text_key(text: &str) -> String {
    format!("t_{}", &crate::util::text::sha256_hex(text.as_bytes())[..12])
}

pub(super) fn collect_texts(v: &Value, out: &mut BTreeMap<String, String>) {
    match v {
        Value::Object(o) => {
            if o.get("c").and_then(|c| c.as_str()) == Some("text") {
                if let Some(t) = o.get("text").and_then(|t| t.as_str()).filter(|t| !t.is_empty()) {
                    out.insert(text_key(t), t.to_string());
                }
            }
            if o.get("c").and_then(|c| c.as_str()) == Some("choice") {
                for opt in o.get("options").and_then(|x| x.as_array()).into_iter().flatten() {
                    if let Some(t) = opt.get("text").and_then(|t| t.as_str()).filter(|t| !t.is_empty()) {
                        out.insert(text_key(t), t.to_string());
                    }
                }
            }
            for x in o.values() {
                collect_texts(x, out);
            }
        }
        Value::Array(a) => {
            for x in a {
                collect_texts(x, out);
            }
        }
        _ => {}
    }
}

pub(super) fn extract_texts(project: &Path) -> BTreeMap<String, String> {
    let files = crate::util::files::source_files(&project.join("events"), &["json"]);
    let mut out = BTreeMap::new();
    for f in files {
        if let Ok(t) = std::fs::read_to_string(&f) {
            if let Ok(v) = serde_json::from_str::<Value>(&t) {
                collect_texts(&v, &mut out);
            }
        }
    }
    let read = |n: &str| std::fs::read_to_string(project.join("kiln").join(n)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    let mut add = |t: Option<&str>| {
        if let Some(t) = t.filter(|t| !t.trim().is_empty()) {
            out.insert(text_key(t), t.to_string());
        }
    };
    for c in super::cast_data::read(project) {
        add(c["name"].as_str());
        for clip in c["voice_clips"].as_array().into_iter().flatten() {
            add(clip["title"].as_str());
        }
    }
    if let Some(Value::Array(a)) = read("moments.json") {
        for m in &a {
            add(m["title"].as_str());
        }
    }
    let goals = super::goals_data::read(project);
    if !goals.is_empty() {
        for g in &goals {
            add(g["name"].as_str());
            add(g["desc"].as_str());
        }
        add(Some("Achievement"));
    }
    if let Some(g) = super::gacha_data::read(project) {
        for (_, it) in g["items"].as_object().into_iter().flatten() {
            add(it["name"].as_str());
        }
        for b in g["banners"].as_array().into_iter().flatten() {
            add(b["name"].as_str());
        }
        for (_, c) in g["currencies"].as_object().into_iter().flatten() {
            add(c["name"].as_str());
        }
    }
    super::po::extract_kit_texts(project, &mut out);
    super::po::extract_story_texts(project, &mut out);
    for text in super::pot::strings(project) {
        if !text.trim().is_empty() && text.chars().any(char::is_alphabetic) {
            out.insert(text_key(&text), text);
        }
    }
    out
}

pub(super) fn languages(project: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(project.join("kiln").join("i18n"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            (p.extension().and_then(|x| x.to_str()) == Some("po")).then(|| p.file_stem().unwrap().to_string_lossy().into_owned())
        })
        .collect();
    v.sort();
    v
}
/// A language's translations, read from the game's `kiln/i18n/<lang>.po` (keys are `text_key` of each line).
pub(super) fn read_table(project: &Path, lang: &str) -> BTreeMap<String, String> {
    let Ok(text) = std::fs::read_to_string(project.join("kiln").join("i18n").join(format!("{lang}.po"))) else { return BTreeMap::new() };
    let mut table = BTreeMap::new();
    super::po::import_po(&text, None, &mut table);
    super::loc_extra::import_po_plurals(lang, &text, &mut table);
    table
}
/// Writes `kiln/i18n/<lang>.po`, the file the game reads through Godot's own translations,
/// and lists every language's file in game.kgame so Godot loads them.
pub(super) fn write_table(
    project: &Path,
    lang: &str,
    source: &BTreeMap<String, String>,
    t: &BTreeMap<String, String>,
) -> anyhow::Result<()> {
    let d = project.join("kiln").join("i18n");
    std::fs::create_dir_all(&d)?;
    let pairs = super::loc_extra::plural_pairs(project, source);
    let body = super::po::to_po_notes(lang, source, t, false, &super::loc_extra::read_map(project, "_notes.json")).replacen(
        "\"Content-Transfer-Encoding: 8bit\\n\"\n",
        &format!("\"Content-Transfer-Encoding: 8bit\\n\"\n{}", super::loc_extra::plural_header(lang)),
        1,
    ) + &super::loc_extra::po_plurals(lang, &pairs, t, false);
    crate::util::files::save_file(d.join(format!("{lang}.po")), body)?;
    register_translations(project);
    Ok(())
}

/// Lists `kiln/i18n/*.po` in game.kgame (Localization > Translations) and the per-language
/// voice files as remaps: `<folder>/<lang>/<file>` or `<name>_<lang>.<ext>` next to the original.
pub(super) fn register_translations(project: &Path) {
    let langs = languages(project);
    let files: Vec<String> = langs.iter().map(|l| format!("\"res://kiln/i18n/{l}.po\"")).collect();
    let path = project.join(crate::project::godot::GAME_FILE);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut out =
        super::refs::ini_set(&text, "internationalization", "locale/translations", &format!("PackedStringArray({})", files.join(", ")));
    let mut remaps = voice_remaps(project, &langs);
    // A font per language is a remap of the project's main font (Project Settings > GUI > Theme > Custom Font).
    let main_font = text.lines().find_map(|l| l.trim().strip_prefix("theme/custom_font=")).map(|v| v.trim().trim_matches('"').to_string());
    if let Some(main) = main_font.filter(|m| m.starts_with("res://")) {
        for (lang, font) in super::loc_extra::read_map(project, "_fonts.json") {
            if langs.contains(&lang) && font.starts_with("res://") {
                remaps.entry(main.clone()).or_default().push((font, lang));
            }
        }
    }
    if !remaps.is_empty() {
        let entries: Vec<String> = remaps
            .iter()
            .map(|(from, to)| {
                let list: Vec<String> = to.iter().map(|(file, lang)| format!("\"{file}:{lang}\"")).collect();
                format!("\"{from}\": PackedStringArray({})", list.join(", "))
            })
            .collect();
        out = super::refs::ini_set(&out, "internationalization", "locale/translation_remaps", &format!("{{{}}}", entries.join(", ")));
    }
    if out != text {
        let _ = crate::util::files::save_file(&path, out);
    }
}

/// Voice files per language found next to their original: res:// original -> [(res:// file, language)].
pub(super) fn voice_remaps(project: &Path, langs: &[String]) -> BTreeMap<String, Vec<(String, String)>> {
    let mut out: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    let res = |p: &Path| p.strip_prefix(project).ok().map(|r| format!("res://{}", r.to_string_lossy().replace('\\', "/")));
    let mut files = vec![];
    crate::util::files::files_into(project, &crate::util::files::not_source, &|_| true, &mut files);
    for p in &files {
        let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
        if !["ogg", "wav", "mp3"].contains(&ext.as_str()) {
            continue;
        }
        let (Some(dir), Some(name), Some(stem)) = (p.parent(), p.file_name(), p.file_stem().and_then(|s| s.to_str())) else { continue };
        for lang in langs {
            for candidate in [dir.join(lang).join(name), dir.join(format!("{stem}_{lang}.{ext}"))] {
                if candidate.is_file()
                    && let (Some(from), Some(to)) = (res(p), res(&candidate))
                {
                    out.entry(from).or_default().push((to, lang.clone()));
                    break;
                }
            }
        }
    }
    out
}

fn csv_cell(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}
pub(super) fn to_csv(source: &BTreeMap<String, String>, table: &BTreeMap<String, String>) -> String {
    let mut s = String::from("key,source,translation\n");
    for (k, src) in source {
        s.push_str(&format!("{},{},{}\n", csv_cell(k), csv_cell(src), csv_cell(table.get(k).map(|x| x.as_str()).unwrap_or(""))));
    }
    s
}
pub(super) fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = vec![];
    let mut row: Vec<String> = vec![];
    let mut cell = String::new();
    let mut q = false;
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if q {
            if c == '"' {
                if it.peek() == Some(&'"') {
                    cell.push('"');
                    it.next();
                } else {
                    q = false;
                }
            } else {
                cell.push(c);
            }
        } else {
            match c {
                '"' => q = true,
                ',' => {
                    row.push(std::mem::take(&mut cell));
                }
                '\r' => {}
                '\n' => {
                    row.push(std::mem::take(&mut cell));
                    rows.push(std::mem::take(&mut row));
                }
                _ => cell.push(c),
            }
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}
pub(super) fn import_csv(text: &str, table: &mut BTreeMap<String, String>) -> usize {
    let mut n = 0;
    for r in parse_csv(text).into_iter().skip(1) {
        if r.len() >= 3 && r[0].starts_with("t_") && !r[2].is_empty() {
            table.insert(r[0].clone(), r[2].clone());
            n += 1;
        }
    }
    n
}

#[derive(Default)]
pub(super) struct Studio {
    pub loaded: bool,
    pub gacha: Value,
    pub gsel: usize,
    pub sim: Option<Sim>,
    pub sim_n: u64,
    pub msg: String,
    pub goals: Vec<Value>,
    pub source: BTreeMap<String, String>,
    pub source_rev: Option<u64>,
    pub langs: Vec<String>,
    pub lang: String,
    pub table: BTreeMap<String, String>,
    pub new_lang: String,
    pub filter: String,
    pub tdirty: bool,
    pub cover: Vec<(String, usize)>,
    pub gadd: bool,
}

impl Studio {
    pub fn load(&mut self, p: &Path) {
        self.gacha = super::gacha_data::read(p).unwrap_or_else(|| json!({"currencies": {"gems": {"name": "Gems", "start": 0}}, "items": {}, "banners": [], "daily": [], "stamina": {"max": 120, "regen_seconds": 360}}));
        self.goals = super::goals_data::read(p);
        self.source = extract_texts(p);
        self.langs = languages(p);
        self.cover = super::po::coverage(p, &self.source, &self.langs);
        if self.sim_n == 0 {
            self.sim_n = 100_000;
        }
        if self.lang.is_empty() || !self.langs.contains(&self.lang) {
            self.lang = self.langs.first().cloned().unwrap_or_default();
        }
        self.table = if self.lang.is_empty() { BTreeMap::new() } else { read_table(p, &self.lang) };
        self.loaded = true;
    }
}

fn row(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    theme::row(ui, |ui| {
        crate::theme::kit::row_label(ui, label, 150.0);
        add(ui);
    });
}

pub(super) fn gacha_ui(ui: &mut egui::Ui, st: &mut Studio, proj: &Path) {
    let mut save = false;
    theme::row(ui, |ui| {
        ui.vertical(|ui| { ui.set_width(160.0);
            let n = st.gacha["banners"].as_array().map(|a| a.len()).unwrap_or(0);
            for i in 0..n { let name = st.gacha["banners"][i]["name"].as_str().unwrap_or("banner").to_string(); if crate::theme::kit::selectable_label(ui, st.gsel == i, name).clicked() { st.gsel = i; st.sim = None; } }
            if crate::theme::btn(ui, "+ Banner").clicked() { st.gadd = true; }
            if std::mem::take(&mut st.gadd) { let id = format!("banner{}", n + 1); if let Some(a) = st.gacha["banners"].as_array_mut() { a.push(json!({"id": id, "name": "New banner", "cost": {"currency": "gems", "amount": 160}, "top": "5", "mid": "4", "rates": {"5": 0.006, "4": 0.051, "3": 0.943}, "pool": {"5": [], "4": [], "3": []}, "featured": {}, "featured_rate": 0.5, "pity": {"hard": 90, "soft_start": 74, "soft_step": 0.06, "guarantee_mid_in": 10}, "spark": 300})); } st.gsel = n; save = true; }
        });
        ui.separator();
        let sel = st.gsel;
        let has = st.gacha["banners"].get(sel).is_some();
        if has {
            ui.vertical(|ui| { let mut ch = false; let mut del = false;
            { let b = &mut st.gacha["banners"][sel];
              theme::section(ui, "Banner"); crate::theme::note(ui, crate::theme::Tone::Teal, "A banner is one pool you can pull from. The id is used by scripts, the name is what players see.
");               for (k, l) in [("id", "Id"), ("name", "Name")] { row(ui, l, |ui| { let mut s = b[k].as_str().unwrap_or("").to_string(); if ui.add(crate::theme::kit::TextEdit::singleline(&mut s).desired_width(200.0)).changed() { b[k] = json!(s); ch = true; } }); }
              theme::section(ui, "Price");               row(ui, "Cost per pull", |ui| { let mut a = b["cost"]["amount"].as_i64().unwrap_or(0); if ui.add(crate::theme::kit::DragValue::new(&mut a).range(0..=1_000_000)).changed() { b["cost"]["amount"] = json!(a); ch = true; } let mut c = b["cost"]["currency"].as_str().unwrap_or("gems").to_string(); if ui.add(crate::theme::kit::TextEdit::singleline(&mut c).desired_width(90.0)).changed() { b["cost"]["currency"] = json!(c); ch = true; } });
              theme::section(ui, "Odds"); crate::theme::note(ui, crate::theme::Tone::Teal, "Chance of each rarity on a normal pull, in percent. They should add up to 100."); 
              let keys: Vec<String> = b["rates"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
              for k in keys { row(ui, &format!("Rate of {k}-star (%)"), |ui| { let mut v = b["rates"][&k].as_f64().unwrap_or(0.0) * 100.0; if ui.add(crate::theme::kit::DragValue::new(&mut v).range(0.0..=100.0).speed(0.05).fixed_decimals(2)).changed() { b["rates"][&k] = json!(v / 100.0); ch = true; } }); }
              theme::section(ui, "Pity (guarantees)"); crate::theme::note(ui, crate::theme::Tone::Teal, "Pity guarantees a top item. Soft pity raises the odds before that."); 
              for (k, l, hi) in [("hard", "Hard pity (pulls)", 1000), ("soft_start", "Soft pity starts at", 1000), ("guarantee_mid_in", "Guaranteed 4-star every", 100)] { row(ui, l, |ui| { let mut v = b["pity"][k].as_i64().unwrap_or(0); if ui.add(crate::theme::kit::DragValue::new(&mut v).range(0..=hi)).changed() { b["pity"][k] = json!(v); ch = true; } }); }
              row(ui, "Soft pity step (%)", |ui| { let mut v = b["pity"]["soft_step"].as_f64().unwrap_or(0.06) * 100.0; if ui.add(crate::theme::kit::DragValue::new(&mut v).range(0.0..=100.0).speed(0.1).fixed_decimals(1)).changed() { b["pity"]["soft_step"] = json!(v / 100.0); ch = true; } });
              row(ui, "Featured win chance (%)", |ui| { let mut v = b["featured_rate"].as_f64().unwrap_or(0.5) * 100.0; if ui.add(crate::theme::kit::DragValue::new(&mut v).range(0.0..=100.0)).changed() { b["featured_rate"] = json!(v / 100.0); ch = true; } });
              row(ui, "Spark at (pulls)", |ui| { let mut v = b["spark"].as_i64().unwrap_or(0); if ui.add(crate::theme::kit::DragValue::new(&mut v).range(0..=10000)).changed() { b["spark"] = json!(v); ch = true; } });
              theme::section(ui, "Items in the pool"); crate::theme::note(ui, crate::theme::Tone::Teal, "Type the ids of items separated by commas."); 
              let top = b["top"].as_str().unwrap_or("5").to_string();
              for (k, l) in [("pool", "Top pool (comma)"), ("featured", "Featured (comma)")] { row(ui, l, |ui| { let mut s = strs(&b[k][top.as_str()]).join(", "); if ui.add(crate::theme::kit::TextEdit::singleline(&mut s).desired_width(260.0)).changed() { b[k][top.as_str()] = json!(s.split(',').map(|x| x.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>()); ch = true; } }); }
            }
            theme::section(ui, "Test the odds"); crate::theme::note(ui, crate::theme::Tone::Teal, "Runs this banner's rules many times in Kiln. The game rolls its own random numbers, so this is the long-run odds.");
            theme::row(ui, |ui| { ui.add(crate::theme::kit::DragValue::new(&mut st.sim_n).range(1_000..=5_000_000).speed(1000.0).prefix("pulls: ")); if theme::primary_button(ui, "", "Simulate", "Run the pity rules this many times").clicked() { st.sim = Some(simulate(&st.gacha["banners"][sel], st.sim_n, 7)); } if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete banner").color(crate::theme::DANGER)).clicked() { del = true; } });
            if let Some(s) = &st.sim { let n = s.pulls.max(1) as f64;
                ui.label(RichText::new(format!("Top rarity: {:.3}% ({} pulls on average, worst streak {}).  Mid: {:.2}%.  Featured wins: {:.1}% of top pulls ({} lost 50/50s).", s.top as f64 / n * 100.0, s.avg_gap.round(), s.max_gap, s.mid as f64 / n * 100.0, if s.top > 0 { s.featured as f64 / s.top as f64 * 100.0 } else { 0.0 }, s.lost_5050)).size(crate::theme::text::BODY).color(theme::TEXT));
                ui.label(RichText::new(s.counts.iter().map(|(k, c)| format!("{k}-star {:.2}%", *c as f64 / n * 100.0)).collect::<Vec<_>>().join("   ")).size(crate::theme::text::BODY).color(theme::TEXT_MUTED)); }
            if del { if let Some(a) = st.gacha["banners"].as_array_mut() { a.remove(sel); } st.gsel = 0; st.sim = None; ch = true; }
            if ch { save = true; } });
        } else {
            ui.vertical(|ui| {
                crate::theme::note(ui, crate::theme::Tone::Gold, "No banners yet.");
                if theme::primary_button(ui, "plus", "Make my first banner", "Adds a banner with common odds").clicked() {
                    st.gadd = true;
                }
            });
        }
    });
    if save {
        super::gacha_data::save(proj, &st.gacha);
    }
}

pub(super) fn goals_ui(ui: &mut egui::Ui, st: &mut Studio, proj: &Path) {
    let mut save = false;
    let mut del: Option<usize> = None;
    egui::ScrollArea::vertical().id_salt("goals_rows").max_height(340.0).show(ui, |ui| {
        for i in 0..st.goals.len() {
            ui.group(|ui| {
                let g = &mut st.goals[i];
                for (k, l, w) in [("id", "Id", 120.0), ("name", "Name", 200.0), ("desc", "Description", 320.0), ("tag", "Tag", 120.0)] {
                    row(ui, l, |ui| {
                        let mut s = g[k].as_str().unwrap_or("").to_string();
                        if ui.add(crate::theme::kit::TextEdit::singleline(&mut s).desired_width(w)).changed() {
                            g[k] = json!(s);
                            save = true;
                        }
                    });
                }
                row(ui, "Hidden", |ui| {
                    let mut h = g["hidden"].as_bool().unwrap_or(false);
                    if crate::theme::kit::checkbox(ui, &mut h, "").on_hover_text("Secret in lists until earned").changed() {
                        g["hidden"] = json!(h);
                        save = true;
                    }
                });
                row(ui, "Count to", |ui| {
                    let mut t = g["target"].as_i64().unwrap_or(0);
                    if ui
                        .add(crate::theme::kit::DragValue::new(&mut t).range(0..=i64::MAX))
                        .on_hover_text("0: earned by grant(id). Above 0: earned when progress(id, value) reaches it")
                        .changed()
                    {
                        g["target"] = json!(t);
                        save = true;
                    }
                });
                row(ui, "Needs", |ui| {
                    let mut n = g["needs"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
                    if ui
                        .add(crate::theme::kit::TextEdit::singleline(&mut n).desired_width(320.0))
                        .on_hover_text("Goal ids, separated by commas: earned once all of them are")
                        .changed()
                    {
                        g["needs"] = json!(n.split(',').map(str::trim).filter(|x| !x.is_empty()).collect::<Vec<_>>());
                        save = true;
                    }
                });
                if theme::sbtn(ui, "Delete").clicked() {
                    del = Some(i);
                }
            });
        }
    });
    if let Some(i) = del {
        st.goals.remove(i);
        save = true;
    }
    if crate::theme::btn(ui, "Export for Steam")
        .on_hover_text("A list to type into Steamworks and the translation file it accepts")
        .clicked()
    {
        match export_for_steam(proj, &st.goals) {
            Ok(folder) => notify(Level::Success, format!("Written to {}", folder.display())),
            Err(why) => notify(Level::Error, format!("{why:#}")),
        }
    }
    if crate::theme::btn(ui, "+ Goal").clicked() {
        let n = st.goals.len() + 1;
        st.goals.push(json!({"id": format!("goal{n}"), "name": format!("Goal {n}"), "desc": "", "tag": "", "hidden": false, "target": 0, "needs": []}));
        save = true;
    }
    if save && let Err(why) = super::goals_data::write(proj, &st.goals) {
        notify(Level::Error, format!("Goals not saved: {why}"));
    }
}

pub(super) fn steam_files(goals: &[Value]) -> (String, String) {
    let quoted = |text: &str| text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ");
    let cell = |text: &str| format!("\"{}\"", text.replace('"', "\"\""));
    let mut table = String::from("api_name,display_name,description,hidden\n");
    let mut tokens = String::new();
    for goal in goals {
        let id = goal["id"].as_str().unwrap_or("").to_uppercase().replace(|c: char| !c.is_ascii_alphanumeric(), "_");
        let name = goal["name"].as_str().unwrap_or("");
        let about = goal["desc"].as_str().unwrap_or("");
        let hidden = goal["hidden"].as_bool().unwrap_or(false);
        table.push_str(&format!("{id},{},{},{}\n", cell(name), cell(about), u8::from(hidden)));
        tokens.push_str(&format!("\t\t\t\"{id}_NAME\"\t\"{}\"\n\t\t\t\"{id}_DESC\"\t\"{}\"\n", quoted(name), quoted(about)));
    }
    let localisation = format!("\"lang\"\n{{\n\t\"Language\"\t\"english\"\n\t\"Tokens\"\n\t{{\n{tokens}\t}}\n}}\n");
    (table, localisation)
}

fn export_for_steam(project: &Path, goals: &[Value]) -> anyhow::Result<PathBuf> {
    let folder = project.join("store").join("steam");
    std::fs::create_dir_all(&folder)?;
    let (table, localisation) = steam_files(goals);
    crate::util::files::save_file(folder.join("achievements.csv"), table)?;
    crate::util::files::save_file(folder.join("achievements_english.vdf"), localisation)?;
    Ok(folder)
}

pub(super) fn text_ui(ui: &mut egui::Ui, st: &mut Studio, proj: &Path) {
    theme::row(ui, |ui| {
        ui.label(
            RichText::new(crate::util::text::pl(format!("{} line(s)", st.source.len())))
                .color(theme::TEXT_SECONDARY)
                .size(crate::theme::text::BODY),
        );
        ui.separator();
        let cur = st.lang.clone();
        let mut pick: Option<String> = None;
        crate::theme::kit::ComboBox::from_id_salt("txt_lang")
            .selected_text(if cur.is_empty() { "no language yet".into() } else { cur.clone() })
            .show_ui(ui, |ui| {
                for l in &st.langs {
                    if crate::theme::kit::selectable_label(ui, &cur == l, l).clicked() {
                        pick = Some(l.clone());
                    }
                }
            });
        if let Some(l) = pick {
            if st.tdirty {
                let _ = write_table(proj, &st.lang, &st.source, &st.table);
                st.tdirty = false;
            }
            st.table = read_table(proj, &l);
            st.lang = l;
        }
        ui.add(crate::theme::kit::TextEdit::singleline(&mut st.new_lang).hint_text("es, fr, ja…").desired_width(70.0));
        if crate::theme::btn(ui, "+ Language").clicked() {
            let l = st.new_lang.trim().to_lowercase();
            if !l.is_empty() && !st.langs.contains(&l) {
                let _ = write_table(proj, &l, &st.source, &BTreeMap::new());
                st.langs.push(l.clone());
                st.langs.sort();
                st.lang = l;
                st.table.clear();
                st.new_lang.clear();
            }
        }
    });
    if st.lang.is_empty() {
        return;
    }
    let done = st.source.keys().filter(|k| st.table.get(*k).is_some_and(|t| !t.is_empty())).count();
    let total = st.source.len().max(1);
    theme::row(ui, |ui| {
        ui.add(
            crate::theme::look::progress(done as f32 / total as f32)
                .desired_width(200.0)
                .text(format!("{done}/{} translated", st.source.len())),
        );
        if crate::theme::btn(ui, "Export CSV").clicked() {
            let out = proj.join("kiln").join("i18n").join(format!("{}.csv", st.lang));
            st.msg = match crate::util::files::save_file(&out, to_csv(&st.source, &st.table)) {
                Ok(_) => format!("Wrote {}", out.display()),
                Err(e) => e.to_string(),
            };
        }
        if crate::theme::btn(ui, "Import CSV").clicked() {
            let f = proj.join("kiln").join("i18n").join(format!("{}.csv", st.lang));
            st.msg = match std::fs::read_to_string(&f) {
                Ok(t) => {
                    let n = import_csv(&t, &mut st.table);
                    st.tdirty = true;
                    format!("Imported {n} translation(s) from {}", f.display())
                }
                Err(_) => format!("Put the CSV at {}", f.display()),
            };
        }
        if crate::theme::btn(ui, "Export POT")
            .on_hover_text("An empty template to hand to a new translator: kiln/i18n/template.pot")
            .clicked()
        {
            let out = proj.join("kiln").join("i18n").join("template.pot");
            let pairs = super::loc_extra::plural_pairs(proj, &st.source);
            let body = super::po::to_po_notes(&st.lang, &st.source, &st.table, true, &super::loc_extra::read_map(proj, "_notes.json"))
                + &super::loc_extra::po_plurals(&st.lang, &pairs, &st.table, true);
            st.msg = match crate::util::files::save_file(&out, body) {
                Ok(_) => format!("Wrote {}", out.display()),
                Err(e) => e.to_string(),
            };
        }
        if crate::theme::btn_any(ui, "Fill blanks with source")
            .on_hover_text("Copies the original line into every empty slot so the game never shows a gap")
            .clicked()
        {
            for (k, s) in &st.source {
                if st.table.get(k).is_none_or(|t| t.is_empty()) {
                    st.table.insert(k.clone(), s.clone());
                }
            }
            st.tdirty = true;
        }
        if crate::theme::btn(ui, "Drop stale").on_hover_text("Remove translations whose original line no longer exists").clicked() {
            let src = &st.source;
            st.table.retain(|k, _| src.contains_key(k));
            st.tdirty = true;
        }
        if theme::primary_button(ui, "", "Save", "Write kiln/i18n/<language>.po, which the game reads").clicked()
            || st.tdirty && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S))
        {
            let _ = write_table(proj, &st.lang, &st.source, &st.table);
            st.tdirty = false;
            st.cover = super::po::coverage(proj, &st.source, &st.langs);
        }
    });
    theme::row(ui, |ui| {
        if crate::theme::btn(ui, "Export XLIFF").on_hover_text("For translation tools: kiln/i18n/<language>.xlf, with your notes").clicked()
        {
            let out = proj.join("kiln").join("i18n").join(format!("{}.xlf", st.lang));
            let notes = super::loc_extra::read_map(proj, "_notes.json");
            st.msg = match crate::util::files::save_file(&out, super::loc_extra::to_xliff(&st.lang, &st.source, &st.table, &notes)) {
                Ok(_) => format!("Wrote {}", out.display()),
                Err(e) => e.to_string(),
            };
        }
        if crate::theme::btn(ui, "Import XLIFF").clicked() {
            let f = proj.join("kiln").join("i18n").join(format!("{}.xlf", st.lang));
            st.msg = match std::fs::read_to_string(&f) {
                Ok(t) => {
                    let n = super::loc_extra::import_xliff(&t, &st.source, &mut st.table);
                    st.tdirty = true;
                    format!("Imported {n} translation(s) from {}", f.display())
                }
                Err(_) => format!("Put the XLIFF file at {}", f.display()),
            };
        }
        let mut fonts = super::loc_extra::read_map(proj, "_fonts.json");
        let mut font = fonts.get(&st.lang).cloned().unwrap_or_default();
        ui.label("Font for this language").on_hover_text(
            "Replaces the project's main font (Project Settings > GUI > Theme > Custom Font) in this language. Without a main font the engine uses the system's fonts.",
        );
        if ui.add(crate::theme::kit::TextEdit::singleline(&mut font).hint_text("res://fonts/….ttf").desired_width(200.0)).changed() {
            if font.trim().is_empty() {
                fonts.remove(&st.lang);
            } else {
                fonts.insert(st.lang.clone(), font.trim().to_string());
            }
            super::loc_extra::write_map(proj, "_fonts.json", &fonts);
            register_translations(proj);
        }
    });
    let capacity = super::loc_extra::box_capacity(proj);
    let long = super::loc_extra::too_long(&st.table, capacity);
    if !long.is_empty() {
        crate::theme::note(
            ui,
            crate::theme::Tone::Gold,
            &crate::util::text::pl(format!(
                "{} translation(s) are longer than the dialogue box holds (about {capacity} character(s)); they are marked below.",
                long.len()
            )),
        );
    }
    if !st.msg.is_empty() {
        ui.label(RichText::new(&st.msg).size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
    }
    if st.cover.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            for (l, n) in &st.cover {
                let pct = (*n as f32 / total as f32 * 100.0).round();
                ui.label(RichText::new(format!("{l} {pct}%")).size(crate::theme::text::BODY).color(if *n == st.source.len() {
                    theme::TEXT
                } else {
                    theme::TEXT_MUTED
                }));
            }
        });
    }
    ui.add(crate::theme::kit::TextEdit::search(&mut st.filter, "Filter").desired_width(200.0));
    egui::ScrollArea::vertical().id_salt("txt_rows").max_height(340.0).show(ui, |ui| {
        let keys: Vec<String> = st
            .source
            .keys()
            .filter(|k| st.filter.is_empty() || st.source[*k].to_lowercase().contains(&st.filter.to_lowercase()))
            .take(400)
            .cloned()
            .collect();
        for k in keys {
            theme::row(ui, |ui| {
                ui.add_sized(
                    [300.0, theme::ROW_H],
                    egui::Label::new(RichText::new(&st.source[&k]).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY)).truncate(),
                );
                let mut t = st.table.get(&k).cloned().unwrap_or_default();
                let edit = ui.add(crate::theme::kit::TextEdit::singleline(&mut t).desired_width(320.0));
                if edit.changed() {
                    st.table.insert(k.clone(), t.clone());
                    st.tdirty = true;
                }
                if t.chars().count() > capacity {
                    ui.label(RichText::new("too long").size(crate::theme::text::SMALL).color(theme::DANGER));
                }
                let note_id = egui::Id::unique(("txt_notes", proj));
                let mut notes: BTreeMap<String, String> =
                    ui.data(|d| d.get_temp(note_id)).unwrap_or_else(|| super::loc_extra::read_map(proj, "_notes.json"));
                let mut note = notes.get(&k).cloned().unwrap_or_default();
                if ui
                    .add(crate::theme::kit::TextEdit::singleline(&mut note).hint_text("Note for translators").desired_width(160.0))
                    .changed()
                {
                    if note.is_empty() {
                        notes.remove(&k);
                    } else {
                        notes.insert(k.clone(), note);
                    }
                    super::loc_extra::write_map(proj, "_notes.json", &notes);
                }
                ui.data_mut(|d| d.insert_temp(note_id, notes));
            });
        }
    });
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/studio/tests.rs"]
mod tests;
