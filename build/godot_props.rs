use crate::godot::kids;
use std::path::Path;

// The Godot settings Model and World show in their "All Godot settings" panels (src/formats/godot_props): every
// plain setting (number, on/off, choice, colour, 3D vector) of these classes, read from Godot's doc XML.
// Each entry: the class shown, then the parents whose settings it also gets. A parent setting takes the class's own
// default when the class overrides it (omni and spot lights have other defaults than directional ones).
const GODOT_PROPS_CLASSES: &[(&str, &[&str])] = &[
    ("Environment", &[]),
    ("ProceduralSkyMaterial", &[]),
    ("PhysicalSkyMaterial", &[]),
    ("PanoramaSkyMaterial", &[]),
    ("CameraAttributesPractical", &["CameraAttributes"]),
    ("DirectionalLight3D", &["Light3D"]),
    ("OmniLight3D", &["Light3D"]),
    ("SpotLight3D", &["Light3D"]),
    ("Camera3D", &[]),
    ("BaseMaterial3D", &[]),
    ("GeometryInstance3D", &["VisualInstance3D"]),
];
// Left out: Kiln writes these itself from its own controls (glb.rs), so showing them again would make two ways to
// set the same thing.
const GODOT_PROPS_SKIP: &[&str] = &[
    "BaseMaterial3D.albedo_color",
    "BaseMaterial3D.alpha_scissor_threshold",
    "BaseMaterial3D.emission",
    "BaseMaterial3D.emission_enabled",
    "BaseMaterial3D.emission_energy_multiplier",
    "BaseMaterial3D.metallic",
    "BaseMaterial3D.roughness",
    "Camera3D.far",
    "Camera3D.fov",
    "Camera3D.near",
    "Environment.ambient_light_color",
    "Environment.ambient_light_energy",
    "Environment.fog_*",
    "Light3D.light_color",
    "Light3D.light_energy",
    "Environment.glow_enabled",
    "Environment.glow_intensity",
    "Environment.tonemap_mode",
    "Environment.volumetric_fog_*",
    "ProceduralSkyMaterial.ground_bottom_color",
    "ProceduralSkyMaterial.ground_horizon_color",
    "ProceduralSkyMaterial.sky_horizon_color",
    "ProceduralSkyMaterial.sky_top_color",
];
// Godot's docs give no default for these (it differs between subclasses); the values are Godot 4.7's, unchanged in 4.8.
const GODOT_PROPS_DEFAULTS: &[(&str, &str)] = &[
    ("BaseMaterial3D.alpha_antialiasing_edge", "0.3"),
    ("BaseMaterial3D.alpha_hash_scale", "1.0"),
    ("BaseMaterial3D.emission_intensity", "1000.0"),
    ("BaseMaterial3D.heightmap_max_layers", "32"),
    ("BaseMaterial3D.heightmap_min_layers", "8"),
    ("BaseMaterial3D.particles_anim_h_frames", "1"),
    ("BaseMaterial3D.particles_anim_v_frames", "1"),
    ("GeometryInstance3D.sorting_use_aabb_center", "true"),
    ("Light3D.light_intensity_lumens", "1000.0"),
    ("Light3D.light_intensity_lux", "1000.0"),
    ("Light3D.light_temperature", "6500.0"),
];

pub fn generate(src: &Path, out: &Path) {
    let skipped = |key: &str| {
        GODOT_PROPS_SKIP.iter().any(|s| match s.strip_suffix('*') {
            Some(prefix) => key.starts_with(prefix),
            None => key == *s,
        })
    };
    let mut rs = String::from("use super::{P, T};\npub const GODOT: &[P] = &[\n");
    for (class, parents) in GODOT_PROPS_CLASSES {
        let own_path = src.join("doc/classes").join(format!("{class}.xml"));
        let own_text = std::fs::read_to_string(&own_path).unwrap_or_else(|_| panic!("missing {}", own_path.display()));
        let own_doc = roxmltree::Document::parse(&own_text).unwrap();
        let overrides: std::collections::HashMap<&str, &str> = kids(own_doc.root_element(), "members", "member")
            .into_iter()
            .filter(|m| m.attribute("overrides").is_some())
            .filter_map(|m| Some((m.attribute("name")?, m.attribute("default")?)))
            .collect();
        for from in std::iter::once(class).chain(parents.iter()) {
            let path = src.join("doc/classes").join(format!("{from}.xml"));
            println!("cargo:rerun-if-changed={}", path.display());
            let text = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("missing {}", path.display()));
            let doc = roxmltree::Document::parse(&text).unwrap();
            let root = doc.root_element();
            let mut members: Vec<roxmltree::Node> = kids(root, "members", "member");
            members.sort_by_key(|m| m.attribute("name").unwrap_or(""));
            for m in members {
                let (Some(name), Some(ty)) = (m.attribute("name"), m.attribute("type")) else { continue };
                // Overrides only change a parent's default; deprecated settings are on their way out of Godot.
                if m.attribute("overrides").is_some() || m.attribute("deprecated").is_some() {
                    continue;
                }
                let key = format!("{class}.{name}");
                let source_key = format!("{from}.{name}");
                if skipped(&key) || skipped(&source_key) {
                    continue;
                }
                let enum_name = m.attribute("enum").filter(|_| ty == "int");
                let kind = match (enum_name, ty) {
                    (Some(_), _) => "Enum",
                    (None, "bool") => "Bool",
                    (None, "int") => "Int",
                    (None, "float") => "Float",
                    (None, "Color") => "Color",
                    (None, "Vector3") => "Vec3",
                    _ => continue,
                };
                let def = m
                    .attribute("default")
                    .filter(|_| from == class)
                    .or_else(|| overrides.get(name).copied())
                    .or(m.attribute("default"))
                    .or_else(|| GODOT_PROPS_DEFAULTS.iter().find(|d| d.0 == key || d.0 == source_key).map(|d| d.1))
                    .unwrap_or("");
                let mut v = [0.0f32; 4];
                if kind == "Bool" {
                    v[0] = if def == "true" { 1.0 } else { 0.0 };
                } else {
                    // "Color(1, 1, 1, 1)" or "Vector3(0, 0, 0)" or "0.5": keep only the numbers.
                    let inner = def.split_once('(').map_or(def, |(_, rest)| rest.trim_end_matches(')'));
                    for (slot, n) in v.iter_mut().zip(inner.split(',').filter_map(|n| n.trim().parse::<f32>().ok())) {
                        *slot = n;
                    }
                }
                let mut labels = String::new();
                if let Some(e) = enum_name {
                    // Every enum these classes use is their own ("Class.Enum" or just "Enum").
                    let short = e.rsplit_once('.').map_or(e, |(_, s)| s);
                    for c in root.descendants().filter(|c| c.has_tag_name("constant") && c.attribute("enum") == Some(short)) {
                        labels += &format!("({:?}, {}), ", c.attribute("name").unwrap_or(""), c.attribute("value").unwrap_or("0"));
                    }
                }
                rs += &format!(
                    "    P {{ class: {class:?}, name: {name:?}, ty: T::{kind}, def: [{:?}f32, {:?}f32, {:?}f32, {:?}f32], labels: &[{}] }},\n",
                    v[0],
                    v[1],
                    v[2],
                    v[3],
                    labels.trim_end_matches(", ")
                );
            }
        }
    }
    rs += "];\n";
    std::fs::write(out.join("godot_props_table.rs"), rs).unwrap();
}
