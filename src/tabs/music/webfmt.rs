//! Converter between the web app's music JSON (js/music*.js: `.kmus.json` song files and the `music` block of a project) and the native model.
//! Differences handled: tracker patterns store each channel as a sparse object `{ "<row>": cell }` (native: dense `Vec<Cell>`), instrument params use
//! camelCase (`loopStart`, `loopEnd`, `gmProgram`), project assets may carry base64 `embed` bytes, and song files say `kilnMusic: 1`.
use super::model::*;
use serde_json::{json, Map, Value};

const CAMEL: [(&str, &str); 3] = [("loop_start", "loopStart"), ("loop_end", "loopEnd"), ("gm_program", "gmProgram")];

fn rename_keys(o: &mut Map<String, Value>, pairs: &[(&str, &str)], to_web: bool) {
    for (native, web) in pairs { let (from, to) = if to_web { (native, web) } else { (web, native) }; if let Some(v) = o.remove(*from) { o.insert((*to).to_string(), v); } }
}
fn fix_inst(v: &mut Value, to_web: bool) { if let Some(p) = v.get_mut("p").and_then(|p| p.as_object_mut()) { rename_keys(p, &CAMEL, to_web); if !to_web { for k in ["hash", "sfx"] { if p.get(k).is_some_and(|x| x.is_null()) { p.remove(k); } } } } }

/// Web song JSON (sparse channels) -> native-serde JSON (dense channels).
fn song_from_web(v: &mut Value) {
    let Some(tr) = v.get_mut("tr").and_then(|t| t.as_object_mut()) else { return };
    tr.remove("channels");
    let nch = tr.get("chan").and_then(|c| c.as_array()).map_or(0, |c| c.len());
    if let Some(pats) = tr.get_mut("patterns").and_then(|p| p.as_array_mut()) { for p in pats {
        let rows = p.get("rows").and_then(|r| r.as_u64()).unwrap_or(64) as usize;
        let chs = p.get("ch").and_then(|c| c.as_array()).cloned().unwrap_or_default(); let mut dense: Vec<Value> = vec![];
        for c in 0..nch.max(chs.len()) {
            let mut col = vec![json!({}); rows];
            match chs.get(c) {
                Some(Value::Object(m)) => for (k, cell) in m { if let Ok(r) = k.parse::<usize>() { if r < rows { col[r] = cell.clone(); } } },
                Some(Value::Array(a)) => for (r, cell) in a.iter().enumerate().take(rows) { if cell.is_object() { col[r] = cell.clone(); } },
                _ => {}
            }
            dense.push(Value::Array(col));
        }
        p["ch"] = Value::Array(dense);
    } }
}
/// Native JSON -> web JSON.
fn song_to_web(v: &mut Value) {
    let Some(tr) = v.get_mut("tr").and_then(|t| t.as_object_mut()) else { return };
    let nch = tr.get("chan").and_then(|c| c.as_array()).map_or(0, |c| c.len()); tr.insert("channels".into(), json!(nch));
    if let Some(pats) = tr.get_mut("patterns").and_then(|p| p.as_array_mut()) { for p in pats {
        let chs = p.get("ch").and_then(|c| c.as_array()).cloned().unwrap_or_default(); let mut out = vec![];
        for col in chs { let mut m = Map::new(); for (r, cell) in col.as_array().cloned().unwrap_or_default().into_iter().enumerate() {
            let Some(o) = cell.as_object() else { continue }; if o.get("n").is_none() && o.get("i").is_none() && o.get("v").is_none() && o.get("fx").is_none() { continue; }
            m.insert(r.to_string(), cell); } out.push(Value::Object(m)); }
        p["ch"] = Value::Array(out);
    } }
}

/// Parse a web `.kmus.json` (or a native `kilnMusic: 2` file): the song plus the instruments and SFX it carries.
pub fn parse_song_file(v: &Value) -> Result<(Song, Vec<Instrument>, Vec<SfxEntry>), String> {
    if v.get("kilnMusic").is_none() { return Err("not a KILN song file".into()); }
    let mut s = v.get("song").cloned().ok_or("song file has no song")?; song_from_web(&mut s);
    let song: Song = serde_json::from_value(s).map_err(|e| format!("song: {e}"))?;
    let mut insts = vec![]; for mut i in v.get("instruments").and_then(|a| a.as_array()).cloned().unwrap_or_default() { fix_inst(&mut i, false); insts.push(serde_json::from_value::<Instrument>(i).map_err(|e| format!("instrument: {e}"))?); }
    let sfx: Vec<SfxEntry> = serde_json::from_value(v.get("sfx").cloned().unwrap_or(json!([]))).map_err(|e| format!("sfx: {e}"))?;
    Ok((song, insts, sfx))
}
/// Write a web-compatible song file (`kilnMusic: 1`).
pub fn song_file(song: &Song, insts: &[&Instrument], sfx: &[&SfxEntry]) -> Value {
    let mut s = serde_json::to_value(song).unwrap_or_default(); song_to_web(&mut s);
    let is: Vec<Value> = insts.iter().map(|i| { let mut v = serde_json::to_value(i).unwrap_or_default(); fix_inst(&mut v, true); v }).collect();
    json!({"kilnMusic": 1, "song": s, "instruments": is, "sfx": sfx})
}
/// Single instrument file: `{ "kilnInstrument": 1, "instrument": .., "sfx": [..] }` (sfx = the generated sound it references).
pub fn instrument_file(i: &Instrument, sfx: Option<&SfxEntry>) -> Value { let mut v = serde_json::to_value(i).unwrap_or_default(); fix_inst(&mut v, true); json!({"kilnInstrument": 1, "instrument": v, "sfx": sfx.into_iter().collect::<Vec<_>>()}) }
pub fn parse_instrument_file(v: &Value) -> Result<(Instrument, Option<SfxEntry>), String> {
    let mut i = v.get("instrument").cloned().ok_or("not a KILN instrument file")?; fix_inst(&mut i, false);
    Ok((serde_json::from_value(i).map_err(|e| e.to_string())?, v.get("sfx").and_then(|a| a.as_array()).and_then(|a| a.first()).and_then(|x| serde_json::from_value(x.clone()).ok())))
}
/// Single SFX file: `{ "kilnSfx": 1, "name": .., "params": {..} }` (params are the same sfxr keys the web generator uses).
pub fn sfx_file(e: &SfxEntry) -> Value { json!({"kilnSfx": 1, "id": e.id, "name": e.name, "params": e.params}) }
pub fn parse_sfx_file(v: &Value) -> Result<SfxEntry, String> {
    let params = serde_json::from_value(v.get("params").cloned().ok_or("not a KILN sfx file")?).map_err(|e| e.to_string())?;
    Ok(SfxEntry { id: uid("s"), name: v.get("name").and_then(|n| n.as_str()).unwrap_or("Imported sfx").into(), params })
}

pub fn unb64(s: &str) -> Vec<u8> {
    let (mut o, mut acc, mut bits) = (vec![], 0u32, 0);
    for ch in s.bytes() { let v = match ch { b'A'..=b'Z' => ch - b'A', b'a'..=b'z' => ch - b'a' + 26, b'0'..=b'9' => ch - b'0' + 52, b'+' => 62, b'/' => 63, _ => continue } as u32; acc = acc << 6 | v; bits += 6; if bits >= 8 { bits -= 8; o.push((acc >> bits) as u8); acc &= (1 << bits) - 1; } }
    o
}
/// A web project's `music` block (or a project object holding one): native data + the embedded asset bytes `(hash, bytes)`.
pub fn parse_project_music(v: &Value) -> Result<(MusicData, Vec<(String, Vec<u8>)>), String> {
    let m = v.get("music").unwrap_or(v); if m.get("songs").is_none() && m.get("instruments").is_none() { return Err("no music data".into()); }
    let mut assets = vec![]; let mut out = Map::new();
    let mut songs = m.get("songs").and_then(|a| a.as_array()).cloned().unwrap_or_default(); for s in &mut songs { song_from_web(s); } out.insert("songs".into(), Value::Array(songs));
    let mut insts = m.get("instruments").and_then(|a| a.as_array()).cloned().unwrap_or_default(); for i in &mut insts { fix_inst(i, false); } out.insert("instruments".into(), Value::Array(insts));
    out.insert("sfx".into(), m.get("sfx").cloned().unwrap_or(json!([])));
    let mut al = vec![]; for a in m.get("assets").and_then(|a| a.as_array()).cloned().unwrap_or_default() {
        if let (Some(h), Some(e)) = (a.get("hash").and_then(|h| h.as_str()), a.get("embed").and_then(|e| e.as_str())) { assets.push((h.to_string(), unb64(e))); }
        al.push(json!({"hash": a.get("hash"), "name": a.get("name"), "size": a.get("size").cloned().unwrap_or(json!(0)), "kind": a.get("kind").cloned().unwrap_or(json!("sample"))}));
    }
    out.insert("assets".into(), Value::Array(al));
    Ok((serde_json::from_value(Value::Object(out)).map_err(|e| format!("music: {e}"))?, assets))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A song file exactly as js/music.js writes it (sparse channels, camelCase params, kilnMusic 1).
    const WEB: &str = r#"{"kilnMusic":1,"song":{"id":"gabc","name":"Web song","mode":"tracker","bpm":125,"master":{"vol":0.8,"reverb":{"on":true,"mix":0.25},"delay":{"on":true,"time":0.3,"fb":0.3,"mix":0.2}},
      "tr":{"channels":2,"rpb":4,"patterns":[{"rows":8,"ch":[{"0":{"n":60,"i":0,"v":48},"4":{"n":-1}},{"2":{"n":64,"i":1,"v":40,"fx":"0","fp":55},"3":{"fx":"0","fp":55}}]}],"order":[0],
      "chan":[{"vol":0.8,"pan":0,"mute":false,"solo":false,"send":0.1,"dsend":0},{"vol":0.7,"pan":0.2,"mute":false,"solo":false,"send":0,"dsend":0}]},"roll":null},
      "instruments":[{"id":"i_lead","name":"Lead","type":"pulse","p":{"a":0.005,"d":0.1,"s":0.6,"r":0.1,"gain":0.3,"vib":{"rate":5.5,"depth":0,"delay":0.15},"pe":{"cents":0,"time":0.06},"duty":0.5}},
      {"id":"i_s","name":"Smp","type":"sample","p":{"hash":"abc123","file":"x.wav","root":60,"loop":true,"loopStart":0.1,"loopEnd":0.4,"a":0.002,"r":0.08,"gain":0.8}}],"sfx":[]}"#;
    #[test] fn web_song_round_trips() {
        let v: Value = serde_json::from_str(WEB).unwrap(); let (song, insts, sfx) = parse_song_file(&v).unwrap();
        let t = song.tr.as_ref().unwrap(); assert_eq!(t.patterns[0].ch.len(), 2); assert_eq!(t.patterns[0].ch[0].len(), 8);
        assert_eq!(t.patterns[0].ch[0][0].n, Some(60)); assert_eq!(t.patterns[0].ch[0][4].n, Some(-1)); assert_eq!(t.patterns[0].ch[1][2].fx, Some('0')); assert_eq!(t.patterns[0].ch[1][2].fp, 55); assert!(t.patterns[0].ch[1][0].is_empty());
        assert!(insts[1].p.looping && (insts[1].p.loop_start - 0.1).abs() < 1e-6 && (insts[1].p.loop_end - 0.4).abs() < 1e-6);
        // export back to the web shape and re-import: identical model, and the JSON has the sparse + camelCase shape
        let out = song_file(&song, &insts.iter().collect::<Vec<_>>(), &sfx.iter().collect::<Vec<_>>());
        assert_eq!(out["kilnMusic"], 1); assert_eq!(out["song"]["tr"]["channels"], 2); assert!(out["song"]["tr"]["patterns"][0]["ch"][0].is_object()); assert_eq!(out["song"]["tr"]["patterns"][0]["ch"][0].as_object().unwrap().len(), 2);
        assert_eq!(out["instruments"][1]["p"]["loopStart"].as_f64().map(|x| (x * 10.0).round()), Some(1.0)); assert!(out["instruments"][1]["p"].get("loop_start").is_none());
        let (s2, i2, _) = parse_song_file(&out).unwrap(); assert_eq!(s2, song); assert_eq!(i2, insts);
    }
    #[test] fn roll_song_and_project_music() {
        let insts = starter_instruments(); let roll = demo_roll(&insts); let f = song_file(&roll, &insts.iter().collect::<Vec<_>>(), &[]); let (s, i, _) = parse_song_file(&f).unwrap(); assert_eq!(s, roll); assert_eq!(i.len(), insts.len());
        let tr = demo_tracker(&insts); let f = song_file(&tr, &[], &[]); assert_eq!(parse_song_file(&f).unwrap().0, tr);
        let proj = json!({"music": {"songs": [serde_json::from_str::<Value>(WEB).unwrap()["song"].clone()], "instruments": serde_json::from_str::<Value>(WEB).unwrap()["instruments"].clone(), "sfx": [], "assets": [{"hash": "abc123", "name": "x.wav", "size": 3, "kind": "sample", "embedded": true, "embed": "AQID"}]}});
        let (d, assets) = parse_project_music(&proj).unwrap(); assert_eq!(d.songs.len(), 1); assert_eq!(assets, vec![("abc123".to_string(), vec![1u8, 2, 3])]); assert_eq!(d.assets[0].kind, "sample");
    }
    #[test] fn instrument_and_sfx_files() {
        let i = default_inst(InstType::Sample, Some("s")); let f = instrument_file(&i, None); assert_eq!(parse_instrument_file(&f).unwrap().0, i);
        let e = SfxEntry { id: "s1".into(), name: "boom".into(), params: Default::default() }; let g = sfx_file(&e); let b = parse_sfx_file(&g).unwrap(); assert_eq!((b.name.as_str(), &b.params), ("boom", &e.params));
        assert!(parse_song_file(&json!({"x": 1})).is_err());
    }
}
