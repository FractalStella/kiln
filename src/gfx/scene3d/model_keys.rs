use super::*;
use anyhow::Context as _;
use egui::{Align2, Pos2, pos2, vec2};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Elem {
    Vert(u32),
    Edge(emesh::Edge),
    Face(usize),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum MenuKind {
    Favourites,
    Delete,
    DeleteObjects,
    Merge,
    Separate,
    Apply,
    Snap,
    Normals,
    Uv,
    Mirror,
    Shading,
    Views,
    Extrude,
    VertexMenu,
    EdgeMenu,
    FaceMenu,
    MeshTools,
    SelectTools,
    PieMode,
    PiePivot,
    PieOrient,
    PieFalloff,
    File,
}
impl MenuKind {
    pub fn is_pie(self) -> bool {
        matches!(
            self,
            MenuKind::Shading | MenuKind::Views | MenuKind::PieMode | MenuKind::PiePivot | MenuKind::PieOrient | MenuKind::PieFalloff
        )
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Cmd {
    Move,
    Rotate,
    Scale,
    RenderImage,
    WeightPaint,
    Duplicate,
    DuplicateLinked,
    MakeSingleUser,
    Subdivision(u8),
    DeleteNow,
    DeleteVerts,
    DeleteEdges,
    DeleteFaces,
    DeleteOnlyFaces,
    SingleVertex,
    ModeTo(u8),
    SetPivot(u8),
    SetOrient(u8),
    SetFalloff(u8),
    Walk,
    ImportFile,
    ExportAsk,
    Workspace(u8),
    AddCurve,
    AddText,
    AddLattice,
    ConvertToMesh,
    WiresToCurve,
    Plus(meshplus::Plus),
    SeparateMaterial,
    Dissolve,
    Join,
    ParentActive,
    ClearParent,
    Hide,
    HideOthers,
    Reveal,
    Rename,
    ShadeSmooth,
    ShadeFlat,
    ApplyLocation,
    ApplyRotation,
    ApplyScale,
    ApplyAll,
    ClearLocation,
    ClearRotation,
    ClearScale,
    OriginToGeometry,
    OriginToCursor,
    GeometryToOrigin,
    CursorToOrigin,
    CursorToSelected,
    CursorToActive,
    CursorToGrid,
    SelectionToCursor,
    SelectionToGrid,
    MirrorX,
    MirrorY,
    MirrorZ,
    Extrude,
    ExtrudeIndividual,
    Inset,
    Bevel,
    LoopCut,
    Knife,
    Subdivide,
    SubdivideSmooth,
    SmoothVerts,
    ShrinkFatten,
    Split,
    Connect,
    Fill,
    Bridge,
    MergeCenter,
    MergeCursor,
    MergeCollapse,
    MergeDistance,
    MergeFirst,
    MergeLast,
    Rip,
    RipFill,
    VertexBevel,
    EdgeSlide,
    AdjustLast,
    PivotNext,
    SeparateSelection,
    SeparateLoose,
    Triangulate,
    TrisToQuads,
    RecalcOutside,
    FlipNormals,
    SelectAll,
    SelectNone,
    Invert,
    Linked,
    Grow,
    Shrink,
    BoxSelect,
    CircleSelect,
    Unwrap,
    LightmapPack,
    MarkSeam,
    ClearSeam,
    UvCylinder,
    UvSphere,
    UvFromView,
    UvEditor,
    ViewFront,
    ViewBack,
    ViewRight,
    ViewLeft,
    ViewTop,
    ViewBottom,
    ViewPersp,
    FrameSelected,
    FrameAll,
    LocalView,
    Wireframe,
    XRay,
    ShadeTextured,
    ShadeUnlit,
    ShadeFlatColor,
    VertexMode,
    EdgeMode,
    FaceMode,
    ToggleEdit,
    ToggleSidebar,
    ToggleToolbar,
    ToggleProportional,
    ToggleSnap,
    Undo,
    Redo,
    Menu(MenuKind),
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Needs {
    Nothing,
    Object,
    Mesh,
    Edit,
    EditSel,
}

pub(super) const COMMANDS: &[(Cmd, &str, &str, Needs)] = &[
    (Cmd::Move, "Move", "G", Needs::Object),
    (Cmd::Rotate, "Rotate", "R", Needs::Object),
    (Cmd::Scale, "Scale", "S", Needs::Object),
    (Cmd::Duplicate, "Duplicate", "Shift D", Needs::Object),
    (Cmd::DuplicateLinked, "Duplicate Linked", "Alt D", Needs::Object),
    (Cmd::WeightPaint, "Weight Paint Mode", "", Needs::Mesh),
    (Cmd::RenderImage, "Render Image", "F12", Needs::Nothing),
    (Cmd::MakeSingleUser, "Make Single User", "", Needs::Mesh),
    (Cmd::Subdivision(1), "Subdivision Surface: Level 1", "Ctrl 1", Needs::Mesh),
    (Cmd::Subdivision(2), "Subdivision Surface: Level 2", "Ctrl 2", Needs::Mesh),
    (Cmd::Subdivision(3), "Subdivision Surface: Level 3", "Ctrl 3", Needs::Mesh),
    (Cmd::Subdivision(0), "Subdivision Surface: Level 0", "Ctrl 0", Needs::Mesh),
    (Cmd::DeleteNow, "Delete", "X", Needs::Object),
    (Cmd::Join, "Join", "Ctrl J", Needs::Object),
    (Cmd::ParentActive, "Set Parent (to active)", "Ctrl P", Needs::Object),
    (Cmd::ClearParent, "Clear Parent", "Alt P", Needs::Object),
    (Cmd::Hide, "Hide Selected", "H", Needs::Object),
    (Cmd::HideOthers, "Hide Unselected", "Shift H", Needs::Object),
    (Cmd::Reveal, "Show Hidden", "Alt H", Needs::Nothing),
    (Cmd::Rename, "Rename", "F2", Needs::Object),
    (Cmd::ShadeSmooth, "Shade Smooth", "", Needs::Mesh),
    (Cmd::ShadeFlat, "Shade Flat", "", Needs::Mesh),
    (Cmd::ApplyLocation, "Apply Location", "", Needs::Mesh),
    (Cmd::ApplyRotation, "Apply Rotation", "", Needs::Mesh),
    (Cmd::ApplyScale, "Apply Scale", "", Needs::Mesh),
    (Cmd::ApplyAll, "Apply All Transforms", "", Needs::Mesh),
    (Cmd::ClearLocation, "Clear Location", "Alt G", Needs::Object),
    (Cmd::ClearRotation, "Clear Rotation", "Alt R", Needs::Object),
    (Cmd::ClearScale, "Clear Scale", "Alt S", Needs::Object),
    (Cmd::OriginToGeometry, "Set Origin: Origin to Geometry", "", Needs::Mesh),
    (Cmd::OriginToCursor, "Set Origin: Origin to 3D Cursor", "", Needs::Mesh),
    (Cmd::GeometryToOrigin, "Set Origin: Geometry to Origin", "", Needs::Mesh),
    (Cmd::CursorToOrigin, "Cursor to World Origin", "Shift C", Needs::Nothing),
    (Cmd::CursorToSelected, "Cursor to Selected", "", Needs::Object),
    (Cmd::CursorToActive, "Cursor to Active", "", Needs::Object),
    (Cmd::CursorToGrid, "Cursor to Grid", "", Needs::Nothing),
    (Cmd::SelectionToCursor, "Selection to Cursor", "", Needs::Object),
    (Cmd::SelectionToGrid, "Selection to Grid", "", Needs::Object),
    (Cmd::MirrorX, "Mirror X", "", Needs::Object),
    (Cmd::MirrorY, "Mirror Y", "", Needs::Object),
    (Cmd::MirrorZ, "Mirror Z", "", Needs::Object),
    (Cmd::Extrude, "Extrude", "E", Needs::EditSel),
    (Cmd::ExtrudeIndividual, "Extrude Individual Faces", "", Needs::EditSel),
    (Cmd::Inset, "Inset Faces", "I", Needs::EditSel),
    (Cmd::Bevel, "Bevel Edges", "Ctrl B", Needs::EditSel),
    (Cmd::LoopCut, "Loop Cut and Slide", "Ctrl R", Needs::Mesh),
    (Cmd::Knife, "Knife", "K", Needs::Mesh),
    (Cmd::Subdivide, "Subdivide", "", Needs::Mesh),
    (Cmd::SubdivideSmooth, "Subdivide Smooth", "", Needs::Mesh),
    (Cmd::SmoothVerts, "Smooth Vertices", "", Needs::EditSel),
    (Cmd::ShrinkFatten, "Shrink / Fatten", "Alt S", Needs::EditSel),
    (Cmd::Split, "Split", "Y", Needs::EditSel),
    (Cmd::Connect, "Connect Vertex Path", "J", Needs::EditSel),
    (Cmd::Fill, "Make Edge / Face", "F", Needs::EditSel),
    (Cmd::Bridge, "Bridge Edge Loops", "", Needs::EditSel),
    (Cmd::Dissolve, "Dissolve Selection", "Ctrl X", Needs::EditSel),
    (Cmd::DeleteVerts, "Delete Vertices", "", Needs::EditSel),
    (Cmd::DeleteEdges, "Delete Edges", "", Needs::EditSel),
    (Cmd::DeleteFaces, "Delete Faces", "", Needs::EditSel),
    (Cmd::DeleteOnlyFaces, "Delete Only Faces, Keep Edges", "", Needs::EditSel),
    (Cmd::SingleVertex, "Add Single Vertex", "", Needs::Nothing),
    (Cmd::Plus(meshplus::Plus::Poke), "Poke Faces", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::Beautify), "Beautify Faces", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::GridFill), "Grid Fill", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::FillHoles), "Fill Holes", "", Needs::Mesh),
    (Cmd::Plus(meshplus::Plus::LimitedDissolve), "Limited Dissolve", "", Needs::Mesh),
    (Cmd::Plus(meshplus::Plus::UnSubdivide), "Un-Subdivide", "", Needs::Mesh),
    (Cmd::Plus(meshplus::Plus::OffsetLoops), "Offset Edge Loops", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::ToSphere), "To Sphere", "Alt Shift S", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::Shear), "Shear", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::Bend), "Bend Selection", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::PushPull), "Push / Pull", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::Randomise), "Randomise Vertices", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::Spin), "Spin", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::Screw), "Screw", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::Bisect), "Bisect", "", Needs::Edit),
    (Cmd::Plus(meshplus::Plus::Symmetrize), "Symmetrize", "", Needs::Mesh),
    (Cmd::Plus(meshplus::Plus::AlongNormals), "Extrude Along Normals", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::SelectRing), "Select Edge Ring", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::SelectBoundary), "Select Boundary Loop", "", Needs::Edit),
    (Cmd::Plus(meshplus::Plus::SelectSimilar), "Select Similar", "Shift G", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::SelectNonManifold), "Select Non Manifold", "", Needs::Edit),
    (Cmd::Plus(meshplus::Plus::SelectLoose), "Select Loose Geometry", "", Needs::Edit),
    (Cmd::Plus(meshplus::Plus::SelectSides), "Select Faces by Sides", "", Needs::Edit),
    (Cmd::Plus(meshplus::Plus::SelectSharp), "Select Sharp Edges", "", Needs::Edit),
    (Cmd::Plus(meshplus::Plus::SelectInterior), "Select Interior Faces", "", Needs::Edit),
    (Cmd::Plus(meshplus::Plus::SelectRandom), "Select Random", "", Needs::Edit),
    (Cmd::Plus(meshplus::Plus::CheckerDeselect), "Checker Deselect", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::SelectMirror), "Select Mirror", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::SelectMaterial), "Select Same Material", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::Flatten), "Make Faces Flat", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::Crease), "Edge Crease", "Shift E", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::BevelWeight), "Edge Bevel Weight", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::MarkSharp), "Mark Sharp", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::ClearSharp), "Clear Sharp", "", Needs::EditSel),
    (Cmd::Plus(meshplus::Plus::SharpByAngle), "Mark Sharp by Angle", "", Needs::Mesh),
    (Cmd::ModeTo(0), "Mode: Object", "", Needs::Nothing),
    (Cmd::ModeTo(1), "Mode: Edit", "", Needs::Mesh),
    (Cmd::ModeTo(2), "Mode: Sculpt", "", Needs::Mesh),
    (Cmd::ModeTo(3), "Mode: Vertex Paint", "", Needs::Mesh),
    (Cmd::ModeTo(4), "Mode: Weight Paint", "", Needs::Mesh),
    (Cmd::ModeTo(5), "Mode: Texture Paint", "", Needs::Mesh),
    (Cmd::SetPivot(0), "Pivot: Median Point", "", Needs::Nothing),
    (Cmd::SetPivot(1), "Pivot: 3D Cursor", "", Needs::Nothing),
    (Cmd::SetPivot(2), "Pivot: Individual Origins", "", Needs::Nothing),
    (Cmd::SetPivot(3), "Pivot: Active Element", "", Needs::Nothing),
    (Cmd::SetPivot(4), "Pivot: Bounding Box Centre", "", Needs::Nothing),
    (Cmd::SetOrient(0), "Orientation: Global", "", Needs::Nothing),
    (Cmd::SetOrient(1), "Orientation: Local", "", Needs::Nothing),
    (Cmd::SetOrient(2), "Orientation: Normal", "", Needs::Nothing),
    (Cmd::SetOrient(3), "Orientation: View", "", Needs::Nothing),
    (Cmd::SetOrient(4), "Orientation: Cursor", "", Needs::Nothing),
    (Cmd::SetFalloff(0), "Falloff: Smooth", "", Needs::Nothing),
    (Cmd::SetFalloff(1), "Falloff: Sphere", "", Needs::Nothing),
    (Cmd::SetFalloff(2), "Falloff: Root", "", Needs::Nothing),
    (Cmd::SetFalloff(3), "Falloff: Inverse Square", "", Needs::Nothing),
    (Cmd::SetFalloff(4), "Falloff: Sharp", "", Needs::Nothing),
    (Cmd::SetFalloff(5), "Falloff: Linear", "", Needs::Nothing),
    (Cmd::SetFalloff(6), "Falloff: Constant", "", Needs::Nothing),
    (Cmd::SetFalloff(7), "Falloff: Random", "", Needs::Nothing),
    (Cmd::Workspace(0), "Workspace: Modelling", "", Needs::Nothing),
    (Cmd::Workspace(1), "Workspace: Sculpting", "", Needs::Nothing),
    (Cmd::Workspace(2), "Workspace: UV Editing", "", Needs::Nothing),
    (Cmd::Workspace(3), "Workspace: Texture Painting", "", Needs::Nothing),
    (Cmd::Workspace(4), "Workspace: Materials", "", Needs::Nothing),
    (Cmd::Workspace(5), "Workspace: Rigging", "", Needs::Nothing),
    (Cmd::Workspace(6), "Workspace: Animation", "", Needs::Nothing),
    (Cmd::Workspace(7), "Workspace: Rendering", "", Needs::Nothing),
    (Cmd::Walk, "Walk Navigation", "Shift `", Needs::Nothing),
    (Cmd::ImportFile, "Import a Model File", "", Needs::Nothing),
    (Cmd::ExportAsk, "Export", "", Needs::Nothing),
    (Cmd::AddCurve, "Add Bezier Curve", "", Needs::Nothing),
    (Cmd::AddText, "Add 3D Text", "", Needs::Nothing),
    (Cmd::AddLattice, "Add Lattice", "", Needs::Nothing),
    (Cmd::ConvertToMesh, "Convert to Mesh", "", Needs::Object),
    (Cmd::WiresToCurve, "Convert Edges to Curve", "", Needs::Mesh),
    (Cmd::SeparateMaterial, "Separate by Material", "", Needs::Mesh),
    (Cmd::MergeCenter, "Merge at Center", "", Needs::EditSel),
    (Cmd::MergeCursor, "Merge at Cursor", "", Needs::EditSel),
    (Cmd::MergeCollapse, "Merge: Collapse", "", Needs::EditSel),
    (Cmd::MergeDistance, "Merge by Distance", "", Needs::Mesh),
    (Cmd::SeparateSelection, "Separate Selection", "", Needs::EditSel),
    (Cmd::SeparateLoose, "Separate by Loose Parts", "", Needs::Mesh),
    (Cmd::MergeFirst, "Merge at First", "", Needs::EditSel),
    (Cmd::MergeLast, "Merge at Last", "", Needs::EditSel),
    (Cmd::Rip, "Rip", "V", Needs::EditSel),
    (Cmd::RipFill, "Rip and Fill", "Alt V", Needs::EditSel),
    (Cmd::VertexBevel, "Bevel Vertices", "Ctrl Shift B", Needs::EditSel),
    (Cmd::EdgeSlide, "Edge Slide", "G G", Needs::EditSel),
    (Cmd::AdjustLast, "Adjust Last Operation", "F9", Needs::Nothing),
    (Cmd::PivotNext, "Pivot Point: Next", "", Needs::Nothing),
    (Cmd::Triangulate, "Triangulate Faces", "Ctrl T", Needs::Mesh),
    (Cmd::TrisToQuads, "Tris to Quads", "Alt J", Needs::Mesh),
    (Cmd::RecalcOutside, "Recalculate Outside", "Shift N", Needs::Mesh),
    (Cmd::FlipNormals, "Flip Normals", "", Needs::Mesh),
    (Cmd::SelectAll, "Select All", "A", Needs::Nothing),
    (Cmd::SelectNone, "Select None", "Alt A", Needs::Nothing),
    (Cmd::Invert, "Select Inverse", "Ctrl I", Needs::Nothing),
    (Cmd::Linked, "Select Linked", "Ctrl L", Needs::EditSel),
    (Cmd::Grow, "Select More", "Ctrl +", Needs::EditSel),
    (Cmd::Shrink, "Select Less", "Ctrl -", Needs::EditSel),
    (Cmd::BoxSelect, "Box Select", "B", Needs::Nothing),
    (Cmd::CircleSelect, "Circle Select", "C", Needs::Nothing),
    (Cmd::Unwrap, "UV: Unwrap", "U U", Needs::Mesh),
    (Cmd::LightmapPack, "UV: Lightmap Pack (one island per face)", "", Needs::Mesh),
    (Cmd::MarkSeam, "Mark Seam", "", Needs::EditSel),
    (Cmd::ClearSeam, "Clear Seam", "", Needs::EditSel),
    (Cmd::UvCylinder, "UV: Cylinder Projection", "", Needs::Mesh),
    (Cmd::UvSphere, "UV: Sphere Projection", "", Needs::Mesh),
    (Cmd::UvFromView, "UV: Project from View", "", Needs::Mesh),
    (Cmd::UvEditor, "UV Editor", "Shift U", Needs::Nothing),
    (Cmd::ViewFront, "View Front", "Numpad 1", Needs::Nothing),
    (Cmd::ViewBack, "View Back", "Ctrl Numpad 1", Needs::Nothing),
    (Cmd::ViewRight, "View Right", "Numpad 3", Needs::Nothing),
    (Cmd::ViewLeft, "View Left", "Ctrl Numpad 3", Needs::Nothing),
    (Cmd::ViewTop, "View Top", "Numpad 7", Needs::Nothing),
    (Cmd::ViewBottom, "View Bottom", "Ctrl Numpad 7", Needs::Nothing),
    (Cmd::ViewPersp, "View Perspective", "Numpad 0", Needs::Nothing),
    (Cmd::FrameSelected, "Frame Selected", "Numpad .", Needs::Nothing),
    (Cmd::FrameAll, "Frame All", "Home", Needs::Nothing),
    (Cmd::LocalView, "Local View", "/", Needs::Nothing),
    (Cmd::Wireframe, "Toggle Wireframe", "Shift Z", Needs::Nothing),
    (Cmd::XRay, "Toggle X-Ray", "Alt Z", Needs::Nothing),
    (Cmd::ShadeTextured, "Viewport: Textured", "", Needs::Nothing),
    (Cmd::ShadeUnlit, "Viewport: Unlit", "", Needs::Nothing),
    (Cmd::ShadeFlatColor, "Viewport: Solid Colour", "", Needs::Nothing),
    (Cmd::ToggleEdit, "Toggle Edit Mode", "Tab", Needs::Mesh),
    (Cmd::VertexMode, "Vertex Select Mode", "1", Needs::Mesh),
    (Cmd::EdgeMode, "Edge Select Mode", "2", Needs::Mesh),
    (Cmd::FaceMode, "Face Select Mode", "3", Needs::Mesh),
    (Cmd::ToggleSidebar, "Toggle Sidebar", "N", Needs::Nothing),
    (Cmd::ToggleToolbar, "Toggle Toolbar", "T", Needs::Nothing),
    (Cmd::ToggleProportional, "Proportional Editing", "O", Needs::Nothing),
    (Cmd::ToggleSnap, "Toggle Snapping", "Shift Tab", Needs::Nothing),
    (Cmd::Undo, "Undo", "Ctrl Z", Needs::Nothing),
    (Cmd::Redo, "Redo", "Ctrl Shift Z", Needs::Nothing),
];

pub(super) fn shown_axis(z_up: bool, shown: usize) -> (usize, f32, &'static str) {
    if z_up { [(0, 1.0, "X"), (2, -1.0, "Y"), (1, 1.0, "Z")][shown] } else { [(0, 1.0, "X"), (1, 1.0, "Y"), (2, 1.0, "Z")][shown] }
}
pub(super) fn axis_name(z_up: bool, stored: usize) -> &'static str {
    if z_up { ["X", "Z", "Y"][stored] } else { ["X", "Y", "Z"][stored] }
}
pub(super) fn axis_sign(z_up: bool, stored: usize) -> f32 {
    if z_up && stored == 2 { -1.0 } else { 1.0 }
}
pub(super) fn z_up_id() -> egui::Id {
    egui::Id::unique("model_z_up")
}
pub(super) fn z_up(ui: &egui::Ui) -> bool {
    ui.ctx().data(|d| d.get_temp::<bool>(z_up_id())).unwrap_or(false)
}

fn favourites_path() -> Option<std::path::PathBuf> {
    let test = cfg!(test) || std::env::var("KILN_AUDIO").is_ok_and(|v| v == "off");
    crate::shell::data_dir(test).map(|d| d.join("model_favourites.json"))
}

pub(super) fn pie_spots(count: usize) -> Vec<egui::Vec2> {
    let radius = if count > 6 { 150.0 } else { 120.0 };
    (0..count)
        .map(|i| {
            let a = std::f32::consts::TAU * i as f32 / count.max(1) as f32 - std::f32::consts::FRAC_PI_2;
            vec2(a.cos() * radius * 1.25, a.sin() * radius * 0.8)
        })
        .collect()
}

fn pie_menu(ctx: &egui::Context, at: Pos2, title: &str, list: &[Entry], chosen: &mut Option<Cmd>) -> egui::Rect {
    let screen = ctx.content_rect();
    let middle = pos2(
        at.x.clamp(screen.left() + 270.0, (screen.right() - 270.0).max(screen.left() + 270.0)),
        at.y.clamp(screen.top() + 150.0, (screen.bottom() - 150.0).max(screen.top() + 150.0)),
    );
    let mut bounds = egui::Rect::from_center_size(middle, vec2(90.0, 40.0));
    for (i, (spot, (label, key, cmd))) in pie_spots(list.len()).into_iter().zip(list).enumerate() {
        let shown = egui::Area::new(egui::Id::unique(("model_pie", i)))
            .pivot(Align2::CENTER_CENTER)
            .fixed_pos(middle + spot)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    let hint = key.map_or(String::new(), |k| k.name().to_string());
                    if ui
                        .add(
                            crate::theme::kit::Button::new(*label)
                                .shortcut_text(hint)
                                .frame_when_inactive(false)
                                .min_size(egui::vec2(132.0, 0.0)),
                        )
                        .clicked()
                    {
                        *chosen = Some(*cmd);
                    }
                });
            })
            .response
            .rect;
        bounds = bounds.union(shown);
    }
    egui::Area::new(egui::Id::unique("model_pie_title"))
        .pivot(Align2::CENTER_CENTER)
        .fixed_pos(middle)
        .order(egui::Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| ui.label(egui::RichText::new(title).strong()));
        });
    bounds
}

pub(super) fn favourite_entries(names: &[String]) -> Vec<Entry> {
    const KEYS: [egui::Key; 9] = [
        egui::Key::Num1,
        egui::Key::Num2,
        egui::Key::Num3,
        egui::Key::Num4,
        egui::Key::Num5,
        egui::Key::Num6,
        egui::Key::Num7,
        egui::Key::Num8,
        egui::Key::Num9,
    ];
    names.iter().filter_map(|n| COMMANDS.iter().find(|c| c.1 == n)).enumerate().map(|(i, c)| (c.1, KEYS.get(i).copied(), c.0)).collect()
}

pub(super) fn info(c: Cmd) -> Option<&'static (Cmd, &'static str, &'static str, Needs)> {
    COMMANDS.iter().find(|x| x.0 == c)
}

type Entry = (&'static str, Option<egui::Key>, Cmd);

pub(super) fn entries(kind: MenuKind) -> (&'static str, Vec<Entry>) {
    use egui::Key as K;
    match kind {
        MenuKind::Favourites => ("Quick Favourites", vec![]),
        MenuKind::Delete => (
            "Delete",
            vec![
                ("Vertices", Some(K::V), Cmd::DeleteVerts),
                ("Edges", Some(K::E), Cmd::DeleteEdges),
                ("Faces", Some(K::F), Cmd::DeleteFaces),
                ("Only faces, keep edges", Some(K::O), Cmd::DeleteOnlyFaces),
                ("Dissolve", Some(K::D), Cmd::Dissolve),
                ("Collapse", Some(K::C), Cmd::MergeCollapse),
            ],
        ),
        MenuKind::DeleteObjects => ("Delete selected objects?", vec![("Delete", Some(K::Enter), Cmd::DeleteNow)]),
        MenuKind::Merge => (
            "Merge",
            vec![
                ("At Center", Some(K::C), Cmd::MergeCenter),
                ("At First", Some(K::F), Cmd::MergeFirst),
                ("At Last", Some(K::A), Cmd::MergeLast),
                ("At Cursor", Some(K::U), Cmd::MergeCursor),
                ("Collapse", Some(K::L), Cmd::MergeCollapse),
                ("By Distance", Some(K::B), Cmd::MergeDistance),
            ],
        ),
        MenuKind::Separate => (
            "Separate",
            vec![
                ("Selection", Some(K::S), Cmd::SeparateSelection),
                ("By Material", Some(K::M), Cmd::SeparateMaterial),
                ("By Loose Parts", Some(K::L), Cmd::SeparateLoose),
            ],
        ),
        MenuKind::Apply => (
            "Apply",
            vec![
                ("Location", Some(K::L), Cmd::ApplyLocation),
                ("Rotation", Some(K::R), Cmd::ApplyRotation),
                ("Scale", Some(K::S), Cmd::ApplyScale),
                ("All Transforms", Some(K::A), Cmd::ApplyAll),
            ],
        ),
        MenuKind::Snap => (
            "Snap",
            vec![
                ("Selection to Grid", Some(K::Num1), Cmd::SelectionToGrid),
                ("Selection to Cursor", Some(K::Num2), Cmd::SelectionToCursor),
                ("Cursor to Selected", Some(K::Num3), Cmd::CursorToSelected),
                ("Cursor to World Origin", Some(K::Num4), Cmd::CursorToOrigin),
                ("Cursor to Grid", Some(K::Num5), Cmd::CursorToGrid),
                ("Cursor to Active", Some(K::Num6), Cmd::CursorToActive),
            ],
        ),
        MenuKind::Normals => {
            ("Normals", vec![("Recalculate Outside", Some(K::R), Cmd::RecalcOutside), ("Flip", Some(K::F), Cmd::FlipNormals)])
        }
        MenuKind::Uv => (
            "UV Mapping",
            vec![
                ("Unwrap", Some(K::U), Cmd::Unwrap),
                ("Lightmap Pack", Some(K::L), Cmd::LightmapPack),
                ("Mark Seam", Some(K::M), Cmd::MarkSeam),
                ("Clear Seam", Some(K::X), Cmd::ClearSeam),
                ("Cylinder Projection", Some(K::C), Cmd::UvCylinder),
                ("Sphere Projection", Some(K::S), Cmd::UvSphere),
                ("Project from View", Some(K::P), Cmd::UvFromView),
                ("UV Editor", Some(K::E), Cmd::UvEditor),
            ],
        ),
        MenuKind::Mirror => (
            "Mirror",
            vec![("X Global", Some(K::X), Cmd::MirrorX), ("Y Global", Some(K::Y), Cmd::MirrorY), ("Z Global", Some(K::Z), Cmd::MirrorZ)],
        ),
        MenuKind::Shading => (
            "Viewport Shading",
            vec![
                ("Wireframe", Some(K::Num4), Cmd::Wireframe),
                ("Solid Colour", Some(K::Num6), Cmd::ShadeFlatColor),
                ("Unlit", Some(K::Num2), Cmd::ShadeUnlit),
                ("Textured", Some(K::Num8), Cmd::ShadeTextured),
                ("X-Ray", Some(K::X), Cmd::XRay),
            ],
        ),
        MenuKind::Views => (
            "View",
            vec![
                ("Front", Some(K::Num1), Cmd::ViewFront),
                ("Right", Some(K::Num3), Cmd::ViewRight),
                ("Top", Some(K::Num7), Cmd::ViewTop),
                ("Back", Some(K::Num2), Cmd::ViewBack),
                ("Left", Some(K::Num4), Cmd::ViewLeft),
                ("Bottom", Some(K::Num8), Cmd::ViewBottom),
                ("Perspective", Some(K::Num0), Cmd::ViewPersp),
                ("Frame Selected", Some(K::Period), Cmd::FrameSelected),
            ],
        ),
        MenuKind::Extrude => (
            "Extrude",
            vec![
                ("Extrude", Some(K::E), Cmd::Extrude),
                ("Individual Faces", Some(K::I), Cmd::ExtrudeIndividual),
                ("Along Normals", Some(K::N), Cmd::Plus(meshplus::Plus::AlongNormals)),
            ],
        ),
        MenuKind::MeshTools => (
            "Shape tools",
            vec![
                ("Make Faces Flat", None, Cmd::Plus(meshplus::Plus::Flatten)),
                ("Poke Faces", None, Cmd::Plus(meshplus::Plus::Poke)),
                ("Beautify Faces", None, Cmd::Plus(meshplus::Plus::Beautify)),
                ("Grid Fill", None, Cmd::Plus(meshplus::Plus::GridFill)),
                ("Fill Holes", None, Cmd::Plus(meshplus::Plus::FillHoles)),
                ("Limited Dissolve", None, Cmd::Plus(meshplus::Plus::LimitedDissolve)),
                ("Un-Subdivide", None, Cmd::Plus(meshplus::Plus::UnSubdivide)),
                ("Offset Edge Loops", None, Cmd::Plus(meshplus::Plus::OffsetLoops)),
                ("To Sphere", None, Cmd::Plus(meshplus::Plus::ToSphere)),
                ("Shear", None, Cmd::Plus(meshplus::Plus::Shear)),
                ("Bend Selection", None, Cmd::Plus(meshplus::Plus::Bend)),
                ("Push / Pull", None, Cmd::Plus(meshplus::Plus::PushPull)),
                ("Randomise Vertices", None, Cmd::Plus(meshplus::Plus::Randomise)),
                ("Spin", None, Cmd::Plus(meshplus::Plus::Spin)),
                ("Screw", None, Cmd::Plus(meshplus::Plus::Screw)),
                ("Bisect", None, Cmd::Plus(meshplus::Plus::Bisect)),
                ("Symmetrize", None, Cmd::Plus(meshplus::Plus::Symmetrize)),
                ("Extrude Along Normals", None, Cmd::Plus(meshplus::Plus::AlongNormals)),
            ],
        ),
        MenuKind::SelectTools => (
            "Select by",
            vec![
                ("Select Edge Ring", None, Cmd::Plus(meshplus::Plus::SelectRing)),
                ("Select Boundary Loop", None, Cmd::Plus(meshplus::Plus::SelectBoundary)),
                ("Select Similar", None, Cmd::Plus(meshplus::Plus::SelectSimilar)),
                ("Select Non Manifold", None, Cmd::Plus(meshplus::Plus::SelectNonManifold)),
                ("Select Loose Geometry", None, Cmd::Plus(meshplus::Plus::SelectLoose)),
                ("Select Faces by Sides", None, Cmd::Plus(meshplus::Plus::SelectSides)),
                ("Select Sharp Edges", None, Cmd::Plus(meshplus::Plus::SelectSharp)),
                ("Select Interior Faces", None, Cmd::Plus(meshplus::Plus::SelectInterior)),
                ("Select Random", None, Cmd::Plus(meshplus::Plus::SelectRandom)),
                ("Checker Deselect", None, Cmd::Plus(meshplus::Plus::CheckerDeselect)),
                ("Select Mirror", None, Cmd::Plus(meshplus::Plus::SelectMirror)),
                ("Select Same Material", None, Cmd::Plus(meshplus::Plus::SelectMaterial)),
            ],
        ),
        MenuKind::PieMode => (
            "Mode",
            vec![
                ("Object", Some(K::Num1), Cmd::ModeTo(0)),
                ("Edit", Some(K::Num2), Cmd::ModeTo(1)),
                ("Sculpt", Some(K::Num3), Cmd::ModeTo(2)),
                ("Vertex Paint", Some(K::Num4), Cmd::ModeTo(3)),
                ("Weight Paint", Some(K::Num5), Cmd::ModeTo(4)),
                ("Texture Paint", Some(K::Num6), Cmd::ModeTo(5)),
            ],
        ),
        MenuKind::PiePivot => (
            "Pivot Point",
            vec![
                ("Median Point", Some(K::Num1), Cmd::SetPivot(0)),
                ("3D Cursor", Some(K::Num2), Cmd::SetPivot(1)),
                ("Individual Origins", Some(K::Num3), Cmd::SetPivot(2)),
                ("Active Element", Some(K::Num4), Cmd::SetPivot(3)),
                ("Bounding Box Centre", Some(K::Num5), Cmd::SetPivot(4)),
            ],
        ),
        MenuKind::PieOrient => (
            "Orientation",
            vec![
                ("Global", Some(K::Num1), Cmd::SetOrient(0)),
                ("Local", Some(K::Num2), Cmd::SetOrient(1)),
                ("Normal", Some(K::Num3), Cmd::SetOrient(2)),
                ("View", Some(K::Num4), Cmd::SetOrient(3)),
                ("Cursor", Some(K::Num5), Cmd::SetOrient(4)),
            ],
        ),
        MenuKind::PieFalloff => (
            "Falloff",
            vec![
                ("Smooth", Some(K::Num1), Cmd::SetFalloff(0)),
                ("Sphere", Some(K::Num2), Cmd::SetFalloff(1)),
                ("Root", Some(K::Num3), Cmd::SetFalloff(2)),
                ("Inverse Square", Some(K::Num4), Cmd::SetFalloff(3)),
                ("Sharp", Some(K::Num5), Cmd::SetFalloff(4)),
                ("Linear", Some(K::Num6), Cmd::SetFalloff(5)),
                ("Constant", Some(K::Num7), Cmd::SetFalloff(6)),
                ("Random", Some(K::Num8), Cmd::SetFalloff(7)),
            ],
        ),
        MenuKind::File => (
            "File",
            vec![
                ("Import…", Some(K::I), Cmd::ImportFile),
                ("Export…", Some(K::E), Cmd::ExportAsk),
                ("Render Image…", Some(K::R), Cmd::RenderImage),
                ("Convert to Mesh", Some(K::C), Cmd::ConvertToMesh),
            ],
        ),
        MenuKind::VertexMenu => (
            "Vertex",
            vec![
                ("Bevel Vertices", None, Cmd::VertexBevel),
                ("Rip", None, Cmd::Rip),
                ("Rip and Fill", None, Cmd::RipFill),
                ("Slide", None, Cmd::EdgeSlide),
                ("Connect Vertex Path", None, Cmd::Connect),
                ("Merge…", None, Cmd::Menu(MenuKind::Merge)),
                ("Make Edge / Face", None, Cmd::Fill),
                ("Smooth", None, Cmd::SmoothVerts),
                ("Shrink / Fatten", None, Cmd::ShrinkFatten),
                ("Dissolve", None, Cmd::Dissolve),
                ("Delete…", None, Cmd::Menu(MenuKind::Delete)),
            ],
        ),
        MenuKind::EdgeMenu => (
            "Edge",
            vec![
                ("Extrude", None, Cmd::Extrude),
                ("Edge Crease", None, Cmd::Plus(meshplus::Plus::Crease)),
                ("Edge Bevel Weight", None, Cmd::Plus(meshplus::Plus::BevelWeight)),
                ("Mark Sharp", None, Cmd::Plus(meshplus::Plus::MarkSharp)),
                ("Clear Sharp", None, Cmd::Plus(meshplus::Plus::ClearSharp)),
                ("Mark Sharp by Angle", None, Cmd::Plus(meshplus::Plus::SharpByAngle)),
                ("Bevel", None, Cmd::Bevel),
                ("Loop Cut and Slide", None, Cmd::LoopCut),
                ("Edge Slide", None, Cmd::EdgeSlide),
                ("Rip", None, Cmd::Rip),
                ("Mark Seam", None, Cmd::MarkSeam),
                ("Clear Seam", None, Cmd::ClearSeam),
                ("Bridge Edge Loops", None, Cmd::Bridge),
                ("Subdivide", None, Cmd::Subdivide),
                ("Make Edge / Face", None, Cmd::Fill),
                ("Dissolve", None, Cmd::Dissolve),
                ("Delete…", None, Cmd::Menu(MenuKind::Delete)),
            ],
        ),
        MenuKind::FaceMenu => (
            "Face",
            vec![
                ("Extrude", None, Cmd::Extrude),
                ("Extrude Individual", None, Cmd::ExtrudeIndividual),
                ("Inset", None, Cmd::Inset),
                ("Subdivide", None, Cmd::Subdivide),
                ("Triangulate", None, Cmd::Triangulate),
                ("Tris to Quads", None, Cmd::TrisToQuads),
                ("Separate…", None, Cmd::Menu(MenuKind::Separate)),
                ("Normals…", None, Cmd::Menu(MenuKind::Normals)),
                ("Dissolve", None, Cmd::Dissolve),
                ("Delete…", None, Cmd::Menu(MenuKind::Delete)),
            ],
        ),
    }
}

pub(super) struct Popup {
    pub kind: MenuKind,
    pub at: Pos2,
    pub fresh: bool,
}
pub(super) struct Search {
    pub text: String,
    pub at: Pos2,
    pub pick: usize,
}

#[derive(Default)]
pub(super) struct State {
    pub menu: Option<Popup>,
    pub search: Option<Search>,
    pub cursor: Vec3,
    pub last: Option<Cmd>,
    pub keyed: bool,
    pub keyed_had_modal: bool,
    pub on_gizmo: Option<Pos2>,
    pub segments: u32,
    pub adjust: Option<model_ops::Last>,
    pub hidden_on: Option<ObjId>,
    pub pivot: model_ops::Pivot,
    pub snap_to: model_ops::SnapTo,
    pub snap_mark: Option<Vec3>,
    pub first: Option<Elem>,
    pub extruding: Option<(Object, HashSet<usize>)>,
    pub circle: Option<f32>,
    pub clicked: Option<Elem>,
    pub axis: Option<Vec3>,
    pub local_axis: bool,
    pub orient: xform::Orient,
    pub prop_shape: xform::PropShape,
    pub prop_connected: bool,
    pub cursor_turn: Quat,
    pub snap_align: bool,
    pub snap_normal: Option<Vec3>,
    pub over: viewtools::Overlays,
    pub noting: bool,
    pub note_color: Option<[f32; 3]>,
    pub lasso: Option<Vec<Pos2>>,
    pub walk: Option<viewtools::Walk>,
    pub workspace: u8,
    pub favourites: Option<Vec<String>>,
    pub group_at: usize,
    pub group_weight: Option<f32>,
    pub slow_from: Option<Pos2>,
    pub slow_offset: egui::Vec2,
    pub tapped_a: Option<Instant>,
}

impl State {
    pub fn reset_precision(&mut self) {
        self.slow_from = None;
        self.slow_offset = egui::Vec2::ZERO;
    }
    pub fn precise(&mut self, at: Pos2, slow: bool) -> Pos2 {
        if slow {
            let from = *self.slow_from.get_or_insert(at);
            from + self.slow_offset + (at - from) * 0.1
        } else {
            if let Some(from) = self.slow_from.take() {
                self.slow_offset += (from - at) * 0.9;
            }
            at + self.slow_offset
        }
    }
}

pub(super) fn shortest_path(m: &emesh::EMesh, from: Elem, to: Elem) -> Option<Vec<Elem>> {
    fn walk<T: Copy + std::hash::Hash + Eq>(start: T, goals: &[T], next: impl Fn(T) -> Vec<T>) -> Option<Vec<T>> {
        let mut came: HashMap<T, T> = HashMap::new();
        let mut queue = std::collections::VecDeque::from([start]);
        came.insert(start, start);
        while let Some(at) = queue.pop_front() {
            if goals.contains(&at) {
                let mut path = vec![at];
                let mut k = at;
                while k != start {
                    k = came[&k];
                    path.push(k);
                }
                path.reverse();
                return Some(path);
            }
            for n in next(at) {
                if let std::collections::hash_map::Entry::Vacant(slot) = came.entry(n) {
                    slot.insert(at);
                    queue.push_back(n);
                }
            }
        }
        None
    }
    let table = emesh::EdgeTable::build(m);
    let mut near: HashMap<u32, Vec<u32>> = HashMap::new();
    for e in &table.edges {
        near.entry(e.0).or_default().push(e.1);
        near.entry(e.1).or_default().push(e.0);
    }
    for list in near.values_mut() {
        list.sort_unstable();
    }
    let verts = |v: u32| near.get(&v).cloned().unwrap_or_default();
    match (from, to) {
        (Elem::Vert(a), Elem::Vert(b)) => walk(a, &[b], verts).map(|p| p.into_iter().map(Elem::Vert).collect()),
        (Elem::Edge(a), Elem::Edge(b)) => {
            let first = walk(a.0, &[b.0, b.1], verts)?;
            let second = walk(a.1, &[b.0, b.1], verts)?;
            let path = if second.len() < first.len() { second } else { first };
            let mut out = vec![Elem::Edge(a)];
            out.extend(path.windows(2).map(|w| Elem::Edge(emesh::edge_key(w[0], w[1]))));
            out.push(Elem::Edge(b));
            Some(out)
        }
        (Elem::Face(a), Elem::Face(b)) => {
            let mut beside: Vec<Vec<usize>> = vec![vec![]; m.faces.len()];
            for pair in &table.faces {
                if pair[1] != u32::MAX {
                    beside[pair[0] as usize].push(pair[1] as usize);
                    beside[pair[1] as usize].push(pair[0] as usize);
                }
            }
            walk(a, &[b], |f| beside.get(f).cloned().unwrap_or_default()).map(|p| p.into_iter().map(Elem::Face).collect())
        }
        _ => None,
    }
}

pub(super) fn select_less(scene: &BuildScene, sel: &mut Sel) {
    let Some(o) = sel.active().and_then(|i| scene.obj(i)).filter(|o| o.is_mesh()) else { return };
    let m = &o.mesh;
    let table = emesh::EdgeTable::build(m);
    match sel.mode {
        Mode::Vertex | Mode::Edge => {
            let had = sel.sel_verts(m);
            let mut keep = had.clone();
            for e in &table.edges {
                if !had.contains(&e.0) {
                    keep.remove(&e.1);
                }
                if !had.contains(&e.1) {
                    keep.remove(&e.0);
                }
            }
            if sel.mode == Mode::Vertex {
                sel.verts = keep;
            } else {
                sel.edges.retain(|e| keep.contains(&e.0) || keep.contains(&e.1));
                sel.edges.retain(|e| keep.contains(&e.0) && keep.contains(&e.1));
            }
        }
        Mode::Face => {
            let mut edge_of_selection: HashSet<usize> = HashSet::new();
            for pair in &table.faces {
                if pair[1] == u32::MAX {
                    continue;
                }
                let (a, b) = (pair[0] as usize, pair[1] as usize);
                if !sel.faces.contains(&a) {
                    edge_of_selection.insert(b);
                }
                if !sel.faces.contains(&b) {
                    edge_of_selection.insert(a);
                }
            }
            sel.faces.retain(|f| !edge_of_selection.contains(f));
        }
        Mode::Object => {}
    }
    sel.touch();
}

pub(super) fn connect(m: &mut emesh::EMesh, a: u32, b: u32) -> bool {
    let Some(fi) = m.faces.iter().position(|f| {
        let (i, j) = (f.v.iter().position(|v| *v == a), f.v.iter().position(|v| *v == b));
        match (i, j) {
            (Some(i), Some(j)) => {
                let d = i.abs_diff(j);
                d != 1 && d != f.v.len() - 1
            }
            _ => false,
        }
    }) else {
        return false;
    };
    let face = m.faces[fi].clone();
    let n = face.v.len();
    let (i, j) = (face.v.iter().position(|v| *v == a).unwrap_or(0), face.v.iter().position(|v| *v == b).unwrap_or(0));
    let (i, j) = (i.min(j), i.max(j));
    let part = |from: usize, to: usize| {
        let mut part = face.clone();
        let ids: Vec<usize> = (0..=(to + n - from) % n).map(|k| (from + k) % n).collect();
        part.v = ids.iter().map(|&k| face.v[k]).collect();
        part.uv = ids.iter().map(|&k| face.uv[k]).collect();
        part.c = face.c.as_ref().map(|c| ids.iter().map(|&k| c[k]).collect());
        part
    };
    m.faces[fi] = part(i, j);
    m.faces.push(part(j, i));
    true
}

pub(super) fn split_faces(m: &mut emesh::EMesh, faces: &HashSet<usize>) -> usize {
    let shared: HashSet<u32> =
        m.faces.iter().enumerate().filter(|(i, _)| !faces.contains(i)).flat_map(|(_, f)| f.v.iter().copied()).collect();
    let mut copies: HashMap<u32, u32> = HashMap::new();
    let mut picked: Vec<usize> = faces.iter().copied().filter(|f| *f < m.faces.len()).collect();
    picked.sort_unstable();
    for fi in picked {
        for k in 0..m.faces[fi].v.len() {
            let v = m.faces[fi].v[k];
            if shared.contains(&v) {
                let to = match copies.get(&v) {
                    Some(to) => *to,
                    None => {
                        m.verts.push(m.verts[v as usize]);
                        let to = m.verts.len() as u32 - 1;
                        copies.insert(v, to);
                        to
                    }
                };
                m.faces[fi].v[k] = to;
            }
        }
    }
    copies.len()
}

pub(super) fn vertex_normals(m: &emesh::EMesh) -> Vec<Vec3> {
    let mut out = vec![Vec3::ZERO; m.verts.len()];
    for f in &m.faces {
        let n = m.face_normal(f);
        for &v in &f.v {
            out[v as usize] += n;
        }
    }
    out.into_iter().map(|n| n.normalize_or_zero()).collect()
}

fn keeping_children(scene: &mut BuildScene, id: ObjId, change: impl FnOnce(&mut BuildScene)) {
    let kids: Vec<(ObjId, Mat4)> = scene.objects.iter().filter(|k| k.parent == Some(id)).map(|k| (k.id, scene.world_of(k.id))).collect();
    change(scene);
    let parent = scene.world_of(id).inverse();
    for (kid, world) in kids {
        if let Some(k) = scene.obj_mut(kid) {
            k.set_local(parent * world);
        }
    }
}

pub(super) fn own_shape(scene: &BuildScene, ids: &[ObjId]) -> anyhow::Result<()> {
    if let Some(o) = ids.iter().filter_map(|id| scene.obj(*id)).find(|o| o.curve.is_some() || o.text.is_some()) {
        return Err(anyhow::anyhow!("{} is a {}: use Convert to Mesh first", o.name, if o.curve.is_some() { "curve" } else { "text" }));
    }
    match ids.iter().find(|id| !scene.sharers(**id).is_empty()) {
        Some(id) => Err(anyhow::anyhow!(
            "{} shares its shape with another object. Use Make Single User first",
            scene.obj(*id).map_or("This object", |o| o.name.as_str())
        )),
        None => Ok(()),
    }
}
pub(super) fn apply_transform(scene: &mut BuildScene, ids: &[ObjId], location: bool, rotation: bool, scale: bool) -> ops::R {
    own_shape(scene, ids)?;
    let mut done = 0;
    for &id in ids {
        if !scene.obj(id).is_some_and(|o| o.is_mesh()) {
            continue;
        }
        if rotation || scale {
            keeping_children(scene, id, |scene| {
                let Some(o) = scene.obj_mut(id) else { return };
                let uneven = (o.scl[0] - o.scl[1]).abs() > 1e-5 || (o.scl[1] - o.scl[2]).abs() > 1e-5;
                let both = rotation && (scale || uneven);
                let s = Mat4::from_scale(Vec3::from(o.scl));
                let r = Mat4::from_quat(o.quat());
                let bake = if both {
                    r * s
                } else if rotation {
                    r
                } else {
                    s
                };
                let m = o.mesh_mut();
                for p in m.verts.iter_mut() {
                    *p = bake.transform_point3(Vec3::from(*p)).to_array();
                }
                if bake.determinant() < 0.0 {
                    let all: Vec<usize> = (0..m.faces.len()).collect();
                    emesh::flip_faces(m, &all);
                }
                if rotation {
                    o.rot = [0.0; 3];
                }
                if scale || both {
                    o.scl = [1.0; 3];
                }
                o.morphs.clear();
            });
        }
        done += 1;
    }
    if done == 0 {
        return Err(anyhow::anyhow!("Select a mesh object first"));
    }
    if location {
        let chosen = Sel { objs: ids.to_vec(), ..Sel::default() };
        ops::set_anchor(scene, &chosen, ops::Anchor::World)?;
    }
    scene.touch();
    Ok("apply transforms")
}

fn world_selection(scene: &BuildScene, sel: &Sel) -> Vec<Vec3> {
    if sel.mode == Mode::Object {
        return sel.objs.iter().filter(|i| scene.obj(**i).is_some()).map(|i| scene.world_of(*i).transform_point3(Vec3::ZERO)).collect();
    }
    let Some(o) = sel.active().and_then(|i| scene.obj(i)) else { return vec![] };
    let w = scene.world_of(o.id);
    sel.sel_verts(&o.mesh).into_iter().map(|v| w.transform_point3(emesh::v3(o.mesh.verts[v as usize]))).collect()
}
fn middle(points: &[Vec3]) -> Option<Vec3> {
    (!points.is_empty()).then(|| points.iter().copied().sum::<Vec3>() / points.len() as f32)
}

pub(super) fn selection_to(scene: &mut BuildScene, sel: &mut Sel, to: Vec3) -> ops::R {
    let from = middle(&world_selection(scene, sel)).context("Select something first")?;
    let step = to - from;
    if sel.mode == Mode::Object {
        for id in sel.objs.clone() {
            let world = scene.world_of(id);
            let Some(o) = scene.obj(id) else { continue };
            let parent = o.parent.map_or(Mat4::IDENTITY, |p| scene.world_of(p));
            let place = parent.inverse().transform_point3(world.transform_point3(Vec3::ZERO) + step);
            if let Some(o) = scene.obj_mut(id) {
                o.pos = place.to_array();
            }
        }
    } else {
        let id = sel.active().context("Select a mesh")?;
        let local = scene.world_of(id).inverse().transform_vector3(step);
        let o = scene.obj_mut(id).context("Select a mesh")?;
        let picked = sel.sel_verts(&o.mesh);
        let m = o.mesh_mut();
        for v in picked {
            m.verts[v as usize] = (emesh::v3(m.verts[v as usize]) + local).to_array();
        }
    }
    scene.touch();
    Ok("snap")
}

impl BuildTab {
    fn pointer_or_middle(&self, ctx: &egui::Context) -> Pos2 {
        ctx.input(|i| i.pointer.latest_pos()).unwrap_or(self.vp_rect.center())
    }
    pub(super) fn open_menu(&mut self, ctx: &egui::Context, kind: MenuKind) {
        let at = self.pointer_or_middle(ctx);
        self.mk.menu = Some(Popup { kind, at, fresh: true });
    }
    pub(super) fn editing(&self) -> bool {
        self.sel.mode != Mode::Object
    }

    pub(super) fn missing(&self, scene: &BuildScene, needs: Needs) -> Option<&'static str> {
        let mesh = self.sel.active().and_then(|i| scene.obj(i)).is_some_and(|o| o.is_mesh());
        match needs {
            Needs::Nothing => None,
            Needs::Object => {
                (if self.editing() { self.sel.sub_count() == 0 } else { self.sel.objs.is_empty() }).then_some("Select something first")
            }
            Needs::Mesh => (!mesh).then_some("Select a mesh object first"),
            Needs::Edit => (!self.editing()).then_some("Press Tab to edit the mesh first"),
            Needs::EditSel => {
                if !self.editing() {
                    Some("Press Tab to edit the mesh first")
                } else {
                    (self.sel.sub_count() == 0).then_some("Select something first")
                }
            }
        }
    }

    pub(super) fn exec(&mut self, cmd: Cmd, scene: &mut BuildScene, cx: &mut TabCtx, ctx: &egui::Context) {
        if let Cmd::Menu(kind) = cmd {
            self.open_menu(ctx, kind);
            return;
        }
        if let Some(why) = info(cmd).and_then(|i| self.missing(scene, i.3)) {
            self.toast(why);
            return;
        }
        if !matches!(cmd, Cmd::Undo | Cmd::Redo | Cmd::Move | Cmd::Rotate | Cmd::Scale) {
            self.mk.last = Some(cmd);
        }
        let objects = self.sel.objs.clone();
        let edit = self.editing();
        let cursor = self.mk.cursor;
        match cmd {
            Cmd::Menu(_) => {}
            Cmd::Move => self.start_transform(scene, GizmoMode::Translate),
            Cmd::Rotate => self.start_transform(scene, GizmoMode::Rotate),
            Cmd::Scale => self.start_transform(scene, GizmoMode::Scale),
            Cmd::Duplicate => {
                if edit && self.sel.mode != Mode::Face {
                    if let Some(o) = self.sel.active().and_then(|i| scene.obj(i)) {
                        let faces = emesh::faces_of_verts(&o.mesh, &self.sel.sel_verts(&o.mesh), true);
                        if faces.is_empty() {
                            self.toast("Select whole faces to duplicate them");
                            return;
                        }
                        self.sel.clear_sub();
                        self.sel.mode = Mode::Face;
                        self.sel.faces = faces;
                        self.sel.touch();
                    }
                }
                match ops::duplicate(scene, &mut self.sel) {
                    Ok(l) => {
                        self.sel.touch();
                        self.commit(scene, l);
                        self.start_transform(scene, GizmoMode::Translate);
                    }
                    Err(e) => self.toast(format!("{e:#}")),
                }
            }
            Cmd::DuplicateLinked => {
                if edit {
                    self.toast("Linked duplicates are whole objects. Press Tab first");
                    return;
                }
                let from = self.sel.objs.clone();
                match ops::duplicate(scene, &mut self.sel) {
                    Ok(_) => {
                        for (a, b) in from.iter().zip(self.sel.objs.clone()) {
                            scene.link_shape(*a, b);
                        }
                        scene.touch();
                        self.sel.touch();
                        self.commit(scene, "linked duplicate");
                        self.start_transform(scene, GizmoMode::Translate);
                    }
                    Err(e) => self.toast(format!("{e:#}")),
                }
            }
            Cmd::RenderImage => {
                self.still.open = true;
                self.still.status.clear();
            }
            Cmd::WeightPaint => {
                self.set_mode(scene, Mode::Object);
                self.set_tool(Tool::Weights);
                self.side = SideTab::Edit;
                self.hide_side = false;
            }
            Cmd::MakeSingleUser => self.run(scene, |s, sel| {
                let made = sel.objs.iter().filter(|id| s.make_single_user(**id)).count();
                if made == 0 {
                    return Err(anyhow::anyhow!("Nothing selected shares its shape"));
                }
                s.touch();
                Ok("make single user")
            }),
            Cmd::Subdivision(level) => self.set_subdivision(scene, level),
            Cmd::DeleteNow => self.run(scene, ops::delete_selection),
            Cmd::DeleteVerts => self.run(scene, |s, sel| {
                let id = sel.active().context("Select a mesh")?;
                let o = s.obj_mut(id).context("Select a mesh")?;
                let verts = sel.sel_verts(&o.mesh);
                emesh::delete_verts(o.mesh_mut(), &verts);
                o.fix_morphs();
                sel.clear_sub();
                s.touch();
                Ok("delete vertices")
            }),
            Cmd::DeleteEdges => self.run(scene, |s, sel| {
                let id = sel.active().context("Select a mesh")?;
                let o = s.obj_mut(id).context("Select a mesh")?;
                let edges = match sel.mode {
                    Mode::Edge => sel.edges.clone(),
                    Mode::Face => emesh::edges_of_faces(&o.mesh, &sel.faces),
                    _ => emesh::edges_of_verts(&o.mesh, &sel.verts),
                };
                emesh::delete_edges(o.mesh_mut(), &edges);
                o.fix_morphs();
                sel.clear_sub();
                sel.touch();
                s.touch();
                Ok("delete edges")
            }),
            Cmd::DeleteOnlyFaces => self.run(scene, |s, sel| {
                let id = sel.active().context("Select a mesh")?;
                let o = s.obj_mut(id).context("Select a mesh")?;
                let faces =
                    if sel.mode == Mode::Face { sel.faces.clone() } else { emesh::faces_of_verts(&o.mesh, &sel.sel_verts(&o.mesh), true) };
                if faces.is_empty() {
                    return Err(anyhow::anyhow!("Select whole faces first"));
                }
                emesh::delete_only_faces(o.mesh_mut(), &faces);
                o.fix_morphs();
                sel.clear_sub();
                sel.touch();
                s.touch();
                Ok("delete only faces")
            }),
            Cmd::SingleVertex => self.single_vertex(scene),
            Cmd::ModeTo(which) => self.go_to_mode(scene, which),
            Cmd::SetPivot(i) => {
                self.mk.pivot = model_ops::Pivot::ALL[(i as usize).min(model_ops::Pivot::ALL.len() - 1)];
            }
            Cmd::SetOrient(i) => {
                let next = xform::Orient::ALL[(i as usize).min(xform::Orient::ALL.len() - 1)].0;
                self.mk.orient = next;
                self.local_space = next == xform::Orient::Local;
            }
            Cmd::SetFalloff(i) => {
                self.mk.prop_shape = xform::PropShape::ALL[(i as usize).min(xform::PropShape::ALL.len() - 1)].0;
                self.soft_on = true;
            }
            Cmd::Walk => self.start_walk(),
            Cmd::ImportFile => self.ask_import(),
            Cmd::ExportAsk => {
                self.export_asked = true;
                ctx.request_repaint();
            }
            Cmd::Workspace(i) => self.workspace(scene, i),
            Cmd::AddCurve => self.add_curve(scene, "bezier"),
            Cmd::AddText => self.add_text(scene, cx),
            Cmd::AddLattice => self.add_lattice(scene),
            Cmd::ConvertToMesh => self.convert_to_mesh(scene),
            Cmd::WiresToCurve => self.curve_from_wires(scene),
            Cmd::Plus(tool) => self.run_plus(scene, tool),
            Cmd::SeparateMaterial => self.run(scene, |s, sel| {
                let id = sel.active().context("Select a mesh")?;
                let mut made = vec![id];
                loop {
                    let o = s.obj(id).context("Select a mesh")?;
                    let Some(first) = o.mesh.faces.first().map(|f| f.m) else { break };
                    let Some(other) = o.mesh.faces.iter().map(|f| f.m).find(|m| *m != first) else { break };
                    let faces: HashSet<usize> = o.mesh.faces.iter().enumerate().filter(|(_, f)| f.m == other).map(|(i, _)| i).collect();
                    let mut one = Sel { objs: vec![id], mode: Mode::Face, ..Sel::default() };
                    one.faces = faces;
                    ops::separate(s, &mut one)?;
                    made.extend(one.objs);
                    if made.len() > 500 {
                        break;
                    }
                }
                if made.len() < 2 {
                    return Err(anyhow::anyhow!("This mesh uses one material"));
                }
                sel.mode = Mode::Object;
                sel.set_objs(made, s);
                Ok("separate by material")
            }),
            Cmd::DeleteFaces => self.run(scene, |s, sel| {
                let id = sel.active().context("Select a mesh")?;
                let o = s.obj_mut(id).context("Select a mesh")?;
                let faces =
                    if sel.mode == Mode::Face { sel.faces.clone() } else { emesh::faces_of_verts(&o.mesh, &sel.sel_verts(&o.mesh), true) };
                emesh::delete_faces(o.mesh_mut(), &faces);
                o.fix_morphs();
                sel.clear_sub();
                s.touch();
                Ok("delete faces")
            }),
            Cmd::Dissolve => self.run(scene, ops::dissolve_selection),
            Cmd::Join => self.obj_op(scene, panels::ObjOp::Join),
            Cmd::ParentActive => self.obj_op(scene, panels::ObjOp::Parent),
            Cmd::ClearParent => self.obj_op(scene, panels::ObjOp::Unparent),
            Cmd::Hide => {
                if edit {
                    self.hide_elements(scene, false)
                } else {
                    self.obj_op(scene, panels::ObjOp::Hide)
                }
            }
            Cmd::HideOthers => {
                if edit {
                    self.hide_elements(scene, true)
                } else {
                    for o in scene.objects.iter_mut() {
                        if !objects.contains(&o.id) {
                            o.visible = false;
                        }
                    }
                    scene.touch();
                    self.commit(scene, "hide others");
                }
            }
            Cmd::Reveal => {
                if edit {
                    self.reveal_faces(scene, true)
                } else if self.mk.hidden_on.is_some() {
                    self.reveal_faces(scene, false)
                } else {
                    for o in scene.objects.iter_mut() {
                        o.visible = true;
                    }
                    scene.touch();
                    self.commit(scene, "unhide");
                }
            }
            Cmd::Rename => self.begin_rename(scene),
            Cmd::ShadeSmooth => self.obj_op(scene, panels::ObjOp::Smooth),
            Cmd::ShadeFlat => self.obj_op(scene, panels::ObjOp::Flat),
            Cmd::ApplyLocation => self.run(scene, |s, _| apply_transform(s, &objects, true, false, false)),
            Cmd::ApplyRotation => self.run(scene, |s, _| apply_transform(s, &objects, false, true, false)),
            Cmd::ApplyScale => self.run(scene, |s, _| apply_transform(s, &objects, false, false, true)),
            Cmd::ApplyAll => self.run(scene, |s, _| apply_transform(s, &objects, true, true, true)),
            Cmd::ClearLocation | Cmd::ClearRotation | Cmd::ClearScale => {
                if edit {
                    self.toast("Clearing works on whole objects. Press Tab first");
                    return;
                }
                for id in objects {
                    if let Some(o) = scene.obj_mut(id) {
                        match cmd {
                            Cmd::ClearLocation => o.pos = [0.0; 3],
                            Cmd::ClearRotation => o.rot = [0.0; 3],
                            _ => o.scl = [1.0; 3],
                        }
                    }
                }
                scene.touch();
                self.commit(scene, "clear transform");
            }
            Cmd::OriginToGeometry => self.obj_op(scene, panels::ObjOp::Anchor(ops::Anchor::Centre)),
            Cmd::OriginToCursor => self.run(scene, |s, sel| {
                own_shape(s, &sel.objs)?;
                for &id in &sel.objs {
                    let w = s.world_of(id);
                    let Some(o) = s.obj(id).filter(|o| o.is_mesh()) else { continue };
                    let local = w.inverse().transform_point3(cursor);
                    let parent = o.parent.map_or(Mat4::IDENTITY, |p| s.world_of(p));
                    let place = parent.inverse().transform_point3(cursor);
                    keeping_children(s, id, |s| {
                        if let Some(o) = s.obj_mut(id) {
                            let m = o.mesh_mut();
                            for p in m.verts.iter_mut() {
                                *p = (emesh::v3(*p) - local).to_array();
                            }
                            o.pos = place.to_array();
                            o.morphs.clear();
                        }
                    });
                }
                s.touch();
                Ok("origin to cursor")
            }),
            Cmd::GeometryToOrigin => self.run(scene, |s, sel| {
                own_shape(s, &sel.objs)?;
                for &id in &sel.objs {
                    let Some(o) = s.obj_mut(id).filter(|o| o.is_mesh() && !o.mesh.verts.is_empty()) else { continue };
                    let b = o.mesh.bounds();
                    let mid = (b.min + b.max) * 0.5;
                    let m = o.mesh_mut();
                    for p in m.verts.iter_mut() {
                        *p = (emesh::v3(*p) - mid).to_array();
                    }
                    o.morphs.clear();
                }
                s.touch();
                Ok("geometry to origin")
            }),
            Cmd::CursorToOrigin => {
                self.mk.cursor = Vec3::ZERO;
            }
            Cmd::CursorToSelected => {
                if let Some(p) = middle(&world_selection(scene, &self.sel)) {
                    self.mk.cursor = p;
                }
            }
            Cmd::CursorToActive => {
                if let Some(id) = self.sel.active() {
                    self.mk.cursor = if edit {
                        middle(&world_selection(scene, &self.sel)).unwrap_or(cursor)
                    } else {
                        scene.world_of(id).transform_point3(Vec3::ZERO)
                    };
                }
            }
            Cmd::CursorToGrid => {
                let g = scene.grid.max(0.001);
                self.mk.cursor = (cursor / g).round() * g;
            }
            Cmd::SelectionToCursor => self.run(scene, |s, sel| selection_to(s, sel, cursor)),
            Cmd::SelectionToGrid => self.run(scene, ops::snap_to_grid),
            Cmd::MirrorX | Cmd::MirrorY | Cmd::MirrorZ => {
                let axis = shown_axis(
                    self.view.zup,
                    match cmd {
                        Cmd::MirrorX => 0,
                        Cmd::MirrorY => 1,
                        _ => 2,
                    },
                )
                .0;
                self.run(scene, |s, sel| ops::mirror(s, sel, axis));
            }
            Cmd::Extrude => self.extrude_and_move(scene),
            Cmd::ExtrudeIndividual => self.run(scene, |s, sel| ops::extrude_individual(s, sel, 0.25)),
            Cmd::Rip => self.rip_and_move(scene, ctx, false),
            Cmd::RipFill => self.rip_and_move(scene, ctx, true),
            Cmd::VertexBevel => self.start_keyed(scene, ctx, tools::DragKind::VertexBevel),
            Cmd::EdgeSlide => self.start_keyed(scene, ctx, tools::DragKind::Slide),
            Cmd::AdjustLast => match &mut self.mk.adjust {
                Some(last) => last.open = !last.open,
                None => self.toast("Nothing to adjust yet"),
            },
            Cmd::PivotNext => {
                let at = model_ops::Pivot::ALL.iter().position(|p| *p == self.mk.pivot).unwrap_or(0);
                self.mk.pivot = model_ops::Pivot::ALL[(at + 1) % model_ops::Pivot::ALL.len()];
                self.toast(format!("Pivot: {}", self.mk.pivot.label()));
            }
            Cmd::MergeFirst | Cmd::MergeLast => {
                let chosen = if cmd == Cmd::MergeFirst { self.mk.first } else { self.mk.clicked };
                match chosen {
                    Some(Elem::Vert(to)) if self.sel.verts.contains(&to) => {
                        let mut from = self.sel.verts.clone();
                        from.remove(&to);
                        self.run(scene, |s, sel| ops::merge_into(s, sel, &from, to));
                    }
                    _ => self.toast("Click the vertices one by one in vertex mode first"),
                }
            }
            Cmd::Inset => self.start_keyed(scene, ctx, tools::DragKind::Inset),
            Cmd::Bevel => self.start_keyed(scene, ctx, tools::DragKind::Bevel),
            Cmd::ShrinkFatten => self.start_keyed(scene, ctx, tools::DragKind::Fatten),
            Cmd::LoopCut => {
                self.set_tool(Tool::LoopCut);
                self.mk.keyed = true;
                self.mk.keyed_had_modal = false;
                self.cut_n = 1;
                self.loop_prev = None;
            }
            Cmd::Knife => self.set_tool(Tool::Knife),
            Cmd::Subdivide => {
                let before = self.sel.active().and_then(|i| scene.obj(i)).cloned();
                let faces = if self.sel.mode == Mode::Face { self.sel.faces.clone() } else { HashSet::new() };
                let (mode, step) = (self.sel.mode, self.undo_idx);
                self.run(scene, |s, sel| ops::subdivide(s, sel, false));
                if let Some(base) = before.filter(|_| self.undo_idx > step && (mode == Mode::Object || mode == Mode::Face)) {
                    self.remember_adjust(
                        model_ops::Adjust::Subdivide { cuts: 1, smooth: 0.0, fractal: 0.0, seed: 1 },
                        base.id,
                        base,
                        faces,
                        HashSet::new(),
                        HashSet::new(),
                        mode,
                    );
                }
            }
            Cmd::SubdivideSmooth => self.run(scene, |s, sel| ops::subdivide(s, sel, true)),
            Cmd::SmoothVerts => self.mesh_op(scene, panels::MeshOp::Smooth),
            Cmd::Split => self.run(scene, |s, sel| {
                let id = sel.active().context("Select a mesh")?;
                let o = s.obj_mut(id).context("Select a mesh")?;
                let faces =
                    if sel.mode == Mode::Face { sel.faces.clone() } else { emesh::faces_of_verts(&o.mesh, &sel.sel_verts(&o.mesh), true) };
                if faces.is_empty() {
                    return Err(anyhow::anyhow!("Select whole faces to split them off"));
                }
                split_faces(o.mesh_mut(), &faces);
                o.fix_morphs();
                sel.clear_sub();
                sel.mode = Mode::Face;
                sel.faces = faces;
                s.touch();
                Ok("split")
            }),
            Cmd::Connect => self.run(scene, |s, sel| {
                let id = sel.active().context("Select a mesh")?;
                let o = s.obj_mut(id).context("Select a mesh")?;
                let mut verts: Vec<u32> = sel.sel_verts(&o.mesh).into_iter().collect();
                verts.sort_unstable();
                if verts.len() != 2 {
                    return Err(anyhow::anyhow!("Select exactly two vertices on the same face"));
                }
                if !connect(o.mesh_mut(), verts[0], verts[1]) {
                    return Err(anyhow::anyhow!("Those two vertices are not across the same face"));
                }
                o.fix_morphs();
                s.touch();
                Ok("connect")
            }),
            Cmd::Fill => self.mesh_op(scene, panels::MeshOp::Fill),
            Cmd::Bridge => self.mesh_op(scene, panels::MeshOp::Bridge),
            Cmd::MergeCenter => self.mesh_op(scene, panels::MeshOp::MergeCenter),
            Cmd::MergeCollapse => self.mesh_op(scene, panels::MeshOp::Collapse),
            Cmd::MergeDistance => {
                let before = self.sel.active().and_then(|i| scene.obj(i)).cloned();
                let verts = before.as_ref().filter(|_| edit).map(|o| self.sel.sel_verts(&o.mesh)).unwrap_or_default();
                let (mode, step, distance) = (self.sel.mode, self.undo_idx, self.merge_eps);
                self.mesh_op(scene, panels::MeshOp::ByDistance);
                if let Some(base) = before.filter(|_| self.undo_idx > step) {
                    self.remember_adjust(
                        model_ops::Adjust::MergeDistance { distance },
                        base.id,
                        base,
                        HashSet::new(),
                        HashSet::new(),
                        verts,
                        mode,
                    );
                }
            }
            Cmd::MergeCursor => self.run(scene, |s, sel| {
                ops::merge_center(s, sel, false).map(|_| ())?;
                let id = sel.active().context("Select a mesh")?;
                let local = s.world_of(id).inverse().transform_point3(cursor);
                let o = s.obj_mut(id).context("Select a mesh")?;
                if let Some(last) = o.mesh_mut().verts.last_mut() {
                    *last = local.to_array();
                }
                s.touch();
                Ok("merge at cursor")
            }),
            Cmd::SeparateSelection => {
                if self.sel.mode != Mode::Face {
                    if let Some(o) = self.sel.active().and_then(|i| scene.obj(i)) {
                        let faces = emesh::faces_of_verts(&o.mesh, &self.sel.sel_verts(&o.mesh), true);
                        self.sel.clear_sub();
                        self.sel.mode = Mode::Face;
                        self.sel.faces = faces;
                        self.sel.touch();
                    }
                }
                self.run(scene, ops::separate);
            }
            Cmd::SeparateLoose => self.run(scene, |s, sel| {
                let id = sel.active().context("Select a mesh")?;
                let mut made = vec![id];
                loop {
                    let o = s.obj(id).context("Select a mesh")?;
                    if o.mesh.faces.is_empty() {
                        break;
                    }
                    let first = emesh::connected_faces(&o.mesh, 0);
                    if first.len() >= o.mesh.faces.len() {
                        break;
                    }
                    let mut one = Sel { objs: vec![id], mode: Mode::Face, ..Sel::default() };
                    one.faces = first;
                    ops::separate(s, &mut one)?;
                    made.extend(one.objs);
                    if made.len() > 500 {
                        break;
                    }
                }
                if made.len() < 2 {
                    return Err(anyhow::anyhow!("This mesh is one connected piece"));
                }
                sel.mode = Mode::Object;
                sel.set_objs(made, s);
                Ok("separate loose parts")
            }),
            Cmd::Triangulate => self.mesh_op(scene, panels::MeshOp::Triangulate),
            Cmd::TrisToQuads => self.mesh_op(scene, panels::MeshOp::TrisToQuads),
            Cmd::RecalcOutside => self.mesh_op(scene, panels::MeshOp::Recalc),
            Cmd::FlipNormals => self.mesh_op(scene, panels::MeshOp::Flip),
            Cmd::SelectAll => ops::select_all(scene, &mut self.sel),
            Cmd::SelectNone => ops::select_none(scene, &mut self.sel),
            Cmd::Invert => ops::invert(scene, &mut self.sel),
            Cmd::Linked => ops::select_linked(scene, &mut self.sel),
            Cmd::Grow => ops::grow(scene, &mut self.sel),
            Cmd::Shrink => select_less(scene, &mut self.sel),
            Cmd::BoxSelect => {
                self.set_tool(Tool::Select);
                self.box_next = true;
                self.toast("Drag to box select");
            }
            Cmd::CircleSelect => {
                if !edit {
                    self.set_tool(Tool::Select);
                    self.box_next = true;
                    self.toast("Circle select works on mesh parts. Drag to box select objects");
                } else {
                    self.set_tool(Tool::Select);
                    self.mk.circle = Some(30.0);
                }
            }
            Cmd::MarkSeam | Cmd::ClearSeam => {
                let on = cmd == Cmd::MarkSeam;
                self.run(scene, |s, sel| {
                    let id = sel.active().context("Select a mesh")?;
                    let o = s.obj_mut(id).context("Select a mesh")?;
                    let edges: HashSet<emesh::Edge> = match sel.mode {
                        Mode::Edge => sel.edges.clone(),
                        Mode::Face => emesh::edges_of_faces(&o.mesh, &sel.faces),
                        _ => emesh::edges_of_verts(&o.mesh, &sel.verts)
                            .into_iter()
                            .filter(|e| sel.verts.contains(&e.0) && sel.verts.contains(&e.1))
                            .collect(),
                    };
                    if edges.is_empty() {
                        return Err(anyhow::anyhow!("Select edges to cut along first"));
                    }
                    unwrap::mark(o.mesh_mut(), &edges, on);
                    s.touch();
                    Ok(if on { "mark seam" } else { "clear seam" })
                });
            }
            Cmd::Unwrap | Cmd::LightmapPack | Cmd::UvCylinder | Cmd::UvSphere | Cmd::UvFromView => {
                let (right, up) = (self.cam.right(), self.cam.up());
                self.run(scene, |s, sel| {
                    let id = sel.active().context("Select a mesh")?;
                    let local = s.world_of(id).inverse();
                    let o = s.obj_mut(id).context("Select a mesh")?;
                    let faces: Vec<usize> = if sel.mode == Mode::Face && !sel.faces.is_empty() {
                        sel.faces.iter().copied().collect()
                    } else {
                        (0..o.mesh.faces.len()).collect()
                    };
                    let m = o.mesh_mut();
                    match cmd {
                        Cmd::Unwrap => {
                            unwrap::unwrap(m, &faces, 0.005).map_err(String::from).map_err(anyhow::Error::msg)?;
                        }
                        Cmd::LightmapPack => uv_editor::unwrap_grid(m, &faces, 0.004),
                        Cmd::UvCylinder => uv_editor::project_round(m, &faces, 0),
                        Cmd::UvSphere => uv_editor::project_round(m, &faces, 1),
                        _ => uv_editor::project_view(
                            m,
                            &faces,
                            local.transform_vector3(right).normalize_or_zero(),
                            local.transform_vector3(up).normalize_or_zero(),
                        ),
                    }
                    s.touch();
                    Ok("unwrap")
                });
                self.uv.open = true;
            }
            Cmd::UvEditor => self.uv.open = !self.uv.open,
            Cmd::ViewFront => self.cam.set_view(ViewName::Front),
            Cmd::ViewBack => self.cam.set_view(ViewName::Back),
            Cmd::ViewRight => self.cam.set_view(ViewName::Right),
            Cmd::ViewLeft => self.cam.set_view(ViewName::Left),
            Cmd::ViewTop => self.cam.set_view(ViewName::Top),
            Cmd::ViewBottom => self.cam.set_view(ViewName::Bottom),
            Cmd::ViewPersp => self.cam.set_view(ViewName::Persp),
            Cmd::FrameSelected => self.focus(scene),
            Cmd::FrameAll => {
                let keep = std::mem::take(&mut self.sel.objs);
                self.focus(scene);
                self.sel.objs = keep;
            }
            Cmd::LocalView => self.toggle_isolate(scene),
            Cmd::Wireframe => self.view.wire = !self.view.wire,
            Cmd::XRay => {
                self.view.xray = !self.view.xray;
                self.toast(if self.view.xray { "X-ray on" } else { "X-ray off" });
            }
            Cmd::ShadeTextured => self.view.shading = 0,
            Cmd::ShadeUnlit => self.view.shading = 1,
            Cmd::ShadeFlatColor => self.view.shading = 2,
            Cmd::ToggleEdit => {
                if self.curve_target(scene).is_some() {
                    self.set_tool(if self.tool == Tool::Curve { Tool::Select } else { Tool::Curve });
                } else if edit {
                    self.last_edit_mode = self.sel.mode;
                    self.set_tool(Tool::Select);
                    self.set_mode(scene, Mode::Object);
                } else {
                    let m = self.last_edit_mode;
                    self.set_mode(scene, m);
                }
            }
            Cmd::VertexMode => {
                self.set_tool(Tool::Select);
                self.set_mode(scene, Mode::Vertex);
            }
            Cmd::EdgeMode => {
                self.set_tool(Tool::Select);
                self.set_mode(scene, Mode::Edge);
            }
            Cmd::FaceMode => {
                self.set_tool(Tool::Select);
                self.set_mode(scene, Mode::Face);
            }
            Cmd::ToggleSidebar => self.hide_side = !self.hide_side,
            Cmd::ToggleToolbar => self.hide_tools = !self.hide_tools,
            Cmd::ToggleProportional => {
                self.soft_on = !self.soft_on;
                self.toast(if self.soft_on { "Proportional editing on" } else { "Proportional editing off" });
            }
            Cmd::ToggleSnap => {
                self.snap = !self.snap;
                self.toast(if self.snap { "Snapping on" } else { "Snapping off" });
            }
            Cmd::Undo => {
                if !(self.tool == Tool::ModelPaint && self.paint_undo(cx)) {
                    self.do_undo(scene)
                }
            }
            Cmd::Redo => self.do_redo(scene),
        }
    }

    fn start_transform(&mut self, scene: &BuildScene, kind: GizmoMode) {
        if self.grab_ready(scene) {
            self.set_tool(Tool::Select);
            self.modal_kind = kind;
            self.grab_req = true;
        } else {
            self.toast("Select something first");
        }
    }

    fn extrude_and_move(&mut self, scene: &mut BuildScene) {
        let Some(id) = self.sel.active() else { return };
        match self.sel.mode {
            Mode::Face => {
                let w = scene.world_of(id);
                let Some(o) = scene.obj(id) else { return };
                let normal: Vec3 = self.sel.faces.iter().filter_map(|f| o.mesh.faces.get(*f)).map(|f| o.mesh.face_normal(f)).sum();
                let normal = w.transform_vector3(normal).try_normalize();
                let before = scene.obj(id).cloned();
                let faces = self.sel.faces.clone();
                match ops::extrude(scene, &mut self.sel, 0.0) {
                    Ok(l) => {
                        self.mk.extruding = before.map(|b| (b, faces));
                        self.sel.touch();
                        self.commit(scene, l);
                        self.set_tool(Tool::Select);
                        self.mk.axis = normal;
                        self.modal_kind = GizmoMode::Translate;
                        self.grab_req = true;
                    }
                    Err(e) => self.toast(format!("{e:#}")),
                }
            }
            Mode::Edge => {
                let Some(o) = scene.obj_mut(id) else { return };
                let edges = self.sel.edges.clone();
                let m = o.mesh_mut();
                let made = meshtools::extrude_edges(m, &edges, Vec3::ZERO);
                emesh::tidy_wires(m);
                o.fix_morphs();
                scene.touch();
                self.sel.clear_sub();
                self.sel.edges = made;
                self.sel.touch();
                self.commit(scene, "extrude edges");
                self.set_tool(Tool::Select);
                self.modal_kind = GizmoMode::Translate;
                self.grab_req = true;
            }
            Mode::Vertex => {
                let Some(o) = scene.obj(id) else { return };
                let verts = self.sel.verts.clone();
                if verts.is_empty() {
                    self.toast("Select something to extrude");
                    return;
                }
                let whole = emesh::faces_of_verts(&o.mesh, &verts, true);
                if !whole.is_empty() {
                    self.sel.clear_sub();
                    self.sel.mode = Mode::Face;
                    self.sel.faces = whole;
                    self.extrude_and_move(scene);
                    return;
                }
                let Some(o) = scene.obj_mut(id) else { return };
                let edges = emesh::edges_of_verts(&o.mesh, &verts);
                let m = o.mesh_mut();
                let new: HashSet<u32> = if edges.is_empty() {
                    let mut from: Vec<u32> = verts.into_iter().collect();
                    from.sort_unstable();
                    from.into_iter()
                        .map(|v| {
                            let p = m.verts[v as usize];
                            m.verts.push(p);
                            let n = m.verts.len() as u32 - 1;
                            m.add_wire(v, n);
                            n
                        })
                        .collect()
                } else {
                    emesh::verts_of_edges(&meshtools::extrude_edges(m, &edges, Vec3::ZERO))
                };
                emesh::tidy_wires(m);
                o.fix_morphs();
                scene.touch();
                self.sel.clear_sub();
                self.sel.verts = new;
                self.sel.touch();
                self.commit(scene, "extrude vertices");
                self.set_tool(Tool::Select);
                self.modal_kind = GizmoMode::Translate;
                self.grab_req = true;
            }
            Mode::Object => self.toast("Switch to edit mode (Tab) to extrude"),
        }
    }

    pub(super) fn go_to_mode(&mut self, scene: &mut BuildScene, which: u8) {
        if matches!(which, 3 | 5) {
            self.keep_face_mask();
        }
        self.set_tool(Tool::Select);
        match which {
            0 => self.set_mode(scene, Mode::Object),
            1 => {
                if self.curve_target(scene).is_some() {
                    self.set_tool(Tool::Curve);
                } else {
                    let to = if self.last_edit_mode == Mode::Object { Mode::Face } else { self.last_edit_mode };
                    self.set_mode(scene, to);
                }
            }
            _ => {
                self.set_mode(scene, Mode::Object);
                self.set_tool(match which {
                    2 => Tool::Brush,
                    3 => Tool::VPaint,
                    4 => Tool::Weights,
                    _ => Tool::ModelPaint,
                });
                self.side = SideTab::Edit;
            }
        }
    }

    pub(super) fn workspace(&mut self, scene: &mut BuildScene, which: u8) {
        if which == 6 {
            self.enter_animate(scene);
            return;
        }
        self.leave_animate(scene);
        self.mk.workspace = which;
        self.uv.open = false;
        self.still.open = false;
        self.hide_side = false;
        self.hide_tools = false;
        let mesh = self.sel.active().and_then(|i| scene.obj(i)).is_some_and(|o| o.is_mesh());
        match which {
            1 => {
                if mesh {
                    self.go_to_mode(scene, 2)
                } else {
                    self.set_tool(Tool::Brush)
                }
            }
            2 => {
                if mesh {
                    self.go_to_mode(scene, 1);
                    self.set_mode(scene, Mode::Face);
                }
                self.uv.open = true;
                self.uv.sync = true;
            }
            3 => {
                if mesh {
                    self.go_to_mode(scene, 5)
                } else {
                    self.set_tool(Tool::ModelPaint)
                }
            }
            4 => {
                self.go_to_mode(scene, 0);
                self.side = SideTab::Look;
            }
            5 => {
                self.go_to_mode(scene, 0);
                self.set_tool(Tool::Bone);
                self.side = SideTab::Edit;
            }
            7 => {
                self.go_to_mode(scene, 0);
                self.still.open = true;
                self.still.status.clear();
            }
            _ => {
                if mesh {
                    self.go_to_mode(scene, 1);
                } else {
                    self.set_tool(Tool::Select);
                }
                self.side = SideTab::Edit;
            }
        }
    }

    pub(super) fn single_vertex(&mut self, scene: &mut BuildScene) {
        let at = self.mk.cursor;
        if self.sel.mode != Mode::Object {
            let Some(id) = self.sel.active() else { return };
            let local = scene.world_of(id).inverse().transform_point3(at);
            let Some(o) = scene.obj_mut(id) else { return };
            let v = o.mesh_mut().add_vert(local.to_array());
            o.fix_morphs();
            scene.touch();
            self.sel.mode = Mode::Vertex;
            self.sel.clear_sub();
            self.sel.verts.insert(v);
            self.sel.touch();
            self.commit(scene, "add vertex");
        } else {
            let mut m = emesh::EMesh::default();
            m.add_vert([0.0; 3]);
            let name = scene.unique_name("Vertex", None);
            let id = scene.add_mesh_object(&name, m);
            if let Some(o) = scene.obj_mut(id) {
                o.pos = at.to_array();
            }
            scene.touch();
            self.sel.set_objs(vec![id], scene);
            self.commit(scene, "add single vertex");
            self.set_tool(Tool::Select);
            self.set_mode(scene, Mode::Vertex);
            self.sel.verts.insert(0);
            self.sel.touch();
        }
    }
    pub(super) fn favourites(&mut self) -> &mut Vec<String> {
        self.mk.favourites.get_or_insert_with(|| {
            if cfg!(test) {
                vec![]
            } else {
                favourites_path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
            }
        })
    }
    pub(super) fn toggle_favourite(&mut self, name: &str) {
        let list = self.favourites();
        match list.iter().position(|n| n == name) {
            Some(i) => {
                list.remove(i);
            }
            None => list.push(name.to_string()),
        }
        let list = list.clone();
        if !cfg!(test) {
            if let Some(p) = favourites_path() {
                if let Ok(b) = serde_json::to_vec_pretty(&list) {
                    if let Err(e) = std::fs::write(p, b) {
                        self.toast(format!("Could not remember favourites: {e}"));
                    }
                }
            }
        }
    }
    fn menu_list(&mut self, kind: MenuKind) -> (&'static str, Vec<Entry>) {
        if kind == MenuKind::Favourites { ("Quick Favourites", favourite_entries(self.favourites())) } else { entries(kind) }
    }

    pub(super) fn model_key(
        &mut self,
        k: egui::Key,
        m: egui::Modifiers,
        scene: &mut BuildScene,
        cx: &mut TabCtx,
        ctx: &egui::Context,
    ) -> bool {
        use egui::Key as K;
        let ctrl = m.command || m.ctrl;
        let (shift, alt) = (m.shift, m.alt);
        let edit = self.editing();
        let plain = !ctrl && !shift && !alt;
        if let Some(kind) = self.mk.menu.as_ref().map(|m| m.kind) {
            let (_, list) = self.menu_list(kind);
            if let Some(entry) = list.iter().find(|e| e.1 == Some(k)) {
                let cmd = entry.2;
                self.mk.menu = None;
                self.exec(cmd, scene, cx, ctx);
            } else if matches!(k, K::Escape | K::Space) {
                self.mk.menu = None;
            }
            return true;
        }
        if self.mk.circle.is_some() {
            if matches!(k, K::Escape | K::Enter | K::C) {
                self.mk.circle = None;
            }
            return true;
        }
        if self.curve_key(k, m, scene, ctx) {
            return true;
        }
        if self.mk.keyed {
            match k {
                K::Escape => {
                    self.modal_cancel(scene);
                    self.end_keyed();
                }
                K::Enter => self.modal_confirm = true,
                K::Num0 | K::Num1 | K::Num2 | K::Num3 | K::Num4 | K::Num5 | K::Num6 | K::Num7 | K::Num8 | K::Num9 => {
                    self.modal_num.push(k.name().chars().last().unwrap_or('0'))
                }
                K::Period => xform::push_dot(&mut self.modal_num),
                K::Minus => {
                    if self.modal_num.starts_with('-') {
                        self.modal_num.remove(0);
                    } else {
                        self.modal_num.insert(0, '-');
                    }
                }
                K::Backspace => {
                    self.modal_num.pop();
                }
                K::I | K::O | K::E | K::F => self.drag_option(scene, k),
                _ => {}
            }
            return true;
        }
        if self.grab {
            return false;
        }
        if matches!(k, K::Escape | K::Enter | K::Backspace | K::OpenBracket | K::CloseBracket) {
            return false;
        }
        if k == K::Tab {
            if shift && !ctrl {
                self.exec(Cmd::ToggleSnap, scene, cx, ctx);
                return true;
            }
            if ctrl {
                self.open_menu(ctx, MenuKind::PieMode);
                return true;
            }
            return false;
        }
        if edit && !ctrl && !shift && !alt && matches!(k, K::Num1 | K::Num2 | K::Num3) {
            return false;
        }
        let menu = |s: &mut Self, kind: MenuKind| s.open_menu(ctx, kind);
        let cmd: Option<Cmd> = match k {
            K::F3 => {
                let at = self.pointer_or_middle(ctx);
                self.mk.search = Some(Search { text: String::new(), at, pick: 0 });
                None
            }
            K::F2 => Some(Cmd::Rename),
            K::F12 => Some(Cmd::RenderImage),
            K::F9 => Some(Cmd::AdjustLast),
            K::A if shift && !ctrl => {
                self.add_menu = Some(self.pointer_or_middle(ctx));
                None
            }
            K::A if ctrl => {
                if !edit {
                    menu(self, MenuKind::Apply);
                }
                None
            }
            K::A if alt => Some(Cmd::SelectNone),
            K::A => {
                let twice = self.mk.tapped_a.take().is_some_and(|t| t.elapsed().as_secs_f32() < 0.35);
                if twice {
                    Some(Cmd::SelectNone)
                } else {
                    self.mk.tapped_a = Some(Instant::now());
                    Some(Cmd::SelectAll)
                }
            }
            K::B if ctrl && shift => Some(Cmd::VertexBevel),
            K::B if ctrl => Some(Cmd::Bevel),
            K::B if plain => Some(Cmd::BoxSelect),
            K::C if ctrl => {
                if !edit {
                    self.clip = self.sel.objs.iter().filter_map(|i| scene.obj(*i).cloned()).collect();
                    self.toast(format!("Copied {}", self.clip.len()));
                }
                None
            }
            K::C if shift => {
                self.mk.cursor = Vec3::ZERO;
                Some(Cmd::FrameAll)
            }
            K::C => Some(Cmd::CircleSelect),
            K::D if shift => Some(Cmd::Duplicate),
            K::D if alt => Some(Cmd::DuplicateLinked),
            K::E if ctrl => {
                if edit {
                    menu(self, MenuKind::EdgeMenu);
                }
                None
            }
            K::E if alt => {
                if edit {
                    menu(self, MenuKind::Extrude);
                }
                None
            }
            K::E if plain => Some(Cmd::Extrude),
            K::F if ctrl => {
                if edit {
                    menu(self, MenuKind::FaceMenu);
                }
                None
            }
            K::F if plain => Some(if edit { Cmd::Fill } else { Cmd::FrameSelected }),
            K::G if alt => Some(Cmd::ClearLocation),
            K::E if shift && !ctrl && !alt && edit => Some(Cmd::Plus(meshplus::Plus::Crease)),
            K::G if shift && !ctrl && edit => Some(Cmd::Plus(meshplus::Plus::SelectSimilar)),
            K::G if plain => Some(Cmd::Move),
            K::H if alt => Some(Cmd::Reveal),
            K::H if shift => Some(Cmd::HideOthers),
            K::H if plain => Some(Cmd::Hide),
            K::I if ctrl => Some(Cmd::Invert),
            K::I if plain => {
                if edit {
                    Some(Cmd::Inset)
                } else {
                    self.toast("Keyframes: switch to Animate in the top bar, or press I with the Pose tool");
                    None
                }
            }
            K::J if ctrl => Some(Cmd::Join),
            K::J if alt => Some(Cmd::TrisToQuads),
            K::J if plain => Some(Cmd::Connect),
            K::K if plain => Some(Cmd::Knife),
            K::L if ctrl => Some(Cmd::Linked),
            K::L if plain || shift => {
                self.linked_under_pointer(scene, ctx, shift);
                None
            }
            K::M if ctrl => {
                menu(self, MenuKind::Mirror);
                None
            }
            K::M if plain => {
                if edit {
                    menu(self, MenuKind::Merge);
                } else {
                    self.ask_collection(ctx);
                }
                None
            }
            K::N if shift => Some(Cmd::RecalcOutside),
            K::N if alt => {
                menu(self, MenuKind::Normals);
                None
            }
            K::N if plain => Some(Cmd::ToggleSidebar),
            K::O if shift && !ctrl => {
                menu(self, MenuKind::PieFalloff);
                None
            }
            K::O if plain => Some(Cmd::ToggleProportional),
            K::F4 => {
                menu(self, MenuKind::File);
                None
            }
            K::Space if ctrl => {
                let hide = !(self.hide_side && self.hide_tools);
                self.hide_side = hide;
                self.hide_tools = hide;
                None
            }
            K::P if ctrl => Some(Cmd::ParentActive),
            K::P if alt => Some(Cmd::ClearParent),
            K::P if plain => {
                if edit {
                    menu(self, MenuKind::Separate);
                }
                None
            }
            K::R if ctrl => Some(Cmd::LoopCut),
            K::R if alt => Some(Cmd::ClearRotation),
            K::R if shift => match self.mk.last {
                Some(last) => Some(last),
                None => {
                    self.toast("Nothing to repeat yet");
                    None
                }
            },
            K::R if plain => Some(Cmd::Rotate),
            K::S if alt && shift && edit => Some(Cmd::Plus(meshplus::Plus::ToSphere)),
            K::S if alt => Some(if edit { Cmd::ShrinkFatten } else { Cmd::ClearScale }),
            K::S if shift && !ctrl => {
                menu(self, MenuKind::Snap);
                None
            }
            K::S if plain => Some(Cmd::Scale),
            K::T if ctrl => Some(Cmd::Triangulate),
            K::T if plain => Some(Cmd::ToggleToolbar),
            K::U if shift => Some(Cmd::UvEditor),
            K::U if plain => {
                if edit {
                    menu(self, MenuKind::Uv);
                }
                None
            }
            K::V if ctrl => {
                if edit {
                    menu(self, MenuKind::VertexMenu);
                } else {
                    self.paste(scene);
                }
                None
            }
            K::V if alt => {
                if edit {
                    Some(Cmd::RipFill)
                } else {
                    None
                }
            }
            K::V if plain => {
                if edit {
                    Some(Cmd::Rip)
                } else {
                    None
                }
            }
            K::W if plain => {
                self.set_tool(Tool::Select);
                None
            }
            K::Q if plain => {
                if self.favourites().is_empty() {
                    self.toast("No favourites yet: press F3 and click the star beside a tool");
                } else {
                    menu(self, MenuKind::Favourites);
                }
                None
            }
            K::X if ctrl => Some(Cmd::Dissolve),
            K::X if plain => {
                if self.missing(scene, Needs::Object).is_none() {
                    menu(self, if edit { MenuKind::Delete } else { MenuKind::DeleteObjects });
                }
                None
            }
            K::Delete => {
                if edit {
                    menu(self, MenuKind::Delete);
                    None
                } else {
                    Some(Cmd::DeleteNow)
                }
            }
            K::Y if ctrl => Some(Cmd::Redo),
            K::Y if plain => Some(Cmd::Split),
            K::Z if ctrl => Some(if shift { Cmd::Redo } else { Cmd::Undo }),
            K::Z if shift => Some(Cmd::Wireframe),
            K::Z if alt => Some(Cmd::XRay),
            K::Z => {
                menu(self, MenuKind::Shading);
                None
            }
            K::Period if shift => {
                menu(self, MenuKind::PiePivot);
                None
            }
            K::Period => Some(Cmd::FrameSelected),
            K::Comma => {
                menu(self, MenuKind::PieOrient);
                None
            }
            K::Slash => Some(Cmd::LocalView),
            K::Home => Some(Cmd::FrameAll),
            K::Backtick if shift => Some(Cmd::Walk),
            K::Backtick => {
                menu(self, MenuKind::Views);
                None
            }
            K::Equals | K::Plus if ctrl => Some(Cmd::Grow),
            K::Minus if ctrl => Some(Cmd::Shrink),
            K::Num0 | K::Num1 | K::Num2 | K::Num3 | K::Num4 | K::Num5
                if ctrl && !shift && !alt && !edit && self.sel.objs.iter().any(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())) =>
            {
                Some(Cmd::Subdivision(match k {
                    K::Num1 => 1,
                    K::Num2 => 2,
                    K::Num3 => 3,
                    K::Num4 => 4,
                    K::Num5 => 5,
                    _ => 0,
                }))
            }
            K::Num1 => Some(if ctrl { Cmd::ViewBack } else { Cmd::ViewFront }),
            K::Num3 => Some(if ctrl { Cmd::ViewLeft } else { Cmd::ViewRight }),
            K::Num7 => Some(if ctrl { Cmd::ViewBottom } else { Cmd::ViewTop }),
            K::Num5 => {
                if self.cam.view == ViewName::Persp {
                    self.cam.flat = !self.cam.flat;
                } else {
                    self.cam.free();
                    self.cam.flat = false;
                }
                self.cam.through = None;
                self.toast(if self.cam.flat { "Orthographic" } else { "Perspective" });
                None
            }
            K::Num0 => Some(Cmd::ViewPersp),
            K::Num9 => {
                self.cam.set_view(match self.cam.view {
                    ViewName::Front => ViewName::Back,
                    ViewName::Back => ViewName::Front,
                    ViewName::Left => ViewName::Right,
                    ViewName::Right => ViewName::Left,
                    ViewName::Top => ViewName::Bottom,
                    ViewName::Bottom => ViewName::Top,
                    v => v,
                });
                None
            }
            K::Num4 | K::Num6 | K::Num8 | K::Num2 => {
                let step = 15.0f32.to_radians() / 0.006;
                if self.cam.view != ViewName::Persp {
                    self.cam.set_view(ViewName::Persp);
                }
                match k {
                    K::Num4 => self.cam.orbit(step, 0.0),
                    K::Num6 => self.cam.orbit(-step, 0.0),
                    K::Num8 => self.cam.orbit(0.0, step),
                    _ => self.cam.orbit(0.0, -step),
                }
                None
            }
            _ => None,
        };
        if let Some(cmd) = cmd {
            self.exec(cmd, scene, cx, ctx);
        }
        true
    }

    pub(super) fn end_keyed(&mut self) {
        self.mk.keyed = false;
        self.mk.keyed_had_modal = false;
        self.modal_num.clear();
        self.modal_confirm = false;
        let mode = self.sel.mode;
        self.set_tool(Tool::Select);
        self.sel.mode = mode;
    }

    fn linked_under_pointer(&mut self, scene: &BuildScene, ctx: &egui::Context, remove: bool) {
        if !self.editing() {
            return;
        }
        let Some(at) = ctx.input(|i| i.pointer.latest_pos()).filter(|p| self.vp_rect.contains(*p)) else {
            self.toast("Point at a part of the mesh, then press L");
            return;
        };
        let ray = self.ray(self.vp_rect, at);
        let Some(id) = self.sel.active() else { return };
        let Some(face) = self.picker.pick_object(scene, id, ray.0, ray.1).and_then(|h| h.face) else {
            self.toast("Point at a part of the mesh, then press L");
            return;
        };
        let Some(o) = scene.obj(id) else { return };
        let faces = emesh::connected_faces(&o.mesh, face as usize);
        match self.sel.mode {
            Mode::Face => {
                for f in faces {
                    if remove {
                        self.sel.faces.remove(&f);
                    } else {
                        self.sel.faces.insert(f);
                    }
                }
            }
            Mode::Vertex => {
                for v in emesh::verts_of_faces(&o.mesh, &faces) {
                    if remove {
                        self.sel.verts.remove(&v);
                    } else {
                        self.sel.verts.insert(v);
                    }
                }
            }
            _ => {
                for e in emesh::edges_of_faces(&o.mesh, &faces) {
                    if remove {
                        self.sel.edges.remove(&e);
                    } else {
                        self.sel.edges.insert(e);
                    }
                }
            }
        }
        self.sel.touch();
    }

    pub(super) fn circle_input(&mut self, scene: &BuildScene, rect: Rect, ctx: &egui::Context, painter: &egui::Painter) {
        let Some(mut radius) = self.mk.circle else { return };
        if !self.editing() {
            self.mk.circle = None;
            return;
        }
        let (at, down, remove, stop, wheel) = ctx.input(|i| {
            (
                i.pointer.latest_pos(),
                i.pointer.primary_down() || i.pointer.middle_down(),
                i.pointer.middle_down() || i.modifiers.ctrl,
                i.pointer.secondary_pressed(),
                i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y.signum() } else { 0.0 }).sum::<f32>(),
            )
        });
        radius = (radius * 1.15f32.powf(-wheel)).clamp(6.0, 300.0);
        if stop {
            self.mk.circle = None;
            self.no_menu = true;
            return;
        }
        self.mk.circle = Some(radius);
        let Some(at) = at.filter(|p| rect.contains(*p)) else { return };
        painter.circle_stroke(at, radius, egui::Stroke::new(1.5, crate::theme::TEXT));
        painter.text(
            rect.center_top() + vec2(0.0, 32.0),
            Align2::CENTER_TOP,
            "Circle select: drag to select, middle drag removes, wheel resizes, right-click or Esc ends",
            egui::FontId::proportional(crate::theme::text::BODY),
            crate::theme::DECORATION,
        );
        ctx.request_repaint();
        if !down {
            return;
        }
        let Some(id) = self.sel.active() else { return };
        let Some(o) = scene.obj(id) else { return };
        let w = scene.world_of(id);
        let size = Vec2::new(rect.width(), rect.height());
        let cur = Vec2::new(at.x - rect.min.x, at.y - rect.min.y);
        let inside = |p: Vec3| {
            let (s, _, ok) = self.cam.project(w.transform_point3(p), size);
            ok && s.distance(cur) <= radius
        };
        let eye = w.inverse().transform_point3(self.cam.eye());
        let through = self.view.xray;
        let facing = |f: &emesh::Face| through || (o.mesh.face_center(f) - eye).dot(o.mesh.face_normal(f)) < 0.0;
        let seen: HashSet<u32> = o.mesh.faces.iter().filter(|f| facing(f)).flat_map(|f| f.v.iter().copied()).collect();
        let hit = |v: u32| seen.contains(&v) && inside(emesh::v3(o.mesh.verts[v as usize]));
        match self.sel.mode {
            Mode::Vertex => {
                for v in 0..o.mesh.verts.len() as u32 {
                    if hit(v) {
                        if remove {
                            self.sel.verts.remove(&v);
                        } else {
                            self.sel.verts.insert(v);
                        }
                    }
                }
            }
            Mode::Edge => {
                for e in emesh::EdgeTable::build(&o.mesh).edges {
                    if seen.contains(&e.0)
                        && seen.contains(&e.1)
                        && inside((emesh::v3(o.mesh.verts[e.0 as usize]) + emesh::v3(o.mesh.verts[e.1 as usize])) * 0.5)
                    {
                        if remove {
                            self.sel.edges.remove(&e);
                        } else {
                            self.sel.edges.insert(e);
                        }
                    }
                }
            }
            _ => {
                for (i, f) in o.mesh.faces.iter().enumerate() {
                    if facing(f) && inside(o.mesh.face_center(f)) {
                        if remove {
                            self.sel.faces.remove(&i);
                        } else {
                            self.sel.faces.insert(i);
                        }
                    }
                }
            }
        }
        self.sel.touch();
    }

    pub(super) fn draw_cursor(&self, rect: Rect, painter: &egui::Painter) {
        let size = Vec2::new(rect.width(), rect.height());
        let (s, _, ok) = self.cam.project(self.mk.cursor, size);
        if !ok {
            return;
        }
        let c = pos2(rect.min.x + s.x, rect.min.y + s.y);
        if !rect.contains(c) {
            return;
        }
        for k in 0..8 {
            let (a, b) = (k as f32 * std::f32::consts::FRAC_PI_4, (k as f32 + 1.0) * std::f32::consts::FRAC_PI_4);
            painter.line_segment(
                [c + vec2(a.cos(), a.sin()) * 8.0, c + vec2(b.cos(), b.sin()) * 8.0],
                egui::Stroke::new(1.5, if k % 2 == 0 { crate::theme::DANGER } else { crate::theme::TEXT }),
            );
        }
        for d in [vec2(1.0, 0.0), vec2(0.0, 1.0)] {
            painter.line_segment([c - d * 13.0, c - d * 5.0], egui::Stroke::new(1.0, crate::theme::TEXT_SECONDARY));
            painter.line_segment([c + d * 5.0, c + d * 13.0], egui::Stroke::new(1.0, crate::theme::TEXT_SECONDARY));
        }
    }

    pub(super) fn model_popups(&mut self, scene: &mut BuildScene, cx: &mut TabCtx, ctx: &egui::Context) {
        let mut chosen = None;
        let showing = self.mk.menu.as_ref().map(|m| m.kind).map(|kind| self.menu_list(kind));
        if let (Some(menu), Some((title, list))) = (&mut self.mk.menu, showing) {
            let fresh = std::mem::take(&mut menu.fresh);
            let area = if menu.kind.is_pie() {
                pie_menu(ctx, menu.at, title, &list, &mut chosen)
            } else {
                egui::Area::new(egui::Id::unique("model_menu"))
                    .fixed_pos(menu.at + vec2(-12.0, -12.0))
                    .constrain(true)
                    .order(egui::Order::Foreground)
                    .show(ctx, |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.set_width(210.0);
                            ui.label(egui::RichText::new(title).strong());
                            ui.separator();
                            for (label, key, cmd) in &list {
                                let hint = key.map_or(String::new(), |k| {
                                    if k == egui::Key::Enter { "Enter".to_string() } else { k.name().to_string() }
                                });
                                if ui
                                    .add(
                                        crate::theme::kit::Button::new(*label)
                                            .shortcut_text(hint)
                                            .frame_when_inactive(false)
                                            .min_size(egui::vec2(210.0, 0.0)),
                                    )
                                    .clicked()
                                {
                                    chosen = Some(*cmd);
                                }
                            }
                        });
                    })
                    .response
                    .rect
            };
            let away =
                !fresh && ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.expand(4.0).contains(p)));
            if chosen.is_some() || away {
                self.mk.menu = None;
            }
        }
        if let Some(mut search) = self.mk.search.take() {
            let mut keep = true;
            let starred = self.favourites().clone();
            let mut star = None;
            let words: Vec<String> = search.text.to_lowercase().split_whitespace().map(str::to_string).collect();
            let found: Vec<&(Cmd, &str, &str, Needs)> = COMMANDS
                .iter()
                .filter(|c| {
                    let name = c.1.to_lowercase();
                    words.iter().all(|w| name.contains(w))
                })
                .collect();
            let (up, down, enter, escape) = ctx.input_mut(|i| {
                (
                    i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
                )
            });
            if down {
                search.pick += 1;
            }
            if up {
                search.pick = search.pick.saturating_sub(1);
            }
            search.pick = search.pick.min(found.len().saturating_sub(1));
            let area = egui::Area::new(egui::Id::unique("model_search"))
                .fixed_pos(search.at + vec2(-40.0, -16.0))
                .constrain(true)
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_width(330.0);
                        let field = ui.add(
                            crate::theme::kit::TextEdit::singleline(&mut search.text)
                                .id(egui::Id::unique("model_search_text"))
                                .hint_text("Search")
                                .desired_width(f32::INFINITY),
                        );
                        field.request_focus();
                        if field.changed() {
                            search.pick = 0;
                        }
                        egui::ScrollArea::vertical().id_salt("model_search_list").min_scrolled_height(300.0).max_height(300.0).show(
                            ui,
                            |ui| {
                                if found.is_empty() {
                                    ui.label("No tool by that name");
                                }
                                for (i, entry) in found.iter().enumerate() {
                                    let off = self.missing(scene, entry.3);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 2.0;
                                        let r = ui.add(
                                            crate::theme::kit::Button::new(entry.1)
                                                .shortcut_text(entry.2)
                                                .selected(i == search.pick)
                                                .frame_when_inactive(false)
                                                .min_size(egui::vec2(294.0, 0.0)),
                                        );
                                        if i == search.pick && (up || down) {
                                            r.scroll_to_me(None);
                                        }
                                        let r = match off {
                                            Some(why) => r.on_hover_text(why),
                                            None => r,
                                        };
                                        if r.clicked() {
                                            chosen = Some(entry.0);
                                        }
                                        let on = starred.iter().any(|n| n == entry.1);
                                        if ui
                                            .add(
                                                crate::theme::kit::Button::new(
                                                    egui::RichText::new(if on { "★" } else { "☆" }).color(if on {
                                                        crate::theme::ACCENT
                                                    } else {
                                                        crate::theme::TEXT_MUTED
                                                    }),
                                                )
                                                .frame_when_inactive(false)
                                                .min_size(egui::vec2(22.0, 0.0)),
                                            )
                                            .on_hover_text(if on {
                                                "Remove from Quick Favourites (Q)"
                                            } else {
                                                "Add to Quick Favourites (Q)"
                                            })
                                            .clicked()
                                        {
                                            star = Some(entry.1);
                                        }
                                    });
                                }
                            },
                        );
                    });
                });
            if let Some(name) = star {
                self.toggle_favourite(name);
            }
            if enter {
                chosen = found.get(search.pick).map(|e| e.0);
            }
            if escape
                || chosen.is_some()
                || ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p)))
            {
                keep = false;
                ctx.memory_mut(|m| m.surrender_focus(egui::Id::unique("model_search_text")));
            }
            if keep {
                self.mk.search = Some(search);
            }
        }
        if let Some(cmd) = chosen {
            self.exec(cmd, scene, cx, ctx);
        }
        self.collection_popup(scene, ctx);
    }

    pub(super) fn context_items(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        ui.set_min_width(230.0);
        let list: Vec<(&str, Cmd)> = match self.sel.mode {
            Mode::Object => vec![
                ("Duplicate", Cmd::Duplicate),
                ("Duplicate Linked", Cmd::DuplicateLinked),
                ("Make Single User", Cmd::MakeSingleUser),
                ("Rename", Cmd::Rename),
                ("Delete", Cmd::DeleteNow),
                ("Join", Cmd::Join),
                ("Shade Smooth", Cmd::ShadeSmooth),
                ("Shade Flat", Cmd::ShadeFlat),
                ("Origin to Geometry", Cmd::OriginToGeometry),
                ("Origin to 3D Cursor", Cmd::OriginToCursor),
                ("Apply…", Cmd::Menu(MenuKind::Apply)),
                ("Mirror…", Cmd::Menu(MenuKind::Mirror)),
                ("Snap…", Cmd::Menu(MenuKind::Snap)),
                ("Set Parent", Cmd::ParentActive),
                ("Clear Parent", Cmd::ClearParent),
                ("Hide", Cmd::Hide),
            ],
            mode => entries(match mode {
                Mode::Vertex => MenuKind::VertexMenu,
                Mode::Edge => MenuKind::EdgeMenu,
                _ => MenuKind::FaceMenu,
            })
            .1
            .into_iter()
            .map(|e| (e.0, e.2))
            .collect(),
        };
        let ctx = ui.ctx().clone();
        for (label, cmd) in list {
            let known = info(cmd);
            let off = known.and_then(|i| self.missing(scene, i.3));
            let r = ui
                .add_enabled(off.is_none(), crate::theme::kit::Button::new(label).shortcut_text(known.map_or("", |i| i.2)))
                .on_disabled_hover_text(off.unwrap_or(""));
            if r.clicked() {
                self.exec(cmd, scene, cx, &ctx);
                ui.close();
            }
        }
        ui.separator();
        if ui.add(crate::theme::kit::Button::new("Search…").shortcut_text("F3")).clicked() {
            let at = self.pointer_or_middle(&ctx);
            self.mk.search = Some(Search { text: String::new(), at, pick: 0 });
            ui.close();
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/model_keys/tests.rs"]
mod tests;
