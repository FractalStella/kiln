//! The gacha setup (Gacha package), kept as a Godot resource `res://kiln/gacha.tres` (a KilnGachaSetup holding
//! currencies, items, banners, login days and shop offers as sub-resources) so it can be edited in Godot's
//! inspector too. Forge edits it as the JSON the package used to read:
//! {"currencies": {id: {"name", "start"}}, "items": {id: {"name", "rarity", "shards"}}, "banners": [...],
//!  "daily": [...], "stamina": {"max", "regen_seconds"}, "shop": [...]}.
//! Dictionaries (odds, pools, pity, what an offer gives) are written as JSON, which Godot's text format reads as is.

use super::tres_data::{get, lines, literal, refs};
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
    super::tres_data::save(project, FILE, &to_tres(setup), "Gacha setup")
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
                K::Raw => literal(v),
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

fn value(raw: &str, kind: K) -> Value {
    match kind {
        K::Str => json!(super::tres_data::read_text(raw)),
        K::Int => json!(raw.trim().parse::<f64>().map(|f| f as i64).unwrap_or(0)),
        K::Real => json!(raw.trim().parse::<f64>().unwrap_or(0.0)),
        K::Raw => super::tres_data::value(raw),
    }
}

pub(super) fn from_tres(file: &str) -> Value {
    let doc = crate::project::scene_text::parse_tscn(file);
    let subs: Vec<(String, Vec<(String, String)>)> =
        doc.sections.iter().filter(|s| s.tag == "sub_resource").map(|s| (s.unquoted("id").unwrap_or_default(), lines(&s.body))).collect();
    let main = doc.sections.iter().find(|s| s.tag == "resource").map(|m| lines(&m.body)).unwrap_or_default();
    let entries = |what: &str| -> Vec<&Vec<(String, String)>> {
        refs(&get(&main, what).unwrap_or_default()).into_iter().filter_map(|id| subs.iter().find(|s| s.0 == id).map(|s| &s.1)).collect()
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
            let id = get(p, "id").map(|v| super::tres_data::read_text(&v)).unwrap_or_default();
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
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/gacha_data/tests.rs"]
mod tests;
