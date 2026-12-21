//! Krita brush presets (.kpp) and bundles (.bundle) as Kiln brushes. Written from Krita's public documentation and the
//! file layout (a .kpp is a PNG whose text chunk "preset" holds the preset as XML; a bundle is a zip of presets and
//! the tips they use), not from Krita's code. Only the settings Kiln has an equal for come over: size, opacity, flow,
//! spacing, angle, roundness, the pressure switches and the tip. Anything else is dropped.

use super::model::Brush;
use super::settings::{Dyn, PRESS, key};
use super::tipfiles;
use super::tips::Pic;
use std::collections::HashMap;
use std::io::Read;

/// Brushes in a .kpp or .bundle file. Empty if it is neither.
pub fn import(file: &[u8]) -> Vec<Brush> {
    if file.starts_with(b"PK") { from_bundle(file) } else { from_kpp(file, &HashMap::new()).into_iter().collect() }
}

/// Every preset of a bundle, with the tips the bundle carries.
pub fn from_bundle(file: &[u8]) -> Vec<Brush> {
    let Ok(mut z) = zip::ZipArchive::new(std::io::Cursor::new(file)) else { return Vec::new() };
    let (mut presets, mut tips) = (Vec::new(), HashMap::new());
    // A hostile pack must not make the program read without end.
    let mut total = 0u64;
    for i in 0..z.len().min(5000) {
        let Ok(mut f) = z.by_index(i) else { continue };
        total += f.size();
        if total > 256 * 1024 * 1024 {
            break;
        }
        let name = f.name().map(|n| n.into_owned()).unwrap_or_default();
        let lower = name.to_ascii_lowercase();
        let base = name.rsplit('/').next().unwrap_or(&name).to_string();
        if f.size() > 64 * 1024 * 1024 || f.is_dir() {
            continue;
        }
        let mut bytes = Vec::new();
        if f.read_to_end(&mut bytes).is_err() {
            continue;
        }
        if lower.ends_with(".kpp") {
            presets.push(bytes);
        } else if [".gbr", ".gih", ".png", ".jpg", ".svg"].iter().any(|e| lower.ends_with(e)) {
            tips.insert(base, bytes);
        }
    }
    presets.iter().filter_map(|p| from_kpp(p, &tips)).collect()
}

/// The preset XML in a .kpp: the "preset" text chunk of the PNG (plain, or compressed).
fn preset_xml(png: &[u8]) -> Option<String> {
    if png.get(..8)? != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let mut at = 8;
    while let Some(head) = png.get(at..at + 8) {
        let len = u32::from_be_bytes(head[..4].try_into().ok()?) as usize;
        let kind = &head[4..8];
        let body = png.get(at + 8..at + 8 + len)?;
        if kind == b"tEXt" {
            if let Some(z) = body.iter().position(|c| *c == 0) {
                if &body[..z] == b"preset" {
                    // Latin-1 is its own first 256 code points.
                    return Some(body[z + 1..].iter().map(|c| *c as char).collect());
                }
            }
        }
        if kind == b"IEND" {
            break;
        }
        at += 12 + len;
    }
    // Compressed text chunks: let the PNG reader unpack them.
    let reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().ok()?;
    let info = reader.info();
    info.compressed_latin1_text
        .iter()
        .find(|t| t.keyword == "preset")
        .and_then(|t| t.get_text().ok())
        .or_else(|| info.utf8_text.iter().find(|t| t.keyword == "preset").and_then(|t| t.get_text().ok()))
}

fn num(params: &HashMap<String, String>, names: &[&str]) -> Option<f32> {
    names.iter().find_map(|n| params.get(*n)).and_then(|v| v.trim().parse::<f32>().ok()).filter(|v| v.is_finite())
}
fn flag(params: &HashMap<String, String>, names: &[&str]) -> bool {
    names.iter().find_map(|n| params.get(*n)).is_some_and(|v| v.trim().eq_ignore_ascii_case("true") || v.trim() == "1")
}

/// Every `resource` element (a tip the preset carries) of `xml`, by file name, with its bytes.
fn embedded(xml: &str, into: &mut HashMap<String, Vec<u8>>) {
    use base64::Engine;
    let Ok(doc) = roxmltree::Document::parse(xml) else { return };
    for r in doc.descendants().filter(|n| n.has_tag_name("resource")) {
        let name = r.attribute("filename").or_else(|| r.attribute("name")).unwrap_or_default();
        let text: String = r.text().unwrap_or_default().chars().filter(|c| !c.is_whitespace()).collect();
        if let Ok(b) = base64::engine::general_purpose::STANDARD.decode(text) {
            let base = name.rsplit(['/', '\\']).next().unwrap_or(name).to_string();
            if !base.is_empty() && !b.is_empty() {
                into.insert(base, b);
            }
        }
    }
}

/// One .kpp as a brush; `tips` are the tip files that came with it (a bundle's). None if it is no preset.
pub fn from_kpp(file: &[u8], tips: &HashMap<String, Vec<u8>>) -> Option<Brush> {
    let xml = preset_xml(file)?;
    let doc = roxmltree::Document::parse(&xml).ok()?;
    let root = doc.root_element();
    if !root.has_tag_name("Preset") {
        return None;
    }
    let mut params = HashMap::new();
    for p in root.children().filter(|n| n.has_tag_name("param")) {
        if let Some(n) = p.attribute("name") {
            params.insert(n.to_string(), p.text().unwrap_or_default().to_string());
        }
    }
    let mut tips = tips.clone();
    for v in params.values().filter(|v| v.trim_start().starts_with('<')) {
        embedded(v, &mut tips);
    }
    let mut b = Brush::default();
    b.name = root.attribute("name").unwrap_or("Krita preset").replace('_', " ");
    b.group = "Imported".into();
    b.note = format!("From an imported preset ({})", root.attribute("paintopid").unwrap_or("paintbrush"));
    // The tip: a picture (with its spacing and angle), or Krita's computed round or square one.
    let def = params.get("brush_definition").and_then(|d| roxmltree::Document::parse(d).ok());
    let (mut size, mut spacing) = (num(&params, &["PaintOpSize", "brush_size"]), None);
    if let Some(d) = &def {
        let brush = d.root_element();
        let get = |n: &roxmltree::Node, a: &str| n.attribute(a).and_then(|v| v.parse::<f32>().ok());
        spacing = get(&brush, "spacing");
        if let Some(a) = get(&brush, "angle") {
            let deg = a.to_degrees().rem_euclid(360.0);
            b.vals.set(key::ANGLE, if deg > 180.0 { deg - 360.0 } else { deg });
        }
        if let Some(m) = brush.descendants().find(|n| n.has_tag_name("MaskGenerator")) {
            size = size.or(get(&m, "diameter"));
            if let Some(r) = get(&m, "ratio") {
                b.vals.set(key::ROUNDNESS, (r * 100.0).clamp(1.0, 100.0));
            }
            if let Some(f) = get(&m, "hfade") {
                b.vals.set(key::HARDNESS, ((1.0 - f) * 100.0).clamp(0.0, 100.0));
            }
            b.vals.set(key::TIP_KIND, 1.0);
            if m.attribute("type") == Some("rect") {
                b.vals.set(key::TIP_KIND, 0.0);
                b.pics[0] = Pic { builtin: "Square".into(), ..Pic::default() };
            }
        } else if let Some(file) = brush.attribute("filename") {
            let base = file.rsplit(['/', '\\']).next().unwrap_or(file);
            if let Some(bytes) = tips.get(base) {
                if let Some(frames) = tipfiles::read_tip(bytes) {
                    tipfiles::use_as_tip(&mut b, &frames);
                }
            }
        }
    }
    if let Some(s) = size {
        b.vals.set(key::SIZE, s.clamp(1.0, 2000.0));
    }
    if let Some(s) = spacing {
        b.vals.set(key::SPACING, (s * 100.0).clamp(1.0, 1000.0));
    }
    if let Some(o) = num(&params, &["OpacityValue"]) {
        b.vals.set(key::OPACITY, (o * 100.0).clamp(0.0, 100.0));
    }
    if let Some(f) = num(&params, &["FlowValue"]) {
        b.vals.set(key::FLOW, (f * 100.0).clamp(0.0, 100.0));
    }
    for (names, id) in [
        (&["PressureSize", "SizeUseCurve"][..], key::SIZE_DYN),
        (&["PressureOpacity", "OpacityUseCurve"][..], key::OPACITY_DYN),
        (&["PressureFlow", "FlowUseCurve"][..], key::FLOW_DYN),
    ] {
        let on = flag(&params, names);
        let d = if on { Dyn { src: PRESS, min: 0.0, ..Dyn::default() } } else { Dyn { src: 0, ..Dyn::default() } };
        b.vals.d.insert(id.0.to_string(), d);
    }
    Some(b)
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/brush/kpp/tests.rs"]
mod tests;
