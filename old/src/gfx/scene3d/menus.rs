//! What Model's and Level's menus offer: one object menu, one mesh menu and one Add list. The ☰, the outliner and a
//! right click in the view all draw these, so their rows and order are the same everywhere. A row is a `Cmd`, with its
//! name and keys in `COMMANDS` and what it does in `exec`.
use super::model_keys::{Cmd, Entry, MenuKind, entries, info};
use super::*;
use crate::theme;
use crate::ui::menu;

/// The rows of a menu, with a line between the groups.
pub(super) fn groups(kind: MenuKind) -> Vec<Vec<Entry>> {
    let row = |name, cmd| (name, None, cmd);
    let list = |name, kind| (name, None, Cmd::Menu(kind));
    let own = match kind {
        MenuKind::Object => {
            return vec![
                vec![row("Edit mesh", Cmd::ToggleEdit), row("Move freely", Cmd::MoveFreely)],
                vec![
                    row("Duplicate", Cmd::Duplicate),
                    row("Duplicate and move", Cmd::DuplicateMove),
                    row("Duplicate linked", Cmd::DuplicateLinked),
                    row("Rename", Cmd::Rename),
                    row("Delete", Cmd::DeleteNow),
                ],
                vec![
                    list("Shading", MenuKind::Shade),
                    list("Apply", MenuKind::Apply),
                    list("Set origin", MenuKind::Origin),
                    list("Snap", MenuKind::Snap),
                    list("Mirror", MenuKind::Mirror),
                    list("Parent", MenuKind::Parent),
                    list("Combine", MenuKind::Combine),
                ],
                vec![row("Subtract (carve)", Cmd::Subtract), row("Hollow", Cmd::Hollow)],
                vec![row("Modifiers…", Cmd::Modifiers), row("Move to collection…", Cmd::ToCollection)],
                vec![row("Hide", Cmd::Hide), row("Isolate", Cmd::LocalView)],
            ];
        }
        MenuKind::Select => {
            return vec![
                vec![row("All", Cmd::SelectAll), row("None", Cmd::SelectNone), row("Invert", Cmd::Invert)],
                vec![row("Grow", Cmd::Grow), row("Shrink", Cmd::Shrink), row("Linked", Cmd::Linked), row("Children", Cmd::Children)],
                vec![list("More ways to select", MenuKind::SelectTools)],
            ];
        }
        MenuKind::VertexMenu => vec![
            row("Make edge / face", Cmd::Fill),
            row("Connect vertex path", Cmd::Connect),
            row("Bevel vertices", Cmd::VertexBevel),
            row("Slide", Cmd::EdgeSlide),
            row("Rip", Cmd::Rip),
            row("Rip and fill", Cmd::RipFill),
            row("Shrink / fatten", Cmd::ShrinkFatten),
        ],
        MenuKind::EdgeMenu => vec![
            row("Extrude", Cmd::Extrude),
            row("Bevel", Cmd::Bevel),
            row("Make edge / face", Cmd::Fill),
            row("Bridge edge loops", Cmd::Bridge),
            row("Loop cut and slide", Cmd::LoopCut),
            row("Edge slide", Cmd::EdgeSlide),
            row("Rip", Cmd::Rip),
            row("Subdivide", Cmd::Subdivide),
            list("Edge marks", MenuKind::Marks),
        ],
        MenuKind::FaceMenu => vec![
            row("Extrude", Cmd::Extrude),
            row("Extrude individually", Cmd::ExtrudeIndividual),
            row("Extrude along normals", Cmd::Plus(meshplus::Plus::AlongNormals)),
            row("Inset", Cmd::Inset),
            row("Shrink / fatten", Cmd::ShrinkFatten),
            row("Subdivide", Cmd::Subdivide),
        ],
        _ => return vec![entries(kind).1],
    };
    vec![
        own,
        vec![
            list("Merge", MenuKind::Merge),
            list("Separate", MenuKind::Separate),
            list("Normals", MenuKind::Normals),
            list("Shape tools", MenuKind::MeshTools),
        ],
        vec![
            row("Move freely", Cmd::MoveFreely),
            row("Duplicate", Cmd::Duplicate),
            row("Duplicate and move", Cmd::DuplicateMove),
            row("Delete", Cmd::DeleteNow),
            list("Delete or dissolve", MenuKind::Delete),
        ],
        vec![row("Back to objects", Cmd::ToggleEdit)],
    ]
}

/// The mesh menu for what is being picked.
pub(super) fn mesh_menu(mode: Mode) -> MenuKind {
    match mode {
        Mode::Object => MenuKind::Object,
        Mode::Vertex => MenuKind::VertexMenu,
        Mode::Edge => MenuKind::EdgeMenu,
        Mode::Face => MenuKind::FaceMenu,
    }
}

/// Whether the tab has what `cmd` works with. Level has no 3D cursor and no operations that follow the pointer from a
/// key or are adjusted afterwards; carving with brushes is Level's.
pub(super) fn fits(kind: Kind, cmd: Cmd) -> bool {
    match kind {
        Kind::Model => !matches!(cmd, Cmd::Subtract | Cmd::Hollow),
        Kind::Level => !matches!(
            cmd,
            Cmd::Plus(_)
                | Cmd::OriginToCursor
                | Cmd::SelectionToCursor
                | Cmd::CursorToSelected
                | Cmd::CursorToOrigin
                | Cmd::CursorToGrid
                | Cmd::CursorToActive
                | Cmd::MergeCursor
                | Cmd::MergeFirst
                | Cmd::MergeLast
                | Cmd::Rip
                | Cmd::RipFill
                | Cmd::VertexBevel
                | Cmd::EdgeSlide
                | Cmd::ShrinkFatten
                | Cmd::ToCollection
        ),
    }
}

/// The tool of Level's column that does `cmd`.
pub(super) fn tool_of(cmd: Cmd) -> Option<Tool> {
    Some(match cmd {
        Cmd::Extrude => Tool::Extrude,
        Cmd::Inset => Tool::Inset,
        Cmd::Bevel => Tool::Bevel,
        Cmd::LoopCut => Tool::LoopCut,
        Cmd::Knife => Tool::Knife,
        _ => return None,
    })
}

/// The keys `cmd` has in Level, as in its key list. Model's are in `COMMANDS`.
pub(super) fn level_keys(cmd: Cmd) -> &'static str {
    match cmd {
        Cmd::ToggleEdit => "Tab",
        Cmd::MoveFreely => "G",
        Cmd::Duplicate => "Ctrl D",
        Cmd::DuplicateMove => "Shift D",
        Cmd::Rename => "F2",
        Cmd::DeleteNow => "X",
        Cmd::Join => "Ctrl J",
        Cmd::ParentActive => "Ctrl Alt P",
        Cmd::ClearParent => "Alt P",
        Cmd::Hollow => "Ctrl Shift H",
        Cmd::Hide => "H",
        Cmd::LocalView => "/",
        Cmd::Extrude => "Shift E",
        Cmd::Inset => "I",
        Cmd::Bevel => "Shift B",
        Cmd::LoopCut => "K",
        Cmd::SelectAll => "A",
        Cmd::SelectNone => "Alt A",
        Cmd::Invert => "Ctrl I",
        Cmd::Linked => "L",
        Cmd::Grow => "=",
        _ => "",
    }
}

/// What a row does, where its name does not say enough.
fn tip(cmd: Cmd) -> &'static str {
    use ops::Anchor;
    match cmd {
        Cmd::DuplicateLinked => "The copy shares the shape: editing one changes both",
        Cmd::MakeSingleUser => "A linked duplicate gets a shape of its own",
        Cmd::Join => "Make the selected meshes one object",
        Cmd::ParentActive => "The last clicked becomes the parent of the others",
        Cmd::ShadeSmooth => "Normals averaged across faces less than 60 degrees apart (hard edges stay hard)",
        Cmd::ShadeFlat => "Hard faceted look",
        Cmd::ApplyScale => "Bake the scale into the mesh: scale becomes 1",
        Cmd::ApplyModifiers => "Bake the modifiers shown in the view into the mesh",
        Cmd::Modifiers => "Mirror, Subdivision Surface, Solidify, Bevel, Array, Decimate and more, in their panel",
        Cmd::Union => "Fuses them into one shell, removing what ends up inside. The last clicked acts on the others, then gets hidden",
        Cmd::Intersect => "Keeps only where they overlap. The last clicked acts on the others, then gets hidden",
        Cmd::Subtract => "Carves the last clicked brush out of the others, then hides it",
        Cmd::Hollow => "Turns a solid brush into a room with walls (thickness in the Clip options)",
        Cmd::OriginToGeometry => "The middle of the shape. The shape itself does not move",
        Cmd::Anchor(Anchor::Bottom) => "Stands on the floor: handy for props, doors and characters",
        Cmd::Anchor(Anchor::Top) => "For things that hang",
        Cmd::Anchor(Anchor::Corner) => "Lines up cleanly on the grid",
        Cmd::Anchor(Anchor::Selection) => "The middle of the points, edges or faces picked in edit mode: put a hinge on an edge",
        Cmd::Anchor(Anchor::World) => "The middle of the scene",
        Cmd::GeometryToOrigin => "The origin stays and the shape comes to it",
        Cmd::ExtrudeIndividual => "Pull each selected face out along its own normal",
        Cmd::Fill => "Make a face through the selected vertices or edges",
        Cmd::Bridge => "Join two edge loops with faces. Alt+click selects a loop, Shift+Alt+click adds another",
        Cmd::MergeCenter => "All selected vertices become one, in their middle",
        Cmd::MergeCollapse => "Each connected group of selected vertices becomes one",
        Cmd::MergeDistance => "Weld vertices that sit on top of each other (the Merge tool sets the distance)",
        Cmd::Dissolve => "Remove the selection but keep the surface: faces merge instead of leaving a hole",
        Cmd::DeleteNow => "In a mesh this leaves a hole. Dissolve keeps the surface",
        Cmd::SmoothVerts => "Relax the selected vertices toward their neighbours",
        Cmd::Triangulate => "Selected faces, or the whole mesh when none are selected",
        Cmd::TrisToQuads => "Merge neighbouring triangles that lie nearly flat",
        Cmd::RecalcOutside => "Make every face point outward. Use when parts look inside out",
        Cmd::SelectHoles => "The edges that border only one face",
        Cmd::Grow => "Adds the elements around the selection",
        Cmd::Linked => "Everything connected to the selection",
        _ => "",
    }
}

/// What a row of the Add list makes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Add {
    Shape(&'static str),
    /// A light, the spawn or a marker (`ops::add_entity`).
    Entity(&'static str),
    /// Picks the tool that places it.
    Tool(Tool),
    Curve(&'static str),
    Wires,
    Text,
    Lattice,
    Vertex,
    Character,
    Instance(u32),
    Sprite,
    /// A clip of a Rig asset, by their places in `rigasset::list`.
    Rig(usize, usize),
    /// Stands in for the clips while there is no Rig asset, to say how to make one.
    NoRig,
    /// A picture to trace; the name its file choice comes back under (`references_ui`).
    Reference(&'static str),
}

pub(super) struct AddRow {
    /// The heading it stands under.
    pub group: &'static str,
    pub icon: &'static str,
    pub name: String,
    pub what: Add,
}

/// Everything that can be added, in the order of the list. Pure, but for the names of the user's Rig assets.
pub(super) fn add_list(kind: Kind, scene: &BuildScene, rigs: &[crate::rigasset::Asset]) -> Vec<AddRow> {
    let mut out: Vec<AddRow> = vec![];
    let mut add = |group, icon, name: &str, what| out.push(AddRow { group, icon, name: name.to_string(), what });
    let level = kind == Kind::Level;
    if level {
        add("Build", "cube", "Block brush  B", Add::Tool(Tool::Block));
        add("Build", "room", "Room brush  N", Add::Tool(Tool::Room));
        add("Build", "fog", "Fog wall  Shift F", Add::Tool(Tool::Fog));
    }
    let shapes = |of: &'static str| emesh::PRIMS.iter().filter(move |p| p.group == of);
    for p in shapes("") {
        add("Shapes", "cube", p.short, Add::Shape(p.key));
    }
    for (key, name) in [("omni", "Light"), ("spot", "Spot light"), ("dir", "Sun"), ("area", "Area light")] {
        add("Lights and cameras", "light", name, Add::Entity(key));
    }
    add("Lights and cameras", "camera", if level { "Camera  Shift K" } else { "Camera" }, Add::Tool(Tool::Camera));
    if level {
        add("Sprites", "image", "Sprite from image…", Add::Sprite);
        if rigs.is_empty() {
            add("Sprites", "bone", "Rig sprite", Add::NoRig);
        }
        for (a, rig) in rigs.iter().enumerate() {
            for (c, clip) in rig.clips.iter().enumerate() {
                add("Sprites", "bone", &format!("{}: {}", rig.name, clip.name), Add::Rig(a, c));
            }
        }
    } else {
        for (key, name) in curves::PRESETS {
            add("Curves and points", "curve", name, Add::Curve(key));
        }
        add("Curves and points", "curve", "Curve from the selected loose edges", Add::Wires);
        add("Curves and points", "vertex", "Single vertex", Add::Vertex);
        add("Curves and points", "text", "3D text", Add::Text);
    }
    add("Helpers", "spawn", "Player spawn", Add::Entity("spawn"));
    add("Helpers", "axes", "Marker", Add::Entity("empty"));
    if !level {
        add("Helpers", "bone", "Bone", Add::Tool(Tool::Bone));
        add("Helpers", "grid", "Lattice", Add::Lattice);
    }
    for (key, name) in [("ref_0", "Reference image, front…"), ("ref_1", "Reference image, side…"), ("ref_2", "Reference image, top…")]
    {
        add("Helpers", "image", name, Add::Reference(key));
    }
    if !level {
        for c in &scene.collections {
            add("Collections", "group", &c.name, Add::Instance(c.id));
        }
        add("Character parts", "user", "Low-poly character", Add::Character);
    }
    for p in shapes("character") {
        add("Character parts", "user", p.short, Add::Shape(p.key));
    }
    for p in shapes("foliage") {
        add("Foliage", "scatter", p.short, Add::Shape(p.key));
    }
    out
}

const NO_RIG: &str = "No Rig assets yet. In Rig, Export > Kiln asset saves one (every clip, ready to place here)";

fn add_tip(what: Add) -> &'static str {
    match what {
        Add::Tool(Tool::Block) => "Drag on the grid or a surface to draw a box",
        Add::Tool(Tool::Room) => "Drag to draw a room (floor, walls, open top)",
        Add::Tool(Tool::Camera) => "Click in the view to place it",
        Add::Tool(Tool::Bone) => "Drag in the view to draw a bone chain",
        Add::Vertex => "One point at the 3D cursor. Extrude it (Shift+E) to draw edges",
        Add::Lattice => "A cage that bends a mesh. With a mesh selected it is fitted round it and wired up",
        Add::Character => {
            "Half a cube with a Mirror modifier (clipping on), a fine grid and Extrude ready: model one side, the other \
             follows. Add Subdivision Surface in the Modifiers tab for a smoother look"
        }
        Add::Sprite => "A flat picture standing in the level: signs, grass cards, posters",
        Add::Rig(..) => "A Rig 2D character or prop playing one of its clips: moving trees, flags, NPCs",
        Add::NoRig => NO_RIG,
        Add::Reference(_) => "An image behind your model to trace, never exported",
        _ => "",
    }
}

impl BuildTab {
    /// The rows of `kind` that this tab has. Gives back the one that was clicked; run it with `exec`.
    pub(super) fn menu_rows(&self, ui: &mut egui::Ui, scene: &BuildScene, kind: MenuKind) -> Option<Cmd> {
        if kind == MenuKind::Object && self.sel.objs.is_empty() {
            ui.label(egui::RichText::new("Select an object first").color(theme::TEXT_MUTED));
        }
        let mut asked = None;
        let fitting = groups(kind).into_iter().map(|g| g.into_iter().filter(|e| fits(self.kind, e.2)).collect::<Vec<_>>());
        for (i, group) in fitting.filter(|g| !g.is_empty()).enumerate() {
            if i > 0 {
                ui.separator();
            }
            for entry in group {
                asked = self.menu_row(ui, scene, entry).or(asked);
            }
        }
        if matches!(kind, MenuKind::Object | MenuKind::VertexMenu | MenuKind::EdgeMenu | MenuKind::FaceMenu) {
            ui.separator();
            if menu::item(ui, "search", "Search…  F3").clicked() {
                crate::modules::request_search();
                ui.close();
            }
        }
        asked
    }

    fn menu_row(&self, ui: &mut egui::Ui, scene: &BuildScene, (name, _, cmd): Entry) -> Option<Cmd> {
        if let Cmd::Menu(kind) = cmd {
            let all: Vec<Entry> = groups(kind).concat().into_iter().filter(|e| fits(self.kind, e.2)).collect();
            return match all[..] {
                [] => None,
                // A list of one is that row, under its full name.
                [(short, key, only)] => self.menu_row(ui, scene, (info(only).map_or(short, |i| i.1), key, only)),
                _ => menu::sub(ui, theme::action_icon(name), name, |ui| self.menu_rows(ui, scene, kind)).inner.flatten(),
            };
        }
        let known = info(cmd);
        let off = known.and_then(|i| self.missing(scene, i.3));
        let keys = match self.kind {
            Kind::Model => known.map_or("", |i| i.2),
            Kind::Level => level_keys(cmd),
        };
        let name = if cmd == Cmd::LocalView && self.iso.is_some() { "Exit isolate" } else { name };
        let row = menu::item_if(ui, off.is_none(), theme::action_icon(name), &format!("{name}  {keys}"));
        let row = row.on_disabled_hover_text(off.unwrap_or(""));
        let tip = tip(cmd);
        let row = if tip.is_empty() { row } else { row.on_hover_text(tip) };
        row.clicked().then(|| {
            ui.close();
            cmd
        })
    }

    /// `menu_rows` that also runs what was clicked.
    pub(super) fn kind_rows(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx, kind: MenuKind) {
        if let Some(cmd) = self.menu_rows(ui, scene, kind) {
            self.exec(cmd, scene, cx, &ui.ctx().clone());
        }
    }

    /// Select, and the menu of the picked objects or of the mesh being edited: the ☰'s part that Model and Level share.
    pub(super) fn picked_menus(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        self.select_sub(ui, scene, cx);
        let (icon, name) = if self.editing() { ("mesh", "Mesh") } else { ("obj", "Object") };
        let asked = menu::sub(ui, icon, name, |ui| self.menu_rows(ui, scene, mesh_menu(self.sel.mode))).inner.flatten();
        if let Some(cmd) = asked {
            self.exec_outside(cmd, scene, cx, &ui.ctx().clone());
        }
    }

    fn select_sub(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        menu::sub(ui, "select", "Select", |ui| self.kind_rows(ui, scene, cx, MenuKind::Select));
    }

    /// A right click in the view. In a mesh it has Select too, which the ☰ has beside its Mesh menu.
    pub(super) fn view_rows(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        if self.editing() {
            self.select_sub(ui, scene, cx);
            ui.separator();
        }
        self.kind_rows(ui, scene, cx, mesh_menu(self.sel.mode));
    }

    /// The Add list: a search field over the groups. True once something was picked.
    pub(super) fn add_rows(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) -> bool {
        // Read from disk, so only when the list opens.
        let id = ui.scope_id().with("rigs");
        let (rigs, _) = menu::kept(ui, id, || std::sync::Arc::new(if self.kind == Kind::Level { crate::rigasset::list() } else { vec![] }));
        menu::keep(ui, id, rigs.clone());
        let list = add_list(self.kind, scene, &rigs);
        let names: Vec<&str> = list.iter().map(|r| r.name.as_str()).collect();
        let mut under = "";
        let found = menu::find(ui, "Find something to add", "", &names, |ui, i| {
            let row = &list[i];
            if row.group != under {
                under = row.group;
                theme::section(ui, under);
            }
            let shown = menu::item(ui, row.icon, &row.name);
            match (add_tip(row.what), clip_of(&rigs, row.what)) {
                (tip, Some((_, clip))) => {
                    let ends = if clip.looping { ", loops" } else { "" };
                    let clip = crate::util::text::pl(format!("{} frame(s) at {:.0} fps{ends}", clip.frames, clip.fps));
                    shown.on_hover_text(format!("{clip}\n{tip}"))
                }
                ("", None) => shown,
                (tip, None) => shown.on_hover_text(tip),
            }
        });
        let Some(menu::Found::Row(i)) = found else { return false };
        self.add(scene, cx, list[i].what, &rigs);
        ui.close();
        true
    }

    fn add(&mut self, scene: &mut BuildScene, cx: &mut TabCtx, what: Add, rigs: &[crate::rigasset::Asset]) {
        let at = self.add_place();
        match what {
            Add::Shape(key) => {
                self.set_tool(Tool::Select);
                if ops::add_primitive(scene, &mut self.sel, cx.shared, key, &at, self.active_mat).is_some() {
                    self.as_model_primitive(scene, key);
                }
            }
            Add::Entity(key) => {
                self.set_tool(Tool::Select);
                ops::add_entity(scene, &mut self.sel, key, &at);
                self.commit(scene, "add entity");
            }
            Add::Tool(tool) => self.set_tool(tool),
            Add::Curve(key) => self.add_curve(scene, key),
            Add::Wires => self.curve_from_wires(scene),
            Add::Text => self.add_text(scene, cx),
            Add::Lattice => self.add_lattice(scene),
            Add::Vertex => self.single_vertex(scene),
            Add::Character => self.new_character(scene),
            Add::Instance(collection) => self.add_instance(scene, collection),
            Add::Sprite => pick_picture("sprite_img"),
            Add::Reference(key) => pick_picture(key),
            Add::NoRig => crate::modules::notify_brief(NO_RIG),
            Add::Rig(..) => {
                if let Some((rig, clip)) = clip_of(rigs, what) {
                    self.add_rig_sprite(scene, cx, rig, clip, &at);
                }
            }
        }
    }

    /// Where new things go: at the 3D cursor, or in the middle of Level's view.
    fn add_place(&self) -> ops::Place {
        match self.kind {
            Kind::Model => {
                let at = self.mk.cursor;
                ops::Place { x: at.x, y: at.y, z: at.z, rot_y: 0.0, snap: false }
            }
            Kind::Level => self.place(self.view_center(), 0.0),
        }
    }
}

fn clip_of(rigs: &[crate::rigasset::Asset], what: Add) -> Option<(&crate::rigasset::Asset, &crate::rigasset::Clip)> {
    let Add::Rig(asset, clip) = what else { return None };
    let rig = rigs.get(asset)?;
    Some((rig, rig.clips.get(clip)?))
}

fn pick_picture(key: &'static str) {
    crate::ui::files::pick(key, || crate::ui::files::Dialog::new().add_filter("Images", &crate::imgfmt::EXTS));
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/menus/tests.rs"]
mod tests;
