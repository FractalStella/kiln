//! The tools for the selected node, in the middle of the row above the scene (UI plan 4.15). They start at the same
//! place whatever is selected, and take only the room the fixed tools leave, so nothing else in the row moves. A tool
//! that cannot be used now is greyed with the reason. What their menus hold is in pick_menus.rs, the engine's side in
//! godot/host/seltools.gd.
use super::kinds::{self, is_a};
use super::poly_edit::PointTool;
use super::tile_ed::{self, TileTool};
use super::*;
use crate::theme::{End, size};
use crate::ui::menu;
use eframe::egui::{Rect, RichText, vec2};

/// The room the fixed tools leave at least: the kind's mark and the tools as icons, or one menu.
pub(super) const LEAST_ROOM: f32 = 150.0;
/// The same where the row itself is at its last fold: the mark and the one menu.
pub(super) const LEAST_ROOM_SMALL: f32 = 2.0 * size::INSET + size::ICON + 2.0 * size::GAP_M + size::ICON_BUTTON + size::GAP_L;
/// How far the tools fold: with labels, as icons, as one menu.
const FOLDS: usize = 3;
/// The mark of the kind, drawn a little smaller than in the scene tree's own size.
const MARK: f32 = 0.85;
const OUTLINE_BY: f32 = 0.05;

/// The tools of a grid map: those of a tile layer that it has too.
const GRID_TOOLS: [TileTool; 5] = [TileTool::Paint, TileTool::Box, TileTool::Fill, TileTool::Erase, TileTool::Pick];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Tool {
    MeshCollider,
    BodyCollider,
    SpriteCollider,
    Outline,
    Walkable,
    Uv,
    Anchors,
    SizeIn,
    Wrap,
    Ratio,
    FitChildren,
    Shadow,
    TurnInto,
    Region,
    Frames,
    PlayFrames,
    ShapeKind,
    ShapeSize,
    FitShape,
    Points(PointTool),
    ClosePath,
    MirrorHandles,
    PolyUv,
    PolyBones,
    Layers,
    EditBones,
    MakeBones,
    Pose,
    PhysicalBones,
    InsertKey,
    Tile(TileTool),
    Grid(TileTool),
    Floor,
    Turn,
    Restart,
    FitArea,
    EmitFrom,
    ToProcessor,
    ToGraphics,
    LookThrough,
    Preview,
    MatchView,
    Limits,
    Reach,
    LightBake,
    NavBake,
    NavClear,
    Flip,
    Scatter,
    Bake,
    Join,
    ToMesh,
    Listen,
    Animation,
    States,
    OpenScene,
    Children,
    Changes,
}

/// What the tools remember between uses.
pub struct Pick {
    /// The node they were last shown for: a tool for its points ends with it.
    pub sel: String,
    /// A mesh's collider goes in a new static body; None lets Kiln choose.
    pub in_body: Option<bool>,
    /// How far from the edge an anchor preset puts a node, in px, and whether the node keeps its size.
    pub margin: i64,
    pub keep_size: bool,
    pub uv: Value,
    pub mirror_angle: bool,
    pub mirror_length: bool,
    pub preview: bool,
    pub scatter: i64,
    pub scatter_turn: bool,
    /// In percent.
    pub scatter_vary: f32,
}

impl Default for Pick {
    fn default() -> Self {
        Pick {
            sel: String::new(),
            in_body: None,
            margin: 0,
            keep_size: false,
            uv: Value::Null,
            mirror_angle: true,
            mirror_length: true,
            preview: true,
            scatter: 200,
            scatter_turn: true,
            scatter_vary: 20.0,
        }
    }
}

/// How a tool shows: its icon, its name, what it does.
pub(super) struct Face {
    pub icon: &'static str,
    pub name: &'static str,
    pub tip: &'static str,
}

/// Where a tool is drawn.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Named,
    Icon,
    Listed,
}

impl Tool {
    /// The tools of a kind of node, in their order. A kind without tools of its own has none.
    pub(super) fn of(class: &str) -> Vec<Tool> {
        use Tool::*;
        let any = |names: &[&str]| names.iter().any(|name| is_a(class, name));
        let points = |tools: &[PointTool]| tools.iter().copied().map(Points).collect::<Vec<_>>();
        let edit = points(&[PointTool::Move, PointTool::Add, PointTool::Remove]);
        if any(&["MeshInstance3D"]) {
            vec![MeshCollider, Outline, Walkable, Uv]
        } else if any(&["AspectRatioContainer"]) {
            vec![Anchors, SizeIn, Wrap, Ratio, FitChildren]
        } else if any(&["Control"]) {
            vec![Anchors, SizeIn, Wrap]
        } else if any(&["Sprite2D"]) {
            vec![SpriteCollider, Shadow, TurnInto, Region]
        } else if any(&["AnimatedSprite2D", "AnimatedSprite3D"]) {
            vec![Frames, PlayFrames]
        } else if any(&["CollisionShape3D"]) {
            vec![ShapeKind, FitShape]
        } else if any(&["CollisionShape2D"]) {
            vec![ShapeKind, ShapeSize, FitShape]
        } else if any(&["Polygon2D"]) {
            [edit, vec![PolyUv, PolyBones]].concat()
        } else if any(&["CollisionPolygon2D", "Line2D", "LightOccluder2D"]) {
            edit
        } else if any(&["CollisionObject3D", "CollisionObject2D"]) {
            vec![BodyCollider, Layers]
        } else if any(&["Path3D"]) {
            [edit, points(&[PointTool::Curve, PointTool::Tilt]), vec![ClosePath, MirrorHandles]].concat()
        } else if any(&["Path2D"]) {
            [edit, points(&[PointTool::Curve]), vec![ClosePath, MirrorHandles]].concat()
        } else if any(&["Skeleton3D"]) {
            vec![EditBones, Pose, PhysicalBones, InsertKey]
        } else if any(&["Skeleton2D"]) {
            vec![MakeBones, Pose]
        } else if any(&["TileMapLayer"]) {
            tile_ed::TOOLS.iter().map(|tool| Tile(tool.0)).collect()
        } else if any(&["GridMap"]) {
            GRID_TOOLS.into_iter().map(Grid).chain([Floor, Turn]).collect()
        } else if any(&["GPUParticles3D", "GPUParticles2D"]) {
            vec![Restart, FitArea, EmitFrom, ToProcessor]
        } else if any(&["CPUParticles3D", "CPUParticles2D"]) {
            vec![Restart, FitArea, EmitFrom, ToGraphics]
        } else if any(&["Camera3D"]) {
            vec![LookThrough, Preview, MatchView]
        } else if any(&["Camera2D"]) {
            vec![MatchView, Limits]
        } else if any(&["Light3D"]) {
            vec![MatchView, Reach, LightBake]
        } else if any(&["PointLight2D"]) {
            vec![Reach]
        } else if any(&["NavigationRegion3D", "NavigationRegion2D"]) {
            vec![NavBake, NavClear]
        } else if any(&["NavigationObstacle3D", "NavigationObstacle2D"]) {
            [edit, vec![Flip, NavClear]].concat()
        } else if any(&["MultiMeshInstance3D"]) {
            vec![Scatter]
        } else if any(&["LightmapGI", "VoxelGI", "OccluderInstance3D"]) {
            vec![Bake]
        } else if any(&["CSGShape3D"]) {
            vec![Join, ToMesh]
        } else if any(&["AudioStreamPlayer3D", "AudioStreamPlayer2D"]) {
            vec![Listen, Reach]
        } else if any(&["AudioStreamPlayer"]) {
            vec![Listen]
        } else if any(&["AnimationPlayer"]) {
            vec![Animation]
        } else if any(&["AnimationTree"]) {
            vec![States]
        } else {
            vec![]
        }
    }

    pub(super) fn face(self, class: &str) -> Face {
        use Tool::*;
        let flat = class.ends_with("2D");
        let face = |icon, name, tip| Face { icon, name, tip };
        match self {
            MeshCollider => face("collider", "Add collider", "Make a collision shape from this mesh"),
            BodyCollider => face("collider", "Add collider", "A collision shape as big as what is seen in this body"),
            SpriteCollider => face("collider", "Add collider", "A collision outline beside this sprite that follows its solid pixels"),
            Outline => face("dashed", "Outline", "A slightly bigger copy beside this mesh: an outline look"),
            Walkable => face("walk_area", "Walkable area", "Characters can find their way over this mesh"),
            Uv => face("uv", "UV", "See how pictures lie on the mesh, and unwrap it for baked light"),
            Anchors => face("anchor", "Anchors", "Where this node sticks to its parent and how it grows"),
            SizeIn => face("size_in", "Size in container", "How much of the container's room this node takes"),
            Wrap => face("wrap_in", "Wrap in", "Put the selection in a new container"),
            Ratio => face("ratio", "Ratio", "The shape this container keeps"),
            FitChildren => face("fit_ratio", "Fit children", "How what is inside fills the container"),
            Shadow => face("shadow_shape", "Shadow shape", "A shape beside this sprite that throws a 2D shadow"),
            TurnInto => {
                face("turn_into", "Turn into", "The same picture on a shape that can bend. A script on the sprite does not come along")
            }
            Region => face("crop", "Region", "Show only a part of the picture"),
            Frames => face("frames", "Frames", "Show the pictures of this sprite in the Frames tab"),
            PlayFrames => face("play", "Play", "Play it in the view. Click again to stop"),
            ShapeKind => face("shape_kind", "Shape", "Another kind of shape, about as big as this one"),
            ShapeSize => face("edit", "Edit size", "Drag the shape's edges in the view"),
            FitShape if flat => face("fit_shape", "Fit to picture", "As big as the pictures beside it"),
            FitShape => face("fit_shape", "Fit to mesh", "As big as the meshes beside it"),
            Points(PointTool::Move) if is_a(class, "Path2D") || is_a(class, "Path3D") => {
                face("point_move", "Move points", "Drag the points of the path")
            }
            Points(PointTool::Move) => {
                face("edit", "Edit points", "Drag points, click a line to add one, Alt+click a point to take it away")
            }
            Points(PointTool::Add) if class.ends_with("3D") => {
                face("point_add", "Add points", "Click on the floor where the next point goes")
            }
            Points(PointTool::Add) => face("point_add", "Add points", "Click where the next point goes, or on a line to split it"),
            Points(PointTool::Remove) => face("point_remove", "Remove points", "Click a point to take it away"),
            Points(PointTool::Curve) => face("curve", "Curve handles", "Drag the handles beside a point to bend the path"),
            Points(PointTool::Tilt) => face("tilt", "Tilt", "Turn a point around the path, for banked curves"),
            ClosePath => face("path_close", "Close path", "Join the last point to the first, or open it again"),
            MirrorHandles => face("mirror", "Mirror handles", "What the other handle of a point does while you drag one"),
            PolyUv => face("uv", "UV", "How the picture lies on the shape"),
            PolyBones => face("weights", "Bones", "Bend the shape with the bones of a skeleton"),
            Layers => face("hit_layers", "Layers", "What this body is, and what it looks for"),
            EditBones => face("bone", "Edit bones", "Drag the end of a bone in the view to turn it"),
            MakeBones => face("bone_add", "Make bones", "A bone for every part of a limb, from its start to its end"),
            Pose => face("pose", "Pose", "The pose of all bones together"),
            PhysicalBones => face("physics", "Make physical bones", "A body for every bone, so the figure can fall like a ragdoll"),
            InsertKey => face("key", "Insert key", "Key every bone at the playhead of the open animation"),
            Tile(tool) | Grid(tool) => {
                let (_, icon, name, tip) = tile_ed::TOOLS.into_iter().find(|entry| entry.0 == tool).unwrap_or(tile_ed::TOOLS[0]);
                face(icon, name, tip)
            }
            Floor => face("floor_level", "Floor", "The floor the tiles are placed on"),
            Turn => face("tile_turn", "Turn", "Which way a placed tile faces"),
            Restart => face("refresh", "Restart", "Play the effect again from the start"),
            FitArea => face("fit_area", "Fit visible area", "As big as where the particles are now, so they are never cut off"),
            EmitFrom if flat => face("emit", "Emit from", "Particles start at the solid pixels of a picture"),
            EmitFrom => face("emit", "Emit from", "Particles start all over a mesh"),
            ToProcessor => face("chip", "Turn into CPU", "Run on the processor, for older graphics cards and the web"),
            ToGraphics => face("chip", "Turn into GPU", "Run on the graphics card, for many more particles"),
            LookThrough => face("camera", "Look through", "See the scene through this camera; moving the view moves the camera"),
            Preview => face("corner_view", "Preview", "Show what a selected camera sees in a corner of the view"),
            MatchView if is_a(class, "Light3D") => face("match_view", "Aim from the view", "Put the light where you look from"),
            MatchView => face("match_view", "Match the view", "Put the camera where you look from"),
            Limits => face("limits", "Limits", "The edges this camera never goes past"),
            Reach => face("reach", "Range", "Drag how far it reaches in the view"),
            LightBake => face("bake", "Bake", "Whether this light is stored in the baked light"),
            NavBake => face("bake", "Bake", "Work out where characters can walk"),
            NavClear => face("clear", "Clear", "Take the shape away, to start again"),
            Flip => face("swap", "Flip", "Keep walkers inside the outline instead of outside, or back"),
            Scatter => face("scatter", "Scatter", "Spread copies over the surface of a mesh"),
            Bake if class == "LightmapGI" => face("bake", "Bake", "Store the scene's still light in pictures. This can take a while"),
            Bake if class == "VoxelGI" => face("bake", "Bake", "Store the bounced light of this box"),
            Bake => face("bake", "Bake", "Build the hidden shape that stops things behind walls being drawn"),
            Join => face("merge", "Join", "What this shape does to the ones before it"),
            ToMesh => face("mesh", "Turn into mesh", "Add an ordinary mesh with this shape beside it"),
            Listen => face("play", "Listen", "Play this sound. Click again to stop"),
            Animation => face("animate", "Open animation", "Show it in the Animation tab"),
            States => face("animate", "Open states", "Show the state map in the Animation tab"),
            OpenScene => face("open", "Open scene", "Open the scene this was placed from"),
            Children => face("subnodes", "Editable children", "Change the nodes inside this placed scene"),
            Changes => face("search", "See changes", "Values that differ from the original scene"),
        }
    }

    /// Whether the tool opens a menu instead of doing something at once.
    pub(super) fn has_menu(self) -> bool {
        use Tool::*;
        matches!(
            self,
            MeshCollider
                | BodyCollider
                | Uv
                | Anchors
                | SizeIn
                | Wrap
                | Ratio
                | FitChildren
                | TurnInto
                | Region
                | ShapeKind
                | MirrorHandles
                | PolyUv
                | PolyBones
                | Layers
                | Pose
                | InsertKey
                | Floor
                | Turn
                | EmitFrom
                | Limits
                | LightBake
                | Scatter
                | Join
        )
    }

    /// Tools of the hand, of which one is current: an icon each, however much room there is.
    fn in_hand(self) -> bool {
        matches!(self, Tool::Points(_) | Tool::Tile(_) | Tool::Grid(_))
    }

    /// Whether it works on several nodes at once.
    pub(super) fn takes_many(self) -> bool {
        use Tool::*;
        !self.in_hand()
            && !matches!(
                self,
                Uv | Region
                    | Frames
                    | PlayFrames
                    | ShapeSize
                    | EditBones
                    | PhysicalBones
                    | InsertKey
                    | Floor
                    | Turn
                    | LookThrough
                    | Preview
                    | MatchView
                    | Reach
                    | Limits
                    | Scatter
                    | Bake
                    | ToMesh
                    | Listen
                    | Animation
                    | States
                    | OpenScene
                    | Children
                    | Changes
            )
    }
}

/// Whether the node is another scene, placed in this one.
fn is_placed(node: &Value) -> bool {
    node["p"].as_str() != Some(".") && node["i"].as_bool() == Some(true)
}

/// One call for all these nodes, as one step to undo. `rest` is what follows the node's path.
pub(super) fn for_nodes(method: &'static str, nodes: &[String], rest: Value) -> Act {
    if let [one] = nodes {
        let args = std::iter::once(json!(one)).chain(rest.as_array().into_iter().flatten().cloned()).collect();
        return Act::Call(method, Value::Array(args), Rk::Mut);
    }
    Act::Call("each", json!([method, nodes, rest]), Rk::Mut)
}

/// Whether the node is in one of these nodes, at any depth.
pub(super) fn inside_any(path: &str, nodes: &HashSet<&str>) -> bool {
    path.match_indices('/').any(|(end, _)| nodes.contains(&path[..end]))
}

fn parent_of(path: &str) -> &str {
    path.rsplit_once('/').map_or(".", |(parent, _)| parent)
}

impl Engine {
    /// The nodes the tools work on: the selection, or the scene root when that is picked.
    fn picked(&self) -> Vec<String> {
        let targets = self.selected_paths();
        if targets.is_empty() && !self.sel.is_empty() { vec![self.sel.clone()] } else { targets }
    }

    fn picked_node(&self, path: &str) -> Option<&Value> {
        find(&self.scene.as_ref()?.tree, path)
    }

    fn class_at(&self, path: &str) -> &str {
        self.picked_node(path).and_then(|node| node["c"].as_str()).unwrap_or("")
    }

    /// The different kinds among these nodes: the class, and whether it is a placed scene. It walks the tree once: this
    /// runs in every frame, and thousands of nodes may be selected.
    fn kinds<'a>(&'a self, paths: impl Iterator<Item = &'a str>) -> Vec<(&'a str, bool)> {
        let wanted: HashSet<&str> = paths.collect();
        let mut nodes: Vec<&Value> = self.scene.iter().map(|scene| &scene.tree).collect();
        let (mut found, mut kinds) = (0, vec![]);
        while let Some(node) = nodes.pop().filter(|_| found < wanted.len()) {
            if node["p"].as_str().is_some_and(|path| wanted.contains(path)) {
                found += 1;
                let kind = (node["c"].as_str().unwrap_or(""), is_placed(node));
                if !kinds.contains(&kind) {
                    kinds.push(kind);
                }
            }
            nodes.extend(node["k"].as_array().into_iter().flatten());
        }
        if found < wanted.len() {
            kinds.push(("", false));
        }
        kinds
    }

    /// The tools of the selection. Several nodes show what they share.
    pub(super) fn pick_list(&self) -> Vec<Tool> {
        let targets = self.picked();
        let tools = |(class, placed): (&str, bool)| {
            let mut tools = Tool::of(class);
            if placed {
                tools.splice(0..0, [Tool::OpenScene, Tool::Children, Tool::Changes]);
            }
            tools
        };
        let Some(first) = targets.first() else { return vec![] };
        let mut shared = tools((self.class_at(first), self.picked_node(first).is_some_and(is_placed)));
        let kinds = self.kinds(targets.iter().map(String::as_str));
        for kind in &kinds {
            let list = tools(*kind);
            shared.retain(|tool| list.contains(tool));
        }
        let limb = |(class, _): &(&str, bool)| is_a(class, "Node2D") && !is_a(class, "Bone2D");
        if targets.len() > 1 && kinds.iter().all(limb) && !shared.contains(&Tool::MakeBones) {
            shared.push(Tool::MakeBones);
        }
        shared
    }

    pub(super) fn parent_class(&self, path: &str) -> &str {
        self.class_at(parent_of(path))
    }

    /// Why a tool cannot be used now.
    pub(super) fn why_not(&self, tool: Tool) -> Option<&'static str> {
        use Tool::*;
        let targets = self.picked();
        let class = self.class_at(&self.sel);
        let root = targets.iter().any(|path| path == ".");
        let parents = || self.kinds(targets.iter().filter(|path| *path != ".").map(|path| parent_of(path)));
        let holds = |(class, _): &(&str, bool)| is_a(class, "Container");
        if targets.len() > 1 && !tool.takes_many() {
            return Some("Select one node for this");
        }
        match tool {
            Wrap | SpriteCollider | Shadow | TurnInto | Outline | ToProcessor | ToGraphics | FitShape if root => {
                Some("Not for the scene's root: nothing can stand beside it")
            }
            Anchors if parents().iter().any(holds) => Some("Its container places it: use Size in container"),
            SizeIn if root || !parents().iter().all(holds) => Some("Only for a node inside a container"),
            Reach if class == "DirectionalLight3D" => Some("A sun reaches everywhere"),
            FitArea if class.starts_with("CPU") => Some("Particles on the processor are never cut off"),
            MakeBones if self.limb_parts().is_empty() => Some("Put the parts of a limb in the skeleton first"),
            MatchView | Preview if self.through() => Some("Choose Perspective in the camera menu first"),
            InsertKey if self.anim_clip().is_none() => Some("Open an animation in the Animation tab first"),
            _ => None,
        }
    }

    /// The parts that get a bone each: the selected ones, or those that lie in the selected skeleton.
    fn limb_parts(&self) -> Vec<String> {
        let targets = self.picked();
        if !is_a(self.class_at(&self.sel), "Skeleton2D") {
            return targets;
        }
        let Some(skeleton) = self.picked_node(&self.sel) else { return vec![] };
        let part = |node: &&Value| node["c"].as_str().is_some_and(|class| is_a(class, "Node2D") && !is_a(class, "Bone2D"));
        skeleton["k"].as_array().into_iter().flatten().filter(part).filter_map(|node| node["p"].as_str().map(String::from)).collect()
    }

    /// Whether the tool is on.
    pub(super) fn is_on(&self, tool: Tool) -> bool {
        match tool {
            // In 3D the points can always be dragged beside the tools of the scene, so Move is no tool in the hand there.
            Tool::Points(PointTool::Move) if self.points_in_3d() => false,
            Tool::Points(point) => self.xf.x.poly.tool == point && (self.xf.x.poly.on || self.points_in_3d()),
            Tool::Tile(tile) => self.painting_tiles() && self.xf.x.tiles.tool == tile,
            Tool::Grid(tile) => gm_paint::painting() == Some(tile),
            Tool::ShapeSize => self.xf.x.poly.on,
            Tool::EditBones => self.xf.x.handles.bones,
            Tool::LookThrough => self.through() && self.xf.nav.look_through == self.sel,
            Tool::Preview => self.xf.x.pick.preview,
            Tool::Reach if self.class_at(&self.sel).ends_with("2D") => self.xf.x.poly.on,
            Tool::Reach => self.xf.x.handles.range,
            Tool::Children => self.picked_node(&self.sel).is_some_and(|node| node["e"].as_bool() == Some(true)),
            _ => false,
        }
    }

    /// Whether a tool for tiles or points takes the clicks and drags in the view, so that no tool of the scene is current.
    pub(super) fn holds_pick_tool(&self) -> bool {
        Tool::of(&self.sel_class()).into_iter().any(|tool| tool.in_hand() && self.is_on(tool))
    }

    /// Puts that tool away: a tool of the scene was picked.
    pub(super) fn drop_pick_tool(&mut self) {
        self.xf.paint = false;
        gm_paint::hold(None);
        if self.holds_pick_tool() {
            self.xf.x.poly.on = false;
        }
        self.xf.x.poly.tool = PointTool::Move;
    }

    /// Whether the points of the selected node are dragged in the 3D view.
    pub(super) fn points_in_3d(&self) -> bool {
        matches!(self.class_at(&self.sel), "Path3D" | "NavigationObstacle3D")
    }

    /// Another node is selected: a tool that adds or takes away points of the last one ends.
    pub(super) fn pick_sync(&mut self) {
        if self.xf.x.pick.sel != self.sel {
            self.xf.x.pick.sel = self.sel.clone();
            self.xf.x.pick.uv = Value::Null;
            self.xf.x.poly.tool = PointTool::Move;
        }
    }

    /// `for_nodes` with every selected node.
    pub(super) fn for_picked(&self, method: &'static str, rest: Value, acts: &mut Vec<Act>) {
        acts.push(for_nodes(method, &self.picked(), rest));
    }

    fn use_tool(&mut self, tool: Tool, acts: &mut Vec<Act>) {
        use Tool::*;
        let sel = self.sel.clone();
        let on = self.is_on(tool);
        match tool {
            SpriteCollider => self.for_picked("sprite_collision", json!([]), acts),
            Outline => self.for_picked("mesh_outline", json!([OUTLINE_BY]), acts),
            Walkable => self.for_picked("walkable", json!([]), acts),
            Shadow => self.for_picked("sprite_shadow", json!([]), acts),
            FitShape => self.for_picked("fit_shape", json!([]), acts),
            ClosePath => self.for_picked("path_close", json!([]), acts),
            Restart => self.for_picked("particles", json!(["restart", "", 0]), acts),
            FitArea => self.for_picked("particles", json!(["bounds", "", 0]), acts),
            ToProcessor => self.for_picked("particles", json!(["to_cpu", "", 0]), acts),
            ToGraphics => self.for_picked("particles", json!(["to_gpu", "", 0]), acts),
            NavBake => self.for_picked("nav_bake", json!([]), acts),
            NavClear => self.for_picked("nav_clear", json!([]), acts),
            Flip => self.for_picked("obstacle_flip", json!([]), acts),
            MakeBones => acts.push(Act::Call("make_bones", json!([self.limb_parts()]), Rk::Mut)),
            PhysicalBones => acts.push(Act::Call("physical_bones", json!([sel]), Rk::Mut)),
            MatchView => acts.push(Act::Call("match_view", json!([sel]), Rk::Mut)),
            Bake | ToMesh => acts.push(Act::Call("bake", json!([sel]), Rk::Toast)),
            Listen => acts.push(Act::Call("listen", json!([sel]), Rk::Toast)),
            PlayFrames => acts.push(Act::Call("sprite_play", json!([sel]), Rk::Toast)),
            Children => acts.push(Act::Call("editable", json!([sel, !on]), Rk::Mut)),
            Changes => acts.push(Act::Call("overrides", json!([sel]), Rk::Overrides(sel))),
            OpenScene => {
                if let Some(file) = self.picked_node(&sel).and_then(|node| node["f"].as_str()).filter(|file| !file.is_empty()) {
                    acts.push(Act::OpenScene(file.to_string()));
                }
            }
            Frames => self.open_tool(Bottom::Frames),
            Animation => self.open_tool(Bottom::Anim),
            States => self.open_tool(Bottom::States),
            Points(point) if self.points_in_3d() => {
                self.xf.x.poly.tool = if on { PointTool::Move } else { point };
                self.xf.x.handles.asked_at = None;
            }
            Points(point) => {
                self.xf.x.poly.on = true;
                self.xf.x.poly.tool = point;
                self.xf.x.poly.for_sel.clear();
            }
            ShapeSize => self.edit_shape(!on),
            Reach if self.class_at(&sel).ends_with("2D") => self.edit_shape(!on),
            Reach => self.xf.x.handles.range = !on,
            EditBones => self.xf.x.handles.bones = !on,
            Preview => self.xf.x.pick.preview = !on,
            LookThrough => self.xf.nav.look_through = if on { String::new() } else { sel },
            // A tool in the hand stays there when it is picked again: a tool of the scene puts it away (`drop_pick_tool`).
            // What a tile tool places is picked in the Tiles tab, which opens with it.
            Tile(tile) => {
                self.xf.paint = true;
                self.xf.x.tiles.tool = tile;
                self.xf.x.tiles.setup = false;
                self.open_tool(Bottom::Tiles);
            }
            Grid(tile) => gm_paint::hold(Some(tile)),
            _ => {}
        }
    }

    fn edit_shape(&mut self, on: bool) {
        self.xf.x.poly.on = on;
        self.xf.x.poly.for_sel.clear();
    }

    /// The kind of the selection and its tools, in the room between the two ends of the row above the scene.
    pub(super) fn pick_bar(&mut self, ui: &mut egui::Ui, room: Rect, acts: &mut Vec<Act>) {
        self.pick_sync();
        let targets = self.picked();
        if targets.is_empty() || room.width() < size::ICON_BUTTON {
            return;
        }
        let tools = self.pick_list();
        let placed = targets.len() == 1 && self.picked_node(&targets[0]).is_some_and(is_placed);
        let class = self.class_at(&targets[0]).to_string();
        let name = match targets.len() {
            1 if placed => "Placed scene".to_string(),
            1 => kinds::label(&class),
            many => crate::util::text::pl(format!("{many} node(s)")),
        };
        let content = (name.clone(), tools.clone());
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(room));
        theme::folding_bar(&mut ui, "forge_pick", content, size::BAR, FOLDS, |ui, end, fold| {
            if end == End::Right {
                return;
            }
            let (mark, resp) = ui.allocate_exact_size(vec2(size::ICON, size::ICON), egui::Sense::hover());
            theme::scaled(ui.painter(), mark.center(), MARK, || {
                kind_glyphs::paint(ui.painter(), mark.center(), kinds::glyph_of(&class), kinds::thing_of(&class).colour());
            });
            resp.on_hover_text(&name);
            if fold == 0 {
                ui.label(RichText::new(&name).font(egui::FontId::new(theme::text::BODY, theme::semibold())));
            }
            if tools.is_empty() {
                return;
            }
            ui.separator();
            if fold + 1 < FOLDS {
                let place = if fold == 0 { Place::Named } else { Place::Icon };
                for tool in &tools {
                    self.pick_tool(ui, *tool, &class, place, acts);
                }
            } else {
                menu::icon(ui, "dots", &format!("Tools for {name}"), |ui| {
                    for tool in &tools {
                        self.pick_tool(ui, *tool, &class, Place::Listed, acts);
                    }
                });
            }
        });
    }

    fn pick_tool(&mut self, ui: &mut egui::Ui, tool: Tool, class: &str, place: Place, acts: &mut Vec<Act>) {
        let Face { icon, name, tip } = tool.face(class);
        let keyed = matches!(tool, Tool::Points(PointTool::Move) | Tool::ShapeSize) && !self.points_in_3d();
        let tip = &if keyed { keymap::KEYS.tip(tip, "poly") } else { tip.to_string() };
        let (on, why) = (self.is_on(tool), self.why_not(tool));
        let used = theme::enabled_group(ui, why.is_none(), why.unwrap_or_default(), |ui| {
            if tool.has_menu() {
                let rows = |ui: &mut egui::Ui| self.tool_menu(ui, tool, class, acts);
                match place {
                    Place::Listed => menu::sub(ui, icon, name, rows).response.on_hover_text(tip),
                    Place::Named => menu::pick(ui, icon, name, false, tip, rows),
                    Place::Icon => menu::pick(ui, icon, "", false, &format!("{name}: {tip}"), rows),
                };
                return false;
            }
            let resp = match place {
                Place::Listed if tool.in_hand() => menu::choice(ui, on, name).on_hover_text(tip),
                Place::Listed if on => menu::tick(ui, on, name).on_hover_text(tip),
                Place::Listed => menu::item(ui, icon, name).on_hover_text(tip),
                Place::Named if !tool.in_hand() => theme::icon_text_button(ui, icon, name, on, tip),
                _ => theme::tool_button(ui, icon, on, name, "", tip),
            };
            if place == Place::Listed && resp.clicked() {
                ui.close();
            }
            resp.clicked()
        });
        if used.inner {
            self.use_tool(tool, acts);
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/stage/pick_tools/tests.rs"]
mod tests;
