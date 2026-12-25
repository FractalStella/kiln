//! The game's calendar (Clock package), kept as a Godot resource `res://kiln/time.tres`
//! (KilnCalendar holding KilnMonth, KilnDayPhase and KilnHoliday sub-resources) so it can be
//! edited in Godot's inspector too. Forge edits it as JSON: {"start_day", "start_time",
//! "year_start", "weekdays", "months": [{"name", "days"}], "phases": [{"name", "from", "tint"}],
//! "holidays": [{"name", "month", "day"}]}, tints as "#rrggbb" ("" for none).

use crate::project::tres::{Tres, num, text};
use serde_json::{Value, json};
use std::path::Path;

pub(super) const FILE: &str = "kiln/time.tres";
const PACKAGE_RES: &str = "res://addons/kiln_time";

/// The calendar of the game in `project`, or `{}` when it has none.
pub(super) fn read(project: &Path) -> Value {
    std::fs::read_to_string(project.join(FILE)).map(|t| from_tres(&t)).unwrap_or_else(|_| json!({}))
}

fn int(v: &Value, d: i64) -> String {
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).unwrap_or(d).to_string()
}

pub(super) fn to_tres(cal: &Value) -> String {
    let mut tres = Tres::new(PACKAGE_RES);
    let mut months = vec![];
    for (i, m) in cal["months"].as_array().into_iter().flatten().enumerate() {
        let props = vec![("name", text(m["name"].as_str().unwrap_or(""))), ("days", int(&m["days"], 28))];
        months.push(tres.sub(&format!("month_{}", i + 1), "month.gd", props));
    }
    let mut phases = vec![];
    for (i, p) in cal["phases"].as_array().into_iter().flatten().enumerate() {
        let mut props = vec![("name", text(p["name"].as_str().unwrap_or(""))), ("from", text(p["from"].as_str().unwrap_or("00:00")))];
        if let Some(c) = p["tint"].as_str().and_then(super::kit_editors::parse_colour) {
            let [r, g, b, a] = c.to_srgba_unmultiplied();
            let f = |v: u8| num(f32::from(v) / 255.0);
            props.push(("tint", format!("Color({}, {}, {}, {})", f(r), f(g), f(b), f(a))));
        }
        phases.push(tres.sub(&format!("phase_{}", i + 1), "day_phase.gd", props));
    }
    let mut holidays = vec![];
    for (i, h) in cal["holidays"].as_array().into_iter().flatten().enumerate() {
        let props = vec![("name", text(h["name"].as_str().unwrap_or(""))), ("month", int(&h["month"], 1)), ("day", int(&h["day"], 1))];
        holidays.push(tres.sub(&format!("holiday_{}", i + 1), "holiday.gd", props));
    }
    let mut props = vec![
        ("start_day", int(&cal["start_day"], 1)),
        ("start_time", text(cal["start_time"].as_str().unwrap_or("08:00"))),
        ("year_start", int(&cal["year_start"], 1)),
    ];
    if let Some(days) = cal["weekdays"].as_array().filter(|a| !a.is_empty()) {
        let names: Vec<String> = days.iter().filter_map(Value::as_str).map(text).collect();
        props.push(("weekdays", format!("PackedStringArray({})", names.join(", "))));
    }
    props.push(("months", tres.list("month.gd", &months)));
    props.push(("phases", tres.list("day_phase.gd", &phases)));
    props.push(("holidays", tres.list("holiday.gd", &holidays)));
    tres.finish("KilnCalendar", "calendar.gd", props)
}

pub(super) fn from_tres(file: &str) -> Value {
    let doc = crate::project::scene_text::parse_tscn(file);
    let props = |body: &[String]| -> Vec<(String, String)> {
        body.iter().filter_map(|l| l.split_once(" = ").map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))).collect()
    };
    let get = |p: &[(String, String)], k: &str| p.iter().find(|x| x.0 == k).map(|x| x.1.clone()).unwrap_or_default();
    let unq = |v: String| crate::project::scene_text::unquote(&v);
    let num = |v: String, d: i64| v.parse::<i64>().unwrap_or(d);
    let refs = |v: &str| -> Vec<String> {
        v.split("SubResource(").skip(1).filter_map(|p| p.split(')').next()).map(crate::project::scene_text::unquote).collect()
    };
    let subs: Vec<(String, Vec<(String, String)>)> =
        doc.sections.iter().filter(|s| s.tag == "sub_resource").map(|s| (s.unquoted("id").unwrap_or_default(), props(&s.body))).collect();
    let sub = |id: &str| subs.iter().find(|s| s.0 == id).map(|s| s.1.clone()).unwrap_or_default();
    let main = doc.sections.iter().find(|s| s.tag == "resource").map(|m| props(&m.body)).unwrap_or_default();
    let months: Vec<Value> = refs(&get(&main, "months"))
        .iter()
        .map(|id| {
            let m = sub(id);
            json!({"name": unq(get(&m, "name")), "days": num(get(&m, "days"), 28)})
        })
        .collect();
    let phases: Vec<Value> = refs(&get(&main, "phases"))
        .iter()
        .map(|id| {
            let p = sub(id);
            let tint = get(&p, "tint")
                .strip_prefix("Color(")
                .and_then(|r| r.strip_suffix(')'))
                .map(|inner| {
                    let c: Vec<f32> = inner.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    let b = |f: f32| (f.clamp(0.0, 1.0) * 255.0).round() as u8;
                    if c.len() == 4 { format!("#{:02x}{:02x}{:02x}{:02x}", b(c[0]), b(c[1]), b(c[2]), b(c[3])) } else { String::new() }
                })
                .unwrap_or_default();
            json!({"name": unq(get(&p, "name")), "from": unq(get(&p, "from")), "tint": tint})
        })
        .collect();
    let holidays: Vec<Value> = refs(&get(&main, "holidays"))
        .iter()
        .map(|id| {
            let h = sub(id);
            json!({"name": unq(get(&h, "name")), "month": num(get(&h, "month"), 1), "day": num(get(&h, "day"), 1)})
        })
        .collect();
    let weekdays: Vec<Value> = get(&main, "weekdays")
        .strip_prefix("PackedStringArray(")
        .and_then(|r| r.strip_suffix(')'))
        .map(|inner| super::relations_data::split_quoted(inner).iter().map(|w| json!(crate::project::scene_text::unquote(w))).collect())
        .unwrap_or_default();
    let start_time = get(&main, "start_time");
    json!({
        "start_day": num(get(&main, "start_day"), 1),
        "start_time": if start_time.is_empty() { "08:00".to_string() } else { unq(start_time) },
        "year_start": num(get(&main, "year_start"), 1),
        "weekdays": weekdays.into_iter().filter(|w| w.as_str().is_some_and(|s| !s.is_empty())).collect::<Vec<_>>(),
        "months": months,
        "phases": phases,
        "holidays": holidays,
    })
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/time_data/tests.rs"]
mod tests;
