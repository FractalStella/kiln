//! Which icon an action has: one table for every module, so an action looks the same everywhere and no two share a
//! drawing. A new action goes in `ACTIONS` first, then its icon is drawn in `draw` (or in `glyphs.rs`).
use super::*;

/// The icon of each action, and the words a label of that action begins with (lower case). The longest match wins, so
/// "keyboard shortcuts" is not a "key". An action without a clear picture is not here and shows none.
pub(super) const ACTIONS: &[(&str, &[&str])] = &[
    ("save", &["save"]),
    ("plus", &["new", "add", "create", "make a", "make my", "make something"]),
    ("delete", &["delete", "remove", "discard", "don't save", "uninstall", "forget", "wipe", "empty the", "throw away", "stop watching"]),
    ("close", &["close", "cancel", "dismiss", "quit", "exit", "not now", "no thanks", "let go"]),
    ("clear", &["clear"]),
    ("eraser", &["erase", "clear to transparent"]),
    ("minus", &["remove from group", "remove from tab group"]),
    ("none", &["none", "(none)", "no folder", "no date", "no collection"]),
    ("apply", &["apply"]),
    ("check", &["ok", "done", "confirm", "got it", "finish", "accept", "yes"]),
    ("undo", &["undo", "revert"]),
    ("redo", &["redo"]),
    ("reset", &["reset", "restore", "bring back", "put back", "back to default", "back to the default"]),
    (
        "refresh",
        &["refresh", "reload", "restart", "reimport", "redraw", "retry", "try again", "look again", "check again", "read the folder again"],
    ),
    ("sync", &["sync", "update"]),
    ("cut", &["cut"]),
    ("copy", &["copy"]),
    ("paste", &["paste"]),
    ("duplicate", &["duplicate", "make a copy", "place another copy"]),
    ("rename", &["rename"]),
    ("edit", &["edit"]),
    ("search", &["search", "find"]),
    ("replace", &["replace"]),
    ("select", &["select", "find the open file"]),
    ("select_all", &["select all", "pick all"]),
    ("deselect", &["deselect", "select none", "clear selection"]),
    ("open", &["open", "browse", "choose", "go to", "show in"]),
    ("stamp", &["clone stamp"]),
    ("import", &["import", "load", "download", "install", "clone", "pull", "fetch"]),
    ("export", &["export", "publish", "share", "push", "send", "upload"]),
    ("commit", &["commit"]),
    ("play", &["play", "run", "preview", "listen", "test", "simulate", "start debugging", "continue"]),
    ("play_scene", &["run this scene", "play this scene", "play scene"]),
    ("stop", &["stop"]),
    ("pause", &["pause"]),
    ("record", &["record", "listen: press"]),
    ("key", &["key", "set key", "set keys"]),
    ("eye", &["show", "unhide"]),
    ("eye_off", &["hide"]),
    ("lock", &["lock"]),
    ("unlock", &["unlock"]),
    ("pin", &["pin"]),
    ("bone", &["pin to bone", "pin selected layers", "edit bones"]),
    ("hole", &["hide beyond"]),
    ("unpin", &["unpin"]),
    ("group", &["group", "back to a plain group"]),
    ("ungroup", &["ungroup"]),
    ("merge", &["merge", "close gaps"]),
    ("link", &["link"]),
    ("unlink", &["unlink", "unplug", "detach", "make local"]),
    ("instance", &["instantiate", "place a scene"]),
    ("zoom_in", &["zoom in"]),
    ("zoom_out", &["zoom out"]),
    ("up", &["move up", "previous match"]),
    ("down", &["move down", "next match", "fill down"]),
    ("left", &["back", "previous", "move left"]),
    ("right", &["next", "move right", "fill right"]),
    ("skip_start", &["back to the start", "go to the start"]),
    ("empty", &["none yet"]),
    ("key_before", &["go to the key before"]),
    ("key_after", &["go to the key after"]),
    ("skip_end", &["go to the end"]),
    ("to_front", &["bring forward", "bring to front"]),
    ("to_back", &["send backward", "send to back"]),
    ("expand", &["expand", "unfold", "open every"]),
    ("collapse", &["collapse", "fold", "close every"]),
    ("sort", &["sort"]),
    ("filter", &["filter"]),
    ("tidy", &["tidy", "arrange"]),
    ("distribute_across", &["distribute across"]),
    ("distribute_down", &["distribute down"]),
    ("mirror", &["mirror", "flip view", "flip horizontal", "flip horizontally", "flip left-right"]),
    ("mirror_h", &["flip vertical", "flip vertically", "flip top-bottom", "mirror y"]),
    ("swap", &["swap"]),
    ("switch", &["swap set"]),
    ("poly", &["edit points of a shape"]),
    ("point_add", &["add points"]),
    ("point_remove", &["remove points"]),
    ("path_close", &["close path"]),
    ("rotate", &["rotate"]),
    ("rotate_left", &["rotate left", "rotate view left"]),
    ("scale", &["scale", "resize"]),
    ("fit", &["fit", "zoom to fit", "frame it", "frame the", "frame all", "frame selected", "focus in view"]),
    ("fit_shape", &["fit to mesh", "fit to picture", "fit the simple mesh"]),
    ("fit_area", &["fit visible area"]),
    ("fit_ratio", &["fit children"]),
    ("crop", &["crop", "trim"]),
    ("grow", &["grow"]),
    ("shrink", &["shrink"]),
    ("invert", &["invert"]),
    ("bucket", &["fill"]),
    ("filled_layer", &["fill layer"]),
    ("split", &["split", "show beside"]),
    ("pop_out", &["pop out"]),
    ("dice", &["random", "randomise", "randomize", "reroll", "shuffle"]),
    ("sparkle", &["generate", "suggest", "fix"]),
    ("measure", &["measure"]),
    ("history", &["history", "open recent"]),
    ("gear", &["settings", "preferences", "options", "import settings", "import options", "fill settings"]),
    ("help", &["help", "shortcuts and tips", "open documentation", "new to"]),
    ("info", &["about"]),
    ("keyboard", &["keyboard shortcuts", "shortcuts"]),
    ("bug", &["debug"]),
    ("user", &["sign in", "log in"]),
    ("leave", &["sign out", "log out"]),
];

/// The icon of the action a label names, or "" when it names none. Only how the label begins counts: "Close other tabs"
/// closes, whatever it closes.
pub fn action_icon(label: &str) -> &'static str {
    let label = label.trim_start();
    // "+ Language": the plus says it adds one.
    if label.starts_with("+ ") {
        return "plus";
    }
    let begins = |words: &str| {
        let bytes = label.as_bytes();
        bytes.len() >= words.len()
            && bytes[..words.len()].eq_ignore_ascii_case(words.as_bytes())
            && !label[words.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '-')
    };
    let mut best = ("", 0);
    for (icon, starts) in ACTIONS {
        for words in *starts {
            if words.len() > best.1 && begins(words) {
                best = (icon, words.len());
            }
        }
    }
    best.0
}

/// Draws the icon `id` for a box of `size::ICON` around `c`, or says that it is not one of these.
pub(super) fn draw(p: &Painter, id: &str, c: Pos2, col: Color32) -> bool {
    use std::f32::consts::PI;
    let st = Stroke::new(1.5, col);
    let thin = Stroke::new(1.1, col);
    let soft = a(col, 70);
    let pt = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    let line = |points: &[(f32, f32)], s: Stroke| {
        p.add(Shape::line(points.iter().map(|q| pt(q.0, q.1)).collect(), s));
    };
    let shape = |points: &[(f32, f32)], fill: Color32, s: Stroke| {
        p.add(Shape::convex_polygon(points.iter().map(|q| pt(q.0, q.1)).collect(), fill, s));
    };
    let frame = |x: f32, y: f32, w: f32, h: f32, r: f32, s: Stroke| {
        p.rect_stroke(Rect::from_min_size(pt(x, y), vec2(w, h)), r, s, StrokeKind::Inside);
    };
    let block = |x: f32, y: f32, w: f32, h: f32, fill: Color32| {
        p.rect_filled(Rect::from_min_size(pt(x, y), vec2(w, h)), 1.0, fill);
    };
    let dot = |x: f32, y: f32, r: f32| {
        p.circle_filled(pt(x, y), r, col);
    };
    // From `from` to `to`, in radians clockwise from the right.
    let arc = |x: f32, y: f32, r: f32, from: f32, to: f32, s: Stroke| {
        let at = |i: usize| from + (to - from) * i as f32 / 16.0;
        p.add(Shape::line((0..=16).map(|i| pt(x + r * at(i).cos(), y + r * at(i).sin())).collect(), s));
    };
    // The open head of an arrow whose tip is at `x`, `y` and which points along `dx`, `dy`.
    let head = |x: f32, y: f32, dx: f32, dy: f32, s: Stroke| {
        const SIZE: f32 = 3.0;
        let back = (x - dx * SIZE, y - dy * SIZE);
        line(&[(back.0 - dy * SIZE, back.1 + dx * SIZE), (x, y), (back.0 + dy * SIZE, back.1 - dx * SIZE)], s);
    };
    let eye = || {
        for half in [-1.0, 1.0] {
            let lid = (0..=12).map(|i| i as f32 / 12.0).map(|t| pt(-7.0 + 14.0 * t, half * 4.4 * (t * PI).sin()));
            p.add(Shape::line(lid.collect(), st));
        }
    };
    let slash = || line(&[(-5.5, -6.0), (6.0, 6.5)], st);
    let pushpin = || {
        shape(&[(-3.0, -6.5), (3.0, -6.5), (2.4, -0.5), (-2.4, -0.5)], soft, st);
        line(&[(-5.0, 0.0), (5.0, 0.0)], st);
        line(&[(0.0, 0.0), (0.0, 6.5)], st);
    };
    let dashes = || {
        for k in [-7.0, -1.75, 3.5] {
            line(&[(k, -7.0), (k + 3.5, -7.0)], thin);
            line(&[(k, 7.0), (k + 3.5, 7.0)], thin);
            line(&[(-7.0, k), (-7.0, k + 3.5)], thin);
            line(&[(7.0, k), (7.0, k + 3.5)], thin);
        }
    };
    match id {
        "save" => {
            line(&[(-6.5, -6.5), (3.5, -6.5), (6.5, -3.5), (6.5, 6.5), (-6.5, 6.5), (-6.5, -7.2)], st);
            frame(-3.0, -6.5, 5.5, 4.0, 0.0, thin);
            block(-3.8, 1.0, 7.6, 5.5, soft);
            frame(-3.8, 1.0, 7.6, 5.5, 0.0, thin);
        }
        "apply" => {
            line(&[(0.0, -7.0), (0.0, 1.0)], st);
            head(0.0, 1.5, 0.0, 1.0, st);
            block(-6.5, 4.0, 13.0, 3.0, soft);
            frame(-6.5, 4.0, 13.0, 3.0, 0.0, thin);
        }
        "clear" => {
            p.circle_filled(c, 6.8, soft);
            p.circle_stroke(c, 6.8, thin);
            line(&[(-2.6, -2.6), (2.6, 2.6)], st);
            line(&[(-2.6, 2.6), (2.6, -2.6)], st);
        }
        "none" => {
            p.circle_stroke(c, 6.3, st);
            line(&[(-4.4, 4.4), (4.4, -4.4)], st);
        }
        "reset" => {
            arc(0.0, 0.5, 5.6, -PI * 0.75, PI * 0.95, st);
            line(&[(-4.4, -7.0), (-4.2, -3.2), (-0.4, -3.4)], st);
            dot(0.0, 0.5, 1.5);
        }
        "refresh" => {
            arc(0.0, 0.5, 5.6, 0.15, PI * 1.75, st);
            line(&[(4.4, -7.0), (4.2, -3.2), (0.4, -3.4)], st);
        }
        "loop" => {
            line(&[(-6.5, 0.5), (-6.5, -3.5), (5.8, -3.5)], st);
            head(6.8, -3.5, 1.0, 0.0, st);
            line(&[(6.5, -0.5), (6.5, 3.5), (-5.8, 3.5)], st);
            head(-6.8, 3.5, -1.0, 0.0, st);
        }
        "rotate" => {
            frame(-3.0, -1.2, 6.0, 6.0, 0.5, thin);
            arc(0.0, 1.6, 7.2, -PI * 0.92, -PI * 0.12, st);
            line(&[(7.4, -4.6), (6.9, -0.9), (3.3, -1.8)], st);
        }
        "rotate_left" => {
            frame(-3.0, -1.2, 6.0, 6.0, 0.5, thin);
            arc(0.0, 1.6, 7.2, -PI * 0.88, -PI * 0.08, st);
            line(&[(-7.4, -4.6), (-6.9, -0.9), (-3.3, -1.8)], st);
        }
        "cut" => {
            p.circle_stroke(pt(-3.6, 4.4), 2.3, st);
            p.circle_stroke(pt(3.6, 4.4), 2.3, st);
            line(&[(-2.4, 2.4), (3.6, -7.0)], st);
            line(&[(2.4, 2.4), (-3.6, -7.0)], st);
        }
        "copy" => {
            line(&[(-2.5, 3.5), (-6.0, 3.5), (-6.0, -7.0), (2.5, -7.0), (2.5, -3.8)], thin);
            block(-2.5, -3.5, 8.5, 10.5, soft);
            frame(-2.5, -3.5, 8.5, 10.5, 1.0, st);
            line(&[(-0.2, 0.0), (3.8, 0.0)], thin);
            line(&[(-0.2, 3.2), (3.8, 3.2)], thin);
        }
        "duplicate" => {
            line(&[(-3.2, 3.2), (-6.5, 3.2), (-6.5, -6.5), (3.2, -6.5), (3.2, -3.4)], thin);
            frame(-3.2, -3.2, 10.0, 10.0, 1.0, st);
            line(&[(1.8, -0.8), (1.8, 4.4)], st);
            line(&[(-0.8, 1.8), (4.4, 1.8)], st);
        }
        "rename" => {
            line(&[(0.0, -4.0), (-7.0, -4.0), (-7.0, 4.0), (0.0, 4.0)], thin);
            line(&[(6.0, -4.0), (7.3, -4.0), (7.3, 4.0), (6.0, 4.0)], thin);
            line(&[(3.0, -6.5), (3.0, 6.5)], st);
            line(&[(1.0, -7.0), (5.0, -7.0)], thin);
            line(&[(1.0, 7.0), (5.0, 7.0)], thin);
            line(&[(-4.4, 0.0), (0.0, 0.0)], st);
        }
        "edit" => {
            line(&[(0.5, -5.5), (-6.5, -5.5), (-6.5, 6.8), (5.5, 6.8), (5.5, 0.5)], thin);
            shape(&[(-2.5, 2.8), (-1.8, -0.2), (4.8, -7.0), (7.2, -4.7), (0.5, 2.1)], soft, st);
        }
        "replace" => {
            frame(-7.0, -7.0, 5.5, 5.5, 0.5, st);
            block(1.5, 1.5, 5.5, 5.5, col);
            line(&[(1.0, -4.5), (4.5, -4.5), (4.5, -0.8)], thin);
            line(&[(2.8, -2.4), (4.5, -0.5), (6.2, -2.4)], thin);
            line(&[(-1.0, 4.5), (-4.5, 4.5), (-4.5, 0.8)], thin);
            line(&[(-2.8, 2.4), (-4.5, 0.5), (-6.2, 2.4)], thin);
        }
        "select_all" => {
            dashes();
            block(-4.0, -4.0, 8.0, 8.0, a(col, 170));
        }
        "deselect" => {
            dashes();
            line(&[(-2.8, -2.8), (2.8, 2.8)], st);
            line(&[(-2.8, 2.8), (2.8, -2.8)], st);
        }
        "commit" => {
            p.circle_stroke(c, 3.4, st);
            line(&[(-7.5, 0.0), (-3.4, 0.0)], st);
            line(&[(3.4, 0.0), (7.5, 0.0)], st);
        }
        "eye" => {
            eye();
            dot(0.0, 0.0, 2.3);
        }
        "eye_off" => {
            eye();
            slash();
        }
        "lock" | "unlock" => {
            let shut = id == "lock";
            block(-5.0, -0.5, 10.0, 7.5, if shut { a(col, 130) } else { a(col, 20) });
            frame(-5.0, -0.5, 10.0, 7.5, 1.0, st);
            // Open, the shackle swings out over the side.
            let x = if shut { 0.0 } else { 5.0 };
            arc(x, -3.4, 3.0, -PI, 0.0, st);
            line(&[(x - 3.0, -3.4), (x - 3.0, -0.5)], st);
            line(&[(x + 3.0, -3.4), (x + 3.0, if shut { -0.5 } else { -2.0 })], st);
        }
        "pin" => pushpin(),
        "unpin" => {
            pushpin();
            slash();
        }
        "group" | "ungroup" => {
            if id == "group" {
                frame(-6.0, -6.0, 12.0, 12.0, 0.0, thin);
                for (x, y) in [(-7.4, -7.4), (4.4, -7.4), (-7.4, 4.4), (4.4, 4.4)] {
                    block(x, y, 3.0, 3.0, col);
                }
                block(-3.4, -3.4, 4.4, 4.4, soft);
                block(-1.0, -1.0, 4.4, 4.4, a(col, 170));
            } else {
                frame(-7.2, -7.2, 6.6, 6.6, 0.0, st);
                frame(0.6, 0.6, 6.6, 6.6, 0.0, st);
                line(&[(2.6, -2.6), (6.0, -6.0)], thin);
                line(&[(-2.6, 2.6), (-6.0, 6.0)], thin);
            }
        }
        "unlink" => {
            line(&[(-1.5, -4.0), (0.8, -6.3), (4.0, -6.8), (6.8, -4.0), (6.3, -0.8), (4.0, 1.5)], st);
            line(&[(1.5, 4.0), (-0.8, 6.3), (-4.0, 6.8), (-6.8, 4.0), (-6.3, 0.8), (-4.0, -1.5)], st);
            line(&[(-6.8, -6.8), (-4.2, -4.2)], thin);
            line(&[(4.2, 4.2), (6.8, 6.8)], thin);
        }
        "instance" => {
            frame(-7.0, -7.0, 14.0, 14.0, 1.5, thin);
            block(-0.5, -0.5, 6.0, 6.0, a(col, 170));
            line(&[(-4.8, -4.8), (-1.8, -1.8)], st);
            line(&[(-1.6, -4.6), (-1.6, -1.6), (-4.6, -1.6)], st);
        }
        "to_front" => {
            frame(-7.0, -7.0, 8.0, 8.0, 0.5, thin);
            block(-2.5, -2.5, 9.5, 9.5, col);
        }
        "to_back" => {
            block(-7.0, -7.0, 9.5, 9.5, a(col, 110));
            block(-1.0, -1.0, 8.0, 8.0, DOCK);
            frame(-1.0, -1.0, 8.0, 8.0, 0.5, st);
        }
        "expand" | "collapse" => {
            line(&[(-6.0, 0.0), (6.0, 0.0)], thin);
            let (tip, wing) = if id == "expand" { (7.0, 4.0) } else { (3.0, 6.0) };
            for way in [-1.0, 1.0] {
                line(&[(-3.2, way * wing), (0.0, way * tip), (3.2, way * wing)], st);
            }
        }
        "filter" => shape(&[(-6.8, -6.0), (6.8, -6.0), (1.6, 0.6), (1.6, 4.6), (-1.6, 6.8), (-1.6, 0.6)], a(col, 0), st),
        "tidy" => {
            for (x, y) in [(-6.8, -6.8), (0.8, -6.8), (-6.8, 0.8)] {
                block(x, y, 6.0, 6.0, soft);
                frame(x, y, 6.0, 6.0, 0.5, thin);
            }
            line(&[(1.2, 4.0), (3.2, 6.2), (7.2, 1.4)], st);
        }
        "distribute_across" => {
            line(&[(-7.0, -6.5), (-7.0, 6.5)], st);
            line(&[(7.0, -6.5), (7.0, 6.5)], st);
            block(-2.0, -4.5, 4.0, 9.0, a(col, 170));
        }
        "distribute_down" => {
            line(&[(-6.5, -7.0), (6.5, -7.0)], st);
            line(&[(-6.5, 7.0), (6.5, 7.0)], st);
            block(-4.5, -2.0, 9.0, 4.0, a(col, 170));
        }
        "top" | "bottom" => {
            let way = if id == "top" { 1.0 } else { -1.0 };
            line(&[(-5.0, way * -5.5), (5.0, way * -5.5)], st);
            line(&[(-4.0, way * 3.0), (0.0, way * -1.5), (4.0, way * 3.0)], st);
        }
        "skip_start" | "skip_end" => {
            let way = if id == "skip_end" { 1.0 } else { -1.0 };
            shape(&[(way * -5.5, -5.5), (way * -5.5, 5.5), (way * 3.0, 0.0)], col, Stroke::NONE);
            line(&[(way * 5.0, -5.5), (way * 5.0, 5.5)], Stroke::new(2.0, col));
        }
        "frame_back" | "frame_on" => {
            let way = if id == "frame_on" { 1.0 } else { -1.0 };
            shape(&[(way * -4.0, -4.8), (way * -4.0, 4.8), (way * 4.0, 0.0)], col, Stroke::NONE);
        }
        "key_before" | "key_after" => {
            let way = if id == "key_after" { 1.0 } else { -1.0 };
            shape(&[(way * 0.0, -4.8), (way * 0.0, 4.8), (way * 8.0, 0.0)], col, Stroke::NONE);
            shape(&[(way * -4.0, -4.0), (0.0, 0.0), (way * -4.0, 4.0), (way * -8.0, 0.0)], col, Stroke::NONE);
        }
        "zoom_in" | "zoom_out" => {
            p.circle_stroke(pt(-1.5, -1.5), 5.2, st);
            line(&[(2.4, 2.4), (7.0, 7.0)], Stroke::new(1.8, col));
            line(&[(-4.0, -1.5), (1.0, -1.5)], thin);
            if id == "zoom_in" {
                line(&[(-1.5, -4.0), (-1.5, 1.0)], thin);
            }
        }
        "swap" => {
            line(&[(-6.0, -3.2), (6.0, -3.2)], st);
            head(6.8, -3.2, 1.0, 0.0, st);
            line(&[(-6.0, 3.2), (6.0, 3.2)], st);
            head(-6.8, 3.2, -1.0, 0.0, st);
        }
        "crop" => {
            line(&[(-4.0, -7.5), (-4.0, 4.0), (7.5, 4.0)], st);
            line(&[(-7.5, -4.0), (4.0, -4.0), (4.0, 7.5)], st);
        }
        "shrink" => {
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                line(&[(x * 7.0, y * 7.0), (x * 2.4, y * 2.4)], thin);
                line(&[(x * 5.6, y * 2.0), (x * 2.0, y * 2.0), (x * 2.0, y * 5.6)], st);
            }
        }
        "split" => {
            frame(-7.0, -6.0, 5.4, 12.0, 0.5, st);
            frame(1.6, -6.0, 5.4, 12.0, 0.5, st);
        }
        "pop_out" => {
            line(&[(-0.5, -5.5), (-6.5, -5.5), (-6.5, 6.5), (5.5, 6.5), (5.5, 0.5)], st);
            line(&[(-1.0, 1.0), (6.2, -6.2)], st);
            line(&[(2.0, -6.8), (6.8, -6.8), (6.8, -2.0)], st);
        }
        // One of three cards is the one that shows.
        "variations" => {
            frame(-8.0, -5.0, 4.5, 10.0, 1.0, thin);
            block(-2.5, -7.0, 5.0, 14.0, col);
            frame(3.5, -5.0, 4.5, 10.0, 1.0, thin);
        }
        // The four signs of a calculator.
        "maths" => {
            line(&[(-7.0, -4.0), (-2.0, -4.0)], st);
            line(&[(-4.5, -6.5), (-4.5, -1.5)], st);
            line(&[(2.0, -4.0), (7.0, -4.0)], st);
            line(&[(-6.5, 2.0), (-2.5, 6.0)], st);
            line(&[(-6.5, 6.0), (-2.5, 2.0)], st);
            line(&[(2.0, 2.8), (7.0, 2.8)], st);
            line(&[(2.0, 5.2), (7.0, 5.2)], st);
        }
        "dice" => {
            frame(-6.5, -6.5, 13.0, 13.0, 2.0, st);
            for (x, y) in [(-3.0, -3.0), (3.0, -3.0), (0.0, 0.0), (-3.0, 3.0), (3.0, 3.0)] {
                dot(x, y, 1.3);
            }
        }
        "history" => {
            p.circle_stroke(c, 6.5, st);
            line(&[(0.0, -3.8), (0.0, 0.3), (3.0, 2.0)], st);
        }
        "info" => {
            p.circle_stroke(c, 7.0, st);
            dot(0.0, -3.3, 1.1);
            line(&[(0.0, -0.8), (0.0, 3.8)], st);
        }
        "keyboard" => {
            frame(-7.5, -5.0, 15.0, 10.0, 1.5, st);
            for x in [-4.5, -1.5, 1.5, 4.5] {
                dot(x, -1.6, 0.9);
            }
            line(&[(-3.2, 1.9), (3.2, 1.9)], st);
        }
        "bug" => {
            p.add(Shape::ellipse_filled(pt(0.0, 1.2), vec2(3.4, 4.8), soft));
            p.add(Shape::ellipse_stroke(pt(0.0, 1.2), vec2(3.4, 4.8), st));
            arc(0.0, -3.6, 2.0, -PI, 0.0, st);
            for side in [-1.0, 1.0] {
                line(&[(side * 3.0, -1.0), (side * 6.5, -3.4)], thin);
                line(&[(side * 3.4, 1.4), (side * 7.2, 1.4)], thin);
                line(&[(side * 3.0, 3.6), (side * 6.5, 6.2)], thin);
            }
        }
        "leave" => {
            line(&[(0.5, -6.5), (-6.5, -6.5), (-6.5, 6.5), (0.5, 6.5)], st);
            line(&[(-2.0, 0.0), (6.0, 0.0)], st);
            head(7.0, 0.0, 1.0, 0.0, st);
        }
        "sliders" => {
            for (x, y) in [(-5.0, 2.5), (0.0, -3.0), (5.0, 1.0)] {
                line(&[(x, -7.0), (x, y - 2.0)], thin);
                line(&[(x, y + 2.0), (x, 7.0)], thin);
                p.circle_stroke(pt(x, y), 2.0, st);
            }
        }
        "chart" => {
            line(&[(-6.8, -7.0), (-6.8, 6.8), (7.0, 6.8)], st);
            for (x, top) in [(-4.4, 1.0), (-0.6, -2.5), (3.2, -5.8)] {
                block(x, top, 2.8, 5.8 - top, a(col, 190));
            }
        }
        "empty" => {
            line(&[(-7.0, 1.0), (-4.5, -5.5), (4.5, -5.5), (7.0, 1.0), (7.0, 6.0), (-7.0, 6.0), (-7.0, 0.4)], st);
            line(&[(-7.0, 1.0), (-2.8, 1.0), (-1.8, 3.2), (1.8, 3.2), (2.8, 1.0), (7.0, 1.0)], thin);
        }
        "image" => {
            frame(-7.0, -5.5, 14.0, 11.0, 1.0, st);
            line(&[(-6.0, 3.8), (-2.2, -0.8), (0.8, 2.4), (2.8, 0.4), (6.0, 3.8)], thin);
            dot(3.4, -2.4, 1.2);
        }
        "template" => {
            // Two joined nodes on a sheet.
            frame(-7.2, -6.5, 14.4, 13.0, 1.5, thin);
            block(-5.0, -4.0, 4.0, 4.0, col);
            block(1.0, 0.5, 4.0, 4.0, soft);
            frame(1.0, 0.5, 4.0, 4.0, 0.5, thin);
            line(&[(-1.0, -2.0), (3.0, -2.0), (3.0, 0.5)], thin);
        }
        "assets" => {
            frame(-6.8, -6.8, 5.6, 5.6, 0.5, st);
            p.circle_stroke(pt(4.0, -4.0), 2.9, st);
            shape(&[(-4.0, 1.0), (-0.8, 6.6), (-7.2, 6.6)], soft, st);
            block(1.2, 1.2, 5.6, 5.6, a(col, 170));
        }
        "script" => {
            line(&[(-2.6, -4.6), (-7.0, 0.0), (-2.6, 4.6)], st);
            line(&[(2.6, -4.6), (7.0, 0.0), (2.6, 4.6)], st);
        }
        "terminal" => {
            frame(-7.2, -6.0, 14.4, 12.0, 1.5, thin);
            line(&[(-4.4, -2.6), (-1.6, 0.0), (-4.4, 2.6)], st);
            line(&[(0.4, 2.8), (4.4, 2.8)], st);
        }
        "table" => {
            frame(-7.0, -6.0, 14.0, 12.0, 0.5, st);
            block(-7.0, -6.0, 14.0, 4.0, soft);
            line(&[(-7.0, -2.0), (7.0, -2.0)], thin);
            line(&[(-7.0, 2.0), (7.0, 2.0)], thin);
            line(&[(-1.5, -2.0), (-1.5, 6.0)], thin);
        }
        "hand" => {
            let palm =
                [(-3.6, 1.0), (-3.6, -4.4), (-1.2, -6.4), (1.2, -6.4), (3.6, -5.2), (5.6, -2.6), (5.6, 2.4), (3.0, 7.0), (-1.6, 7.0)];
            line(&palm[1..], st);
            line(&[(-1.6, 7.0), (-6.4, 1.6), (-5.0, 0.2), (-3.6, 1.4), (-3.6, -4.6)], st);
            for x in [-1.2, 1.2, 3.6] {
                line(&[(x, -5.2), (x, -0.6)], thin);
            }
        }
        "opacity" => {
            frame(-6.5, -6.5, 13.0, 13.0, 1.0, st);
            for (x, y) in [(-5.4, -5.4), (-1.8, -1.8), (-5.4, 1.8), (-1.8, 5.4 - 3.6), (1.8, 1.8), (1.8, -5.4)] {
                block(x, y, 3.6, 3.6, a(col, 130));
            }
        }
        "align_left" | "align_center" | "align_right" | "align_justify" => {
            for (row, wide) in [(-6.0, 13.0), (-2.0, 8.0), (2.0, 13.0), (6.0, 6.0)] {
                let (x, wide) = match id {
                    "align_left" => (-6.5, wide),
                    "align_center" => (-wide / 2.0, wide),
                    "align_right" => (6.5 - wide, wide),
                    _ => (-6.5, 13.0),
                };
                line(&[(x, row), (x + wide, row)], st);
            }
        }
        "align_top" | "align_middle" | "align_bottom" => {
            let (edge, block_at) = match id {
                "align_top" => (-6.5, -4.0),
                "align_middle" => (0.0, -4.0),
                _ => (6.5, -4.0),
            };
            line(&[(-7.0, edge), (7.0, edge)], st);
            block(-3.5, block_at, 7.0, 8.0, a(col, 170));
        }
        "grip" => {
            for y in [-4.5, 0.0, 4.5] {
                dot(-2.2, y, 1.2);
                dot(2.2, y, 1.2);
            }
        }
        "indent" | "outdent" => {
            line(&[(-7.0, -6.0), (7.0, -6.0)], st);
            line(&[(0.5, -2.0), (7.0, -2.0)], st);
            line(&[(0.5, 2.0), (7.0, 2.0)], st);
            line(&[(-7.0, 6.0), (7.0, 6.0)], st);
            let way = if id == "indent" { 1.0 } else { -1.0 };
            shape(&[(-4.5 - way * 2.0, -2.6), (-4.5 - way * 2.0, 2.6), (-4.5 + way * 2.0, 0.0)], col, Stroke::NONE);
        }
        "line_spacing" => {
            for row in [-6.0, 0.0, 6.0] {
                line(&[(0.0, row), (7.0, row)], st);
            }
            line(&[(-4.5, -5.8), (-4.5, 5.8)], thin);
            line(&[(-6.7, -4.4), (-4.5, -6.8), (-2.3, -4.4)], st);
            line(&[(-6.7, 4.4), (-4.5, 6.8), (-2.3, 4.4)], st);
        }
        "numbered" => {
            for (row, n) in [(-5.0, "1"), (0.0, "2"), (5.0, "3")] {
                p.text(pt(-5.0, row), egui::Align2::CENTER_CENTER, n, egui::FontId::proportional(crate::theme::text::SMALL * 0.7), col);
                line(&[(-1.5, row), (7.0, row)], st);
            }
        }
        "highlighter" => {
            shape(&[(-3.5, -0.5), (3.0, -7.0), (6.5, -3.5), (0.0, 3.0)], soft, st);
            shape(&[(-3.5, -0.5), (0.0, 3.0), (-4.5, 4.0)], col, thin);
            line(&[(-6.5, 6.8), (6.5, 6.8)], Stroke::new(2.0, col));
        }
        "connector" => {
            p.circle_stroke(pt(-5.0, 5.0), 2.0, st);
            line(&[(-3.4, 3.4), (5.6, -5.6)], st);
            line(&[(0.8, -6.0), (6.0, -6.0), (6.0, -0.8)], st);
        }
        "error" => {
            p.circle_stroke(c, 6.8, st);
            line(&[(0.0, -3.8), (0.0, 0.8)], st);
            dot(0.0, 3.6, 1.1);
        }
        // The view's tools and switches.
        "rect" => {
            frame(-6.5, -5.0, 13.0, 10.0, 0.0, thin);
            for (x, y) in [(-8.0, -6.5), (5.0, -6.5), (-8.0, 3.5), (5.0, 3.5)] {
                block(x, y, 3.0, 3.0, col);
            }
        }
        "snap" => {
            line(&[(-3.2, -7.0), (-3.2, 0.5)], st);
            line(&[(3.2, -7.0), (3.2, 0.5)], st);
            arc(0.0, 0.5, 3.2, 0.0, PI, st);
            line(&[(-6.6, -7.0), (-6.6, 0.5)], st);
            line(&[(6.6, -7.0), (6.6, 0.5)], st);
            arc(0.0, 0.5, 6.6, 0.0, PI, st);
            block(-6.6, -7.0, 3.4, 3.4, col);
            block(3.2, -7.0, 3.4, 3.4, col);
        }
        "snap_edges" => {
            line(&[(0.0, -7.5), (0.0, 7.5)], thin);
            frame(-6.5, -6.0, 6.5, 4.5, 0.0, st);
            frame(0.0, 1.5, 6.5, 4.5, 0.0, st);
        }
        "snap_surface" => {
            line(&[(-7.5, 6.5), (7.5, 6.5)], st);
            frame(-3.5, -1.5, 7.0, 7.0, 0.5, st);
            line(&[(0.0, -7.5), (0.0, -3.4)], thin);
            line(&[(-2.0, -5.2), (0.0, -3.2), (2.0, -5.2)], thin);
        }
        "axes" => {
            line(&[(-5.0, -7.0), (-5.0, 5.0), (7.0, 5.0)], st);
            line(&[(-5.0, 5.0), (3.0, -3.0)], thin);
            line(&[(-7.0, -5.0), (-5.0, -7.2), (-3.0, -5.0)], thin);
            line(&[(5.0, 3.0), (7.2, 5.0), (5.0, 7.0)], thin);
        }
        "center" => {
            frame(-6.5, -6.5, 13.0, 13.0, 1.0, thin);
            dot(0.0, 0.0, 2.4);
        }
        "own_pivot" => {
            frame(-6.5, -6.5, 13.0, 13.0, 1.0, thin);
            dot(-3.4, 3.4, 2.4);
        }
        "rulers" => {
            line(&[(7.0, -6.8), (-6.8, -6.8), (-6.8, 7.0)], st);
            for k in [-2.8, 1.0, 4.8] {
                line(&[(k, -6.8), (k, -3.6)], thin);
                line(&[(-6.8, k), (-3.6, k)], thin);
            }
        }
        "collider" => {
            p.circle_stroke(c, 7.0, thin);
            block(-3.4, -3.4, 6.8, 6.8, soft);
            frame(-3.4, -3.4, 6.8, 6.8, 0.5, st);
        }
        "spawn" => shape(&[(0.0, -6.5), (5.0, 6.0), (0.0, 3.0), (-5.0, 6.0)], a(col, 90), st),
        // Things a page is about.
        "chip" => {
            frame(-5.0, -5.0, 10.0, 10.0, 1.5, st);
            block(-2.0, -2.0, 4.0, 4.0, col);
            for d in [-2.8, 0.0, 2.8] {
                line(&[(d, -7.5), (d, -5.0)], thin);
                line(&[(d, 5.0), (d, 7.5)], thin);
                line(&[(-7.5, d), (-5.0, d)], thin);
                line(&[(5.0, d), (7.5, d)], thin);
            }
        }
        "crown" => line(&[(-7.0, 5.5), (-7.0, -3.5), (-3.5, 0.8), (0.0, -5.5), (3.5, 0.8), (7.0, -3.5), (7.0, 5.5), (-7.6, 5.5)], st),
        "phone" => {
            frame(-4.5, -7.5, 9.0, 15.0, 2.0, st);
            dot(0.0, 5.0, 1.1);
        }
        "globe" => {
            p.circle_stroke(c, 6.8, st);
            line(&[(-6.8, 0.0), (6.8, 0.0)], thin);
            p.add(Shape::ellipse_stroke(c, vec2(3.0, 6.8), thin));
        }
        "pixels" => {
            block(-5.5, -5.5, 5.0, 5.0, col);
            block(0.5, 0.5, 5.0, 5.0, col);
            frame(0.5, -5.5, 5.0, 5.0, 0.5, thin);
            frame(-5.5, 0.5, 5.0, 5.0, 0.5, thin);
        }
        "frame" => {
            frame(-7.5, -6.0, 15.0, 12.0, 1.5, st);
            frame(-4.0, -2.8, 8.0, 5.6, 0.5, thin);
        }
        "gauge" => {
            arc(0.0, 2.5, 7.0, -PI, 0.0, st);
            line(&[(0.0, 2.5), (3.4, -2.2)], st);
            dot(0.0, 2.5, 1.3);
        }
        "book" => {
            for side in [-1.0, 1.0] {
                line(&[(0.0, -5.0), (side * 3.0, -6.2), (side * 7.0, -6.0), (side * 7.0, 5.2), (side * 3.0, 5.0), (0.0, 6.2)], st);
            }
            line(&[(0.0, -5.0), (0.0, 6.2)], thin);
        }
        "booklet" => {
            // Open, with a page on its way over.
            line(&[(0.0, 6.5), (-7.0, 4.2), (-7.0, -4.0), (0.0, -1.7), (0.0, 6.5), (7.0, 4.2), (7.0, -4.0), (5.0, -3.4)], st);
            shape(&[(0.0, -1.7), (3.6, -7.0), (3.6, 1.0), (0.0, 6.5)], soft, st);
        }
        "swatches" => {
            block(-7.0, -6.0, 6.0, 5.0, col);
            block(1.0, -6.0, 6.0, 5.0, soft);
            frame(1.0, -6.0, 6.0, 5.0, 0.5, thin);
            block(-7.0, 1.0, 14.0, 5.0, soft);
            frame(-7.0, 1.0, 14.0, 5.0, 0.5, thin);
        }
        "plug" => {
            line(&[(-2.6, -7.5), (-2.6, -3.0)], st);
            line(&[(2.6, -7.5), (2.6, -3.0)], st);
            frame(-5.2, -3.0, 10.4, 6.6, 1.5, st);
            line(&[(0.0, 3.6), (0.0, 7.5)], st);
        }
        _ => return false,
    }
    true
}
