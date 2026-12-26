// Story's dialogue files: the data model, its expressions, Ink import, and the spoken lines of a dialogue
// (Scenes reads those to time its steps).
use anyhow::Context as _;

pub mod expr;
pub mod ink_compile;
pub mod ink_read;
pub mod model;

/// The file of a story in a game: the story compiled by Ink, which any Ink player can read, with Kiln's own data beside it.
pub const GAME_EXT: &str = "inkjson";

/// The files a story can be read from: Ink, the file of a game (.kdlg before Ink) and Kiln's own export.
pub const STORY_EXTS: [&str; 4] = ["ink", GAME_EXT, "kdlg", "json"];

/// Kiln's data in the game file of a story (`model::story_data`). None for ink that another program compiled.
pub fn story_in(path: &std::path::Path) -> Option<serde_json::Value> {
    let mut file: serde_json::Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    (file["kiln"] == model::KIND).then(|| file["story"].take())
}

/// The nodes of a conversation in `story_in`.
pub fn nodes_in(graph: &serde_json::Value) -> impl Iterator<Item = &serde_json::Value> {
    graph["nodes"].as_object().into_iter().flat_map(|o| o.values())
}

pub fn script_lines(path: &std::path::Path) -> anyhow::Result<Vec<(String, String)>> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let story: model::Dialogue = match ext.as_str() {
        "ink" => {
            let text = std::fs::read_to_string(path)?;
            ink_read::from_ink(&text, &model::Dialogue::default()).map_err(|e| e.join("; ")).map_err(anyhow::Error::msg)?
        }
        _ => {
            let entries = crate::project::load_doc(path)?;
            let bytes = entries
                .iter()
                .find(|(n, _)| n.as_str() == "doc.json" || n.ends_with("/doc.json") && n.contains("dialogue"))
                .map(|e| e.1)
                .context("That file has no Story dialogue in it")?;
            let value: serde_json::Value = serde_json::from_slice(bytes)?;
            serde_json::from_value(value["dialogue"].clone()).map_err(|e| anyhow::anyhow!("That file has no Story dialogue in it ({e})"))?
        }
    };
    let lines = walk_lines(&story);
    if lines.is_empty() {
        return Err(anyhow::anyhow!("No spoken lines were found in the first conversation"));
    }
    Ok(lines)
}
fn walk_lines(story: &model::Dialogue) -> Vec<(String, String)> {
    let Some(graph) = story.graphs.first() else { return vec![] };
    let Some(mut at) = graph.nodes.iter().find(|n| n.ty == model::Ty::Start) else { return vec![] };
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    while seen.insert(at.id.clone()) && out.len() < 500 {
        if at.ty == model::Ty::Line && !at.text.trim().is_empty() {
            out.push((story.character(&at.speaker).map_or_else(|| at.speaker.clone(), |c| c.name.clone()), at.text.clone()));
        }
        let Some(next) = at.targets().next().map(|t| t.1.to_string()) else { break };
        let Some(node) = graph.nodes.iter().find(|n| n.id == next) else { break };
        at = node;
    }
    out
}
