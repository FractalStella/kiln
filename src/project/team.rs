use anyhow::Context as _;
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const COLOURS: [[u8; 3]; 10] = [
    [232, 132, 72],
    [92, 160, 232],
    [130, 196, 100],
    [214, 96, 150],
    [236, 186, 72],
    [72, 170, 180],
    [168, 120, 220],
    [220, 100, 80],
    [150, 190, 90],
    [110, 132, 220],
];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Member {
    pub name: String,
    pub role: String,
    pub email: String,
    pub github: String,
    pub colour: [u8; 3],
    pub notes: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Team {
    pub members: Vec<Member>,
    pub me: String,
}

static CACHE: Mutex<Option<(Option<PathBuf>, Team)>> = Mutex::new(None);

fn private_dir() -> Option<PathBuf> {
    crate::shell::data_dir(cfg!(test) || crate::dev_env("KILN_INPUT").is_ok() || crate::dev_env("KILN_SCENARIO").is_ok())
}
fn shared_file() -> Option<PathBuf> {
    private_dir().map(|d| d.join("team.json"))
}
fn identity_file() -> Option<PathBuf> {
    private_dir().map(|d| d.join("me.json"))
}
pub fn own_file(project: &Path) -> PathBuf {
    project.join("kiln").join("team.json")
}
fn file_for(project: Option<&Path>) -> Option<PathBuf> {
    project.map(own_file).or_else(shared_file)
}
fn file() -> Option<PathBuf> {
    file_for(crate::workspace::current_folder().as_deref())
}
pub fn source() -> Option<PathBuf> {
    file()
}

fn read(f: Option<&Path>) -> Team {
    f.and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// An error when `file` is there but cannot be read as a team: saving would replace the people in it.
pub fn check(file: &Path) -> anyhow::Result<()> {
    let text = crate::util::files::read_or_empty(file).with_context(|| format!("Could not read {}", file.display()))?;
    if !text.trim().is_empty() {
        serde_json::from_str::<Team>(&text).with_context(|| format!("{} is damaged, so Kiln does not save over it", file.display()))?;
    }
    Ok(())
}

pub fn identity() -> Option<Member> {
    let saved = identity_file().and_then(|f| std::fs::read(f).ok());
    match saved {
        Some(bytes) => serde_json::from_slice::<Member>(&bytes).ok().filter(|m| !m.name.trim().is_empty()),
        None => read(shared_file().as_deref()).mine().cloned().or_else(from_git),
    }
}

/// You as git knows you: the name and e-mail your commits carry.
pub fn from_git() -> Option<Member> {
    if cfg!(test) {
        return None;
    }
    let (name, email) = crate::platform::git::identity(None).filter(|(n, _)| !n.trim().is_empty())?;
    Some(Member { name, email, ..Default::default() })
}

pub fn set_identity(me: Option<&Member>) -> anyhow::Result<()> {
    let f = identity_file().context("There is nowhere to keep this on this computer")?;
    if let Some(d) = f.parent() {
        std::fs::create_dir_all(d)?;
    }
    let bytes = serde_json::to_vec_pretty(&me.cloned().unwrap_or_default())?;
    crate::util::files::save_file(&f, &bytes)?;
    forget();
    Ok(())
}

/// Writes down who you are on this computer (`team.me`) and keeps the list.
pub fn keep_me(team: &Team) -> anyhow::Result<()> {
    set_identity(team.mine())?;
    store(team)
}

/// Marks `person` as you, adding them to the list if they are not in it; the name you have there.
pub fn be(person: Member) -> anyhow::Result<String> {
    let mut team = load();
    team.recognise(Some(person));
    keep_me(&team)?;
    Ok(team.me)
}

pub fn forget() {
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

impl Team {
    /// Where `person` is in the list, matched by GitHub handle, e-mail or name.
    pub fn find(&self, person: &Member) -> Option<usize> {
        let found = [&person.github, &person.email, &person.name].iter().find_map(|t| self.who(t))?;
        self.members.iter().position(|m| m.name == found.name)
    }

    pub fn add(&mut self, mut person: Member) -> usize {
        if let Some(at) = self.find(&person) {
            let m = &mut self.members[at];
            if m.github.trim().is_empty() {
                m.github = person.github;
            }
            if m.email.trim().is_empty() {
                m.email = person.email;
            }
            return at;
        }
        if person.colour == [0, 0, 0] {
            person.colour = COLOURS[self.members.len() % COLOURS.len()];
        }
        self.members.push(person);
        self.members.len() - 1
    }

    pub fn recognise(&mut self, me: Option<Member>) {
        if let Some(me) = me {
            let at = self.add(me);
            self.me = self.members[at].name.clone();
        }
    }
}

pub fn load() -> Team {
    let from = file();
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    match cache.as_ref() {
        Some((at, team)) if *at == from => team.clone(),
        _ => {
            let mut team = read(from.as_deref());
            team.recognise(identity());
            *cache = Some((from, team.clone()));
            team
        }
    }
}

pub fn store(team: &Team) -> anyhow::Result<()> {
    let to = file();
    if let Some(f) = &to {
        check(f)?;
        let mut kept = team.clone();
        if crate::workspace::current_folder().is_some() {
            kept.me.clear();
        }
        crate::util::files::save_json(f, &kept)?;
    }
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some((to, team.clone()));
    Ok(())
}

/// Adds a person to the team of `project`, open or not. A folder that is no Kiln project gets no list of people.
pub fn add_to(project: &Path, person: Member) -> anyhow::Result<()> {
    if crate::workspace::current_folder().as_deref() == Some(project) {
        let mut team = load();
        team.add(person);
        return store(&team);
    }
    let file = own_file(project);
    if !file.exists() && !project.join(crate::workspace::MARK).exists() {
        return Ok(());
    }
    check(&file)?;
    let mut team = read(Some(&file));
    team.add(person);
    crate::util::files::save_json(&file, &team)
}

pub fn earlier_people() -> Vec<Member> {
    read(shared_file().as_deref()).members
}

impl Team {
    pub fn who(&self, text: &str) -> Option<&Member> {
        let t = text.trim().trim_start_matches('@').to_lowercase();
        if t.is_empty() {
            return None;
        }
        let is = |v: &str| !v.trim().is_empty() && v.trim().trim_start_matches('@').to_lowercase() == t;
        self.members.iter().find(|m| is(&m.name) || is(&m.email) || is(&m.github))
    }
    pub fn mine(&self) -> Option<&Member> {
        if self.me.trim().is_empty() {
            return None;
        }
        self.members.iter().find(|m| m.name == self.me)
    }
    pub fn names(&self) -> Vec<String> {
        self.members.iter().map(|m| m.name.clone()).filter(|n| !n.trim().is_empty()).collect()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/project/team/tests.rs"]
mod tests;
