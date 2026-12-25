//! Reads the nodes and connections of a scene file (.tscn) without the engine.
use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneNode {
    /// The names from the root to the node; empty for the root itself.
    pub path: Vec<String>,
    /// The engine class, empty for a node from an instanced scene.
    pub class: String,
    /// The res:// path of its script.
    pub script: Option<String>,
    /// An instanced scene: what is inside it is not in this file.
    pub instanced: bool,
    /// It has a unique (%) name.
    pub unique: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Connection {
    pub signal: String,
    pub from: String,
    pub to: String,
    pub method: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub nodes: Vec<SceneNode>,
    pub connections: Vec<Connection>,
}

impl SceneNode {
    /// The path as a connection writes it: "." for the root.
    pub fn written_path(&self) -> String {
        if self.path.is_empty() { ".".to_string() } else { self.path.join("/") }
    }
}

fn attribute(line: &str, name: &str) -> Option<String> {
    let from = line.find(&format!(" {name}=\""))? + name.len() + 3;
    line[from..].split_once('"').map(|(value, _)| value.to_string())
}

/// Follows the quotes of one line: true when a text is still open at its end.
fn open_text_after(line: &str, mut open: bool) -> bool {
    let mut escaped = false;
    for c in line.chars() {
        if escaped {
            escaped = false;
        } else if c == '\\' && open {
            escaped = true;
        } else if c == '"' {
            open = !open;
        }
    }
    open
}

pub fn read(text: &str) -> Scene {
    let mut scene = Scene::default();
    let mut files: HashMap<String, String> = HashMap::new();
    let mut in_node = false;
    let mut in_text = false;
    for line in text.lines() {
        // A text can run over several lines, and what it says is never a line of the scene.
        let inside = in_text;
        in_text = open_text_after(line, in_text);
        if inside {
            continue;
        }
        if line.starts_with('[') {
            in_node = false;
        }
        if line.starts_with("[ext_resource") {
            if let (Some(id), Some(path)) = (attribute(line, "id"), attribute(line, "path")) {
                files.insert(id, path);
            }
        } else if line.starts_with("[connection ") {
            if let (Some(signal), Some(from), Some(to), Some(method)) =
                (attribute(line, "signal"), attribute(line, "from"), attribute(line, "to"), attribute(line, "method"))
            {
                scene.connections.push(Connection { signal, from, to, method });
            }
        } else if line.starts_with("[node ") {
            let Some(name) = attribute(line, "name") else { continue };
            in_node = true;
            scene.nodes.push(SceneNode {
                path: match attribute(line, "parent").as_deref() {
                    None => vec![],
                    Some(".") => vec![name],
                    Some(parent) => parent.split('/').map(str::to_string).chain([name]).collect(),
                },
                class: attribute(line, "type").unwrap_or_default(),
                script: None,
                instanced: line.contains(" instance=") || line.contains(" instance_placeholder="),
                unique: false,
            });
        } else if in_node && let Some(node) = scene.nodes.last_mut() {
            if line.trim() == "unique_name_in_owner = true" {
                node.unique = true;
            } else if let Some(id) = line.strip_prefix("script = ExtResource(\"").and_then(|rest| rest.split('"').next()) {
                node.script = files.get(id).cloned();
            }
        }
    }
    scene
}

#[cfg(test)]
#[path = "../../tests/unit/project/scene_read/tests.rs"]
mod tests;
