//! What is in a scene file: its nodes, their scripts, and which signals call what.

use std::collections::HashMap;

use crate::text::{Section, Text};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub nodes: Vec<Node>,
    pub connections: Vec<Connection>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    /// The way from the root, as the engine writes it: `.` for the root itself, `Body/Arm` for a node in it.
    pub path: String,
    /// The engine's class. Empty for a node that comes from another scene.
    pub class: String,
    pub script: NodeScript,
    /// The scene that is placed here, as `res://...`. What is inside it is not in this file.
    pub scene: Option<String>,
    /// It has a unique name, which scripts find with `%`.
    pub is_unique: bool,
}

/// What a scene file says about the script of a node.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum NodeScript {
    /// Nothing: a node from another scene has the script that it has there.
    #[default]
    NotSaid,
    /// None, or one that is inside the scene itself.
    NoFile,
    /// A file, as `res://...`.
    File(String),
}

/// A signal of one node that calls a function of another.
#[derive(Clone, Debug, PartialEq)]
pub struct Connection {
    pub signal: String,
    pub from: String,
    pub to: String,
    pub method: String,
}

impl Scene {
    /// Lists what is in a scene file.
    pub fn of(text: &Text) -> Scene {
        let mut scene = Scene::default();
        let mut files: HashMap<String, String> = HashMap::new();
        for section in &text.sections {
            match section.name.as_str() {
                "ext_resource" => {
                    if let (Some(id), Some(path)) = (section.field_text("id"), section.field_text("path")) {
                        files.insert(id, path);
                    }
                }
                "node" => scene.nodes.push(Node {
                    path: node_path(section),
                    class: section.field_text("type").unwrap_or_default(),
                    script: match section.get("script") {
                        None => NodeScript::NotSaid,
                        Some(value) => file_in(&value.0, &files).map_or(NodeScript::NoFile, NodeScript::File),
                    },
                    scene: section
                        .field("instance")
                        .and_then(|value| file_in(&value.0, &files))
                        .or_else(|| section.field_text("instance_placeholder")),
                    is_unique: section.get("unique_name_in_owner").and_then(|value| value.is_on()) == Some(true),
                }),
                "connection" => {
                    let field = |name| section.field_text(name).unwrap_or_default();
                    let (signal, from, to, method) = (field("signal"), field("from"), field("to"), field("method"));
                    scene.connections.push(Connection { signal, from, to, method });
                }
                _ => {}
            }
        }
        scene
    }

    /// The node at a path.
    pub fn node(&self, path: &str) -> Option<&Node> {
        self.nodes.iter().find(|node| node.path == path)
    }
}

/// The path of a node, from the `[node ...]` section it has.
pub(crate) fn node_path(section: &Section) -> String {
    let name = section.field_text("name").unwrap_or_default();
    match section.field_text("parent").as_deref() {
        None => ".".into(),
        Some(".") => name,
        Some(parent) => format!("{parent}/{name}"),
    }
}

/// The path of the node that holds this one. None for the root.
pub(crate) fn parent_of(path: &str) -> Option<&str> {
    (path != ".").then(|| path.rsplit_once('/').map_or(".", |(parent, _)| parent))
}

/// The file that `ExtResource("id")` stands for.
fn file_in(value: &str, files: &HashMap<String, String>) -> Option<String> {
    let id = value.trim().strip_prefix("ExtResource(\"")?.strip_suffix("\")")?;
    files.get(id).cloned()
}
