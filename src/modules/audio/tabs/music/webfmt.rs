use super::model::*;
use anyhow::Context as _;
use serde_json::{Map, Value, json};

const CAMEL: [(&str, &str); 3] = [("loop_start", "loopStart"), ("loop_end", "loopEnd"), ("gm_program", "gmProgram")];

fn rename_keys(o: &mut Map<String, Value>, pairs: &[(&str, &str)], to_web: bool) {
    for (native, web) in pairs {
        let (from, to) = if to_web { (native, web) } else { (web, native) };
        if let Some(v) = o.remove(*from) {
            o.insert((*to).to_string(), v);
        }
    }
}
fn fix_inst(v: &mut Value, to_web: bool) {
    if let Some(p) = v.get_mut("p").and_then(|p| p.as_object_mut()) {
        rename_keys(p, &CAMEL, to_web);
        if !to_web {
            for k in ["hash", "sfx"] {
                if p.get(k).is_some_and(|x| x.is_null()) {
                    p.remove(k);
                }
            }
        }
    }
}

fn song_from_web(v: &mut Value) {
    let Some(tr) = v.get_mut("tr").and_then(|t| t.as_object_mut()) else { return };
    tr.remove("channels");
    let nch = tr.get("chan").and_then(|c| c.as_array()).map_or(0, |c| c.len());
    if let Some(pats) = tr.get_mut("patterns").and_then(|p| p.as_array_mut()) {
        for p in pats {
            let rows = p.get("rows").and_then(|r| r.as_u64()).unwrap_or(64) as usize;
            let chs = p.get("ch").and_then(|c| c.as_array()).cloned().unwrap_or_default();
            let mut dense: Vec<Value> = vec![];
            for c in 0..nch.max(chs.len()) {
                let mut col = vec![json!({}); rows];
                match chs.get(c) {
                    Some(Value::Object(m)) => {
                        for (k, cell) in m {
                            if let Ok(r) = k.parse::<usize>() {
                                if r < rows {
                                    col[r] = cell.clone();
                                }
                            }
                        }
                    }
                    Some(Value::Array(a)) => {
                        for (r, cell) in a.iter().enumerate().take(rows) {
                            if cell.is_object() {
                                col[r] = cell.clone();
                            }
                        }
                    }
                    _ => {}
                }
                dense.push(Value::Array(col));
            }
            p["ch"] = Value::Array(dense);
        }
    }
}
fn song_to_web(v: &mut Value) {
    let Some(tr) = v.get_mut("tr").and_then(|t| t.as_object_mut()) else { return };
    let nch = tr.get("chan").and_then(|c| c.as_array()).map_or(0, |c| c.len());
    tr.insert("channels".into(), json!(nch));
    if let Some(pats) = tr.get_mut("patterns").and_then(|p| p.as_array_mut()) {
        for p in pats {
            let chs = p.get("ch").and_then(|c| c.as_array()).cloned().unwrap_or_default();
            let mut out = vec![];
            for col in chs {
                let mut m = Map::new();
                for (r, cell) in col.as_array().cloned().unwrap_or_default().into_iter().enumerate() {
                    let Some(o) = cell.as_object() else { continue };
                    if o.get("n").is_none() && o.get("i").is_none() && o.get("v").is_none() && o.get("fx").is_none() {
                        continue;
                    }
                    m.insert(r.to_string(), cell);
                }
                out.push(Value::Object(m));
            }
            p["ch"] = Value::Array(out);
        }
    }
}

pub fn parse_song_file(v: &Value) -> anyhow::Result<(Song, Vec<Instrument>, Vec<SfxEntry>)> {
    if v.get("kilnMusic").is_none() {
        return Err(anyhow::anyhow!("not a KILN song file"));
    }
    let mut s = v.get("song").cloned().context("song file has no song")?;
    song_from_web(&mut s);
    let song: Song = serde_json::from_value(s).map_err(|e| anyhow::anyhow!("song: {e}"))?;
    let mut insts = vec![];
    for mut i in v.get("instruments").and_then(|a| a.as_array()).cloned().unwrap_or_default() {
        fix_inst(&mut i, false);
        insts.push(serde_json::from_value::<Instrument>(i).map_err(|e| anyhow::anyhow!("instrument: {e}"))?);
    }
    let sfx: Vec<SfxEntry> = serde_json::from_value(v.get("sfx").cloned().unwrap_or(json!([]))).map_err(|e| anyhow::anyhow!("sfx: {e}"))?;
    Ok((song, insts, sfx))
}
pub fn song_file(song: &Song, insts: &[&Instrument], sfx: &[&SfxEntry]) -> Value {
    let mut s = serde_json::to_value(song).unwrap_or_default();
    song_to_web(&mut s);
    let is: Vec<Value> = insts
        .iter()
        .map(|i| {
            let mut v = serde_json::to_value(i).unwrap_or_default();
            fix_inst(&mut v, true);
            v
        })
        .collect();
    json!({"kilnMusic": 1, "song": s, "instruments": is, "sfx": sfx})
}
pub fn instrument_file(i: &Instrument, sfx: Option<&SfxEntry>) -> Value {
    let mut v = serde_json::to_value(i).unwrap_or_default();
    fix_inst(&mut v, true);
    json!({"kilnInstrument": 1, "instrument": v, "sfx": sfx.into_iter().collect::<Vec<_>>()})
}
pub fn parse_instrument_file(v: &Value) -> anyhow::Result<(Instrument, Option<SfxEntry>)> {
    let mut i = v.get("instrument").cloned().context("not a KILN instrument file")?;
    fix_inst(&mut i, false);
    Ok((
        serde_json::from_value(i)?,
        v.get("sfx").and_then(|a| a.as_array()).and_then(|a| a.first()).and_then(|x| serde_json::from_value(x.clone()).ok()),
    ))
}
pub fn sfx_file(e: &SfxEntry) -> Value {
    json!({"kilnSfx": 1, "id": e.id, "name": e.name, "params": e.params})
}
pub fn parse_sfx_file(v: &Value) -> anyhow::Result<SfxEntry> {
    let params = serde_json::from_value(v.get("params").cloned().context("not a KILN sfx file")?)?;
    Ok(SfxEntry { id: uid("s"), name: v.get("name").and_then(|n| n.as_str()).unwrap_or("Imported sfx").into(), params })
}

pub use crate::util::text::unb64_lossy as unb64;
pub fn parse_project_music(v: &Value) -> anyhow::Result<(MusicData, Vec<(String, Vec<u8>)>)> {
    let m = v.get("music").unwrap_or(v);
    if m.get("songs").is_none() && m.get("instruments").is_none() {
        return Err(anyhow::anyhow!("no music data"));
    }
    let mut assets = vec![];
    let mut out = Map::new();
    let mut songs = m.get("songs").and_then(|a| a.as_array()).cloned().unwrap_or_default();
    for s in &mut songs {
        song_from_web(s);
    }
    out.insert("songs".into(), Value::Array(songs));
    let mut insts = m.get("instruments").and_then(|a| a.as_array()).cloned().unwrap_or_default();
    for i in &mut insts {
        fix_inst(i, false);
    }
    out.insert("instruments".into(), Value::Array(insts));
    out.insert("sfx".into(), m.get("sfx").cloned().unwrap_or(json!([])));
    let mut al = vec![];
    for a in m.get("assets").and_then(|a| a.as_array()).cloned().unwrap_or_default() {
        if let (Some(h), Some(e)) = (a.get("hash").and_then(|h| h.as_str()), a.get("embed").and_then(|e| e.as_str())) {
            assets.push((h.to_string(), unb64(e)));
        }
        al.push(json!({"hash": a.get("hash"), "name": a.get("name"), "size": a.get("size").cloned().unwrap_or(json!(0)), "kind": a.get("kind").cloned().unwrap_or(json!("sample"))}));
    }
    out.insert("assets".into(), Value::Array(al));
    Ok((serde_json::from_value(Value::Object(out)).map_err(|e| anyhow::anyhow!("music: {e}"))?, assets))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/audio/tabs/music/webfmt/tests.rs"]
mod tests;
