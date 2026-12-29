//! The people who work on a project, and which one the user is. The list goes to teammates with the project, with one person on
//! each line: when two teammates add someone, git keeps both lines. Who the user is stays on this computer.

use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::Path;

use kiln_base::files::{read_or_empty, save_file, save_json};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::list::COLOURS;
use crate::project::{Error, Project, Result};

/// The list, in the folder of the project.
pub const FILE: &str = "people.jsonl";
/// Tells git to keep the lines of both when two people changed the list.
const KEEP_BOTH: &str = "/people.jsonl merge=union";
/// Who the user is, in the folder with Kiln's settings.
const ME: &str = "me.json";

/// Someone who works on a project.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    pub name: String,
    /// What they do, such as "Music".
    pub role: String,
    pub email: String,
    /// Their name on GitHub, with or without the `@`.
    pub github: String,
    pub colour: [u8; 3],
    pub notes: String,
    /// What a newer Kiln wrote and this one does not know, so that saving does not lose it.
    #[serde(flatten)]
    other: Map<String, Value>,
}

/// Everyone who works on a project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct People(pub Vec<Person>);

impl Person {
    /// The name and e-mail that this person's commits carry. `from_git` is the e-mail in git's settings, for someone who gave
    /// none here. Without either, it is the one that GitHub gives to everyone. None when all are missing.
    pub fn author(&self, from_git: Option<&str>) -> Option<(String, String)> {
        let name = Some(self.name.trim()).filter(|name| !name.is_empty())?;
        let given = [Some(self.email.as_str()), from_git].into_iter().flatten().map(str::trim).find(|email| !email.is_empty());
        let handle = Some(plain(&self.github)).filter(|handle| !handle.is_empty());
        let email = given.map(String::from).or_else(|| Some(format!("{}@users.noreply.github.com", handle?)))?;
        Some((name.into(), email))
    }

    /// Fills in what is empty here with what another line says about the same person.
    fn fill(&mut self, other: Person) {
        let Person { name, role, email, github, colour, notes, other: unknown } = other;
        let pairs = [(&mut self.name, name), (&mut self.role, role), (&mut self.email, email), (&mut self.github, github)];
        for (own, other) in pairs.into_iter().chain([(&mut self.notes, notes)]).filter(|(own, _)| own.trim().is_empty()) {
            *own = other;
        }
        if self.colour == [0; 3] {
            self.colour = colour;
        }
        unknown.into_iter().for_each(|(key, value)| _ = self.other.entry(key).or_insert(value));
    }
}

impl People {
    /// Finds someone by their name, e-mail or name on GitHub, in capitals or not. The author of a commit is one of these.
    pub fn who(&self, text: &str) -> Option<&Person> {
        let wanted = plain(text);
        let is = |value: &String| plain(value) == wanted;
        self.0.iter().find(|person| !wanted.is_empty() && [&person.github, &person.email, &person.name].into_iter().any(is))
    }

    /// Adds someone, or fills in what is not known yet about someone who is there. Gives their place in the list.
    pub fn add(&mut self, mut person: Person) -> usize {
        let is_same = |own: &str, other: &str| !plain(own).is_empty() && plain(own) == plain(other);
        let differ = |own: &str, other: &str| !plain(own).is_empty() && !plain(other).is_empty() && plain(own) != plain(other);
        // Two people can share a name.
        let is_them = |own: &Person| {
            let is_other = differ(&own.github, &person.github) || differ(&own.email, &person.email);
            is_same(&own.github, &person.github) || is_same(&own.email, &person.email) || (is_same(&own.name, &person.name) && !is_other)
        };
        if let Some(at) = self.0.iter().position(is_them) {
            self.0[at].fill(person);
            return at;
        }
        if person.colour == [0; 3] {
            person.colour = COLOURS[self.0.len() % COLOURS.len()];
        }
        self.0.push(person);
        self.0.len() - 1
    }
}

/// A name without what does not matter in it.
fn plain(text: &str) -> String {
    text.trim().trim_start_matches('@').to_lowercase()
}

impl Project {
    /// The people who work on this project.
    pub fn people(&self) -> Result<People> {
        let file = self.folder.join(FILE);
        let text = read_or_empty(&file)?;
        let mut people = People::default();
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            // Two lines for one person are left when two teammates changed the same one.
            people.add(serde_json::from_str(line).map_err(|why| Error::Damaged(file.clone(), why.to_string()))?);
        }
        Ok(people)
    }

    /// Changes the list of people, and saves it when it differs. It is read again first, because a pull or another Kiln can
    /// have changed it, and one Kiln at a time does this.
    pub fn change_people(&self, change: impl FnOnce(&mut People)) -> Result<People> {
        let lock = File::options().write(true).create(true).truncate(false).open(self.state("project")?.join("people.lock"))?;
        lock.lock()?;
        let old = self.people()?;
        let mut people = old.clone();
        change(&mut people);
        if people != old {
            let lines: serde_json::Result<Vec<_>> = people.0.iter().map(serde_json::to_string).collect();
            let lines = lines.map_err(|why| Error::Failed(why.to_string()))?;
            save_file(self.folder.join(FILE), lines.iter().map(|line| format!("{line}\n")).collect::<String>())?;
            self.tell_git(&[KEEP_BOTH])?;
        }
        Ok(people)
    }
}

/// Who the user is. `settings` is the folder with Kiln's settings. None when they did not say.
pub fn me(settings: &Path) -> Result<Option<Person>> {
    let file = settings.join(ME);
    match fs::read(&file) {
        Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|why| Error::Damaged(file, why.to_string())),
        Err(why) if why.kind() == ErrorKind::NotFound => Ok(None),
        Err(why) => Err(why.into()),
    }
}

/// Writes down who the user is, or forgets it.
pub fn set_me(settings: &Path, me: Option<&Person>) -> Result<()> {
    let file = settings.join(ME);
    match me {
        Some(me) => fs::create_dir_all(settings).and_then(|()| save_json(&file, me))?,
        None if file.exists() => fs::remove_file(&file)?,
        None => {}
    }
    Ok(())
}
