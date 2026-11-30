use serde::{Deserialize, Serialize};
use std::{path::{Path, PathBuf}, sync::Mutex};

pub const COLOURS: [[u8; 3]; 10] = [[232, 132, 72], [92, 160, 232], [130, 196, 100], [214, 96, 150], [236, 186, 72], [72, 170, 180], [168, 120, 220], [220, 100, 80], [150, 190, 90], [110, 132, 220]];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)] #[serde(default)]
pub struct Member { pub name: String, pub role: String, pub email: String, pub github: String, pub colour: [u8; 3], pub notes: String }

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)] #[serde(default)]
pub struct Team { pub members: Vec<Member>, pub me: String }

static CACHE: Mutex<Option<(Option<PathBuf>, Team)>> = Mutex::new(None);

fn shared_file() -> Option<PathBuf> { crate::shell::data_dir(cfg!(test) || crate::dev_env("KILN_INPUT").is_ok() || crate::dev_env("KILN_SCENARIO").is_ok()).map(|d| d.join("team.json")) }
pub fn own_file(project: &Path) -> PathBuf { project.join("kiln").join("team.json") }
fn set_aside(project: &Path) -> PathBuf { project.join("kiln").join("team.set-aside.json") }
fn file_for(project: Option<&Path>) -> Option<PathBuf> { project.map(own_file).filter(|f| f.is_file()).or_else(shared_file) }
fn file() -> Option<PathBuf> { file_for(crate::workspace::current_folder().as_deref()) }
pub fn source() -> Option<PathBuf> { file() }

fn read(f: Option<&Path>) -> Team { f.and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
fn write(f: &Path, team: &Team) -> Result<(), String> { if let Some(d) = f.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; } crate::project::write_bytes_atomic(f, &serde_json::to_vec_pretty(team).map_err(|e| e.to_string())?).map_err(|e| e.to_string()) }

pub fn set_own(project: &Path, own: bool) -> Result<(), String> {
    let (here, parked) = (own_file(project), set_aside(project));
    if own == here.is_file() { return Ok(()); }
    if !own { return std::fs::rename(&here, &parked).map_err(|e| e.to_string()); }
    if let Some(d) = here.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    if parked.is_file() { std::fs::rename(&parked, &here).map_err(|e| e.to_string()) } else { write(&here, &read(shared_file().as_deref())) }
}

pub fn load() -> Team {
    let from = file();
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    match cache.as_ref() { Some((at, team)) if *at == from => team.clone(), _ => { let team = read(from.as_deref()); *cache = Some((from, team.clone())); team } }
}

pub fn store(team: &Team) -> Result<(), String> {
    let to = file();
    if let Some(f) = &to { write(f, team)?; }
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some((to, team.clone())); Ok(())
}

impl Team {
    pub fn who(&self, text: &str) -> Option<&Member> {
        let t = text.trim().trim_start_matches('@').to_lowercase(); if t.is_empty() { return None; }
        let is = |v: &str| !v.trim().is_empty() && v.trim().trim_start_matches('@').to_lowercase() == t;
        self.members.iter().find(|m| is(&m.name) || is(&m.email) || is(&m.github))
    }
    pub fn mine(&self) -> Option<&Member> { if self.me.trim().is_empty() { return None; } self.members.iter().find(|m| m.name == self.me) }
    pub fn names(&self) -> Vec<String> { self.members.iter().map(|m| m.name.clone()).filter(|n| !n.trim().is_empty()).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_project_can_keep_its_own_team_and_give_it_back_later() {
        let project = std::env::temp_dir().join(format!("kiln-own-team-{}", std::process::id())); let _ = std::fs::remove_dir_all(&project); std::fs::create_dir_all(&project).unwrap();
        assert_eq!(file_for(Some(&project)), shared_file(), "off by default");
        set_own(&project, true).unwrap(); assert_eq!(file_for(Some(&project)), Some(own_file(&project)));
        write(&own_file(&project), &Team { members: vec![Member { name: "Only here".into(), ..Default::default() }], me: String::new() }).unwrap();
        set_own(&project, false).unwrap(); assert_eq!(file_for(Some(&project)), shared_file()); assert!(!own_file(&project).exists());
        set_own(&project, true).unwrap(); assert_eq!(read(Some(&own_file(&project))).members[0].name, "Only here", "turning it back on brings the same people");
        let _ = std::fs::remove_dir_all(project);
    }
    #[test] fn people_are_found_by_name_mail_or_handle() {
        let t = Team { members: vec![Member { name: "Rae Ito".into(), email: "rae@example.com".into(), github: "@raeito".into(), ..Default::default() }, Member::default()], me: String::new() };
        let mine = Team { me: "Rae Ito".into(), ..t.clone() }; assert!(mine.mine().is_some() && t.mine().is_none());
        for text in ["rae ito", "RAE@example.com", "raeito", "@RaeIto"] { assert_eq!(t.who(text).map(|m| m.name.as_str()), Some("Rae Ito"), "{text}"); }
        assert!(t.who("").is_none() && t.who("dee").is_none()); assert_eq!(t.names(), ["Rae Ito"]);
    }
}
