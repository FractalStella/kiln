use super::dbg::{self, Var};
use super::*;

fn leaf(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub(super) fn messages(method: &str, args: &Value, next_id: &mut i64) -> Vec<(&'static str, Vec<Var>)> {
    let text = |i: usize| args[i].as_str().unwrap_or("").to_string();
    let mut out: Vec<(&'static str, Vec<Var>)> = vec![];
    match method {
        "set" => {
            if args[1].as_array().is_some_and(|sub| !sub.is_empty()) || text(0).starts_with("@res:") {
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
        "add" => out.push(("scene:live_create_node", vec![Var::Str(text(0)), Var::Str(text(1)), Var::Str(if text(2).is_empty() { text(1) } else { text(2) })])),
        "instance" => {
            let file: String = text(1);
            let stem: String = leaf(&file).rsplit_once('.').map(|p| p.0.to_string()).unwrap_or_else(|| leaf(&file).to_string());
            out.push(("scene:live_instantiate_node", vec![Var::Str(text(0)), Var::Str(file), Var::Str(stem)]));
        }
        "delete" => out.push(("scene:live_remove_node", vec![Var::Str(text(0))])),
        "reparent" => {
            let from: String = text(0);
            out.push(("scene:live_reparent_node", vec![Var::Str(from.clone()), Var::Str(text(1)), Var::Str(leaf(&from).to_string()), Var::Int(args[2].as_i64().unwrap_or(-1))]));
        }
        "rename" => {
            let from: String = text(0);
            let parent: String = from.rsplit_once('/').map(|p| p.0.to_string()).unwrap_or_else(|| ".".into());
            out.push(("scene:live_reparent_node", vec![Var::Str(from.clone()), Var::Str(parent), Var::Str(text(1)), Var::Int(-1)]));
        }
        _ => {}
    }
    out
}

impl Engine {
    pub(super) fn live_push(&mut self, method: &str, args: &Value) {
        if !self.playing || self.game_host.is_none() || !run_debug::opts().sync_scene || !matches!(method, "set" | "add" | "instance" | "delete" | "reparent" | "rename") {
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
            d.send("scene:live_set_root", vec![Var::Str("/root".into()), Var::Str(root)]);
            for (name, data) in list {
                d.send(name, data);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_property_edit_names_the_node_then_sets_it() {
        let mut id: i64 = 0;
        let out = messages("set", &json!(["A/B", [], "position", "Vector2(3, 4)"]), &mut id);
        assert_eq!(out.len(), 2);
        assert_eq!(out[1].1[2], Var::Nums(5, vec![3.0, 4.0]));
        assert!(messages("set", &json!(["A", [], "transform", "Transform2D(1, 0, 0, 1, 0, 0)"]), &mut id).len() == 1);
    }

    #[test]
    #[ignore]
    fn live_edits_reach_a_running_game() {
        let engine: PathBuf = PathBuf::from(std::env::var("KILN_GODOT").expect("KILN_GODOT"));
        let folder: PathBuf = std::env::temp_dir().join(format!("kiln-live-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("project.godot"), "config_version=5\n\n[application]\n\nrun/main_scene=\"res://main.tscn\"\n").unwrap();
        std::fs::write(folder.join("main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://watch.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n\n[node name=\"Box\" type=\"Node2D\" parent=\".\"]\n").unwrap();
        std::fs::write(folder.join("watch.gd"), "extends Node2D\n\nvar frames := 0\n\nfunc _process(_d):\n\tframes += 1\n\tif frames == 420:\n\t\tvar names := []\n\t\tfor c in get_children():\n\t\t\tnames.append(str(c.name))\n\t\tvar f := FileAccess.open(\"res://seen.txt\", FileAccess.WRITE)\n\t\tf.store_string(str(get_node(\"Box\").position) + \" \" + str(names))\n\t\tf.close()\n\t\tget_tree().quit()\n").unwrap();
        let server = dbg::Dbg::listen(None).expect("listen");
        let mut game = crate::engine_command::engine_command(engine).arg("--headless").arg("--path").arg(&folder).args(["--max-fps", "60", "--remote-debug", &format!("tcp://127.0.0.1:{}", server.port)]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
        let started = std::time::Instant::now();
        while !server.is_connected() && started.elapsed().as_secs() < 20 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        std::thread::sleep(std::time::Duration::from_millis(2500));
        let mut id: i64 = 0;
        server.send("scene:live_set_root", vec![Var::Str("/root".into()), Var::Str("res://main.tscn".into())]);
        for (method, args) in [("set", json!(["Box", [], "position", "Vector2(7, 9)"])), ("add", json!([".", "Node2D", "Added"]))] {
            for (name, data) in messages(method, &args, &mut id) {
                server.send(name, data);
            }
        }
        while game.try_wait().ok().flatten().is_none() {
            while let Ok(m) = server.rx.try_recv() {
                if m.name == "error" || m.name == "output" {
                    eprintln!("GAME {} {}", m.name, m.data.iter().map(|d| d.show()).collect::<Vec<_>>().join(" "));
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let seen: String = std::fs::read_to_string(folder.join("seen.txt")).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&folder);
        assert!(seen.contains("(7.0, 9.0)") && seen.contains("Added"), "{seen}");
    }
}
