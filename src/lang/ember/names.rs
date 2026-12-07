use super::ast::*;
use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};

static GLOBALS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
#[cfg(test)]
thread_local! {
    static OWN_GLOBALS: std::cell::RefCell<Option<Vec<String>>> = const { std::cell::RefCell::new(None) };
    static OWN_PASCAL: std::cell::RefCell<Option<Vec<String>>> = const { std::cell::RefCell::new(None) };
}
pub fn set_globals(names: Vec<String>) {
    #[cfg(test)]
    OWN_GLOBALS.with(|o| *o.borrow_mut() = Some(names.clone()));
    if let Ok(mut g) = GLOBALS.lock() {
        *g = names;
    }
}
static PASCAL: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
#[cfg(test)]
pub fn pascal_members() -> Vec<String> {
    if let Some(own) = OWN_PASCAL.with(|o| o.borrow().clone()) {
        return own;
    }
    PASCAL.lock().map(|g| g.clone()).unwrap_or_default()
}
pub fn globals() -> Vec<String> {
    #[cfg(test)]
    if let Some(own) = OWN_GLOBALS.with(|o| o.borrow().clone()) {
        return own;
    }
    GLOBALS.lock().map(|g| g.clone()).unwrap_or_default()
}
pub fn set_pascal_members(names: Vec<String>) {
    #[cfg(test)]
    OWN_PASCAL.with(|o| *o.borrow_mut() = Some(names.clone()));
    if let Ok(mut g) = PASCAL.lock() {
        *g = names;
    }
}
fn is_pascal_member(n: &str) -> bool {
    #[cfg(test)]
    if let Some(found) = OWN_PASCAL.with(|o| o.borrow().as_ref().map(|v| v.iter().any(|x| x == n))) {
        return found;
    }
    PASCAL.lock().map(|g| g.iter().any(|x| x == n)).unwrap_or(false)
}
/// Names a script declares in PascalCase (enums, inner classes, preload aliases): they keep their spelling when the C#-like version is translated back.
pub fn scan_pascal_members(src: &str) -> Vec<String> {
    let mut v = vec![];
    for l in src.lines() {
        let l = l.trim_start();
        for kw in ["enum ", "class ", "const "] {
            if let Some(r) = l.strip_prefix(kw) {
                let n: String = r.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                if n.chars().next().is_some_and(|c| c.is_uppercase()) && !is_screaming(&n) {
                    v.push(n);
                }
            }
        }
    }
    v
}
fn is_global(n: &str) -> bool {
    #[cfg(test)]
    if let Some(found) = OWN_GLOBALS.with(|o| o.borrow().as_ref().map(|v| v.iter().any(|x| x == n))) {
        return found;
    }
    GLOBALS.lock().map(|g| g.iter().any(|x| x == n)).unwrap_or(false)
}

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
fn bound_names(pattern: &Expr, into: &mut HashSet<String>) {
    match pattern {
        Expr::Bind(name, _) => {
            into.insert(name.clone());
        }
        Expr::Array(v) => v.iter().for_each(|x| bound_names(x, into)),
        Expr::Dict(v) => v.iter().for_each(|(_, x)| bound_names(x, into)),
        Expr::Binary(a, _, _) => bound_names(a, into),
        _ => {}
    }
}

fn reversible_pascal(n: &str) -> String {
    let p = to_pascal(n);
    if to_snake(&p) == n { p } else { n.to_string() }
}

pub fn is_screaming(s: &str) -> bool {
    s.chars().count() >= 2 && s.chars().any(|c| c.is_uppercase()) && s.chars().all(|c| c.is_uppercase() || c.is_ascii_digit() || c == '_')
}
pub fn to_upper_snake(s: &str) -> String {
    if s.chars().all(|c| c.is_uppercase() || c.is_ascii_digit() || c == '_') { s.to_string() } else { to_snake(s).to_uppercase() }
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
static CONSTANTS: OnceLock<HashMap<String, HashMap<String, String>>> = OnceLock::new();
static PARENTS: OnceLock<HashMap<String, String>> = OnceLock::new();
fn squash(n: &str) -> String {
    n.chars().filter(|c| *c != '_').flat_map(|c| c.to_lowercase()).collect()
}
/// The real name of an engine constant (Input.MouseModeCaptured -> MOUSE_MODE_CAPTURED), looked up through the class and its parents.
pub fn engine_const(class: &str, name: &str) -> Option<String> {
    let table = CONSTANTS.get_or_init(|| {
        include_str!(concat!(env!("OUT_DIR"), "/godot_api/constants.txt"))
            .lines()
            .filter_map(|l| l.split_once(':'))
            .map(|(c, names)| (c.to_string(), names.split(' ').map(|n| (squash(n), n.to_string())).collect()))
            .collect()
    });
    let parents = PARENTS.get_or_init(class_parents);
    let key = squash(name);
    let mut c = class.to_string();
    let mut guard = 0;
    while !c.is_empty() && guard < 40 {
        if let Some(m) = table.get(&c) {
            if let Some(r) = m.get(&key) {
                return Some(r.clone());
            }
        }
        c = parents.get(&c).cloned().unwrap_or_default();
        guard += 1;
    }
    None
}
static FUNCTIONS: OnceLock<HashSet<&'static str>> = OnceLock::new();
pub fn is_utility_function(n: &str) -> bool {
    FUNCTIONS.get_or_init(|| include_str!(concat!(env!("OUT_DIR"), "/godot_api/functions.txt")).lines().collect()).contains(n)
}
pub fn is_global_const(n: &str) -> bool {
    engine_const("@Global", n).as_deref() == Some(n)
}
pub fn global_const(name: &str) -> Option<String> {
    engine_const("@Global", name)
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

const ENUM_PREFIXES: &[(&str, &str)] = &[
    ("JoyButton", "JOY_BUTTON_"),
    ("JoyAxis", "JOY_AXIS_"),
    ("MouseButtonMask", "MOUSE_BUTTON_MASK_"),
    ("Side", "SIDE_"),
    ("Corner", "CORNER_"),
    ("HorizontalAlignment", "HORIZONTAL_ALIGNMENT_"),
    ("VerticalAlignment", "VERTICAL_ALIGNMENT_"),
    ("InlineAlignment", "INLINE_ALIGNMENT_"),
    ("EulerOrder", "EULER_ORDER_"),
    ("KeyModifierMask", "KEY_MASK_"),
    ("PropertyHint", "PROPERTY_HINT_"),
    ("PropertyUsageFlags", "PROPERTY_USAGE_"),
    ("MethodFlags", "METHOD_FLAG_"),
];

const SINGLETON_CLASSES: &[&str] = &[
    "AudioServer",
    "CameraServer",
    "ClassDB",
    "DisplayServer",
    "Engine",
    "EngineDebugger",
    "Geometry2D",
    "Geometry3D",
    "IP",
    "Input",
    "InputMap",
    "JavaClassWrapper",
    "Marshalls",
    "NavigationServer2D",
    "NavigationServer3D",
    "OS",
    "Performance",
    "PhysicsServer2D",
    "PhysicsServer3D",
    "ProjectSettings",
    "RenderingServer",
    "ResourceLoader",
    "ResourceSaver",
    "ResourceUID",
    "TextServerManager",
    "ThemeDB",
    "Time",
    "TranslationServer",
    "WorkerThreadPool",
    "XRServer",
];
const ENGINE_ENUMS: &str = include_str!(concat!(env!("OUT_DIR"), "/godot_api/enums.txt"));

const GD_FUNCS: &[(&str, &str)] = &[
    ("Color8", "Color8"),
    ("Print", "print"),
    ("PrintErr", "printerr"),
    ("PrintRich", "print_rich"),
    ("PushError", "push_error"),
    ("PushWarning", "push_warning"),
    ("Randf", "randf"),
    ("Randi", "randi"),
    ("RandRange", "randf_range"),
    ("Load", "load"),
    ("Str", "str"),
    ("Seed", "seed"),
    ("Randomize", "randomize"),
];
const MATHF: &[(&str, &str)] = &[
    ("Lerp", "lerp"),
    ("Clamp", "clamp"),
    ("Abs", "abs"),
    ("Sqrt", "sqrt"),
    ("Sin", "sin"),
    ("Cos", "cos"),
    ("Tan", "tan"),
    ("Pow", "pow"),
    ("Min", "min"),
    ("Max", "max"),
    ("Floor", "floor"),
    ("Ceil", "ceil"),
    ("Round", "round"),
    ("Sign", "sign"),
    ("MoveToward", "move_toward"),
    ("LerpAngle", "lerp_angle"),
    ("Wrap", "wrapf"),
    ("DegToRad", "deg_to_rad"),
    ("RadToDeg", "rad_to_deg"),
    ("Atan2", "atan2"),
    ("SmoothStep", "smoothstep"),
    ("InverseLerp", "inverse_lerp"),
    ("Remap", "remap"),
    ("IsEqualApprox", "is_equal_approx"),
    ("IsZeroApprox", "is_zero_approx"),
    ("FloorToInt", "floori"),
    ("CeilToInt", "ceili"),
    ("RoundToInt", "roundi"),
    ("Log", "log"),
    ("Exp", "exp"),
];
const MATHF_CONST: &[(&str, &str)] = &[("Pi", "PI"), ("Tau", "TAU"), ("Inf", "INF"), ("NaN", "NAN")];

const KEEP_NAME: &str = "keep_name";

#[derive(Default)]
struct Decl {
    consts: HashSet<String>,
    enums: HashSet<String>,
    enum_vals: HashSet<String>,
    classes: HashSet<String>,
    members: HashSet<String>,
    signals: HashSet<String>,
}

fn collect(items: &[Item], d: &mut Decl) {
    for it in items {
        match it {
            Item::Var(v) => {
                if v.kind == VarKind::Const {
                    d.consts.insert(v.name.clone());
                } else {
                    d.members.insert(v.name.clone());
                }
            }
            Item::Func(f) => {
                d.members.insert(f.name.clone());
            }
            Item::Signal(s) => {
                d.members.insert(s.name.clone());
                d.signals.insert(s.name.clone());
            }
            Item::Enum(e) => {
                if let Some(n) = &e.name {
                    d.enums.insert(n.clone());
                }
                for (n, _) in &e.items {
                    d.enum_vals.insert(n.clone());
                }
            }
            Item::Inner(i) => {
                d.classes.insert(i.name.clone());
                collect(&i.items, d);
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Dir {
    ToGd,
    ToCs,
}
struct Rn {
    dir: Dir,
    d: Decl,
    locals: HashSet<String>,
}

pub fn api_name_in_csharp(n: &str) -> String {
    if !is_lower_api(n) || is_builtin_fn(n) {
        return n.to_string();
    }
    let p = to_pascal(n);
    if p != n && is_type(&p) { n.to_string() } else { p }
}

fn is_lower_api(n: &str) -> bool {
    n.chars().next().is_some_and(|c| c.is_lowercase() || c == '_')
}

impl Rn {
    fn member_name(&self, n: &str) -> String {
        match self.dir {
            Dir::ToGd => {
                if n.starts_with('_') && n.chars().nth(1).is_some_and(|c| c.is_uppercase())
                    || n.chars().next().is_some_and(|c| c.is_uppercase())
                {
                    to_snake(n)
                } else {
                    n.to_string()
                }
            }
            Dir::ToCs => self.pascal_or_keep(n),
        }
    }
    fn pascal_or_keep(&self, n: &str) -> String {
        let p = to_pascal(n);
        if is_screaming(&p) || to_snake(&p) != n || (p != n && (is_type(&p) || self.d.enums.contains(&p) || self.d.classes.contains(&p))) {
            n.to_string()
        } else {
            p
        }
    }
    fn decl_name(&self, n: &str) -> String {
        if self.d.consts.contains(n) {
            n.to_string()
        } else if self.d.enums.contains(n) || self.d.enum_vals.contains(n) || self.d.classes.contains(n) {
            n.to_string()
        } else {
            self.member_name(n)
        }
    }
    fn items(&mut self, items: &mut Vec<Item>) {
        for it in items.iter_mut() {
            match it {
                Item::Var(v) => {
                    v.name = self.decl_name(&v.name);
                    v.annots.retain(|a| a.name != KEEP_NAME);
                    if let Some(e) = &mut v.init {
                        self.expr(e, false);
                    }
                    for a in &mut v.annots {
                        for e in &mut a.args {
                            self.expr(e, false);
                        }
                    }
                    for a in &mut v.acc {
                        if let Some(f) = &a.func {
                            a.func = Some(self.decl_name(f));
                            continue;
                        }
                        let old = std::mem::take(&mut self.locals);
                        self.locals.insert(a.param.clone().unwrap_or_else(|| "value".into()));
                        collect_locals(&a.body, &mut self.locals);
                        self.stmts(&mut a.body);
                        self.locals = old;
                    }
                }
                Item::Func(f) => {
                    f.name = self.decl_name(&f.name);
                    let old = std::mem::take(&mut self.locals);
                    for p in &f.params {
                        self.locals.insert(p.name.clone());
                    }
                    collect_locals(&f.body, &mut self.locals);
                    for p in &mut f.params {
                        if let Some(e) = &mut p.default {
                            self.expr(e, false);
                        }
                    }
                    self.stmts(&mut f.body);
                    self.locals = old;
                }
                Item::Signal(s) => {
                    s.name = self.decl_name(&s.name);
                }
                Item::Inner(i) => {
                    self.items(&mut i.items);
                }
                Item::Enum(e) => {
                    for (_, v) in &mut e.items {
                        if let Some(x) = v {
                            self.expr(x, false);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    fn stmts(&mut self, v: &mut Vec<Stmt>) {
        for s in v.iter_mut() {
            if let SK::Assign(Expr::Ident(n, _), op, rhs) = &s.kind {
                if (op == "+=" || op == "-=") && self.d.signals.contains(n) && self.dir == Dir::ToGd && !self.locals.contains(n) {
                    let sig = to_snake(n);
                    let call = Expr::Call(
                        Box::new(Expr::Member(
                            Box::new(Expr::Ident(sig, Pos::default())),
                            if op == "+=" { "connect".into() } else { "disconnect".into() },
                            Pos::default(),
                        )),
                        vec![rhs.clone()],
                    );
                    s.kind = SK::Expr(call);
                }
            }
            match &mut s.kind {
                SK::Expr(e) => self.expr(e, false),
                SK::Var(d) => {
                    if let Some(e) = &mut d.init {
                        self.expr(e, false);
                    }
                }
                SK::Assign(a, _, b) => {
                    self.expr(a, false);
                    self.expr(b, false);
                }
                SK::If(arms, els) => {
                    for (c, b) in arms {
                        self.expr(c, false);
                        self.stmts(b);
                    }
                    if let Some(b) = els {
                        self.stmts(b);
                    }
                }
                SK::While(c, b) => {
                    self.expr(c, false);
                    self.stmts(b);
                }
                SK::For(_, _, it, b) => {
                    self.expr(it, false);
                    self.stmts(b);
                }
                SK::Match(e, arms) => {
                    self.expr(e, false);
                    for (p, b) in arms {
                        for x in p.iter() {
                            bound_names(x, &mut self.locals);
                        }
                        for x in p.iter_mut() {
                            self.expr(x, false);
                        }
                        self.stmts(b);
                    }
                }
                SK::Return(Some(e)) => self.expr(e, false),
                SK::Assert(a) => {
                    for e in a {
                        self.expr(e, false);
                    }
                }
                _ => {}
            }
        }
    }
    fn ident(&self, n: &str) -> String {
        if self.locals.contains(n) {
            return n.to_string();
        }
        if self.d.consts.contains(n) {
            return n.to_string();
        }
        if self.d.enums.contains(n) || self.d.enum_vals.contains(n) || self.d.classes.contains(n) {
            return n.to_string();
        }
        if self.d.members.contains(n) {
            return self.member_name(n);
        }
        if is_type(n) || is_global(n) {
            return n.to_string();
        }
        match self.dir {
            Dir::ToGd => {
                if n.chars().next().is_some_and(|c| c.is_uppercase()) && !is_screaming(n) {
                    global_const(n).unwrap_or_else(|| to_snake(n))
                } else {
                    n.to_string()
                }
            }
            Dir::ToCs => {
                if is_lower_api(n) && !is_builtin_fn(n) {
                    self.pascal_or_keep(n)
                } else {
                    n.to_string()
                }
            }
        }
    }
    fn expr(&mut self, e: &mut Expr, callee: bool) {
        if let Expr::Multi(inner) = e {
            self.expr(inner, callee);
            if !matches!(**inner, Expr::Array(_) | Expr::Dict(_) | Expr::Call(..)) {
                *e = std::mem::replace(&mut **inner, Expr::Null);
            }
            return;
        }
        match e {
            Expr::Ident(n, _) => {
                *n = self.ident(n);
            }
            Expr::Member(b, n, _) => {
                let base_type = matches!(&**b, Expr::Ident(t, _) if !self.locals.contains(t) && (is_type(t) || self.d.enums.contains(t) || self.d.classes.contains(t) || (is_screaming(n) && ENGINE_ENUMS.lines().any(|e| e == t))));
                if let Expr::Ident(t, _) = &**b {
                    if base_type && self.dir == Dir::ToGd {
                        if self.d.enums.contains(t) || self.d.classes.contains(t) {
                        } else if t == "Mathf" && !callee {
                            if let Some((_, g)) = MATHF_CONST.iter().find(|(a, _)| a == n) {
                                *n = g.to_string();
                            } else {
                                *n = to_upper_snake(n);
                            }
                        } else if let Some((_, prefix)) = ENUM_PREFIXES.iter().find(|(e, _)| e == t).filter(|_| !is_screaming(n)) {
                            *n = format!("{prefix}{}", to_upper_snake(n));
                            *b = Box::new(Expr::Ident(String::new(), Pos::default()));
                        } else if t == "Error" {
                            let shout = to_upper_snake(n);
                            *n = if shout == "OK" || shout == "FAILED" {
                                shout
                            } else {
                                format!("ERR_{}", shout.trim_start_matches("ERR_"))
                            };
                            *b = Box::new(Expr::Ident(String::new(), Pos::default()));
                        } else if t == "Key" {
                            *n = format!("KEY_{}", to_upper_snake(n));
                            *b = Box::new(Expr::Ident(String::new(), Pos::default()));
                        } else if t == "MouseButton" {
                            *n = format!("MOUSE_BUTTON_{}", to_upper_snake(n));
                            *b = Box::new(Expr::Ident(String::new(), Pos::default()));
                        } else if callee {
                            *n = to_snake(n);
                        } else if is_screaming(n) {
                        } else if ENGINE_ENUMS.lines().any(|e| e == n)
                            && (t == "Variant" || (is_type(t) && !SINGLETON_CLASSES.contains(&t.as_str())))
                        {
                        } else if let Some(c) = engine_const(t, n) {
                            *n = c;
                        } else if BUILTIN_TYPES.contains(&t.as_str()) {
                            *n = to_upper_snake(n);
                        } else {
                            *n = to_snake(n);
                        }
                        return;
                    }
                    if base_type && self.dir == Dir::ToCs {
                        if self.d.enums.contains(t) || self.d.classes.contains(t) {
                        } else if callee {
                            *n = reversible_pascal(n);
                        } else {
                            *n = reversible_pascal(n);
                        }
                        return;
                    }
                }
                self.expr(b, false);
                if matches!(**b, Expr::SelfE) && self.d.consts.contains(n.as_str()) {
                    return;
                }
                match self.dir {
                    Dir::ToGd if self.d.consts.contains(n.as_str()) => {}
                    Dir::ToGd => {
                        if n.chars().next().is_some_and(|c| c.is_uppercase()) && !is_screaming(n) && !is_pascal_member(n) {
                            *n = if self.d.enums.contains(n.as_str()) || self.d.enum_vals.contains(n.as_str()) {
                                n.clone()
                            } else if matches!(**b, Expr::SelfE) && self.d.members.contains(n.as_str()) {
                                to_snake(n)
                            } else {
                                to_snake(n)
                            };
                        }
                    }
                    Dir::ToCs => {
                        if is_lower_api(n) && !n.is_empty() && !is_pascal_member(&to_pascal(n)) {
                            *n = reversible_pascal(n);
                        }
                    }
                }
            }
            Expr::Call(c, args) => {
                if self.dir == Dir::ToGd {
                    if let Some(shortcut) = csharp_shortcut(c, args, &self.d.members) {
                        *e = shortcut;
                        self.expr(e, callee);
                        return;
                    }
                    if let Expr::Member(b, n, _) = &**c {
                        if let Expr::Ident(t, _) = &**b {
                            if t == "GD" {
                                if let Some((_, g)) = GD_FUNCS.iter().find(|(a, _)| a == n) {
                                    **c = Expr::Ident(g.to_string(), Pos::default());
                                }
                            } else if t == "Mathf" {
                                if let Some((_, g)) = MATHF.iter().find(|(a, _)| a == n) {
                                    **c = Expr::Ident(g.to_string(), Pos::default());
                                }
                            }
                        }
                    }
                    if let Expr::Ident(n, _) = &**c
                        && let Some((_, g)) = GD_FUNCS.iter().find(|(a, g)| a == n && a == g)
                    {
                        let kept = g.to_string();
                        for a in args.iter_mut() {
                            self.expr(a, false);
                        }
                        **c = Expr::Ident(kept, Pos::default());
                        return;
                    }
                    if let Expr::Ident(n, _) = &**c {
                        if n == "EmitSignal" {
                            if let Some(Expr::Member(_, s, _)) = args.first() {
                                let sig = to_snake(s);
                                let rest: Vec<Expr> = args[1..].to_vec();
                                *e = Expr::Call(
                                    Box::new(Expr::Member(Box::new(Expr::Ident(sig, Pos::default())), "emit".into(), Pos::default())),
                                    rest,
                                );
                                if let Expr::Call(_, a) = e {
                                    for x in a.iter_mut() {
                                        self.expr(x, false);
                                    }
                                }
                                return;
                            }
                        }
                    }
                    if let Expr::Member(b, n, _) = &**c {
                        if n == "Add" && args.len() == 1 {
                            **c = Expr::Member(b.clone(), "append".into(), Pos::default());
                        }
                    }
                } else if let Expr::Ident(n, _) = &**c {
                    if let Some(g) = GD_FUNCS.iter().find(|(_, g)| g == n) {
                        **c = Expr::Member(Box::new(Expr::Ident("GD".into(), Pos::default())), g.0.to_string(), Pos::default());
                    } else if let Some(m) = MATHF.iter().find(|(_, g)| g == n) {
                        **c = Expr::Member(Box::new(Expr::Ident("Mathf".into(), Pos::default())), m.0.to_string(), Pos::default());
                    }
                }
                if !matches!(&**c, Expr::Member(b, _, _) if matches!(&**b, Expr::Ident(t, _) if t == "GD" || t == "Mathf")) {
                    self.expr(c, true);
                } else if let Expr::Member(_, n, _) = &mut **c {
                    *n = n.clone();
                }
                for a in args.iter_mut() {
                    self.expr(a, false);
                }
                if self.dir == Dir::ToGd {
                    if let Expr::Member(b, n, _) = &**c {
                        if (n == "size") && args.is_empty() && false {
                            let _ = b;
                        }
                    }
                }
            }
            Expr::Index(a, b) => {
                self.expr(a, false);
                self.expr(b, false);
            }
            Expr::Unary(_, a) | Expr::As(a, _) | Expr::Is(a, _) | Expr::Await(a) => self.expr(a, false),
            Expr::Binary(a, _, b) => {
                self.expr(a, false);
                self.expr(b, false);
            }
            Expr::Ternary(a, b, c) => {
                self.expr(a, false);
                self.expr(b, false);
                self.expr(c, false);
            }
            Expr::Array(v) => {
                for x in v {
                    self.expr(x, false);
                }
            }
            Expr::Dict(v) => {
                for (k, x) in v {
                    self.expr(k, false);
                    self.expr(x, false);
                }
            }
            Expr::Lambda(ps, b) => {
                let old = self.locals.clone();
                for p in ps.iter() {
                    self.locals.insert(p.name.clone());
                }
                collect_locals(b, &mut self.locals);
                self.stmts(b);
                self.locals = old;
            }
            _ => {}
        }
        if self.dir == Dir::ToCs {
            if let Expr::Member(b, n, _) = e {
                if n == "Length" && !callee && !matches!(&**b, Expr::Ident(t, _) if is_type(t)) {
                    let base = b.clone();
                    *e = Expr::Call(Box::new(Expr::Member(base, "Get".into(), Pos::default())), vec![Expr::Str("\"length\"".into())]);
                }
            }
        }
        if self.dir == Dir::ToGd {
            if let Expr::Member(b, n, _) = e {
                if (n == "length" || n == "count") && !callee && !matches!(&**b, Expr::Ident(t, _) if is_type(t)) {
                    let base = b.clone();
                    *e = Expr::Call(Box::new(Expr::Member(base, "size".into(), Pos::default())), vec![]);
                }
            }
        }
    }
}

fn csharp_shortcut<S: std::hash::BuildHasher>(callee: &Expr, args: &[Expr], own: &std::collections::HashSet<String, S>) -> Option<Expr> {
    let ident = |n: &str| Expr::Ident(n.to_string(), Pos::default());
    let member = |on: &Expr, n: &str| Expr::Member(Box::new(on.clone()), n.to_string(), Pos::default());
    let call = |on: Expr, with: Vec<Expr>| Expr::Call(Box::new(on), with);
    let Expr::Member(base, name, _) = callee else { return None };
    if own.contains(name.as_str()) {
        return None;
    }
    if let Expr::Ident(kind, _) = &**base {
        match (kind.as_str(), name.as_str(), args.len()) {
            ("Console", "WriteLine" | "Write", _) | ("Debug", "Log", _) => return Some(call(ident("print"), args.to_vec())),
            ("int", "Parse", 1) => return Some(call(ident("int"), args.to_vec())),
            ("float" | "double", "Parse", 1) => return Some(call(ident("float"), args.to_vec())),
            ("Convert", "ToInt32", 1) => return Some(call(ident("int"), args.to_vec())),
            ("Convert", "ToSingle" | "ToDouble", 1) => return Some(call(ident("float"), args.to_vec())),
            ("Convert", "ToString", 1) => return Some(call(ident("str"), args.to_vec())),
            ("string" | "String", "IsNullOrEmpty", 1) => return Some(Expr::Unary("not ".into(), Box::new(args[0].clone()))),
            ("string" | "String", "Join", 2) => return Some(call(member(&args[0], "join"), vec![args[1].clone()])),
            ("GD" | "Mathf", _, _) => return None,
            _ => {}
        }
    }
    let renamed = |to: &str| Some(call(member(base, to), args.to_vec()));
    match (name.as_str(), args.len()) {
        ("ToString", 0) => Some(call(ident("str"), vec![(**base).clone()])),
        ("Contains", 1) => Some(Expr::Binary(Box::new(args[0].clone()), "in".into(), base.clone())),
        ("ContainsKey", 1) => renamed("has"),
        ("ToUpper", 0) => renamed("to_upper"),
        ("ToLower", 0) => renamed("to_lower"),
        ("StartsWith", 1) => renamed("begins_with"),
        ("EndsWith", 1) => renamed("ends_with"),
        ("Trim", 0) => renamed("strip_edges"),
        ("IndexOf", 1) => renamed("find"),
        ("Substring", 1 | 2) => renamed("substr"),
        ("First", 0) => renamed("front"),
        ("Last", 0) => renamed("back"),
        _ => None,
    }
}

fn is_builtin_fn(n: &str) -> bool {
    matches!(
        n,
        "range"
            | "len"
            | "str"
            | "int"
            | "float"
            | "bool"
            | "preload"
            | "load"
            | "print"
            | "assert"
            | "self"
            | "super"
            | "typeof"
            | "push_error"
            | "push_warning"
            | "printerr"
            | "print_rich"
            | "randf"
            | "randi"
            | "lerp"
            | "clamp"
            | "abs"
            | "sqrt"
            | "sin"
            | "cos"
            | "min"
            | "max"
            | "floor"
            | "ceil"
            | "round"
            | "sign"
            | "move_toward"
            | "randf_range"
            | "randi_range"
            | "emit"
            | "connect"
            | "disconnect"
            | "size"
            | "append"
            | "pow"
            | "tan"
            | "atan2"
            | "deg_to_rad"
            | "rad_to_deg"
            | "snapped"
            | "wrapf"
            | "wrapi"
            | "is_instance_valid"
            | "is_equal_approx"
            | "is_zero_approx"
            | "floori"
            | "ceili"
            | "roundi"
            | "remap"
            | "inverse_lerp"
            | "smoothstep"
            | "lerp_angle"
            | "log"
            | "exp"
            | "seed"
            | "randomize"
            | "hash"
            | "var_to_str"
            | "str_to_var"
            | "error_string"
            | "to_string"
    )
}

fn collect_locals(v: &[Stmt], out: &mut HashSet<String>) {
    for s in v {
        match &s.kind {
            SK::Var(d) => {
                out.insert(d.name.clone());
            }
            SK::For(n, _, _, b) => {
                out.insert(n.clone());
                collect_locals(b, out);
            }
            SK::If(arms, els) => {
                for (_, b) in arms {
                    collect_locals(b, out);
                }
                if let Some(b) = els {
                    collect_locals(b, out);
                }
            }
            SK::While(_, b) => collect_locals(b, out),
            SK::Match(_, arms) => {
                for (p, b) in arms {
                    for x in p {
                        if let Expr::Ident(n, _) = x {
                            out.insert(n.clone());
                        }
                    }
                    collect_locals(b, out);
                }
            }
            _ => {}
        }
    }
}

fn run(s: &mut Script, dir: Dir) {
    let mut d = Decl::default();
    collect(&s.items, &mut d);
    let mut r = Rn { dir, d, locals: HashSet::new() };
    r.items(&mut s.items);
}
pub fn cs_to_gd(s: &mut Script) {
    run(s, Dir::ToGd)
}
pub fn gd_to_cs(s: &mut Script) {
    run(s, Dir::ToCs)
}
