use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Mutex};

pub const COLOURS: [[u8; 3]; 10] = [[232, 132, 72], [92, 160, 232], [130, 196, 100], [214, 96, 150], [236, 186, 72], [72, 170, 180], [168, 120, 220], [220, 100, 80], [150, 190, 90], [110, 132, 220]];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)] #[serde(default)]
pub struct Member { pub name: String, pub role: String, pub email: String, pub github: String, pub colour: [u8; 3], pub notes: String }

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)] #[serde(default)]
pub struct Team { pub members: Vec<Member> }

static CACHE: Mutex<Option<Team>> = Mutex::new(None);

fn file() -> Option<PathBuf> { crate::shell::data_dir(cfg!(test) || crate::dev_env("KILN_INPUT").is_ok() || crate::dev_env("KILN_SCENARIO").is_ok()).map(|d| d.join("team.json")) }

pub fn load() -> Team {
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    cache.get_or_insert_with(|| file().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()).clone()
}

pub fn store(team: &Team) -> Result<(), String> {
    if let Some(f) = file() { if let Some(d) = f.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; } crate::project::write_bytes_atomic(&f, &serde_json::to_vec_pretty(team).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?; }
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some(team.clone()); Ok(())
}

impl Team {
    pub fn who(&self, text: &str) -> Option<&Member> {
        let t = text.trim().trim_start_matches('@').to_lowercase(); if t.is_empty() { return None; }
        let is = |v: &str| !v.trim().is_empty() && v.trim().trim_start_matches('@').to_lowercase() == t;
        self.members.iter().find(|m| is(&m.name) || is(&m.email) || is(&m.github))
    }
    pub fn names(&self) -> Vec<String> { self.members.iter().map(|m| m.name.clone()).filter(|n| !n.trim().is_empty()).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn people_are_found_by_name_mail_or_handle() {
        let t = Team { members: vec![Member { name: "Rae Ito".into(), email: "rae@example.com".into(), github: "@raeito".into(), ..Default::default() }, Member::default()] };
        for text in ["rae ito", "RAE@example.com", "raeito", "@RaeIto"] { assert_eq!(t.who(text).map(|m| m.name.as_str()), Some("Rae Ito"), "{text}"); }
        assert!(t.who("").is_none() && t.who("dee").is_none()); assert_eq!(t.names(), ["Rae Ito"]);
    }
}
