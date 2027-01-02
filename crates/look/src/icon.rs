//! Every icon of Kiln, drawn by code. An action has one icon everywhere, and no two icons look the same
//! (`tests/icons.rs`). A new one gets a name here and a drawing in the file of its group.
use crate::colours::{DANGER, DOCK, SUCCESS, TEXT_MUTED, faded};
use crate::sizes::{BADGE, ICON};
use egui::{Color32, Painter, Pos2, Rect, Shape, vec2};
use pen::Pen;

mod actions;
mod draw;
mod model;
mod modules;
mod node_tools;
mod pen;
mod play;
mod signs;
mod things;
mod writing;

/// Makes the list of names, and `Icon::ALL` with all of them.
macro_rules! icons {
    ($($(#[$about:meta])* $name:ident,)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum Icon {
            $($(#[$about])* $name,)*
        }

        impl Icon {
            pub const ALL: &[Icon] = &[$(Icon::$name,)*];

            /// The icon with this name, for what is described without this folder, such as a kind of node.
            pub fn named(name: &str) -> Option<Icon> {
                match name {
                    $(stringify!($name) => Some(Icon::$name),)*
                    _ => None,
                }
            }
        }
    };
}

icons! {
    // What a module is about: `icon/modules.rs`.
    Rig,
    Build,
    Sun,
    Animate,
    Generate,
    Patterns,
    Shaders,
    Nodes,
    Dialogue,
    Music,
    Microphone,
    Tracks,
    Font,
    Library,
    // What a button does: `icon/actions.rs`.
    Save,
    Apply,
    Clear,
    /// For: none, (none), no folder, no date, no collection.
    Nothing,
    /// For: reset, restore, bring back, put back, back to default, back to the default.
    Reset,
    /// For: refresh, reload, restart, reimport, redraw, retry, try again, look again, check again, read the folder again.
    Refresh,
    Loop,
    /// For: undo, revert.
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    /// For: duplicate, make a copy, place another copy.
    Duplicate,
    Rename,
    Edit,
    Replace,
    /// For: search, find.
    Search,
    /// For: select all, pick all.
    SelectAll,
    /// For: deselect, select none, clear selection.
    Deselect,
    /// For: import, load, download, install, clone, pull, fetch.
    Import,
    /// For: export, publish, share, push, send, upload.
    Export,
    Commit,
    /// For: sync, update.
    Sync,
    /// For: delete, remove, discard, uninstall, forget, wipe, empty the, throw away, stop watching.
    Delete,
    /// For: close, cancel, dismiss, quit, exit, not now, no thanks, let go.
    Close,
    /// For: new, add, create, make a, make my, make something.
    Plus,
    /// For: remove from group, remove from tab group.
    Minus,
    /// For: ok, done, confirm, got it, finish, accept, yes.
    Check,
    Create,
    /// For: show, unhide.
    Eye,
    /// For: hide.
    EyeOff,
    Lock,
    Unlock,
    Pin,
    Unpin,
    Link,
    /// For: unlink, unplug, detach, make local.
    Unlink,
    NoteLink,
    LinkedPair,
    /// For: group, back to a plain group.
    Group,
    Ungroup,
    /// For: merge, close gaps.
    Merge,
    Separate,
    /// For: split, show beside.
    Split,
    PopOut,
    /// For: instantiate, place a scene.
    Instance,
    Swap,
    /// For: swap set.
    Switch,
    /// For: crop, trim.
    Crop,
    Grow,
    Shrink,
    Invert,
    /// For: random, randomise, randomize, reroll, shuffle.
    Dice,
    /// For: generate, suggest, fix.
    Sparkle,
    /// For: history, open recent.
    History,
    /// For: settings, preferences, options, import settings, import options, fill settings.
    Gear,
    /// For: help, shortcuts and tips, open documentation, new to.
    Help,
    /// For: about.
    Info,
    /// For: keyboard shortcuts, shortcuts.
    Keyboard,
    /// For: debug.
    Bug,
    /// For: sign out, log out.
    Leave,
    Filter,
    Sort,
    /// For: tidy, arrange.
    Tidy,
    Menu,
    Dots,
    Grip,
    ZoomIn,
    ZoomOut,
    /// For: fit, zoom to fit, frame it, frame the, frame all, frame selected, focus in view.
    Fit,
    /// For: move up, previous match.
    Up,
    /// For: move down, next match, fill down.
    Down,
    /// For: back, previous, move left.
    Left,
    /// For: next, move right, fill right.
    Right,
    Top,
    Bottom,
    /// For: expand, unfold, open every.
    Expand,
    /// For: collapse, fold, close every.
    Collapse,
    /// One canvas on the whole work area, and back.
    FullScreen,
    LeaveFullScreen,
    /// Only this canvas counts.
    Focus,
    // Playing, debugging and animation: `icon/play.rs`.
    /// For: play, run, preview, listen, test, simulate, start debugging, continue.
    Play,
    /// For: run this scene, play this scene, play scene.
    PlayScene,
    /// For: record, listen: press.
    Record,
    Stop,
    Pause,
    StepFrame,
    StepInto,
    StepOut,
    StepOver,
    /// For: back to the start, go to the start.
    SkipStart,
    /// For: go to the end.
    SkipEnd,
    FrameBack,
    FrameOn,
    /// For: key, set key, set keys.
    Key,
    /// For: go to the key before.
    KeyBefore,
    /// For: go to the key after.
    KeyAfter,
    Curve,
    KeyRows,
    OnionSkin,
    Clip,
    Volume,
    Mute,
    Drive,
    Wind,
    Physics,
    // Drawing and painting: `icon/draw.rs`.
    /// For: select, find the open file.
    Select,
    /// A rectangle in dashes.
    SelectBox,
    Move,
    Rotate,
    /// For: rotate left, rotate view left.
    RotateLeft,
    /// For: scale, resize.
    Scale,
    Brush,
    /// For: pencil, draw whole pixels.
    Pencil,
    PaintModel,
    /// For: erase, clear to transparent.
    Eraser,
    /// For: fill.
    Bucket,
    /// A rough stroke to and fro.
    Scribble,
    /// A strip that goes over from clear to full.
    Gradient,
    Lasso,
    Wand,
    Eyedropper,
    Pen,
    PenNib,
    Highlighter,
    Knife,
    PaintDots,
    VertexColour,
    Liquid,
    Mask,
    Opacity,
    Blend,
    Outline,
    Flame,
    Effect,
    EffectLayer,
    Layers,
    Paper,
    Pressure,
    Tilt,
    Radial,
    Kaleidoscope,
    Wrap,
    /// For: flip view.
    Flip,
    /// For: mirror, flip horizontal, flip horizontally, flip left-right.
    Mirror,
    /// For: flip vertical, flip vertically, flip top-bottom, mirror y.
    MirrorDown,
    Silhouette,
    Saturation,
    ColourBlind,
    Variations,
    /// For: edit points of a shape.
    Polygon,
    /// A gradient of square rings.
    Diamond,
    /// For: draw a line, line ruler.
    Line,
    Rect,
    Ellipse,
    Pixels,
    Grid,
    Snap,
    SnapEdges,
    SnapSurface,
    Rulers,
    Guides,
    Measure,
    Scatter,
    Hand,
    // Models, bones and levels: `icon/model.rs`.
    Cube,
    WireCube,
    Box,
    Face,
    Edge,
    Vertex,
    Extrude,
    Inset,
    Bevel,
    LoopCut,
    Subdivide,
    /// For: hide beyond.
    Hole,
    Door,
    Corridor,
    Room,
    Uv,
    Sculpt,
    Mesh,
    Wireframe,
    Weights,
    /// For: pin to bone, pin selected layers, edit bones.
    Bone,
    Pose,
    Pivot,
    OwnPivot,
    Centre,
    Axes,
    Light,
    Fog,
    Camera,
    CameraView,
    Anchor,
    Collider,
    Trigger,
    Spawn,
    Decal,
    // Text, tables and pages: `icon/writing.rs`.
    Text,
    Heading,
    Bold,
    Italic,
    Bullets,
    Numbered,
    Checkbox,
    Quote,
    Code,
    Columns,
    Table,
    AlignLeft,
    AlignCentre,
    AlignRight,
    AlignJustify,
    AlignTop,
    AlignMiddle,
    AlignBottom,
    Indent,
    Outdent,
    LineSpacing,
    RowsCompact,
    Rows,
    RowsLarge,
    Portrait,
    Landscape,
    DistributeAcross,
    DistributeDown,
    /// For: bring forward, bring to front.
    ToFront,
    /// For: send backward, send to back.
    ToBack,
    Connector,
    // Things: `icon/things.rs`.
    Entity,
    Note,
    Folder,
    /// For: open, browse, choose, go to, show in.
    Open,
    Image,
    Assets,
    Script,
    Terminal,
    Book,
    Tag,
    Flag,
    Star,
    Bolt,
    Chip,
    Crown,
    Phone,
    Globe,
    Frame,
    Gauge,
    Plug,
    /// For: sign in, log in.
    User,
    Team,
    Board,
    Calendar,
    Roadmap,
    Archive,
    Docks,
    Sliders,
    Chart,
    Git,
    Variable,
    Function,
    Condition,
    Fork,
    Jump,
    Finish,
    // How something stands: `icon/signs.rs`.
    Warning,
    Error,
    /// For: none yet.
    Empty,
    Dashed,
    // Tools for one thing of a scene: `icon/node_tools.rs`.
    ColliderExact,
    ColliderConvex,
    ColliderSimple,
    ColliderSeveral,
    ColliderBox,
    ColliderSphere,
    ColliderCapsule,
    ColliderCylinder,
    ColliderRect,
    ColliderCircle,
    ColliderPill,
    ColliderPolygon,
    ShapeKind,
    /// For: fit to mesh, fit to picture.
    FitShape,
    HitLayers,
    WalkArea,
    Unwrap,
    Bake,
    SizeIn,
    WrapIn,
    WrapMargin,
    WrapCentre,
    WrapRatio,
    WrapScroll,
    WrapColumn,
    WrapRow,
    WrapGrid,
    WrapPanel,
    Ratio,
    /// For: fit children.
    FitRatio,
    ShadowShape,
    TurnInto,
    Frames,
    PointMove,
    /// For: add points.
    PointAdd,
    /// For: remove points.
    PointRemove,
    /// For: close path.
    PathClose,
    BoneAdd,
    FloorLevel,
    /// For: fit visible area.
    FitArea,
    Emit,
    CornerView,
    MatchView,
    Limits,
    Reach,
    BlockAdd,
    BlockCut,
    BlockOverlap,
    TileTurn,
    Children,
}

impl Icon {
    /// Draws the icon at its usual size, with its middle at `centre`.
    pub fn draw(self, painter: &Painter, centre: Pos2, colour: Color32) {
        self.draw_sized(painter, centre, colour, ICON);
    }

    /// Draws the icon `size` wide.
    pub fn draw_sized(self, painter: &Painter, centre: Pos2, colour: Color32, size: f32) {
        painter.extend(self.shapes(painter, centre, colour, size));
    }

    /// Draws the icon small in the bottom right corner of a picture, on a dark ground so that it shows on any picture.
    /// Answers where it is, for its tooltip.
    pub fn draw_badge(self, painter: &Painter, picture: Rect, colour: Color32) -> Rect {
        let badge = Rect::from_min_size(picture.right_bottom() - vec2(BADGE, BADGE), vec2(BADGE, BADGE));
        painter.rect_filled(badge, 3.0, faded(DOCK, 217));
        self.draw_sized(painter, badge.center(), colour, BADGE);
        badge
    }

    /// The colour of the icon on a control: what deletes, stops or records is red and what plays is green, unless the
    /// control is off. The others keep the colour they are given.
    pub fn ink(self, colour: Color32) -> Color32 {
        match self {
            _ if colour == TEXT_MUTED => colour,
            Icon::Delete | Icon::Stop | Icon::Record => DANGER,
            Icon::Play => SUCCESS,
            _ => colour,
        }
    }

    /// The shapes of the icon. `painter` only measures letters.
    pub fn shapes(self, painter: &Painter, centre: Pos2, colour: Color32, size: f32) -> Vec<Shape> {
        let mut pen = Pen::new(painter, colour);
        let files =
            [modules::draw, actions::draw, play::draw, draw::draw, model::draw, writing::draw, things::draw, signs::draw, node_tools::draw];
        // One of the files has it: a test draws them all.
        let _ = files.iter().any(|draw| draw(self, &mut pen));
        pen.finish(centre, size / ICON)
    }
}
