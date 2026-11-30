use super::nav::{self, Cam3, FIELD_OF_VIEW_DEGREES};
use glam::Vec3;
use serde_json::{Value, json};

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
    let view: [f32; 6] =
        [world[0] * zoom, world[1] * zoom, world[2] * zoom, world[3] * zoom, world[4] * zoom + offset.0, world[5] * zoom + offset.1];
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
#[path = "../../../../tests/unit/modules/engine/gizmo_live/tests.rs"]
mod tests;
