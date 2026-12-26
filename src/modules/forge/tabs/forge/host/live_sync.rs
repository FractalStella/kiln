use super::dbg::{self, Var};
use super::*;

fn leaf(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub(super) fn messages(method: &str, args: &Value, next_id: &mut i64) -> Vec<(&'static str, Vec<Var>)> {
    let text = |i: usize| args[i].as_str().unwrap_or("").to_string();
    let mut out: Vec<(&'static str, Vec<Var>)> = vec![];
    match method {
        // The call, its nodes and what follows the node (host/seltools.gd).
        "each" => {
            for path in args[1].as_array().into_iter().flatten() {
                let whole = std::iter::once(path).chain(args[2].as_array().into_iter().flatten()).cloned().collect();
                out.extend(messages(&text(0), &Value::Array(whole), next_id));
            }
        }
        "set" => {
            let inner: Vec<String> = crate::util::json::strings(&args[1]);
            let readable = |value: &str| -> Option<Var> {
                let parsed: Var = dbg::parse_value(value);
                let lost: bool = matches!(&parsed, Var::Str(s) if s.contains('(') && s.ends_with(')'));
                (!lost).then_some(parsed)
            };
            if let Some(file) = text(0).strip_prefix("@res:") {
                if !inner.is_empty() {
                    return out;
                }
                *next_id += 1;
                let id: i64 = *next_id;
                let value: String = text(3);
                let message = if value.starts_with("res://") {
                    Some(("scene:live_res_prop_res", vec![Var::Int(id), Var::Str(text(2)), Var::Str(value)]))
                } else {
                    readable(&value).map(|parsed| ("scene:live_res_prop", vec![Var::Int(id), Var::Str(text(2)), parsed]))
                };
                if let Some(message) = message {
                    out.push(("scene:live_res_path", vec![Var::Str(file.to_string()), Var::Int(id)]));
                    out.push(message);
                }
                return out;
            }
            if !inner.is_empty() {
                let value: String = text(3);
                if let Some(parsed) = readable(&value).filter(|_| !value.starts_with("res://")) {
                    *next_id += 1;
                    let id: i64 = *next_id;
                    let deep = format!("{}:{}", inner.join(":"), text(2));
                    out.push(("scene:live_node_path", vec![Var::Str(text(0)), Var::Int(id)]));
                    out.push(("scene:live_node_call", vec![Var::Int(id), Var::Str("set_indexed".into()), Var::Str(deep), parsed]));
                }
                return out;
            }
            *next_id += 1;
            let id: i64 = *next_id;
            out.push(("scene:live_node_path", vec![Var::Str(text(0)), Var::Int(id)]));
            let value: String = text(3);
            if value.starts_with("res://") {
                out.push(("scene:live_node_prop_res", vec![Var::Int(id), Var::Str(text(2)), Var::Str(value)]));
            } else {
                let parsed: Var = dbg::parse_value(&value);
                let lost: bool = matches!(&parsed, Var::Str(s) if s.contains('(') && s.ends_with(')'));
                if !lost {
                    out.push(("scene:live_node_prop", vec![Var::Int(id), Var::Str(text(2)), parsed]));
                }
            }
        }
        "add" => out.push((
            "scene:live_create_node",
            vec![Var::Str(text(0)), Var::Str(text(1)), Var::Str(if text(2).is_empty() { text(1) } else { text(2) })],
        )),
        "instance" => {
            let file: String = text(1);
            let stem: String = leaf(&file).rsplit_once('.').map(|p| p.0.to_string()).unwrap_or_else(|| leaf(&file).to_string());
            out.push(("scene:live_instantiate_node", vec![Var::Str(text(0)), Var::Str(file), Var::Str(stem)]));
        }
        // This and the two below come from Forge's reply (godot/host/tree.gd): the node, its copy's name and place.
        "dup" => {
            let (from, name) = (text(0), text(1));
            if !name.is_empty() {
                let parent = from.rsplit_once('/').map_or(".", |p| p.0).to_string();
                let copy = if parent == "." { name.clone() } else { format!("{parent}/{name}") };
                out.push(("scene:live_duplicate_node", vec![Var::Str(from), Var::Str(name.clone())]));
                // The game puts it last.
                let place = Var::Int(args[2].as_i64().unwrap_or(-1));
                out.push(("scene:live_reparent_node", vec![Var::Str(copy), Var::Str(parent), Var::Str(name), place]));
            }
        }
        "delete" => out.push(("scene:live_remove_node", vec![Var::Str(text(0))])),
        // The node, its new parent, place and name.
        "reparent" => {
            out.push((
                "scene:live_reparent_node",
                vec![Var::Str(text(0)), Var::Str(text(1)), Var::Str(text(3)), Var::Int(args[2].as_i64().unwrap_or(-1))],
            ));
        }
        _ => {}
    }
    out
}

impl Engine {
    pub(super) fn live_push(&mut self, method: &str, args: &Value) {
        if !self.playing
            || self.game_host.is_none()
            || !run_debug::opts().sync_scene
            || !matches!(method, "each" | "set" | "add" | "instance" | "delete" | "reparent" | "dup")
        {
            return;
        }
        let Some(root) = self.scene.as_ref().map(|s| s.path.clone()) else { return };
        if !self.dbg.as_ref().is_some_and(|d| d.is_connected()) {
            return;
        }
        let list: Vec<(&'static str, Vec<Var>)> = messages(method, args, &mut self.xf.x.live_id);
        if list.is_empty() {
            return;
        }
        if let Some(d) = &self.dbg {
            // live_set_root takes "/root", not the scene's own node.
            d.send("scene:live_set_root", vec![Var::Str("/root".into()), Var::Str(root)]);
            for (name, data) in list {
                d.send(name, data);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/host/live_sync/tests.rs"]
mod tests;
