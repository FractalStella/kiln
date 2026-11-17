//! Live link to the source .clip / .psd: when the file changes on disk, the rig takes the new pixels and any new layers / groups,
//! keeping bones, skins, keys and everything edited in Kiln. Layers are matched through the path they had in the file (stored per node
//! in `Ext::src_keys`), so renaming or regrouping them in Kiln does not break the link. Layers deleted in Kiln stay deleted.
use super::*;
use std::path::Path;
use std::time::{Duration, Instant, UNIX_EPOCH};

#[derive(Clone, Default, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Source { pub path: String, pub mtime: u64 }

#[derive(Default)]
pub struct SyncState {
    next_check: Option<Instant>,
    /// a changed mtime seen once: import when it is the same on the next check (the painting app has finished writing)
    seen: Option<u64>,
    rx: Option<mpsc::Receiver<(u64, anyhow::Result<ImpDoc>)>>,
}

fn mtime(p: &Path) -> Option<u64> { std::fs::metadata(p).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_nanos() as u64) }
fn syncable(p: &Path) -> bool { p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["clip", "psd", "psb"].contains(&e.to_lowercase().as_str())) }

/// Path of every node in the file order: "parent key/name#n" plus a kind tag, n counting same-named siblings.
fn keys(d: &Doc) -> Vec<(Id, String)> {
    fn walk(d: &Doc, ids: &[Id], prefix: &str, out: &mut Vec<(Id, String)>, depth: usize) {
        if depth > 64 { return; }
        let mut seen: HashMap<(&str, bool), usize> = HashMap::new();
        for &i in ids { let Some(n) = d.nodes.get(i) else { continue }; let g = matches!(n.kind, Kind::Group { .. });
            let c = seen.entry((n.name.as_str(), g)).or_default(); let k = format!("{prefix}/{}{}#{}", if g { "g:" } else { "" }, n.name, *c); *c += 1;
            out.push((i, k.clone())); walk(d, d.children(i), &k, out, depth + 1); }
    }
    let mut out = vec![]; walk(d, &d.roots, "", &mut out, 0); out
}
/// Remember where `doc` came from (only layered files can be re-read).
pub fn link(doc: &mut Doc, path: &Path) {
    if !syncable(path) { doc.ext.source = None; doc.ext.src_keys.clear(); return; }
    let p = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    doc.ext.source = Some(Source { path: p.to_string_lossy().into(), mtime: mtime(&p).unwrap_or(0) });
    doc.ext.src_keys = keys(doc).into_iter().collect();
}
/// Rest position of a node in world units (the sum of its own and its parents' offsets; imported files have no rotation or scale).
fn rest_pos(d: &Doc, id: Id) -> [f32; 2] { let (mut p, mut x, mut n) = (Some(id), [0.0f32; 2], 0); while let Some(i) = p { let Some(nd) = d.nodes.get(i) else { break }; x[0] += nd.xf.x; x[1] += nd.xf.y; p = nd.parent; n += 1; if n > 256 { break; } } x }

impl Rig2d {
    pub(super) fn sync_tick(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.qa.sync.rx {
            match rx.try_recv() {
                Ok((m, r)) => { self.qa.sync.rx = None; match r { Ok(imp) => self.apply_sync(imp, m), Err(e) => { if let Some(s) = self.doc.as_mut().and_then(|d| d.ext.source.as_mut()) { s.mtime = m; } self.status = format!("The source file changed but could not be read: {e}"); } } }
                Err(mpsc::TryRecvError::Empty) => { ctx.request_repaint_after(Duration::from_millis(200)); return; }
                Err(mpsc::TryRecvError::Disconnected) => self.qa.sync.rx = None,
            }
        }
        let Some(src) = self.doc.as_ref().and_then(|d| d.ext.source.clone()) else { return };
        ctx.request_repaint_after(Duration::from_secs(1));
        let now = Instant::now(); if self.loading.is_some() || self.drag.is_some() || self.qa.sync.next_check.is_some_and(|t| now < t) { return; }
        self.qa.sync.next_check = Some(now + Duration::from_millis(900));
        let p = PathBuf::from(&src.path); let Some(m) = mtime(&p) else { return };
        if m == src.mtime { self.qa.sync.seen = None; return; }
        if self.qa.sync.seen != Some(m) { self.qa.sync.seen = Some(m); return; }
        self.qa.sync.seen = None;
        let (tx, rx) = mpsc::channel(); let o = self.opts; std::thread::spawn(move || { let _ = tx.send((m, import::open(&p, &o))); });
        self.qa.sync.rx = Some(rx); self.status = "Source file changed: updating the layers…".into();
    }

    fn apply_sync(&mut self, imp: ImpDoc, m: u64) {
        let fresh = Doc::from_import(&self.gpu, imp);
        let fkeys = keys(&fresh); let fpos: Vec<[f32; 2]> = (0..fresh.nodes.len()).map(|i| rest_pos(&fresh, i)).collect();
        let fparent: Vec<Option<Id>> = fresh.nodes.iter().map(|n| n.parent).collect();
        let fgroups = fresh.ext.groups.clone(); let froots = fresh.roots.clone();
        let fchildren: Vec<Vec<Id>> = (0..fresh.nodes.len()).map(|i| fresh.children(i).to_vec()).collect();
        let mut fnodes: Vec<Option<Node>> = fresh.nodes.into_iter().map(Some).collect();
        let (sharp, g) = (self.sharp, &self.gpu);
        let Some(doc) = self.doc.as_mut() else { return };
        if doc.ext.src_keys.is_empty() { doc.ext.src_keys = keys(doc).into_iter().collect(); }
        let by_key: HashMap<String, Id> = doc.ext.src_keys.iter().filter(|(i, _)| **i < doc.nodes.len()).map(|(i, k)| (k.clone(), *i)).collect();
        // fresh id -> existing id (None: new in the file); deleted-in-Kiln nodes map to themselves but are left alone
        let mut map: HashMap<Id, Id> = HashMap::new(); let mut skip: HashSet<Id> = HashSet::new();
        let (mut updated, mut added, mut reskin) = (0usize, 0usize, vec![]);
        for (f, k) in &fkeys {
            let Some(&e) = by_key.get(k) else { continue };
            let kind_ok = matches!((&doc.nodes[e].kind, fnodes[*f].as_ref().map(|n| &n.kind)), (Kind::Group { .. }, Some(Kind::Group { .. })) | (Kind::Layer(_), Some(Kind::Layer(_))));
            if !kind_ok { continue; }
            map.insert(*f, e); if !doc.is_live(e) { skip.insert(*f); }
        }
        // matched layers: new pixels (and position / mesh when the size changed)
        for (&f, &e) in &map {
            if skip.contains(&f) { continue; }
            let Some(Node { kind: Kind::Layer(fl), .. }) = fnodes[f].take() else { continue };
            let clip = fl.clip.and_then(|c| map.get(&c).copied());
            let Node { xf, kind: Kind::Layer(l), .. } = &mut doc.nodes[e] else { continue };
            let resized = l.w != fl.w || l.h != fl.h || l.src[0] != fl.src[0] || l.src[1] != fl.src[1];
            if resized {
                let (oc, nc) = ([l.src[0] + l.w as f32 / 2.0, l.src[1] + l.h as f32 / 2.0], [fl.src[0] + fl.w as f32 / 2.0, fl.src[1] + fl.h as f32 / 2.0]);
                xf.x += nc[0] - oc[0]; xf.y -= nc[1] - oc[1];
                l.w = fl.w; l.h = fl.h; l.src = fl.src;
                let (cols, rows, tight) = (l.mesh.cols, l.mesh.rows, l.mesh.tight && !l.mesh.is_contour());
                l.mesh = Mesh { cols, rows, tight, detail: l.mesh.detail, density: l.mesh.density, margin: l.mesh.margin, shade: l.mesh.shade.clone(), ..Default::default() };
                if let Some(b) = l.bind.take() { reskin.push((e, b.bones)); }
            }
            l.color = fl.color; l.pick = fl.pick; l.masks = fl.masks; if clip.is_some() { l.clip = clip; }
            if resized || l.mesh.tight { l.rebuild_geo(g); }
            updated += 1;
        }
        // new nodes, in file order (parents come before their children)
        for (f, k) in &fkeys {
            if map.contains_key(f) { continue; }
            let Some(mut n) = fnodes[*f].take() else { continue };
            let parent = fparent[*f].and_then(|p| map.get(&p).copied()); if fparent[*f].is_some() && parent.is_none() { continue; }
            if parent.is_some_and(|p| !doc.is_live(p)) { continue; }
            let pp = parent.map_or([0.0; 2], |p| rest_pos(doc, p)); n.xf.x = fpos[*f][0] - pp[0]; n.xf.y = fpos[*f][1] - pp[1];
            n.parent = parent; let id = doc.nodes.len();
            match &mut n.kind { Kind::Group { children } => { children.clear(); if let Some(gp) = fgroups.get(f) { doc.ext.groups.insert(id, *gp); } }
                Kind::Layer(l) => { l.clip = l.clip.and_then(|c| map.get(&c).copied()); added += 1; } }
            doc.nodes.push(n); map.insert(*f, id); doc.ext.src_keys.insert(id, k.clone());
            // place it just above the node that sat below it in the file (bottom of the list when none)
            let sibs: &[Id] = match fparent[*f] { Some(p) => &fchildren[p], None => &froots };
            let below = sibs.iter().position(|x| x == f).and_then(|i| sibs[..i].iter().rev().find_map(|s| map.get(s).copied()));
            let list = match parent { Some(p) => match &mut doc.nodes[p].kind { Kind::Group { children } => children, _ => continue }, None => &mut doc.roots };
            let at = below.and_then(|b| list.iter().position(|x| *x == b)).map_or(0, |i| i + 1); list.insert(at.min(list.len()), id);
        }
        for (e, bones) in &reskin { let set: Vec<u32> = bones.iter().copied().filter(|b| doc.bones.iter().any(|x| x.id == *b)).collect(); if !set.is_empty() { doc.auto_bind(*e, &set, sharp); } }
        let gone = by_key.iter().filter(|(k, i)| doc.is_live(**i) && !fkeys.iter().any(|(_, fk)| fk == *k)).count();
        if let Some(s) = doc.ext.source.as_mut() { s.mtime = m; }
        self.status = format!("Synced with the source file: {updated} layer(s) updated, {added} new{}{}", if reskin.is_empty() { String::new() } else { format!(", {} resized layer(s) re-skinned with automatic weights", reskin.len()) }, if gone > 0 { format!(" · {gone} item(s) no longer in the file were kept") } else { String::new() });
        bump_rev(); self.dirty = true; self.refresh_pose(); self.commit();
    }
}
