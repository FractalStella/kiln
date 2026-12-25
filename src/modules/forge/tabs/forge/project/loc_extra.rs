use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

pub(super) fn plural_categories(lang: &str) -> (&'static [&'static str], &'static str) {
    match lang.split('-').next().unwrap_or(lang) {
        "ja" | "zh" | "ko" | "vi" | "th" | "id" | "ms" => (&["other"], "nplurals=1; plural=0;"),
        "fr" | "pt" => (&["one", "other"], "nplurals=2; plural=(n > 1);"),
        "ru" | "uk" | "be" => (
            &["one", "few", "many"],
            "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<12 || n%100>14) ? 1 : 2);",
        ),
        "pl" => (&["one", "few", "many"], "nplurals=3; plural=(n==1 ? 0 : n%10>=2 && n%10<=4 && (n%100<12 || n%100>14) ? 1 : 2);"),
        "cs" | "sk" => (&["one", "few", "other"], "nplurals=3; plural=(n==1) ? 0 : (n>=2 && n<=4) ? 1 : 2;"),
        "ar" => (
            &["zero", "one", "two", "few", "many", "other"],
            "nplurals=6; plural=(n==0 ? 0 : n==1 ? 1 : n==2 ? 2 : n%100>=3 && n%100<=10 ? 3 : n%100>=11 ? 4 : 5);",
        ),
        _ => (&["one", "other"], "nplurals=2; plural=(n != 1);"),
    }
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}

/// Plural pairs from tn() calls and from {#count:one|many} tags in the lines.
pub(super) fn plural_pairs(project: &Path, source: &BTreeMap<String, String>) -> Vec<(String, String)> {
    let mut out = super::pot::plural_pairs(project);
    for text in source.values() {
        let mut rest = text.as_str();
        while let Some(at) = rest.find("{#") {
            let tail = &rest[at + 2..];
            let Some(end) = tail.find('}') else { break };
            if let Some((_, forms)) = tail[..end].split_once(':') {
                if let Some((one, many)) = forms.split_once('|') {
                    out.push((one.to_string(), many.to_string()));
                }
            }
            rest = &tail[end..];
        }
    }
    out.sort();
    out.dedup();
    out
}

/// PO entries with msgid_plural for each pair; translations live under "<key>#<category>".
pub(super) fn po_plurals(lang: &str, pairs: &[(String, String)], table: &BTreeMap<String, String>, template: bool) -> String {
    let (cats, _) = plural_categories(lang);
    let mut out = String::new();
    for (one, many) in pairs {
        let key = super::studio::text_key(one);
        out.push_str(&format!("msgid \"{}\"\nmsgid_plural \"{}\"\n", escape(one), escape(many)));
        for (i, cat) in cats.iter().enumerate() {
            let value = if template { "" } else { table.get(&format!("{key}#{cat}")).map(String::as_str).unwrap_or("") };
            out.push_str(&format!("msgstr[{i}] \"{}\"\n", escape(value)));
        }
        out.push('\n');
    }
    out
}

pub(super) fn plural_header(lang: &str) -> String {
    format!("\"Plural-Forms: {}\\n\"\n", plural_categories(lang).1)
}

fn unquote(line: &str) -> String {
    let inner = line.trim().trim_start_matches('"').trim_end_matches('"');
    inner.replace("\\n", "\n").replace("\\\"", "\"").replace("\\\\", "\\")
}

/// Reads msgstr[i] lines of plural entries back into "<key>#<category>" slots. Returns how many were set.
pub(super) fn import_po_plurals(lang: &str, text: &str, table: &mut BTreeMap<String, String>) -> usize {
    let (cats, _) = plural_categories(lang);
    let mut key: Option<String> = None;
    let mut singular = String::new();
    let mut set = 0;
    for line in text.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("msgid ") {
            singular = unquote(rest);
        } else if l.starts_with("msgid_plural ") {
            key = Some(super::studio::text_key(&singular));
        } else if let (Some(k), Some(rest)) = (&key, l.strip_prefix("msgstr[")) {
            let Some((index, value)) = rest.split_once(']') else { continue };
            let Ok(i) = index.parse::<usize>() else { continue };
            let value = unquote(value);
            if let Some(cat) = cats.get(i).filter(|_| !value.is_empty()) {
                table.insert(format!("{k}#{cat}"), value);
                set += 1;
            }
        } else if l.is_empty() {
            key = None;
        }
    }
    set
}

pub(super) fn to_xliff(
    lang: &str,
    source: &BTreeMap<String, String>,
    table: &BTreeMap<String, String>,
    notes: &BTreeMap<String, String>,
) -> String {
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xliff version=\"1.2\" xmlns=\"urn:oasis:names:tc:xliff:document:1.2\">\n  <file original=\"kiln\" source-language=\"en\" target-language=\"{}\" datatype=\"plaintext\">\n    <body>\n",
        crate::util::text::xml_attr(lang)
    );
    for (key, text) in source {
        out.push_str(&format!(
            "      <trans-unit id=\"{}\">\n        <source>{}</source>\n",
            crate::util::text::xml_attr(key),
            crate::util::text::xml_text(text)
        ));
        if let Some(t) = table.get(key).filter(|t| !t.is_empty()) {
            out.push_str(&format!("        <target>{}</target>\n", crate::util::text::xml_text(t)));
        }
        if let Some(n) = notes.get(key).filter(|n| !n.is_empty()) {
            out.push_str(&format!("        <note>{}</note>\n", crate::util::text::xml_text(n)));
        }
        out.push_str("      </trans-unit>\n");
    }
    out.push_str("    </body>\n  </file>\n</xliff>\n");
    out
}

// Translations come back from the translator's tool: every <trans-unit id=".."> with a non-empty <target> for a
// known key is taken. A file that is not valid XML imports nothing.
pub(super) fn import_xliff(text: &str, source: &BTreeMap<String, String>, table: &mut BTreeMap<String, String>) -> usize {
    let Ok(doc) = roxmltree::Document::parse(text) else { return 0 };
    let mut set = 0;
    for unit in doc.descendants().filter(|n| n.tag_name().name() == "trans-unit") {
        let Some(id) = unit.attribute("id") else { continue };
        let target: String = unit
            .children()
            .find(|n| n.tag_name().name() == "target")
            .map(|t| t.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect())
            .unwrap_or_default();
        if source.contains_key(id) && !target.is_empty() {
            table.insert(id.to_string(), target);
            set += 1;
        }
    }
    set
}

pub(super) fn read_map(project: &Path, name: &str) -> BTreeMap<String, String> {
    std::fs::read_to_string(project.join("kiln/i18n").join(name)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub(super) fn write_map(project: &Path, name: &str, map: &BTreeMap<String, String>) {
    let _ = std::fs::create_dir_all(project.join("kiln/i18n"));
    let text = serde_json::to_string_pretty(map).unwrap_or_default() + "\n";
    if let Err(e) = crate::project::save_game_json(&project.join("kiln/i18n").join(name), &text) {
        crate::modules::notify(crate::modules::Level::Error, format!("Could not save {name}: {e:#}"));
    }
}

/// How many characters fit in the dialogue box of the active text box look (columns × lines).
pub(super) fn box_capacity(project: &Path) -> usize {
    let godot = crate::project::godot::settings_text(project);
    let read =
        |k: &str, d: f64| godot.lines().find_map(|l| l.trim().strip_prefix(k).and_then(|v| v.trim().parse::<f64>().ok())).unwrap_or(d);
    let (vw, vh) = (read("window/size/viewport_width=", 1152.0), read("window/size/viewport_height=", 648.0));
    let skins: Value = super::narration_looks::read(project);
    let active = skins["active"].as_str().unwrap_or("");
    let look = &skins["skins"][active];
    let num = |k: &str, d: f64| look[k].as_f64().unwrap_or(d);
    let size = num("font_size", 16.0).max(6.0);
    let width = (num("right", 0.95) - num("left", 0.05)) * vw - 40.0;
    let height = (num("bottom", 0.96) - num("top", 0.72)) * vh - 24.0;
    let cols = (width / (size * 0.55)).max(10.0);
    let lines = (height / (size * 1.35)).floor().max(1.0);
    (cols * lines) as usize
}

/// Lines whose translation will not fit the dialogue box.
pub(super) fn too_long(table: &BTreeMap<String, String>, capacity: usize) -> Vec<String> {
    table.iter().filter(|(k, t)| !k.contains('#') && t.chars().count() > capacity).map(|(k, _)| k.clone()).collect()
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/project/loc_extra/tests.rs"]
mod tests;
