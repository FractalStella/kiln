use super::nav::{self, Cam3, FIELD_OF_VIEW_DEGREES};
use glam::Vec3;
use serde_json::{json, Value};

const NEAR: f32 = 0.05;
const ORTHO_BACKOFF: f32 = 2000.0;
const ORTHO_SIZE: f32 = 1.53;
const RING_POINTS: usize = 49;
const RING_PIXELS: f32 = 70.0;

pub(super) fn project(cam: &Cam3, ortho: bool, size: (f32, f32), point: Vec3) -> Option<[f32; 2]> {
    let forward: Vec3 = nav::forward(cam);
    let eye: Vec3 = if ortho { nav::target(cam) + nav::direction(cam) * ORTHO_BACKOFF } else { nav::eye(cam) };
    let relative: Vec3 = point - eye;
    let depth: f32 = relative.dot(forward);
    if depth < NEAR {
        return None;
    }
    let (width, height): (f32, f32) = (size.0.max(1.0), size.1.max(1.0));
    let aspect: f32 = width / height;
    let (ndc_x, ndc_y): (f32, f32) = if ortho {
        let half_height: f32 = cam[2] * ORTHO_SIZE * 0.5;
        (relative.dot(nav::right(cam)) / (half_height * aspect), relative.dot(nav::up(cam)) / half_height)
    } else {
        let tan_half: f32 = (FIELD_OF_VIEW_DEGREES.to_radians() * 0.5).tan();
        (relative.dot(nav::right(cam)) / (depth * tan_half * aspect), relative.dot(nav::up(cam)) / (depth * tan_half))
    };
    Some([(ndc_x * 0.5 + 0.5) * width, (0.5 - ndc_y * 0.5) * height])
}

fn numbers(value: &Value) -> Vec<f32> {
    value.as_array().map(|list| list.iter().map(|item| item.as_f64().unwrap_or(0.0) as f32).collect()).unwrap_or_default()
}

fn vector(value: &Value) -> Option<Vec3> {
    match numbers(value).as_slice() {
        [x, y, z] => Some(Vec3::new(*x, *y, *z)),
        _ => None,
    }
}

fn gizmo_3d(info: &Value, cam: &Cam3, ortho: bool, size: (f32, f32)) -> Option<Value> {
    let origin: Vec3 = vector(&info["w"])?;
    let axes: Vec<Vec3> = info["bs"].as_array()?.iter().filter_map(vector).collect();
    if axes.len() != 3 {
        return None;
    }
    let Some(screen_origin) = project(cam, ortho, size, origin) else { return Some(json!({"k": "3d", "behind": true})) };
    let mut ends: Vec<Value> = vec![];
    let mut units: Vec<f32> = vec![];
    for axis in &axes {
        let end: [f32; 2] = project(cam, ortho, size, origin + *axis).unwrap_or(screen_origin);
        units.push(((end[0] - screen_origin[0]).powi(2) + (end[1] - screen_origin[1]).powi(2)).sqrt());
        ends.push(json!([end[0], end[1]]));
    }
    let average: f32 = ((units[0] + units[1] + units[2]) / 3.0).max(0.001);
    let radius: f32 = RING_PIXELS / average;
    let mut rings: Vec<Value> = vec![];
    for index in 0..3 {
        let first: Vec3 = axes[(index + 1) % 3];
        let second: Vec3 = axes[(index + 2) % 3];
        let points: Vec<Value> = (0..RING_POINTS)
            .map(|step| {
                let angle: f32 = std::f32::consts::TAU * step as f32 / (RING_POINTS - 1) as f32;
                match project(cam, ortho, size, origin + (first * angle.cos() + second * angle.sin()) * radius) {
                    Some(point) => json!([point[0], point[1]]),
                    None => Value::Null,
                }
            })
            .collect();
        rings.push(Value::Array(points));
    }
    Some(json!({"k": "3d", "o": [screen_origin[0], screen_origin[1]], "ax": ends, "u": units, "rg": rings}))
}

fn gizmo_2d(info: &Value, zoom: f32, offset: (f32, f32)) -> Option<Value> {
    let world: Vec<f32> = numbers(&info["gw"]);
    if world.len() != 6 {
        return None;
    }
    let view: [f32; 6] = [world[0] * zoom, world[1] * zoom, world[2] * zoom, world[3] * zoom, world[4] * zoom + offset.0, world[5] * zoom + offset.1];
    Some(json!({"k": "2d", "gt": view, "r": info["r"].clone(), "ctl": info["ctl"].clone()}))
}

pub(super) fn live(info: &Value, cam3: &Cam3, cam2: &[f32; 3], ortho: bool, size: (f32, f32)) -> Option<Value> {
    match info["k"].as_str()? {
        "2d" => gizmo_2d(info, cam2[0], (cam2[1], cam2[2])),
        "3d" => gizmo_3d(info, cam3, ortho, size),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info_3d() -> Value {
        json!({"k": "3d", "w": [1.0, 0.5, -2.0], "bs": [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]})
    }

    #[test]
    fn the_target_is_the_middle_of_the_picture() {
        let cam: Cam3 = [0.6, 0.4, 9.0, 1.0, 0.5, -2.0];
        let centre: [f32; 2] = project(&cam, false, (1000.0, 600.0), Vec3::new(1.0, 0.5, -2.0)).unwrap();
        assert!((centre[0] - 500.0).abs() < 1e-2 && (centre[1] - 300.0).abs() < 1e-2);
        let ortho: [f32; 2] = project(&cam, true, (1000.0, 600.0), Vec3::new(1.0, 0.5, -2.0)).unwrap();
        assert!((ortho[0] - 500.0).abs() < 1e-2 && (ortho[1] - 300.0).abs() < 1e-2);
    }

    #[test]
    fn a_point_above_the_target_is_drawn_higher() {
        let cam: Cam3 = [0.0, 0.0, 10.0, 0.0, 0.0, 0.0];
        let above: [f32; 2] = project(&cam, false, (1000.0, 600.0), Vec3::new(0.0, 2.0, 0.0)).unwrap();
        assert!(above[1] < 300.0 && (above[0] - 500.0).abs() < 1e-2);
        let right_side: [f32; 2] = project(&cam, false, (1000.0, 600.0), nav::right(&cam) * 2.0).unwrap();
        assert!(right_side[0] > 500.0);
    }

    #[test]
    fn points_behind_the_camera_do_not_project() {
        let cam: Cam3 = [0.0, 0.0, 10.0, 0.0, 0.0, 0.0];
        assert!(project(&cam, false, (1000.0, 600.0), nav::eye(&cam) + nav::direction(&cam) * 3.0).is_none());
    }

    #[test]
    fn the_gizmo_follows_the_camera_with_no_engine_answer() {
        let mut cam: Cam3 = [0.6, 0.4, 9.0, 0.0, 0.0, 0.0];
        let before: Value = live(&info_3d(), &cam, &[1.0, 0.0, 0.0], false, (1000.0, 600.0)).unwrap();
        nav::orbit(&mut cam, 40.0, 10.0);
        let after: Value = live(&info_3d(), &cam, &[1.0, 0.0, 0.0], false, (1000.0, 600.0)).unwrap();
        assert_ne!(before["o"], after["o"]);
        assert_eq!(after["ax"].as_array().unwrap().len(), 3);
        assert_eq!(after["rg"].as_array().unwrap().len(), 3);
        assert_eq!(after["rg"][0].as_array().unwrap().len(), RING_POINTS);
    }

    #[test]
    fn a_part_behind_the_camera_has_no_gizmo() {
        let cam: Cam3 = [0.0, 0.0, 10.0, 0.0, 0.0, 0.0];
        let behind: Vec3 = nav::eye(&cam) + nav::direction(&cam) * 5.0;
        let info: Value = json!({"k": "3d", "w": [behind.x, behind.y, behind.z], "bs": [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]});
        assert_eq!(live(&info, &cam, &[1.0, 0.0, 0.0], false, (800.0, 600.0)).unwrap()["behind"], json!(true));
    }

    #[test]
    fn an_old_host_answer_without_world_data_is_left_alone() {
        let cam: Cam3 = [0.0, 0.0, 10.0, 0.0, 0.0, 0.0];
        assert!(live(&json!({"k": "3d", "o": [1.0, 2.0]}), &cam, &[1.0, 0.0, 0.0], false, (800.0, 600.0)).is_none());
        assert!(live(&json!({"k": ""}), &cam, &[1.0, 0.0, 0.0], false, (800.0, 600.0)).is_none());
    }

    #[test]
    fn a_2d_part_lands_where_the_mapper_puts_it() {
        let info: Value = json!({"k": "2d", "gw": [1.0, 0.0, 0.0, 1.0, 100.0, 50.0], "r": [-8.0, -8.0, 16.0, 16.0], "ctl": false});
        let live_info: Value = live(&info, &[0.0; 6], &[2.0, 30.0, -10.0], false, (800.0, 600.0)).unwrap();
        let gt: Vec<f32> = numbers(&live_info["gt"]);
        let mapper = nav::Mapper { origin_x: 0.0, origin_y: 0.0, k: 1.0, zoom: 2.0, offset_x: 30.0, offset_y: -10.0 };
        let (sx, sy): (f32, f32) = mapper.to_screen(100.0, 50.0);
        assert!((gt[4] - sx).abs() < 1e-3 && (gt[5] - sy).abs() < 1e-3);
        assert_eq!(gt[0], 2.0);
        assert_eq!(live_info["r"], info["r"]);
    }
}
