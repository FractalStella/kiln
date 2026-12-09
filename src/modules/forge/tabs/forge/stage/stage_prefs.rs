use super::docking::Layout;
use super::*;
use std::hash::{Hash, Hasher};

fn file(project: &Path) -> PathBuf {
    project.join("kiln").join("stage.json")
}

impl Engine {
    fn prefs_json(&self) -> Value {
        let layouts: serde_json::Map<String, Value> =
            self.xf.x.layouts.iter().map(|(name, layout)| (name.clone(), layout.to_json())).collect();
        let bookmarks: Vec<Value> = self.xf.nav.bookmarks.iter().map(|(name, cam)| json!({"n": name, "c": cam})).collect();
        let guides: Vec<Value> = self.xf.nav.guides.iter().map(|guide| json!({"v": guide.vertical, "a": guide.at})).collect();
        json!({"layout": self.xf.x.layout.to_json(), "layouts": layouts, "bookmarks": bookmarks, "guides": guides})
    }

    fn apply_prefs(&mut self, value: &Value) {
        self.xf.x.layout = Layout::from_json(&value["layout"]);
        self.xf.x.layouts = value["layouts"]
            .as_object()
            .map(|map| map.iter().map(|(name, layout)| (name.clone(), Layout::from_json(layout))).collect())
            .unwrap_or_default();
        self.xf.nav.bookmarks = value["bookmarks"]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|entry| {
                        let cam: Vec<f32> = entry["c"].as_array()?.iter().filter_map(|number| number.as_f64().map(|n| n as f32)).collect();
                        let fixed: [f32; 6] = cam.try_into().ok()?;
                        Some((entry["n"].as_str()?.to_string(), fixed))
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.xf.nav.guides = value["guides"]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|entry| Some(nav::Guide { vertical: entry["v"].as_bool()?, at: entry["a"].as_f64()? as f32 }))
                    .collect()
            })
            .unwrap_or_default();
    }

    fn hash_of(value: &Value) -> u64 {
        let mut hasher: std::collections::hash_map::DefaultHasher = std::collections::hash_map::DefaultHasher::new();
        value.to_string().hash(&mut hasher);
        hasher.finish()
    }

    pub(super) fn sync_prefs(&mut self) {
        let Some(project) = self.project() else { return };
        if self.xf.x.prefs_for.as_ref() != Some(&project) {
            let loaded: Value =
                std::fs::read_to_string(file(&project)).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or(Value::Null);
            self.apply_prefs(&loaded);
            self.xf.x.prefs_hash = Self::hash_of(&self.prefs_json());
            self.xf.x.prefs_for = Some(project);
            return;
        }
        if self.xf.x.prefs_at.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.xf.x.prefs_at = Instant::now();
        let current: Value = self.prefs_json();
        let hash: u64 = Self::hash_of(&current);
        if hash != self.xf.x.prefs_hash {
            self.xf.x.prefs_hash = hash;
            let path: PathBuf = file(&project);
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let first_write: bool = !path.exists();
            let _ = std::fs::write(path, current.to_string());
            if first_write {
                super::newgame::keep_generated_out_of_git(&project);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/stage/stage_prefs/tests.rs"]
mod tests;
