//! What Story takes in: the story of a game (.inkjson, or .kdlg from before Ink), Kiln's own JSON, ink and pictures. All are added to the
//! story that is open.
use super::*;
use crate::formats::dialogue::GAME_EXT;
use std::path::{Component, PathBuf};

/// The files Import… offers.
pub(super) const STORIES: [&str; 4] = ["ink", GAME_EXT, "kdlg", "json"];
pub(super) const NOT_A_STORY: &str = "this file is not a story. Choose an .ink file, or an .inkjson, .kdlg or .json exported from Kiln";

/// More mistakes than these are not told in one message.
const TOLD: usize = 3;

/// The picture a story file names: beside that file or in a folder under it, and nowhere else on the computer.
fn beside(dir: &Path, named: &str) -> Option<PathBuf> {
    let path = Path::new(named);
    let inside = path.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
    // On another system these can still start a drive or a network address.
    (inside && !named.contains(['\\', ':'])).then(|| dir.join(path))
}

/// Why a file picked to import is none of Story's: it cannot be read, it is damaged, or it is something else.
pub(super) fn why_not(p: &Path) -> String {
    let json = p.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("json"));
    let read = || -> anyhow::Result<()> {
        serde_json::from_slice::<serde_json::Value>(&std::fs::read(p)?)?;
        Ok(())
    };
    match read() {
        Err(e) if json => format!("the file is damaged or cannot be read ({e}). Export it from Kiln again"),
        _ => NOT_A_STORY.to_string(),
    }
}

impl DialogueTab {
    /// Takes in a file; None when it is none of Story's.
    pub(super) fn import_file(&mut self, p: &Path, cx: &mut TabCtx) -> Option<anyhow::Result<String>> {
        let ext = p.extension()?.to_string_lossy().to_ascii_lowercase();
        match ext.as_str() {
            "ink" => Some(std::fs::read_to_string(p).map_err(anyhow::Error::from).and_then(|source| self.import_ink(source))),
            "kdlg" | GAME_EXT => Some(self.import_game_file(p, cx)),
            "json" => {
                let bytes = std::fs::read(p).ok()?;
                let kind = serde_json::from_slice::<serde_json::Value>(&bytes).ok()?["kiln"].clone();
                (kind == model::GRAPHS_KIND).then(|| self.import_json(&bytes))
            }
            _ => None,
        }
    }

    /// Ink with mistakes waits in its panel until they are gone.
    fn import_ink(&mut self, source: String) -> anyhow::Result<String> {
        let done = self.add_ink(&source);
        if let Err(errors) = &done {
            let told = errors.iter().take(TOLD).cloned().collect::<Vec<_>>().join("; ");
            self.panels.want = Some(docks::INK);
            self.drop_ink();
            self.ink_file = true;
            self.ink_text = Some((source, errors.clone()));
            return Err(anyhow::anyhow!("the ink has to be corrected first, in the Ink text panel. {told}"));
        }
        done.map_err(|e| anyhow::anyhow!(e.join("; ")))
    }

    /// Adds the conversations of an ink text to the story.
    pub(super) fn add_ink(&mut self, source: &str) -> Result<String, Vec<String>> {
        let known = Dialogue { characters: self.d.characters.clone(), functions: self.d.functions.clone(), ..Default::default() };
        let mut new = ink_read::from_ink(source, &known)?;
        for i in 0..new.graphs.len() {
            let taken = self.d.graphs.iter().chain(&new.graphs[..i]).map(|g| g.name.as_str());
            let name = free_name(&new.graphs[i].name, taken);
            let g = &mut new.graphs[i];
            g.name = name;
            model::auto_layout(g, &|n| (canvas::node_w(n.ty), canvas::node_h(n)));
        }
        let count = new.graphs.len();
        self.absorb(new);
        Ok(pl(format!("Added {count} conversation(s) from the ink file")))
    }

    /// Adds another story to this one. What has the id of something here takes its place; a variable or a function that
    /// is here already stays.
    fn absorb(&mut self, new: Dialogue) {
        for c in new.characters {
            match self.d.characters.iter_mut().find(|x| x.id == c.id) {
                Some(own) => *own = c,
                None => self.d.characters.push(c),
            }
        }
        if let Some(first) = new.graphs.first() {
            self.gid = first.id.clone();
        }
        for g in new.graphs {
            match self.d.graphs.iter_mut().find(|x| x.id == g.id) {
                Some(own) => *own = g,
                None => self.d.graphs.push(g),
            }
        }
        for v in new.variables {
            if !self.d.variables.iter().any(|x| x.name == v.name) {
                self.d.variables.push(v);
            }
        }
        for f in new.functions {
            if !self.d.functions.iter().any(|x| x.name == f.name) {
                self.d.functions.push(f);
            }
        }
        self.sel.clear();
        self.cv.open_next = true;
        self.fix_refs();
        self.mark_struct();
        self.commit_now();
    }

    /// The portraits of a character, from picture files.
    pub(super) fn import_images(&mut self, ch_id: &str, paths: Vec<PathBuf>, cx: &mut TabCtx) {
        let (mut done, mut failed) = (0, vec![]);
        for p in paths {
            let Ok(img) = crate::imgfmt::open(&p) else {
                failed.push(p.display().to_string());
                continue;
            };
            let Some(ci) = self.d.characters.iter().position(|c| c.id == ch_id) else {
                self.status = "The character these pictures were for is gone".into();
                return;
            };
            let rgba = img.to_rgba8();
            let (w, h) = (rgba.width(), rgba.height());
            let mood = p.file_stem().map_or_else(|| "portrait".into(), |s| s.to_string_lossy().to_string());
            let name = format!("{}_{mood}", self.d.characters[ci].name).to_lowercase();
            let sid = cx.shared.add_texture(&name, w, h, rgba.clone().into_raw());
            let tex = self.images.add(&name, w, h, rgba.into_raw());
            self.images.link(tex, sid, 1);
            self.d.characters[ci].set_portrait(&mood, tex);
            done += 1;
        }
        if done > 0 {
            self.mark_struct();
            self.commit_now();
        }
        self.status =
            if failed.is_empty() { pl(format!("Imported {done} portrait(s)")) } else { format!("Could not read {}", failed.join(", ")) };
    }

    pub(super) fn import_json(&mut self, bytes: &[u8]) -> anyhow::Result<String> {
        let v: serde_json::Value = serde_json::from_slice(bytes)?;
        if v["kiln"] != model::GRAPHS_KIND {
            return Err(anyhow::anyhow!("not a KILN dialogue graphs file"));
        }
        let mut d: Dialogue = serde_json::from_value(v["dialogue"].clone())?;
        let mut map = HashMap::new();
        for im in v["images"].as_array().cloned().unwrap_or_default() {
            let Some((w, h, px)) = crate::imgfmt::decode_rgba(&unb64(im["png"].as_str().unwrap_or(""))) else { continue };
            map.insert(im["id"].as_u64().unwrap_or(0) as u32, self.images.add(im["name"].as_str().unwrap_or("portrait"), w, h, px));
        }
        for p in d.characters.iter_mut().flat_map(|c| &mut c.portraits) {
            p.tex = p.tex.and_then(|t| map.get(&t).copied());
        }
        let done = pl(format!("Imported {} conversation(s), {} character(s)", d.graphs.len(), d.characters.len()));
        self.absorb(d);
        Ok(done)
    }

    fn import_game_file(&mut self, p: &Path, cx: &mut TabCtx) -> anyhow::Result<String> {
        let bytes = std::fs::read(p)?;
        let v: serde_json::Value = serde_json::from_slice(&bytes)?;
        let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "dialogue".into());
        self.import_story_data(v, p.parent().unwrap_or(Path::new("")), &stem, &mut *cx.shared)
    }

    pub(super) fn import_story_data(
        &mut self,
        file: serde_json::Value,
        dir: &Path,
        stem: &str,
        shared: &mut Shared,
    ) -> anyhow::Result<String> {
        let v = match file["kiln"].as_str() {
            Some(model::KIND) => &file["story"],
            Some(model::OLD_KIND) => &file,
            _ if !file["inkVersion"].is_null() => {
                return Err(anyhow::anyhow!("another program compiled this ink, so its conversations are not in it. Import its .ink file"));
            }
            _ => return Err(anyhow::anyhow!(NOT_A_STORY)),
        };
        let list = |key: &str| v[key].as_array().cloned().unwrap_or_default();
        let id_of = |v: &serde_json::Value, kind: &str| match v["id"].as_str() {
            Some(id) if !id.is_empty() => id.to_string(),
            _ => model::uid(kind),
        };
        let mut new = Dialogue {
            variables: list("variables").into_iter().filter_map(|x| serde_json::from_value(x).ok()).collect(),
            functions: list("functions").into_iter().filter_map(|x| serde_json::from_value(x).ok()).collect(),
            ..Default::default()
        };
        // First, because a node that cannot be read stops the import before anything is added.
        for g in list("graphs") {
            new.graphs.push(graph_from(&g, id_of(&g, "g"))?);
        }
        for c in list("characters") {
            let name = c["name"].as_str().unwrap_or("Character").to_string();
            let color = c["color"].as_str().map_or_else(|| new.next_colour(), Into::into);
            let mut ch = Character { id: id_of(&c, "c"), name, color, portraits: vec![] };
            for (mood, path) in c["portraits"].as_object().into_iter().flatten() {
                let tex = self.own_portrait(&ch.id, mood).or_else(|| {
                    let picture = crate::imgfmt::open(&beside(dir, path.as_str()?)?).ok()?.to_rgba8();
                    let (w, h) = (picture.width(), picture.height());
                    let name = format!("{}_{mood}", ch.name).to_lowercase();
                    let sid = shared.add_texture(&name, w, h, picture.clone().into_raw());
                    let tex = self.images.add(&name, w, h, picture.into_raw());
                    self.images.link(tex, sid, 1);
                    Some(tex)
                });
                ch.portraits.push(Portrait { name: mood.clone(), tex });
            }
            if ch.portraits.is_empty() {
                ch.portraits.push(Portrait::default());
            }
            new.characters.push(ch);
        }
        let nodes: usize = new.graphs.iter().map(|g| g.nodes.len()).sum();
        let (graphs, people) = (new.graphs.len(), new.characters.len());
        self.absorb(new);
        Ok(pl(format!("Imported {stem}: {graphs} conversation(s), {nodes} node(s), {people} character(s)")))
    }

    /// The picture that a character of this story has for a mood.
    fn own_portrait(&self, character: &str, mood: &str) -> Option<u32> {
        let c = self.d.characters.iter().find(|c| c.id == character)?;
        let tex = c.portraits.iter().find(|p| p.name == mood)?.tex?;
        self.images.list.iter().any(|i| i.id == tex).then_some(tex)
    }
}

/// One conversation of a game file, laid out anew: the file has no places.
fn graph_from(g: &serde_json::Value, id: String) -> anyhow::Result<Graph> {
    let mut out = Graph {
        id,
        name: g["name"].as_str().unwrap_or("Imported").to_string(),
        start: g["start"].as_str().unwrap_or("").to_string(),
        nodes: vec![],
        groups: serde_json::from_value(g["groups"].clone()).unwrap_or_default(),
    };
    for (id, node) in g["nodes"].as_object().into_iter().flatten() {
        let mut n: Node = serde_json::from_value(node.clone()).map_err(|e| anyhow::anyhow!("node {id}: {e}"))?;
        if n.id.is_empty() {
            n.id = id.clone();
        }
        out.nodes.push(n);
    }
    if out.node(&out.start).is_none() {
        let start = out.nodes.iter().find(|n| n.ty == Ty::Start).cloned().unwrap_or_else(|| {
            let start = Node::new(Ty::Start, 0.0, 0.0);
            out.nodes.insert(0, start.clone());
            start
        });
        out.start = start.id;
    }
    model::auto_layout(&mut out, &|n| (canvas::node_w(n.ty), canvas::node_h(n)));
    Ok(out)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/story/tabs/dialogue/import/tests.rs"]
mod tests;
