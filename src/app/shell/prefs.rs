use super::*;

const PREFS: &str = "prefs.json";

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Prefs {
    pub open_tabs: Vec<String>,
    pub still: bool,
    pub no_heat: bool,
    pub size: Option<[f32; 2]>,
    pub pos: Option<[f32; 2]>,
    pub maximized: bool,
    pub monitor: Option<[f32; 2]>,
    pub tab: Option<String>,
    pub last_project: Option<String>,
    pub recent: Vec<String>,
    pub ui_scale: f32,
    pub density: u8,
    pub rail_small: bool,
    pub wall: Vec<String>,
    pub off_wall: Vec<String>,
    pub recent_by: BTreeMap<String, Vec<String>>,
    pub last_by: BTreeMap<String, String>,
    pub popped: Vec<String>,
    pub popped_size: BTreeMap<String, [f32; 2]>,
    pub pins: Option<Vec<String>>,
    pub hidden_widgets: Vec<String>,
    pub volume_down: f32,
    pub muted: bool,
    pub group_order: Vec<String>,
    pub tab_groups: Vec<tab_groups::TabGroup>,
    pub update_channel: Option<crate::update::Channel>,
    /// Feature usage counting (Settings > Privacy): None until the user answered the first-start question.
    pub usage: Option<bool>,
}

impl Prefs {
    pub fn load(dir: &Path) -> Prefs {
        std::fs::read(dir.join(PREFS)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> anyhow::Result<()> {
        crate::util::files::save_json(dir.join(PREFS), self)
    }

    /// `save` without holding up the window. A failure is told once: this runs again after every change.
    pub(super) fn save_beside(&self, dir: &Path) {
        static TOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let failed = |e: String| {
            if !TOLD.swap(true, std::sync::atomic::Ordering::Relaxed) {
                notify(Level::Warn, format!("Could not save preferences: {e}"));
            }
        };
        match serde_json::to_vec_pretty(self) {
            Ok(bytes) => crate::ui::background::write(dir.join(PREFS), bytes, move |e| failed(e.to_string())),
            Err(e) => failed(e.to_string()),
        }
    }

    pub(super) fn add_recent(&mut self, module: &str, p: &Path) {
        let s = p.display().to_string();
        let r = self.recent_by.entry(module.to_string()).or_default();
        r.retain(|x| *x != s);
        r.insert(0, s.clone());
        r.truncate(RECENT_MAX);
        self.last_by.insert(module.to_string(), s);
    }

    pub fn recent(&self, module: &str) -> Vec<PathBuf> {
        self.recent_by.get(module).map(|r| r.iter().map(PathBuf::from).filter(|p| p.exists()).collect()).unwrap_or_default()
    }
}

pub fn restore_geometry(p: &Prefs) -> ([f32; 2], Option<[f32; 2]>) {
    let mut size = p.size.unwrap_or([1600.0, 900.0]);
    size = [size[0].max(640.0), size[1].max(400.0)];
    if let Some(m) = p.monitor {
        size = [size[0].min(m[0].max(640.0)), size[1].min(m[1].max(400.0))];
    }
    let pos = p.pos.filter(|q| q[0].is_finite() && q[1].is_finite()).map(|q| {
        let x = q[0].max(160.0 - size[0]);
        let y = match p.monitor {
            Some(m) => q[1].clamp(0.0, (m[1] - 80.0).max(0.0)),
            None => q[1].max(0.0),
        };
        [x, y]
    });
    (size, pos)
}

// Test runs get no data folder unless KILN_DATA_DIR is set, so they never overwrite the user's real preferences or autosave.
pub fn data_dir(test_mode: bool) -> Option<PathBuf> {
    if let Ok(d) = std::env::var("KILN_DATA_DIR") {
        return Some(PathBuf::from(d));
    }
    if test_mode {
        return None;
    }
    data_dir_for(crate::update::is_preview(crate::update::VERSION))
}

/// The normal Kiln's folder, or a test build's own one next to it (kiln-beta, "Kiln Beta").
pub fn data_dir_for(test_build: bool) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        return std::env::var("APPDATA").ok().map(|h| PathBuf::from(h).join(if test_build { "Kiln Beta" } else { "Kiln" }));
    }
    #[cfg(not(windows))]
    {
        std::env::var("HOME")
            .ok()
            .map(|h| PathBuf::from(h).join(if test_build { ".local/share/kiln-beta" } else { ".local/share/kiln-native" }))
    }
}

/// A test build's first start: its own folder begins with the normal Kiln's settings, recent files and home layout
/// (copies; later changes stay apart). Nothing happens once the folder exists, or for KILN_DATA_DIR.
pub fn seed_test_build_dir() {
    if !crate::update::is_preview(crate::update::VERSION) || std::env::var("KILN_DATA_DIR").is_ok() {
        return;
    }
    let (Some(own), Some(normal)) = (data_dir_for(true), data_dir_for(false)) else { return };
    if own.exists() || !normal.is_dir() {
        return;
    }
    if std::fs::create_dir_all(&own).is_ok() {
        for name in [PREFS, "workspace.json", "launcher.json"] {
            let _ = std::fs::copy(normal.join(name), own.join(name));
        }
    }
}

pub(super) fn fingerprint(entries: &[(String, Vec<u8>)]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    let mut mix = |w: u64| {
        h = (h ^ w).wrapping_mul(0x100000001b3);
        h ^= h >> 29;
    };
    for (n, b) in entries {
        for c in n.bytes() {
            mix(c as u64);
        }
        mix(b.len() as u64);
        let mut ch = b.chunks_exact(8);
        for c in &mut ch {
            mix(u64::from_le_bytes(c.try_into().unwrap_or_default()));
        }
        for &c in ch.remainder() {
            mix(c as u64);
        }
    }
    h
}

pub(super) fn mix64(h: u64, w: u64) -> u64 {
    let h = (h ^ w).wrapping_mul(0x100000001b3);
    h ^ (h >> 29)
}
