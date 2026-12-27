use super::*;

pub(super) fn extension_of(path: &str) -> String {
    path.rsplit('.').next().unwrap_or("").to_ascii_lowercase()
}

/// The files that are placed in a scene as a scene: Forge's own, and models.
pub(super) const PLACED: &[&str] = &["tscn", "scn", "glb", "gltf", "obj", "fbx", "dae"];

/// The host's call that puts a file dragged out of Assets in the scene. None: it is nothing to place.
pub(super) fn place_method(path: &str) -> Option<&'static str> {
    match extension_of(path).as_str() {
        kind if PLACED.contains(&kind) => Some("instance"),
        "png" | "jpg" | "jpeg" | "webp" | "svg" | "bmp" | "tga" | "hdr" | "exr" => Some("add_image"),
        _ => None,
    }
}

impl Engine {
    fn drop_target(&self, payload: &str) -> Option<(&'static str, String)> {
        if payload.starts_with("res://") {
            return place_method(payload).map(|method| (method, payload.to_string()));
        }
        let (kind, id): (&str, &str) = payload.split_once(':')?;
        let hub = self.hub.as_ref()?;
        let cards: &Vec<Value> = if kind == "cast" { &hub.cast } else { &hub.moments };
        let card: &Value = cards.iter().find(|entry| entry["id"].as_str() == Some(id))?;
        let picture: &str =
            ["portrait", "image", "sprite", "thumb", "path"].iter().find_map(|key| card[*key].as_str().filter(|text| !text.is_empty()))?;
        Some(("add_image", format!("res://{}", picture.trim_start_matches("res://"))))
    }

    pub(super) fn drop_asset(&mut self, payload: &str, view_x: f32, view_y: f32, is3d: bool) {
        if let Some(id) = payload.strip_prefix("part:") {
            if let Some(scene) = self.part_ready(id) {
                self.drop_asset(&scene, view_x, view_y, is3d);
            }
            return;
        }
        let Some((method, resource)) = self.drop_target(payload) else { return };
        if let Some(("cast", id)) = payload.split_once(':') {
            let title: String = self
                .hub
                .as_ref()
                .and_then(|hub| hub.cast.iter().find(|card| card["id"].as_str() == Some(id)))
                .and_then(|card| card["name"].as_str().or(card["id"].as_str()))
                .unwrap_or(id)
                .to_string();
            self.xf.x.cast_bind = Some((id.to_string(), title));
        }
        let position: String = self.place_text(view_x, view_y, is3d);
        // The position goes with the add, so one Ctrl+Z takes the new node away (QA-0109).
        self.call(method, json!([".", resource, position]), Rk::Mut);
    }
}
