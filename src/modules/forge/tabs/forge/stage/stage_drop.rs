use super::*;

fn extension_of(path: &str) -> String {
    path.rsplit('.').next().unwrap_or("").to_ascii_lowercase()
}

fn snapped(value: f32) -> f32 {
    (value * 2.0).round() / 2.0
}

impl Engine {
    fn drop_target(&self, payload: &str) -> Option<(&'static str, String)> {
        if payload.starts_with("res://") {
            let method: &str = match extension_of(payload).as_str() {
                "tscn" | "scn" | "glb" | "gltf" | "obj" | "fbx" | "dae" | "vrm" => "instance",
                "png" | "jpg" | "jpeg" | "webp" | "svg" | "bmp" | "tga" => "add_image",
                _ => return None,
            };
            return Some((method, payload.to_string()));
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
        let position: String = if is3d {
            let (width, height): (f32, f32) = (self.frame_size.0 as f32, self.frame_size.1 as f32);
            let ground: glam::Vec3 = nav::ground_point(&self.cam3, view_x, view_y, width, height, self.xf.nav.ortho, 0.0);
            format!("Vector3({:.3}, {:.3}, {:.3})", snapped(ground.x), ground.y, snapped(ground.z))
        } else {
            let zoom: f32 = self.cam2[0].max(0.001);
            format!("Vector2({:.1}, {:.1})", (view_x - self.cam2[1]) / zoom, (view_y - self.cam2[2]) / zoom)
        };
        // The position goes with the add, so one Ctrl+Z takes the new node away (QA-0109).
        self.call(method, json!([".", resource, position]), Rk::Mut);
    }
}
