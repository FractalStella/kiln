//! The gacha setup (Gacha package), kept as a Godot resource `res://kiln/gacha.tres` (a KilnGachaSetup holding
//! currencies, items, banners, login days and shop offers as sub-resources) so it can be edited in Godot's
//! inspector too. Forge edits it as the JSON the package used to read:
//! {"currencies": {id: {"name", "start"}}, "items": {id: {"name", "rarity", "shards"}}, "banners": [...],
//!  "daily": [...], "stamina": {"max", "regen_seconds"}, "shop": [...]}.
//! Dictionaries (odds, pools, pity, what an offer gives) are written as JSON, which Godot's text format reads as is.

use crate::project::tres::{Tres, num, text};
use serde_json::{Map, Value, json};
use std::path::Path;

pub(super) const FILE: &str = "kiln/gacha.tres";
const PACKAGE_RES: &str = "res://addons/kiln_gacha";

#[derive(Clone, Copy)]
enum K {
    Str,
    Int,
    Real,
    Raw,
}

/// (property in Godot, path in the JSON, kind)
type Spec = &'static [(&'static str, &'static str, K)];

const CURRENCY: Spec = &[("name", "name", K::Str), ("start", "start", K::Int)];
const ITEM: Spec = &[("name", "name", K::Str), ("rarity", "rarity", K::Str), ("shards", "shards", K::Int)];
const BANNER: Spec = &[
    ("id", "id", K::Str),
    ("name", "name", K::Str),
    ("desc", "desc", K::Str),
    ("cost_currency", "cost/currency", K::Str),
    ("cost_amount", "cost/amount", K::Int),
    ("top", "top", K::Str),
    ("mid", "mid", K::Str),
    ("rates", "rates", K::Raw),
    ("pool", "pool", K::Raw),
    ("featured", "featured", K::Raw),
    ("featured_rate", "featured_rate", K::Real),
    ("pity", "pity", K::Raw),
    ("spark", "spark", K::Int),
    ("pity_group", "pity_group", K::Str),
    ("start", "start", K::Str),
    ("end", "end", K::Str),
];
const DAILY: Spec = &[("currency", "currency", K::Str), ("amount", "amount", K::Int), ("item", "item", K::Str), ("count", "count", K::Int)];
const OFFER: Spec = &[
    ("id", "id", K::Str),
    ("name", "name", K::Str),
    ("desc", "desc", K::Str),
    ("price_label", "price_label", K::Str),
    ("cost_currency", "cost/currency", K::Str),
    ("cost_amount", "cost/amount", K::Int),
    ("gives", "gives", K::Raw),
    ("limit", "limit", K::Int),
    ("limit_period", "limit_period", K::Str),
    ("start", "start", K::Str),
    ("end", "end", K::Str),
];

/// The setup of the game in `project`, or None when it has none.
pub(super) fn read(project: &Path) -> Option<Value> {
    std::fs::read_to_string(project.join(FILE)).ok().map(|t| from_tres(&t))
}

/// Writes the setup, reporting a failure the way the other Hub files do.
pub(super) fn save(project: &Path, setup: &Value) -> bool {
    let wrote = std::fs::create_dir_all(project.join("kiln")).and_then(|_| std::fs::write(project.join(FILE), to_tres(setup)));
    match wrote {
        Ok(()) => true,
        Err(why) => {
            crate::modules::notify(crate::modules::Level::Error, format!("Gacha setup not saved: {why}"));
            false
        }
    }
}

fn at<'a>(v: &'a Value, path: &str) -> &'a Value {
    path.split('/').fold(v, |cur, key| &cur[key])
}

fn put(v: &mut Value, path: &str, value: Value) {
    let mut cur = v;
    let keys: Vec<&str> = path.split('/').collect();
    for key in &keys[..keys.len() - 1] {
        if !cur[*key].is_object() {
            cur[*key] = json!({});
        }
        cur = &mut cur[*key];
    }
    cur[keys[keys.len() - 1]] = value;
}

/// Only the fields the JSON has are written: Godot keeps the class defaults for the others.
fn props(entry: &Value, spec: Spec) -> Vec<(&'static str, String)> {
    let mut out = vec![];
    for (prop, path, kind) in spec {
        let v = at(entry, path);
        if v.is_null() {
            continue;
        }
        out.push((
            *prop,
            match kind {
                K::Str => text(&v.as_str().map(String::from).unwrap_or_else(|| v.to_string())),
                K::Int => v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).unwrap_or(0).to_string(),
                K::Real => num(v.as_f64().unwrap_or(0.0) as f32),
                K::Raw => serde_json::to_string(v).unwrap_or_default(),
            },
        ));
    }
    out
}

pub(super) fn to_tres(setup: &Value) -> String {
    let mut tres = Tres::new(PACKAGE_RES);
    let keyed = |tres: &mut Tres, what: &str, script: &str, spec: Spec| -> String {
        let mut ids = vec![];
        for (n, (id, entry)) in setup[what].as_object().into_iter().flatten().enumerate() {
            let mut p = vec![("id", text(id))];
            p.extend(props(entry, spec));
            ids.push(tres.sub(&format!("{what}_{}", n + 1), script, p));
        }
        tres.list(script, &ids)
    };
    let currencies = keyed(&mut tres, "currencies", "gacha_currency.gd", CURRENCY);
    let items = keyed(&mut tres, "items", "gacha_item.gd", ITEM);
    let listed = |tres: &mut Tres, what: &str, script: &str, spec: Spec| -> String {
        let mut ids = vec![];
        for (n, entry) in setup[what].as_array().into_iter().flatten().enumerate() {
            ids.push(tres.sub(&format!("{what}_{}", n + 1), script, props(entry, spec)));
        }
        tres.list(script, &ids)
    };
    let banners = listed(&mut tres, "banners", "gacha_banner.gd", BANNER);
    let daily = listed(&mut tres, "daily", "gacha_daily.gd", DAILY);
    let shop = listed(&mut tres, "shop", "gacha_offer.gd", OFFER);
    let int = |v: &Value, d: i64| v.as_i64().unwrap_or(d).to_string();
    tres.finish(
        "KilnGachaSetup",
        "gacha_setup.gd",
        vec![
            ("currencies", currencies),
            ("items", items),
            ("banners", banners),
            ("daily", daily),
            ("stamina_max", int(&setup["stamina"]["max"], 120)),
            ("stamina_regen_seconds", int(&setup["stamina"]["regen_seconds"], 360)),
            ("shop", shop),
        ],
    )
}

/// The `key = value` lines of a section, with values that Godot spreads over several lines joined.
fn lines(body: &[String]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    let (mut depth, mut quoted) = (0i32, false);
    for line in body {
        if depth > 0 || quoted {
            if let Some(last) = out.last_mut() {
                last.1.push('\n');
                last.1.push_str(line);
            }
        } else if let Some((k, v)) = line.split_once(" = ") {
            out.push((k.trim().to_string(), v.trim().to_string()));
        } else {
            continue;
        }
        let mut escaped = false;
        for ch in line.chars() {
            match ch {
                _ if escaped => escaped = false,
                '\\' if quoted => escaped = true,
                '"' => quoted = !quoted,
                '{' | '[' | '(' if !quoted => depth += 1,
                '}' | ']' | ')' if !quoted => depth -= 1,
                _ => {}
            }
        }
    }
    out
}

fn value(raw: &str, kind: K) -> Value {
    match kind {
        K::Str => json!(super::parts::unquote(raw).replace("\\n", "\n")),
        K::Int => json!(raw.trim().parse::<f64>().map(|f| f as i64).unwrap_or(0)),
        K::Real => json!(raw.trim().parse::<f64>().unwrap_or(0.0)),
        K::Raw => serde_json::from_str(raw).unwrap_or(Value::Null),
    }
}

pub(super) fn from_tres(file: &str) -> Value {
    let doc = super::parts::parse_tscn(file);
    let subs: Vec<(String, Vec<(String, String)>)> =
        doc.sections.iter().filter(|s| s.tag == "sub_resource").map(|s| (s.unquoted("id").unwrap_or_default(), lines(&s.body))).collect();
    let main = doc.sections.iter().find(|s| s.tag == "resource").map(|m| lines(&m.body)).unwrap_or_default();
    let get = |p: &[(String, String)], k: &str| p.iter().find(|x| x.0 == k).map(|x| x.1.clone());
    let entries = |what: &str| -> Vec<&Vec<(String, String)>> {
        get(&main, what)
            .unwrap_or_default()
            .split("SubResource(")
            .skip(1)
            .filter_map(|p| p.split(')').next())
            .map(super::parts::unquote)
            .filter_map(|id| subs.iter().find(|s| s.0 == id).map(|s| &s.1))
            .collect()
    };
    let fill = |p: &[(String, String)], spec: Spec| -> Value {
        let mut out = json!({});
        for (prop, path, kind) in spec {
            if let Some(raw) = get(p, prop) {
                put(&mut out, path, value(&raw, *kind));
            }
        }
        out
    };
    let keyed = |what: &str, spec: Spec| -> Value {
        let mut out = Map::new();
        for p in entries(what) {
            let id = get(p, "id").map(|v| super::parts::unquote(&v)).unwrap_or_default();
            out.insert(id, fill(p, spec));
        }
        Value::Object(out)
    };
    let listed = |what: &str, spec: Spec| -> Value { Value::Array(entries(what).into_iter().map(|p| fill(p, spec)).collect()) };
    let int = |k: &str, d: i64| get(&main, k).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(d);
    json!({
        "currencies": keyed("currencies", CURRENCY),
        "items": keyed("items", ITEM),
        "banners": listed("banners", BANNER),
        "daily": listed("daily", DAILY),
        "stamina": {"max": int("stamina_max", 120), "regen_seconds": int("stamina_regen_seconds", 360)},
        "shop": listed("shop", OFFER),
    })
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/gacha_data/tests.rs"]
mod tests;
