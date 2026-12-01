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
    format!("t_{}", &format!("{:x}", md5::compute(text.as_bytes()))[..12])
}

pub(super) fn collect_texts_pub(v: &Value, out: &mut BTreeMap<String, String>) {
    collect_texts(v, out)
}

fn collect_texts(v: &Value, out: &mut BTreeMap<String, String>) {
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
    let mut files = vec![];
    super::hub::walk_files_pub(project, &project.join("events"), &mut files, &["json"]);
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
    if let Some(Value::Array(a)) = read("cast.json") {
        for c in &a {
            add(c["name"].as_str());
            for e in c["expressions"].as_array().into_iter().flatten() {
                add(e["label"].as_str());
            }
        }
    }
    if let Some(Value::Array(a)) = read("moments.json") {
        for m in &a {
            add(m["title"].as_str());
        }
    }
    if let Some(Value::Array(a)) = read("achievements.json") {
        for g in &a {
            add(g["name"].as_str());
            add(g["desc"].as_str());
        }
        add(Some("Achievement"));
    }
    if let Some(g) = read("gacha.json") {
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
            (p.extension().and_then(|x| x.to_str()) == Some("json")).then(|| p.file_stem().unwrap().to_string_lossy().into_owned())
        })
        .collect();
    v.sort();
    v
}
pub(super) fn read_table(project: &Path, lang: &str) -> BTreeMap<String, String> {
    std::fs::read_to_string(project.join("kiln").join("i18n").join(format!("{lang}.json")))
        .ok()
        .and_then(|t| serde_json::from_str::<BTreeMap<String, String>>(&t).ok())
        .unwrap_or_default()
}
pub(super) fn write_table(project: &Path, lang: &str, t: &BTreeMap<String, String>) -> Result<(), String> {
    let d = project.join("kiln").join("i18n");
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    crate::util::save_file(d.join(format!("{lang}.json")), serde_json::to_string_pretty(t).map_err(|e| e.to_string())? + "\n")
        .map_err(|e| e.to_string())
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
    pub online: Value,
    pub server: Option<crate::server::Handle>,
    pub health: Option<mpsc::Receiver<String>>,
    pub msg: String,
    pub goals: Vec<Value>,
    pub source: BTreeMap<String, String>,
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
        let kd = p.join("kiln");
        self.gacha = std::fs::read_to_string(kd.join("gacha.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({"currencies": {"gems": {"name": "Gems", "start": 0}}, "items": {}, "banners": [], "daily": [], "stamina": {"max": 120, "regen_seconds": 360}}));
        self.online = std::fs::read_to_string(kd.join("online.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_else(|| json!({"server": "http://127.0.0.1:8787", "poll_ms": 400}));
        self.goals = std::fs::read_to_string(kd.join("achievements.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok())
            .unwrap_or_default();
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
        crate::forge_ui::left_label(ui, label, 150.0, theme::ROW_H, theme::BONE2);
        add(ui);
    });
}

pub(super) fn gacha_ui(ui: &mut egui::Ui, st: &mut Studio, proj: &Path) {
    let mut save = false;
    crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "The KilnGacha autoload uses these numbers in the game.");
    theme::row(ui, |ui| {
        ui.vertical(|ui| { ui.set_width(160.0);
            let n = st.gacha["banners"].as_array().map(|a| a.len()).unwrap_or(0);
            for i in 0..n { let name = st.gacha["banners"][i]["name"].as_str().unwrap_or("banner").to_string(); if ui.selectable_label(st.gsel == i, name).clicked() { st.gsel = i; st.sim = None; } }
            if ui.button("+ Banner").clicked() { st.gadd = true; }
            if std::mem::take(&mut st.gadd) { let id = format!("banner{}", n + 1); if let Some(a) = st.gacha["banners"].as_array_mut() { a.push(json!({"id": id, "name": "New banner", "cost": {"currency": "gems", "amount": 160}, "top": "5", "mid": "4", "rates": {"5": 0.006, "4": 0.051, "3": 0.943}, "pool": {"5": [], "4": [], "3": []}, "featured": {}, "featured_rate": 0.5, "pity": {"hard": 90, "soft_start": 74, "soft_step": 0.06, "guarantee_mid_in": 10}, "spark": 300})); } st.gsel = n; save = true; }
        });
        ui.separator();
        let sel = st.gsel;
        let has = st.gacha["banners"].get(sel).is_some();
        if has {
            ui.vertical(|ui| { let mut ch = false; let mut del = false;
            { let b = &mut st.gacha["banners"][sel];
              theme::section(ui, "Banner"); crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "A banner is one pool you can pull from. The id is used by scripts, the name is what players see.
");               for (k, l) in [("id", "Id"), ("name", "Name")] { row(ui, l, |ui| { let mut s = b[k].as_str().unwrap_or("").to_string(); if ui.add(egui::TextEdit::singleline(&mut s).desired_width(200.0)).changed() { b[k] = json!(s); ch = true; } }); }
              theme::section(ui, "Price");               row(ui, "Cost per pull", |ui| { let mut a = b["cost"]["amount"].as_i64().unwrap_or(0); if ui.add(egui::DragValue::new(&mut a).range(0..=1_000_000)).changed() { b["cost"]["amount"] = json!(a); ch = true; } let mut c = b["cost"]["currency"].as_str().unwrap_or("gems").to_string(); if ui.add(egui::TextEdit::singleline(&mut c).desired_width(90.0)).changed() { b["cost"]["currency"] = json!(c); ch = true; } });
              theme::section(ui, "Odds"); crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Chance of each rarity on a normal pull, in percent. They should add up to 100."); 
              let keys: Vec<String> = b["rates"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
              for k in keys { row(ui, &format!("Rate of {k}-star (%)"), |ui| { let mut v = b["rates"][&k].as_f64().unwrap_or(0.0) * 100.0; if ui.add(egui::DragValue::new(&mut v).range(0.0..=100.0).speed(0.05).fixed_decimals(2)).changed() { b["rates"][&k] = json!(v / 100.0); ch = true; } }); }
              theme::section(ui, "Pity (guarantees)"); crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Pity guarantees a top item. Soft pity raises the odds before that."); 
              for (k, l, hi) in [("hard", "Hard pity (pulls)", 1000), ("soft_start", "Soft pity starts at", 1000), ("guarantee_mid_in", "Guaranteed 4-star every", 100)] { row(ui, l, |ui| { let mut v = b["pity"][k].as_i64().unwrap_or(0); if ui.add(egui::DragValue::new(&mut v).range(0..=hi)).changed() { b["pity"][k] = json!(v); ch = true; } }); }
              row(ui, "Soft pity step (%)", |ui| { let mut v = b["pity"]["soft_step"].as_f64().unwrap_or(0.06) * 100.0; if ui.add(egui::DragValue::new(&mut v).range(0.0..=100.0).speed(0.1).fixed_decimals(1)).changed() { b["pity"]["soft_step"] = json!(v / 100.0); ch = true; } });
              row(ui, "Featured win chance (%)", |ui| { let mut v = b["featured_rate"].as_f64().unwrap_or(0.5) * 100.0; if ui.add(egui::DragValue::new(&mut v).range(0.0..=100.0)).changed() { b["featured_rate"] = json!(v / 100.0); ch = true; } });
              row(ui, "Spark at (pulls)", |ui| { let mut v = b["spark"].as_i64().unwrap_or(0); if ui.add(egui::DragValue::new(&mut v).range(0..=10000)).changed() { b["spark"] = json!(v); ch = true; } });
              theme::section(ui, "Items in the pool"); crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Type the ids of items separated by commas."); 
              let top = b["top"].as_str().unwrap_or("5").to_string();
              for (k, l) in [("pool", "Top pool (comma)"), ("featured", "Featured (comma)")] { row(ui, l, |ui| { let mut s = strs(&b[k][top.as_str()]).join(", "); if ui.add(egui::TextEdit::singleline(&mut s).desired_width(260.0)).changed() { b[k][top.as_str()] = json!(s.split(',').map(|x| x.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>()); ch = true; } }); }
            }
            theme::section(ui, "Test the odds"); crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Runs this banner's rules many times in Kiln. The game rolls its own random numbers, so this is the long-run odds.");
            theme::row(ui, |ui| { ui.add(egui::DragValue::new(&mut st.sim_n).range(1_000..=5_000_000).speed(1000.0).prefix("pulls: ")); if theme::primary_button(ui, "", "Simulate", "Run the pity rules this many times").clicked() { st.sim = Some(simulate(&st.gacha["banners"][sel], st.sim_n, 7)); } if ui.button(eframe::egui::RichText::new("Delete banner").color(crate::theme::DANGER)).clicked() { del = true; } });
            if let Some(s) = &st.sim { let n = s.pulls.max(1) as f64;
                ui.label(RichText::new(format!("Top rarity: {:.3}% ({} pulls on average, worst streak {}).  Mid: {:.2}%.  Featured wins: {:.1}% of top pulls ({} lost 50/50s).", s.top as f64 / n * 100.0, s.avg_gap.round(), s.max_gap, s.mid as f64 / n * 100.0, if s.top > 0 { s.featured as f64 / s.top as f64 * 100.0 } else { 0.0 }, s.lost_5050)).size(12.0).color(theme::BONE));
                ui.label(RichText::new(s.counts.iter().map(|(k, c)| format!("{k}-star {:.2}%", *c as f64 / n * 100.0)).collect::<Vec<_>>().join("   ")).size(12.0).color(theme::BONE3)); }
            if del { if let Some(a) = st.gacha["banners"].as_array_mut() { a.remove(sel); } st.gsel = 0; st.sim = None; ch = true; }
            if ch { save = true; } });
        } else {
            ui.vertical(|ui| {
                crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "No banners yet.");
                if theme::primary_button(ui, "plus", "Make my first banner", "Adds a banner with common odds").clicked() {
                    st.gadd = true;
                }
            });
        }
    });
    if save {
        super::hub::save_json(&proj.join("kiln").join("gacha.json"), &st.gacha);
    }
}

pub(super) fn online_ui(ui: &mut egui::Ui, st: &mut Studio, proj: &Path, ctx: &egui::Context) {
    let mut save = false;
    crate::forge_ui::callout(
        ui,
        crate::forge_ui::Tone::Teal,
        "Accounts, cloud saves and rooms for multiplayer, through the KilnOnline autoload. The server is part of Kiln: run it here to test, or on a machine you own with  kiln-rs --serve --host 0.0.0.0 --port 8787 --data /srv/kiln.",
    );
    row(ui, "Server address", |ui| {
        let mut s = st.online["server"].as_str().unwrap_or("").to_string();
        if ui.add(egui::TextEdit::singleline(&mut s).desired_width(300.0).hint_text("http://127.0.0.1:8787")).changed() {
            st.online["server"] = json!(s);
            save = true;
        }
    });
    row(ui, "Room poll (ms)", |ui| {
        let mut v = st.online["poll_ms"].as_i64().unwrap_or(400);
        if ui.add(egui::DragValue::new(&mut v).range(100..=5000)).changed() {
            st.online["poll_ms"] = json!(v);
            save = true;
        }
    });
    theme::row(ui, |ui| {
        if crate::forge_ui::tip(
            ui.button("Test connection"),
            "Test connection",
            "Asks the server at this address if it is running and answers.",
        )
        .clicked()
        {
            let url = format!("{}/api/health", st.online["server"].as_str().unwrap_or("").trim_end_matches('/'));
            let (tx, rx) = mpsc::channel();
            st.health = Some(rx);
            let c = ctx.clone();
            std::thread::spawn(move || {
                let r = match ureq::get(&url).config().timeout_global(Some(Duration::from_secs(4))).build().call() {
                    Ok(_) => "Server answered".to_string(),
                    Err(e) => format!("No answer: {e}"),
                };
                let _ = tx.send(r);
                c.request_repaint();
            });
        }
        if st.server.is_none() {
            if crate::forge_ui::tip(
                ui.button("Run a local server"),
                "Run a local server",
                "Starts a test server on this computer so you can try accounts, saves and rooms without hosting anything.",
            )
            .clicked()
            {
                let dd =
                    crate::shell::data_dir(false).map(|d| d.join("engine").join("server")).unwrap_or_else(|| proj.join(".kiln-server"));
                let port = st.online["server"]
                    .as_str()
                    .and_then(|s| s.rsplit(':').next())
                    .and_then(|p| p.trim_end_matches('/').parse::<u16>().ok())
                    .unwrap_or(8787);
                match crate::server::spawn(&format!("127.0.0.1:{port}"), &dd) {
                    Ok(h) => {
                        st.msg = format!("Local server on port {} (data in {})", h.port, dd.display());
                        st.server = Some(h);
                    }
                    Err(e) => st.msg = format!("Could not start: {e}"),
                }
            }
        } else if crate::forge_ui::tip(ui.button("Stop local server"), "Stop local server", "Shuts the test server down.").clicked() {
            if let Some(h) = st.server.take() {
                h.stop();
            }
            st.msg = "Local server stopped".into();
        }
    });
    if let Some(rx) = &st.health {
        if let Ok(m) = rx.try_recv() {
            st.msg = m;
            st.health = None;
        }
    }
    if !st.msg.is_empty() {
        crate::forge_ui::callout(
            ui,
            if st.msg.starts_with("No answer") || st.msg.starts_with("Could not") {
                crate::forge_ui::Tone::Rust
            } else {
                crate::forge_ui::Tone::Moss
            },
            &st.msg.clone(),
        );
    }
    theme::section(ui, "In the game");
    crate::forge_ui::code_box(
        ui,
        "KilnOnline.register(name, password) / login(...)   KilnOnline.upload_slot(n) / download_slot(n) / sync_slot(n)\nKilnOnline.create_room(name, size) / join_room(id) / send(room, data) / watch_room(id) and the room_message signal",
    );
    theme::section(ui, "Putting it online");
    ui.add(egui::Label::new(RichText::new("1. Run kiln-rs --serve on a server, behind an https proxy.\n2. Put that address above before building.\n3. Back up the --data folder.").size(12.0).color(theme::BONE2)).wrap());
    if save {
        super::hub::save_json(&proj.join("kiln").join("online.json"), &st.online);
    }
}

pub(super) fn goals_ui(ui: &mut egui::Ui, st: &mut Studio, proj: &Path) {
    let mut save = false;
    let mut del: Option<usize> = None;
    crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Progress is kept in the save file.");
    egui::ScrollArea::vertical().id_salt("goals_rows").max_height(340.0).show(ui, |ui| {
        for i in 0..st.goals.len() {
            ui.group(|ui| {
                let g = &mut st.goals[i];
                for (k, l, w) in [("id", "Id", 120.0), ("name", "Name", 200.0), ("desc", "Description", 320.0), ("tag", "Tag", 120.0)] {
                    row(ui, l, |ui| {
                        let mut s = g[k].as_str().unwrap_or("").to_string();
                        if ui.add(egui::TextEdit::singleline(&mut s).desired_width(w)).changed() {
                            g[k] = json!(s);
                            save = true;
                        }
                    });
                }
                let kind = ["var", "switch", "item", "unlocked_count", "completion", "playtime", "achieved"]
                    .iter()
                    .find(|k| g["cond"].get(**k).is_some())
                    .copied()
                    .unwrap_or("var");
                row(ui, "When", |ui| {
                    egui::ComboBox::from_id_salt(("goal_kind", i))
                        .selected_text(match kind {
                            "var" => "a variable",
                            "switch" => "a switch is on",
                            "item" => "you hold an item",
                            "unlocked_count" => "gallery unlocks",
                            "playtime" => "seconds played",
                            "achieved" => "another goal is done",
                            _ => "gallery completion",
                        })
                        .show_ui(ui, |ui| {
                            for (k, l) in [
                                ("var", "a variable"),
                                ("switch", "a switch is on"),
                                ("item", "you hold an item"),
                                ("unlocked_count", "gallery unlocks"),
                                ("completion", "gallery completion"),
                                ("playtime", "seconds played"),
                                ("achieved", "another goal is done"),
                            ] {
                                if ui.selectable_label(kind == k, l).clicked() && kind != k {
                                    g["cond"] = match k {
                                        "var" => json!({"var": ["gold", ">=", 100]}),
                                        "switch" => json!({"switch": "door"}),
                                        "item" => json!({"item": ["key", ">=", 1]}),
                                        "unlocked_count" => json!({"unlocked_count": [">=", 5]}),
                                        "playtime" => json!({"playtime": [">=", 3600]}),
                                        "achieved" => json!({"achieved": "other_goal"}),
                                        _ => json!({"completion": [">=", 0.5]}),
                                    };
                                    save = true;
                                }
                            }
                        });
                });
                if matches!(kind, "switch" | "achieved") {
                    row(ui, if kind == "switch" { "Switch" } else { "Goal id" }, |ui| {
                        let mut s = g["cond"][kind].as_str().unwrap_or("").to_string();
                        if ui.add(egui::TextEdit::singleline(&mut s).desired_width(160.0)).changed() {
                            g["cond"][kind] = json!(s);
                            save = true;
                        }
                    });
                } else {
                    let arr = g["cond"][kind].as_array().cloned().unwrap_or_default();
                    let off = if matches!(kind, "var" | "item") { 1 } else { 0 };
                    row(ui, "Rule", |ui| {
                        let mut arr = arr.clone();
                        if off == 1 {
                            let mut n = arr.first().and_then(|x| x.as_str()).unwrap_or("").to_string();
                            if ui.add(egui::TextEdit::singleline(&mut n).desired_width(110.0)).changed() {
                                arr[0] = json!(n);
                                save = true;
                            }
                        }
                        let mut op = arr.get(off).and_then(|x| x.as_str()).unwrap_or(">=").to_string();
                        egui::ComboBox::from_id_salt(("goal_op", i)).selected_text(op.clone()).width(50.0).show_ui(ui, |ui| {
                            for o in [">=", ">", "==", "<=", "<", "!="] {
                                if ui.selectable_label(op == o, o).clicked() {
                                    op = o.to_string();
                                    arr[off] = json!(o);
                                    save = true;
                                }
                            }
                        });
                        let mut v = arr.get(off + 1).and_then(|x| x.as_f64()).unwrap_or(0.0);
                        if ui.add(egui::DragValue::new(&mut v).speed(if kind == "completion" { 0.01 } else { 1.0 })).changed() {
                            arr[off + 1] = if kind == "completion" { json!(v) } else { json!(v as i64) };
                            save = true;
                        }
                        g["cond"][kind] = json!(arr);
                    });
                }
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
    if ui.button("Export for Steam").on_hover_text("A list to type into Steamworks and the translation file it accepts").clicked() {
        match export_for_steam(proj, &st.goals) {
            Ok(folder) => notify(Level::Success, format!("Written to {}", folder.display())),
            Err(why) => notify(Level::Error, why),
        }
    }
    if ui.button("+ Goal").clicked() {
        let n = st.goals.len() + 1;
        st.goals.push(json!({"id": format!("goal{n}"), "name": format!("Goal {n}"), "desc": "", "cond": {"var": ["gold", ">=", 100]}}));
        save = true;
    }
    if save {
        super::hub::save_json(&proj.join("kiln").join("achievements.json"), &json!(st.goals));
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

fn export_for_steam(project: &Path, goals: &[Value]) -> Result<PathBuf, String> {
    let folder = project.join("store").join("steam");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let (table, localisation) = steam_files(goals);
    std::fs::write(folder.join("achievements.csv"), table).map_err(|e| e.to_string())?;
    std::fs::write(folder.join("achievements_english.vdf"), localisation).map_err(|e| e.to_string())?;
    Ok(folder)
}

pub(super) fn text_ui(ui: &mut egui::Ui, st: &mut Studio, proj: &Path) {
    crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Translations are saved in kiln/i18n/<language>.json.");
    theme::row(ui, |ui| {
        if theme::quiet_button(ui, "Rescan events", "Find new and changed lines").clicked() {
            st.source = extract_texts(proj);
        }
        ui.label(RichText::new(format!("{} lines", st.source.len())).color(theme::BONE2).size(12.0));
        ui.separator();
        let cur = st.lang.clone();
        let mut pick: Option<String> = None;
        egui::ComboBox::from_id_salt("txt_lang")
            .selected_text(if cur.is_empty() { "no language yet".into() } else { cur.clone() })
            .show_ui(ui, |ui| {
                for l in &st.langs {
                    if ui.selectable_label(&cur == l, l).clicked() {
                        pick = Some(l.clone());
                    }
                }
            });
        if let Some(l) = pick {
            if st.tdirty {
                let _ = write_table(proj, &st.lang, &st.table);
                st.tdirty = false;
            }
            st.table = read_table(proj, &l);
            st.lang = l;
        }
        ui.add(egui::TextEdit::singleline(&mut st.new_lang).hint_text("es, fr, ja…").desired_width(70.0));
        if ui.button("+ Language").clicked() {
            let l = st.new_lang.trim().to_lowercase();
            if !l.is_empty() && !st.langs.contains(&l) {
                let _ = write_table(proj, &l, &BTreeMap::new());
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
            egui::ProgressBar::new(done as f32 / total as f32).desired_width(200.0).text(format!("{done}/{} translated", st.source.len())),
        );
        if ui.button("Export CSV").clicked() {
            let out = proj.join("kiln").join("i18n").join(format!("{}.csv", st.lang));
            st.msg = match std::fs::write(&out, to_csv(&st.source, &st.table)) {
                Ok(_) => format!("Wrote {}", out.display()),
                Err(e) => e.to_string(),
            };
        }
        if ui.button("Import CSV").clicked() {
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
        if ui.button("Export PO").on_hover_text("Standard gettext file for translators: kiln/i18n/<language>.po").clicked() {
            let out = proj.join("kiln").join("i18n").join(format!("{}.po", st.lang));
            let pairs = super::loc_extra::plural_pairs(proj, &st.source);
            let body =
                super::po::to_po_notes(&st.lang, &st.source, &st.table, false, &super::loc_extra::read_map(proj, "_notes.json")).replacen(
                    "\"Content-Transfer-Encoding: 8bit\\n\"\n",
                    &format!("\"Content-Transfer-Encoding: 8bit\\n\"\n{}", super::loc_extra::plural_header(&st.lang)),
                    1,
                ) + &super::loc_extra::po_plurals(&st.lang, &pairs, &st.table, false);
            st.msg = match std::fs::write(&out, body) {
                Ok(_) => format!("Wrote {}", out.display()),
                Err(e) => e.to_string(),
            };
        }
        if ui.button("Export POT").on_hover_text("An empty template to hand to a new translator: kiln/i18n/template.pot").clicked() {
            let out = proj.join("kiln").join("i18n").join("template.pot");
            let pairs = super::loc_extra::plural_pairs(proj, &st.source);
            let body = super::po::to_po_notes(&st.lang, &st.source, &st.table, true, &super::loc_extra::read_map(proj, "_notes.json"))
                + &super::loc_extra::po_plurals(&st.lang, &pairs, &st.table, true);
            st.msg = match std::fs::write(&out, body) {
                Ok(_) => format!("Wrote {}", out.display()),
                Err(e) => e.to_string(),
            };
        }
        if ui.button("Import PO").clicked() {
            let f = proj.join("kiln").join("i18n").join(format!("{}.po", st.lang));
            st.msg = match std::fs::read_to_string(&f) {
                Ok(t) => {
                    let n = super::po::import_po(&t, &st.source, &mut st.table)
                        + super::loc_extra::import_po_plurals(&st.lang, &t, &mut st.table);
                    st.tdirty = true;
                    format!("Imported {n} translation(s) from {}", f.display())
                }
                Err(_) => format!("Put the PO file at {}", f.display()),
            };
        }
        if ui
            .button("Fill blanks with source")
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
        if ui.button("Drop stale").on_hover_text("Remove translations whose original line no longer exists").clicked() {
            let src = &st.source;
            st.table.retain(|k, _| src.contains_key(k));
            st.tdirty = true;
        }
        if theme::primary_button(ui, "", "Save", "Write kiln/i18n").clicked()
            || st.tdirty && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S))
        {
            let _ = write_table(proj, &st.lang, &st.table);
            st.tdirty = false;
            st.cover = super::po::coverage(proj, &st.source, &st.langs);
        }
    });
    theme::row(ui, |ui| {
        if ui.button("Export XLIFF").on_hover_text("For translation tools: kiln/i18n/<language>.xlf, with your notes").clicked() {
            let out = proj.join("kiln").join("i18n").join(format!("{}.xlf", st.lang));
            let notes = super::loc_extra::read_map(proj, "_notes.json");
            st.msg = match std::fs::write(&out, super::loc_extra::to_xliff(&st.lang, &st.source, &st.table, &notes)) {
                Ok(_) => format!("Wrote {}", out.display()),
                Err(e) => e.to_string(),
            };
        }
        if ui.button("Import XLIFF").clicked() {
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
        ui.label("Font for this language");
        if ui.add(egui::TextEdit::singleline(&mut font).hint_text("res://fonts/….ttf").desired_width(200.0)).changed() {
            if font.trim().is_empty() {
                fonts.remove(&st.lang);
            } else {
                fonts.insert(st.lang.clone(), font.trim().to_string());
            }
            super::loc_extra::write_map(proj, "_fonts.json", &fonts);
        }
    });
    let capacity = super::loc_extra::box_capacity(proj);
    let long = super::loc_extra::too_long(&st.table, capacity);
    if !long.is_empty() {
        crate::forge_ui::callout(
            ui,
            crate::forge_ui::Tone::Gold,
            &format!(
                "{} translation(s) are longer than the dialogue box holds (about {capacity} characters); they are marked below.",
                long.len()
            ),
        );
    }
    if !st.msg.is_empty() {
        ui.label(RichText::new(&st.msg).size(12.0).color(theme::BONE3));
    }
    if st.cover.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            for (l, n) in &st.cover {
                let pct = (*n as f32 / total as f32 * 100.0).round();
                ui.label(RichText::new(format!("{l} {pct}%")).size(12.0).color(if *n == st.source.len() {
                    theme::BONE
                } else {
                    theme::BONE3
                }));
            }
        });
    }
    ui.add(egui::TextEdit::singleline(&mut st.filter).hint_text("filter").desired_width(200.0));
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
                    egui::Label::new(RichText::new(&st.source[&k]).size(12.0).color(theme::BONE2)).truncate(),
                );
                let mut t = st.table.get(&k).cloned().unwrap_or_default();
                let edit = ui.add(egui::TextEdit::singleline(&mut t).desired_width(320.0));
                if edit.changed() {
                    st.table.insert(k.clone(), t.clone());
                    st.tdirty = true;
                }
                if t.chars().count() > capacity {
                    ui.label(RichText::new("too long").size(11.0).color(theme::DANGER));
                }
                let note_id = egui::Id::new(("txt_notes", proj));
                let mut notes: BTreeMap<String, String> =
                    ui.data(|d| d.get_temp(note_id)).unwrap_or_else(|| super::loc_extra::read_map(proj, "_notes.json"));
                let mut note = notes.get(&k).cloned().unwrap_or_default();
                if ui.add(egui::TextEdit::singleline(&mut note).hint_text("note for translators").desired_width(160.0)).changed() {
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
#[path = "../../../../tests/unit/modules/engine/studio/tests.rs"]
mod tests;
