//! The help topics: what there is to know beyond the keys, as short pages of the F1 window. One file per tab in
//! assets/help/topics, named by the tab's id (kiln.txt is about Kiln itself). A topic is a `# Title` line, one or two
//! sentences, and `[keys] what they do` lines for keys and gestures that have no action in the shortcut list.
use std::sync::LazyLock;

pub struct Topic {
    pub title: &'static str,
    pub text: &'static str,
    /// (what the keys or the gesture do, the keys)
    pub keys: Vec<(&'static str, &'static str)>,
}

macro_rules! files {
    ($($id:literal),* $(,)?) => {
        &[$(($id, include_str!(concat!("../../../assets/help/topics/", $id, ".txt")))),*]
    };
}

const FILES: &[(&str, &str)] = files![
    "kiln",
    "brushes",
    "customize",
    "cut",
    "database",
    "daw",
    "dialogue",
    "engine",
    "foley",
    "font",
    "generate",
    "jams",
    "level",
    "library",
    "mind",
    "model",
    "music",
    "nodes",
    "paint",
    "particles",
    "patterns",
    "playtest",
    "pose",
    "present",
    "projects",
    "rig2d",
    "rooms",
    "scenes",
    "scribe",
    "shaders",
    "soundfx",
    "studio",
    "team",
    "texmix",
    "tiles",
    "vector",
    "wavedit",
];

static TOPICS: LazyLock<Vec<(&str, Vec<Topic>)>> = LazyLock::new(|| FILES.iter().map(|(id, text)| (*id, parse(text))).collect());

/// The topics of the tab `id` ("kiln": about Kiln itself); none for a tab without a file.
pub fn of(id: &str) -> &'static [Topic] {
    TOPICS.iter().find(|(tab, _)| *tab == id).map_or(&[], |(_, topics)| topics)
}

fn parse(file: &'static str) -> Vec<Topic> {
    let mut topics: Vec<Topic> = Vec::new();
    for line in file.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(title) = line.strip_prefix("# ") {
            topics.push(Topic { title, text: "", keys: Vec::new() });
        } else if let Some(topic) = topics.last_mut() {
            // "[[ ]] Brush size": the keys themselves may be brackets, so split at the last "] ".
            match line.strip_prefix('[').and_then(|l| l.rsplit_once("] ")) {
                Some((keys, what)) => topic.keys.push((what, keys)),
                None => topic.text = line,
            }
        }
    }
    topics
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/help/topics/tests.rs"]
mod tests;
