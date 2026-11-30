use super::*;
use crate::auto_export::ForgeFile;
use std::{collections::BTreeMap, path::PathBuf, sync::Mutex};

static MADE: Mutex<BTreeMap<PathBuf, u64>> = Mutex::new(BTreeMap::new());

pub(super) fn extension(unity: bool) -> &'static str { if unity { "mp4" } else { "ogv" } }

pub(super) fn fingerprint(doc: &Doc, ext: &str) -> u64 {
    let mut bytes = serde_json::to_vec(doc).unwrap_or_default(); bytes.extend_from_slice(ext.as_bytes());
    for m in &doc.media { if let Ok(meta) = std::fs::metadata(&m.path) { bytes.extend(meta.len().to_le_bytes()); if let Some(t) = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()) { bytes.extend(t.as_nanos().to_le_bytes()); } } }
    crate::auto_export::hash(&bytes)
}

pub(super) fn encode_args(doc: &Doc, out: &str, dir: &str, ext: &str) -> Result<(Vec<String>, Vec<render::MaskJob>), String> {
    let (mut args, masks) = doc.export_plan(out, dir)?;
    if ext == "ogv" {
        let from = args.iter().rposition(|a| a == "-c:v").ok_or("No video settings")?;
        let length = args.iter().rposition(|a| a == "-t").and_then(|i| args.get(i + 1).cloned()).ok_or("No video length")?;
        args.truncate(from);
        if let Some(i) = args.iter().position(|a| a == "-c:a") { args[i + 1] = "libvorbis".into(); if args.get(i + 2).is_some_and(|a| a == "-b:a") { args[i + 2] = "-q:a".into(); args[i + 3] = "5".into(); } }
        args.extend(["-c:v", "libtheora", "-q:v", "7", "-pix_fmt", "yuv420p", "-r"].map(String::from)); args.push(doc.fps.max(1).to_string()); args.extend(["-t".to_string(), length, out.to_string()]);
    }
    Ok((args, masks))
}

fn encode(doc: &Doc, ext: &str) -> Result<Vec<u8>, String> {
    let dir = render::mask_dir("forge"); std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let out = std::path::Path::new(&dir).join(format!("video.{ext}"));
    let result = (|| {
        let (args, masks) = encode_args(doc, &out.display().to_string(), &dir, ext)?; doc.write_masks(&masks)?;
        let o = crate::ffmpeg::command("ffmpeg").args(&args).output().map_err(|_| "ffmpeg was not found. Install it to export video".to_string())?;
        if !o.status.success() { let e = String::from_utf8_lossy(&o.stderr); return Err(e.lines().rev().take(3).collect::<Vec<_>>().join(" | ")); }
        std::fs::read(&out).map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

pub(super) fn files(doc: &Doc, stem: &str) -> Vec<ForgeFile> {
    if !doc.clips.iter().any(|c| c.track == 0) { return vec![]; }
    let ext = extension(crate::unity::is_unity()); let name = format!("{stem}.{ext}"); let print = fingerprint(doc, ext);
    let place = crate::auto_export::game_folder().and_then(|(project, game)| crate::auto_export::target(&project, &game, &ForgeFile::new("video", name.clone(), vec![])));
    if let Some(p) = &place && p.is_file() && MADE.lock().is_ok_and(|m| m.get(p) == Some(&print)) { return vec![]; }
    let doc = doc.clone();
    vec![ForgeFile::later("video", name, move || match encode(&doc, ext) {
        Ok(bytes) => { if let Some(p) = place && let Ok(mut m) = MADE.lock() { m.insert(p, print); } bytes }
        Err(e) => { notify(Level::Warn, format!("Could not make the game's video: {e}")); vec![] }
    })]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc() -> Doc { let mut d = Doc::default(); d.media = vec![Media { path: "a.mp4".into(), dur: 4.0, video: true, audio: true, ..Media::default() }]; d.clips = vec![Clip { media: 0, len: 4.0, ..Clip::default() }]; d }
    #[test] fn forge_gets_theora_for_godot_and_h264_for_unity() {
        let d = doc(); let (a, _) = encode_args(&d, "out.ogv", "/tmp/m", "ogv").unwrap();
        assert!(a.iter().any(|x| x == "libtheora") && a.iter().any(|x| x == "libvorbis") && !a.iter().any(|x| x == "libx264" || x == "aac" || x == "+faststart"), "{a:?}"); assert_eq!(a.last().unwrap(), "out.ogv");
        let (b, _) = encode_args(&d, "out.mp4", "/tmp/m", "mp4").unwrap(); assert!(b.iter().any(|x| x == "libx264"));
        assert_eq!((extension(false), extension(true)), ("ogv", "mp4"));
    }
    #[test] fn an_empty_timeline_makes_no_game_file_and_edits_change_the_fingerprint() {
        assert!(files(&Doc::default(), "x").is_empty());
        let a = doc(); let mut b = a.clone(); b.clips[0].len = 2.0; assert_ne!(fingerprint(&a, "ogv"), fingerprint(&b, "ogv")); assert_ne!(fingerprint(&a, "ogv"), fingerprint(&a, "mp4"));
    }
}
