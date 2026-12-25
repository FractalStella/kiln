use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};

pub fn to_snake(s: &str) -> String {
    if !s.is_ascii() {
        return s.to_string();
    }
    let c: Vec<char> = s.chars().collect();
    let mut o = String::new();
    for (i, &ch) in c.iter().enumerate() {
        if ch.is_uppercase() {
            let prev = if i > 0 { Some(c[i - 1]) } else { None };
            let next = c.get(i + 1);
            if let Some(p) = prev {
                if p != '_' && (p.is_lowercase() || (p.is_uppercase() && next.is_some_and(|n| n.is_lowercase()))) {
                    o.push('_');
                }
            }
            o.extend(ch.to_lowercase());
        } else {
            o.push(ch);
        }
    }
    o
}

pub fn to_pascal(s: &str) -> String {
    if !s.is_ascii() {
        return s.to_string();
    }
    let lead: String = s.chars().take_while(|c| *c == '_').collect();
    let rest: Vec<char> = s[lead.len()..].chars().collect();
    let screaming = rest.iter().all(|c| c.is_uppercase() || c.is_ascii_digit() || *c == '_');
    let mut o = lead;
    let mut up = true;
    for (i, &ch) in rest.iter().enumerate() {
        if ch == '_' {
            if i > 0 && rest.get(i + 1).is_some_and(|c| c.is_ascii_digit()) {
                o.push('_');
            }
            up = true;
            continue;
        }
        if up {
            o.extend(ch.to_uppercase());
            up = false;
        } else if screaming {
            o.push(ch.to_ascii_lowercase());
        } else {
            o.push(ch);
        }
    }
    o
}
static FUNCTIONS: OnceLock<HashSet<&'static str>> = OnceLock::new();
pub fn is_utility_function(n: &str) -> bool {
    FUNCTIONS.get_or_init(|| include_str!(concat!(env!("OUT_DIR"), "/godot_api/functions.txt")).lines().collect()).contains(n)
}
static GLOBAL_CONSTS: OnceLock<HashSet<&'static str>> = OnceLock::new();
/// A constant of the engine's `@GlobalScope`, such as KEY_A.
pub fn is_global_const(n: &str) -> bool {
    GLOBAL_CONSTS
        .get_or_init(|| {
            let table = include_str!(concat!(env!("OUT_DIR"), "/godot_api/constants.txt"));
            table.lines().find_map(|l| l.strip_prefix("@Global:")).map(|names| names.split(' ').collect()).unwrap_or_default()
        })
        .contains(n)
}

static CLASSES: OnceLock<HashSet<String>> = OnceLock::new();
fn classes() -> &'static HashSet<String> {
    CLASSES.get_or_init(|| {
        include_str!(concat!(env!("OUT_DIR"), "/godot_api/classes.txt"))
            .lines()
            .filter_map(|l| l.split(':').next())
            .map(String::from)
            .collect()
    })
}
pub fn class_parents() -> HashMap<String, String> {
    include_str!(concat!(env!("OUT_DIR"), "/godot_api/classes.txt"))
        .lines()
        .filter_map(|l| l.split_once(':'))
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}
pub const BUILTIN_TYPES: &[&str] = &[
    "Vector2",
    "Vector2i",
    "Vector3",
    "Vector3i",
    "Vector4",
    "Vector4i",
    "Color",
    "Rect2",
    "Rect2i",
    "Transform2D",
    "Transform3D",
    "Basis",
    "Quaternion",
    "Plane",
    "AABB",
    "Projection",
    "RID",
    "Callable",
    "Signal",
    "NodePath",
    "StringName",
    "String",
    "Array",
    "Dictionary",
    "PackedByteArray",
    "PackedInt32Array",
    "PackedInt64Array",
    "PackedFloat32Array",
    "PackedFloat64Array",
    "PackedStringArray",
    "PackedVector2Array",
    "PackedVector3Array",
    "PackedVector4Array",
    "PackedColorArray",
    "Variant",
    // Godot's C# names, for the colours of C# files (`Colors` below too).
    "Mathf",
    "GD",
    "Key",
    "MouseButton",
    "JoyButton",
    "Error",
    "JoyAxis",
    "MouseButtonMask",
    "Side",
    "Corner",
    "HorizontalAlignment",
    "VerticalAlignment",
    "InlineAlignment",
    "EulerOrder",
    "KeyModifierMask",
    "PropertyHint",
    "PropertyUsageFlags",
    "MethodFlags",
    "Colors",
    "float",
    "int",
    "bool",
    "void",
];
pub fn is_type(n: &str) -> bool {
    BUILTIN_TYPES.contains(&n) || classes().contains(n)
}
