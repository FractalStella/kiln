// The shared asset list: what each module offers to the Assets library and to other modules (Provided),
// their kinds, which ones are starter content, and Assets' requests to open a module.
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Kind {
    Tex,
    Material,
    Model,
    Shader,
    Audio,
    Dialogue,
    Other,
}
impl Kind {
    pub const ALL: [Kind; 7] = [Kind::Tex, Kind::Material, Kind::Model, Kind::Shader, Kind::Audio, Kind::Dialogue, Kind::Other];
    pub fn label(self) -> &'static str {
        match self {
            Kind::Tex => "Textures & tiles",
            Kind::Material => "Materials",
            Kind::Model => "Models",
            Kind::Shader => "Shaders",
            Kind::Audio => "Songs & sound",
            Kind::Dialogue => "Dialogues",
            Kind::Other => "Other files",
        }
    }
    pub fn tag(self) -> &'static str {
        match self {
            Kind::Tex => "TEX",
            Kind::Material => "MAT",
            Kind::Model => "3D",
            Kind::Shader => "SHD",
            Kind::Audio => "SND",
            Kind::Dialogue => "DLG",
            Kind::Other => "FILE",
        }
    }
    pub fn folder(self) -> &'static str {
        match self {
            Kind::Tex => "textures",
            Kind::Material => "materials",
            Kind::Model => "models",
            Kind::Shader => "shaders",
            Kind::Audio => "audio",
            Kind::Dialogue => "dialogue",
            Kind::Other => "files",
        }
    }
    pub fn idx(self) -> usize {
        Kind::ALL.iter().position(|k| *k == self).unwrap_or(0)
    }
}

#[derive(Clone)]
pub struct Provided {
    pub source: String,
    pub kind: Kind,
    pub name: String,
    pub detail: String,
    pub files: Arc<dyn Fn() -> Vec<(String, Vec<u8>)> + Send + Sync>,
}
static PROVIDED: Mutex<Vec<Provided>> = Mutex::new(Vec::new());
static PGEN: AtomicU64 = AtomicU64::new(0);
pub fn provide(source: &str, list: Vec<Provided>) {
    if let Ok(mut p) = PROVIDED.lock() {
        p.retain(|x| x.source != source);
        p.extend(list);
        PGEN.fetch_add(1, Ordering::Relaxed);
    }
}
pub fn provided_snapshot() -> (u64, Vec<Provided>) {
    (PGEN.load(Ordering::Relaxed), PROVIDED.lock().map(|p| p.clone()).unwrap_or_default())
}
pub fn provided_gen() -> u64 {
    PGEN.load(Ordering::Relaxed)
}

static STARTERS: std::sync::Mutex<std::collections::BTreeSet<(String, String)>> = std::sync::Mutex::new(std::collections::BTreeSet::new());
pub fn mark_starter(source: &str, name: &str, starter: bool) {
    if let Ok(mut set) = STARTERS.lock() {
        let key = (source.to_string(), name.to_string());
        if starter {
            set.insert(key);
        } else {
            set.remove(&key);
        }
    }
}
pub fn is_marked_starter(source: &str, name: &str) -> bool {
    STARTERS.lock().is_ok_and(|set| set.contains(&(source.to_string(), name.to_string())))
}

static NAV: Mutex<Option<String>> = Mutex::new(None);
pub fn take_nav_request() -> Option<String> {
    NAV.lock().ok().and_then(|mut n| n.take())
}
// Asks the shell to open a module tab (Assets' "Open in" buttons).
pub fn nav(id: &str) {
    if let Ok(mut n) = NAV.lock() {
        *n = Some(id.to_string());
    }
}
