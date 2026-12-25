//! Where each property stands in the inspector: sections by what they are for (Transform, Look, Physics...), not by the
//! engine's classes. Every property has one home, so none is shown twice and none moves when its value changes.
use super::kinds;
use super::types::PropItem;

/// The sections, in the order they are drawn.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Purpose {
    Pinned,
    Transform,
    Layout,
    /// What the node itself is: a lamp, a button, a camera.
    Own,
    Look,
    Physics,
    Interaction,
    Baking,
    Script,
    /// What only a few games touch.
    Advanced,
}
use Purpose::{Advanced, Baking, Interaction, Layout, Look, Own, Physics, Script, Transform};

impl Purpose {
    /// Whether it starts open.
    pub fn open(self) -> bool {
        !matches!(self, Interaction | Baking | Advanced)
    }
    fn title(self, class: &str) -> String {
        match self {
            Purpose::Pinned => "Pinned".into(),
            Transform => "Transform".into(),
            Layout => "Layout".into(),
            Own => kinds::label(class),
            Look => "Look".into(),
            Physics => "Physics".into(),
            Interaction => "Interaction".into(),
            Script => "Script".into(),
            Baking => "Light baking".into(),
            Advanced => "Advanced".into(),
        }
    }
    /// Its icon in the theme; the node's own section shows the picture of its kind.
    pub fn icon(self) -> &'static str {
        match self {
            Purpose::Pinned => "pin",
            Transform => "axes",
            Layout => "fit",
            Own => "sliders",
            Look => "opacity",
            Physics => "physics",
            Interaction => "hand",
            Script => "script",
            Baking => "light",
            Advanced => "gear",
        }
    }
}

/// Which section takes the properties a class gives its nodes: the first line whose class and start of the name fit.
/// A class that is not listed gives the node's own section (physics bodies and areas: Physics).
const HOMES: &[(&str, &str, Purpose)] = &[
    ("Node", "", Advanced),
    ("Node3D", "rotation_edit_mode", Advanced),
    ("Node3D", "rotation_order", Advanced),
    ("Node3D", "top_level", Advanced),
    ("Node3D", "vis", Advanced),
    ("Node3D", "", Transform),
    ("Node2D", "", Transform),
    ("CanvasItem", "", Look),
    ("GeometryInstance3D", "gi_", Baking),
    ("Light3D", "light_bake_mode", Baking),
    ("Control", "theme", Look),
    ("Control", "focus", Interaction),
    ("Control", "mouse", Interaction),
    ("Control", "tooltip", Interaction),
    ("Control", "accessibility", Interaction),
    ("Control", "shortcut", Interaction),
    ("Control", "localize", Advanced),
    ("Control", "", Layout),
    ("Resource", "", Advanced),
];

/// The properties used every day, first in their section in this order, with a plain name where the engine's is not
/// (empty: the engine's name reads well).
const EVERYDAY: &[(&str, &str)] = &[
    ("position", ""),
    ("rotation", ""),
    ("scale", ""),
    ("size", ""),
    ("custom_minimum_size", "Least size"),
    ("text", ""),
    ("placeholder_text", "Hint"),
    ("icon", ""),
    ("disabled", ""),
    ("toggle_mode", "Stays pressed"),
    ("button_pressed", "Pressed"),
    ("flat", ""),
    ("horizontal_alignment", "Align"),
    ("vertical_alignment", "Align up or down"),
    ("mesh", ""),
    ("skin", ""),
    ("cast_shadow", "Cast shadows"),
    ("visibility_range_end", "Visible to"),
    ("lod_bias", "Far detail"),
    ("light_color", "Colour"),
    ("light_energy", "Brightness"),
    ("omni_range", "Range"),
    ("spot_range", "Range"),
    ("spot_angle", "Cone angle"),
    ("shadow_enabled", "Cast shadows"),
    ("projection", ""),
    ("fov", "Field of view"),
    ("current", ""),
    ("near", "See from"),
    ("far", "See to"),
    ("enabled", ""),
    ("zoom", ""),
    ("texture", "Picture"),
    ("hframes", "Frames across"),
    ("vframes", "Frames down"),
    ("frame", ""),
    ("flip_h", "Flip sideways"),
    ("flip_v", "Flip upside down"),
    ("stream", "Sound"),
    ("volume_db", "Volume"),
    ("pitch_scale", "Pitch"),
    ("autoplay", "Play at the start"),
    ("wait_time", "Wait"),
    ("one_shot", "Only once"),
    ("autostart", "Start by itself"),
    ("emitting", ""),
    ("amount", ""),
    ("lifetime", ""),
    ("shape", ""),
    ("mass", ""),
    ("gravity_scale", "Gravity"),
    ("collision_layer", "Is on layers"),
    ("collision_mask", "Meets layers"),
    ("modulate", "Tint"),
    ("self_modulate", "Own tint"),
    ("z_index", "Depth order"),
    ("mouse_filter", "Mouse"),
    ("tooltip_text", "Tooltip"),
];

/// The classes whose own rows are rare: what is not used every day goes under More.
const BASES: &[&str] = &["CanvasItem", "VisualInstance3D", "GeometryInstance3D"];
pub const MORE: &str = "More";
const EXTRA_DATA: &str = "Extra data";

/// Groups with a plainer name than the engine's.
const GROUP_NAMES: &[(&str, &str)] = &[
    ("Process", "Running"),
    ("Thread Group", "Threads"),
    ("Physics Interpolation", "Smooth movement"),
    ("Auto Translate", "Translation"),
    ("Editor Description", "Note"),
    ("Visibility Range", "Seen from afar"),
    // A light's section already says what these are about.
    ("Light", MORE),
    ("Omni", MORE),
    ("Spot", MORE),
    ("Directional", MORE),
];

pub struct Row<'a> {
    pub item: &'a PropItem,
    pub label: String,
}

pub struct Group<'a> {
    /// Empty for the rows that stand straight under the section.
    pub name: String,
    pub rows: Vec<Row<'a>>,
}

pub struct Section<'a> {
    pub purpose: Purpose,
    pub title: String,
    pub groups: Vec<Group<'a>>,
}

impl Section<'_> {
    pub fn changed(&self) -> usize {
        self.groups.iter().map(Group::changed).sum()
    }
}

impl Group<'_> {
    pub fn changed(&self) -> usize {
        self.rows.iter().filter(|row| row.item.r).count()
    }
}

/// What to show of the properties.
#[derive(Default)]
pub struct Shown<'q> {
    /// Lower case; matches the shown name and the engine's.
    pub find: &'q str,
    pub changed_only: bool,
    pub pins: &'q [String],
    /// Properties that something else in the panel shows (the picture row, the Visible box). A search finds them anyway.
    pub elsewhere: &'q [&'q str],
}

impl Shown<'_> {
    /// Whether only some rows are asked for.
    pub fn filters(&self) -> bool {
        !self.find.is_empty() || self.changed_only
    }
    fn takes(&self, item: &PropItem, label: &str) -> bool {
        let named = self.find.is_empty()
            || label.to_lowercase().contains(self.find)
            || item.n.to_lowercase().replace('_', " ").contains(&self.find.replace('_', " "));
        named && (!self.changed_only || item.listed())
    }
}

/// An engine name in words: "light_energy" reads "Light energy".
pub fn friendly(name: &str) -> String {
    let words: Vec<String> = name
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| match w.to_ascii_lowercase().as_str() {
            "db" => "dB".to_string(),
            "id" | "fps" | "uv" | "uv2" | "hdr" | "url" | "lod" | "aabb" | "gi" | "ssao" | "ssr" | "ssil" | "sdfgi" | "fov" | "msaa"
            | "fxaa" | "taa" | "dof" | "ui" | "h" | "v" | "2d" | "3d" => w.to_ascii_uppercase(),
            _ => w.to_string(),
        })
        .collect();
    capital(&words.join(" "))
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default()
}

/// The name a row shows: the part after the last "/", without its group's prefix ("offset_transform_enabled" in Offset
/// Transform reads "Enabled").
pub fn shown_name(prefix: &str, name: &str) -> String {
    let tail = name.rsplit('/').next().unwrap_or(name);
    if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) && name.contains("surface") {
        return format!("Surface {tail}");
    }
    friendly(tail.strip_prefix(prefix).filter(|rest| !rest.is_empty()).unwrap_or(tail))
}

/// The engine's group name in Kiln's words: a plain one, or sentence case.
fn plain_group(group: &str) -> String {
    if let Some((_, plain)) = GROUP_NAMES.iter().find(|(engine, _)| *engine == group) {
        return (*plain).to_string();
    }
    let words = friendly(group);
    let mut out: Vec<String> = vec![];
    for (i, word) in words.split(' ').enumerate() {
        let shout = word.chars().filter(|c| c.is_uppercase()).count() > 1;
        out.push(if i == 0 || shout { word.to_string() } else { word.to_lowercase() });
    }
    out.join(" ")
}

/// The group a name with a path belongs to: "theme_override_colors/font_color" is in "Theme colours".
fn path_group(name: &str) -> Option<String> {
    let (head, _) = name.rsplit_once('/')?;
    Some(match head.strip_prefix("theme_override_") {
        Some(kind) => format!("Theme {}", kind.replace('_', " ").replace("color", "colour")),
        None => capital(&head.replace(['_', '/'], " ")),
    })
}

fn is_word(text: &str) -> bool {
    text.chars().any(char::is_alphanumeric)
}

fn home(class: &str, name: &str) -> Purpose {
    if name.starts_with("metadata/") {
        return Advanced;
    }
    if let Some((_, _, purpose)) = HOMES.iter().find(|(c, start, _)| *c == class && name.starts_with(start)) {
        return *purpose;
    }
    if kinds::is_a(class, "CollisionObject3D") || kinds::is_a(class, "CollisionObject2D") {
        return Physics;
    }
    // A class the engine does not know is one of the game's scripts.
    if class.is_empty() || kinds::class_exists(class) { Own } else { Script }
}

/// `props` as the engine lists them (heads of classes and groups between them), sorted into sections. `class` names the
/// node's own section.
pub fn sections<'a>(props: &'a [PropItem], class: &str, shown: &Shown) -> Vec<Section<'a>> {
    let mut out: Vec<Section<'a>> = vec![];
    // The class, then the group and what its names start with, that the rows below a head belong to.
    let mut from = String::new();
    let (mut group, mut prefix) = (String::new(), String::new());
    // The node's own script by its file: the engine may list the scripts it builds on before it.
    let file = props.iter().find(|p| p.n == "script").map_or("", |p| p.rp.as_str());
    let mut main_script: Option<String> =
        props.iter().find(|p| !p.cat.is_empty() && !file.is_empty() && p.hs == file).map(|p| p.cat.trim().to_string());
    for item in props {
        if !item.cat.is_empty() {
            from = if is_word(&item.cat) { item.cat.trim().to_string() } else { String::new() };
            group.clear();
            prefix.clear();
            continue;
        }
        if !item.group.is_empty() {
            group = if is_word(&item.group) { item.group.clone() } else { String::new() };
            prefix = item.hs.clone();
            continue;
        }
        if item.n.is_empty() && item.t == 0 {
            group.clear();
            prefix.clear();
            continue;
        }
        if item.n == "script" || (!shown.filters() && shown.elsewhere.contains(&item.n.as_str())) {
            continue;
        }
        let mut purpose = home(&from, &item.n);
        let everyday = if purpose == Script { None } else { EVERYDAY.iter().find(|(name, _)| *name == item.n) };
        let label = match everyday {
            Some((_, plain)) if !plain.is_empty() => (*plain).to_string(),
            _ => shown_name(&prefix, &item.n),
        };
        if shown.filters() && !shown.takes(item, &label) {
            continue;
        }
        let mut name = if item.n.starts_with("metadata/") {
            EXTRA_DATA.to_string()
        } else if purpose == Script {
            // The script's own rows stand first; another script it builds on, or a heading of its own, is a group.
            let main = main_script.get_or_insert_with(|| from.clone());
            match (group.is_empty(), *main == from) {
                (false, _) => friendly(&group),
                (true, true) => String::new(),
                (true, false) => from.clone(),
            }
        } else if everyday.is_some() || purpose == Baking || (purpose == Advanced && from != "Node") {
            String::new()
        } else if let Some(path) = path_group(&item.n) {
            path
        } else if !group.is_empty() {
            plain_group(&group)
        } else if BASES.contains(&from.as_str()) {
            MORE.to_string()
        } else {
            String::new()
        };
        if !shown.filters() && shown.pins.contains(&item.n) {
            purpose = Purpose::Pinned;
            name.clear();
        }
        let at = out.iter().position(|s| s.purpose == purpose).unwrap_or_else(|| {
            out.push(Section { purpose, title: purpose.title(class), groups: vec![] });
            out.len() - 1
        });
        let section = &mut out[at];
        // A group named as its section would only repeat it.
        if name == section.title {
            name.clear();
        }
        let row = Row { item, label };
        match section.groups.iter_mut().find(|g| g.name == name) {
            Some(known) => known.rows.push(row),
            None => section.groups.push(Group { name, rows: vec![row] }),
        }
    }
    let place = |row: &Row| EVERYDAY.iter().position(|(name, _)| *name == row.item.n).unwrap_or(EVERYDAY.len());
    for section in &mut out {
        // Both sorts keep the engine's order for the rest.
        section.groups.sort_by_key(|g| (!g.name.is_empty(), g.name == MORE));
        for group in section.groups.iter_mut().filter(|_| section.purpose != Script) {
            group.rows.sort_by_key(place);
        }
    }
    out.sort_by_key(|s| s.purpose);
    out
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/sections/tests.rs"]
mod tests;
