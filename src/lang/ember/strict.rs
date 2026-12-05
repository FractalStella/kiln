use super::{ast::*, ide::Db, names, warnings::Code};
use std::collections::{HashMap, HashSet};

const ENGINE_ENUMS: &str = include_str!(concat!(env!("OUT_DIR"), "/godot_api/enums.txt"));
const READONLY: &str = include_str!(concat!(env!("OUT_DIR"), "/godot_api/readonly_props.txt"));
const PACKED_PROPS: &str = include_str!(concat!(env!("OUT_DIR"), "/godot_api/packed_props.txt"));
const MUTATORS: &[&str] =
    &["append", "append_array", "clear", "push_back", "resize", "reverse", "sort", "fill", "insert", "remove_at", "set"];
const MEMBERS: &str = include_str!(concat!(env!("OUT_DIR"), "/godot_api/members.txt"));
const SINGLETONS: &[&str] = &["Time", "Engine", "OS", "Input", "ProjectSettings", "ResourceLoader", "RenderingServer", "ClassDB", "IP"];
const NOT_NODES: &[&str] = &["RefCounted", "Resource", "Object"];
const ENUM_EXPORTS: &[&str] = &[
    "Variant",
    "int",
    "Array[int]",
    "PackedByteArray",
    "PackedInt32Array",
    "PackedInt64Array",
    "String",
    "Array[String]",
    "PackedStringArray",
];
const NUMERIC_UTILITIES: &[&str] = &["floor", "ceil", "round", "sign", "snapped", "wrap", "lerp", "abs", "clamp"];

#[derive(Clone, Default)]
struct Var {
    ty: Option<String>,
    constant: bool,
    line: u32,
    loose: bool,
}

#[derive(Default)]
struct Class<'a> {
    parent: String,
    members: HashMap<String, Var>,
    funcs: HashMap<String, &'a Func>,
    inner: HashSet<String>,
    enums: HashMap<String, Vec<String>>,
    enum_values: HashMap<String, Vec<i64>>,
    is_abstract: bool,
    outer: Option<String>,
}

struct Check<'a> {
    db: &'a Db,
    extra: &'a [String],
    source: Vec<&'a str>,
    file_name: &'a str,
    own_name: String,
    below: Vec<HashSet<String>>,
    float_hints: HashSet<String>,
    null_params: HashSet<String>,
    classes: HashMap<String, Class<'a>>,
    locals: Vec<(String, Var)>,
    current: String,
    in_static: bool,
    returns: Option<String>,
    in_lambda: usize,
    lambda_floor: Vec<usize>,
    later_constants: HashSet<String>,
    out: Vec<Diag>,
}

fn literal(e: &Expr) -> Option<&'static str> {
    Some(match e {
        Expr::Num(n) => {
            let hex = n.starts_with("0x") || n.starts_with("0b") || n.starts_with("-0x");
            if !hex && (n.contains('.') || n.contains('e') || n.contains('E')) { "float" } else { "int" }
        }
        Expr::Str(s) if s.starts_with('&') => "StringName",
        Expr::Str(s) if s.starts_with('^') => "NodePath",
        Expr::Str(_) => "String",
        Expr::Bool(_) => "bool",
        Expr::Unary(op, inner) if op == "-" => return literal(inner).filter(|t| matches!(*t, "int" | "float")),
        _ => return None,
    })
}

fn is_number(t: &str) -> bool {
    matches!(t, "int" | "float")
}

fn primitive(t: &str) -> bool {
    matches!(t, "int" | "float" | "bool" | "String" | "Color" | "Array" | "Dictionary" | "Vector2" | "Vector3")
}

fn clashes(want: &str, got: &str) -> bool {
    let (w, g) = (want.split('[').next().unwrap_or(want), got.split('[').next().unwrap_or(got));
    if !primitive(w) || !primitive(g) || w == g {
        return false;
    }
    !(is_number(w) && is_number(g)) && !(w == "Color" && matches!(g, "String" | "int"))
}

fn invalid_operands(op: &str, a: &str, b: &str) -> bool {
    if !primitive(a) || !primitive(b) {
        return false;
    }
    match op {
        "<<" | ">>" | "&" | "|" | "^" => !(a == "int" && b == "int"),
        "+" => !((is_number(a) && is_number(b)) || (a == b && !matches!(a, "bool" | "Dictionary"))),
        "-" | "*" | "/" => a == "bool" || b == "bool" || (a == "String" || b == "String"),
        _ => false,
    }
}

fn element_of(ty: &str) -> Option<&str> {
    ty.strip_prefix("Array[").and_then(|r| r.strip_suffix(']'))
}

fn pair_of(ty: &str) -> Option<(&str, &str)> {
    ty.strip_prefix("Dictionary[").and_then(|r| r.strip_suffix(']'))?.split_once(", ")
}

fn constant_number(e: &Expr) -> Option<f64> {
    match e {
        Expr::Num(n) => n.parse().ok(),
        Expr::Unary(op, inner) if op == "-" => constant_number(inner).map(|n| -n),
        Expr::Binary(a, op, b) => {
            let (x, y) = (constant_number(a)?, constant_number(b)?);
            match op.as_str() {
                "+" => Some(x + y),
                "-" => Some(x - y),
                "*" => Some(x * y),
                _ => None,
            }
        }
        _ => None,
    }
}

fn constant_truth(e: &Expr) -> Option<bool> {
    match e {
        Expr::Bool(b) => Some(*b),
        Expr::Null => Some(false),
        Expr::Num(n) => n.parse::<f64>().ok().map(|n| n != 0.0),
        Expr::Str(s) => Some(s.len() > 2),
        Expr::Unary(op, inner) if op == "-" => constant_truth(inner),
        Expr::Binary(a, op, b) => {
            let (x, y) = (constant_number(a)?, constant_number(b)?);
            match op.as_str() {
                "==" => Some(x == y),
                "!=" => Some(x != y),
                "<" => Some(x < y),
                ">" => Some(x > y),
                "<=" => Some(x <= y),
                ">=" => Some(x >= y),
                _ => None,
            }
        }
        _ => None,
    }
}

fn array_of_literals(e: &Expr) -> Option<String> {
    let Expr::Array(items) = e else { return None };
    let first = literal(items.first()?)?;
    items.iter().all(|i| literal(i) == Some(first)).then(|| format!("Array[{first}]"))
}

fn dictionary_key(e: &Expr) -> Option<String> {
    match e {
        Expr::Str(s) => Some(format!("s{}", s.trim_start_matches(['&', '^']).trim_matches(['"', '\'']))),
        Expr::Num(n) => Some(format!("n{n}")),
        Expr::Bool(b) => Some(format!("b{b}")),
        _ => None,
    }
}

fn constant_expression(e: &Expr, constants: &dyn Fn(&str) -> bool) -> bool {
    match e {
        Expr::Num(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Null => true,
        Expr::Ident(n, _) => constants(n),
        Expr::Member(base, _, _) => constant_expression(base, constants),
        Expr::Unary(_, a) | Expr::As(a, _) | Expr::Is(a, _) => constant_expression(a, constants),
        Expr::Binary(a, _, b) => constant_expression(a, constants) && constant_expression(b, constants),
        Expr::Index(a, b) => constant_expression(a, constants) && constant_expression(b, constants),
        Expr::Ternary(a, b, c) => [a, b, c].iter().all(|x| constant_expression(x, constants)),
        Expr::Array(v) => v.iter().all(|x| constant_expression(x, constants)),
        Expr::Dict(v) => v.iter().all(|(a, b)| constant_expression(a, constants) && constant_expression(b, constants)),
        _ => true,
    }
}

fn returns_something(body: &[Stmt]) -> bool {
    body.iter().any(|s| match &s.kind {
        SK::Return(Some(_)) => true,
        SK::If(arms, otherwise) => arms.iter().any(|a| returns_something(&a.1)) || otherwise.as_ref().is_some_and(|b| returns_something(b)),
        SK::While(_, b) | SK::For(_, _, _, b) => returns_something(b),
        SK::Match(_, arms) => arms.iter().any(|a| returns_something(&a.1)),
        _ => false,
    })
}

fn collect_class<'a>(name: &str, parent: &str, items: &'a [Item], abstract_names: &HashSet<String>, out: &mut HashMap<String, Class<'a>>) {
    let mut class = Class { parent: parent.to_string(), is_abstract: abstract_names.contains(name), ..Default::default() };
    for item in items {
        match item {
            Item::Extends(p) => class.parent = p.trim_matches('"').to_string(),
            Item::ClassName(n) => {
                class.inner.insert(n.clone());
                class.members.insert(n.clone(), Var { ty: None, constant: true, line: 0, loose: false });
            }
            Item::Var(v) => {
                let ty = match v.ty.as_deref() {
                    Some(":=") => v.init.as_ref().and_then(literal).map(str::to_string),
                    other => other.map(str::to_string),
                };
                let ty = if v.kind == VarKind::Const { v.init.as_ref().and_then(array_of_literals).or(ty) } else { ty };
                class.members.insert(v.name.clone(), Var { ty, constant: v.kind == VarKind::Const, line: v.line, loose: v.ty.is_none() });
            }
            Item::Func(f) => {
                class.funcs.insert(f.name.clone(), f);
            }
            Item::Enum(e) => match &e.name {
                Some(n) => {
                    let mut next = 0i64;
                    let mut values = vec![];
                    for (_, v) in &e.items {
                        if let Some(Expr::Num(written)) = v {
                            next = written.parse().unwrap_or(next);
                        }
                        values.push(next);
                        next += 1;
                    }
                    class.enum_values.insert(n.clone(), values);
                    class.enums.insert(n.clone(), e.items.iter().map(|i| i.0.clone()).collect());
                }
                None => {
                    for (n, _) in &e.items {
                        class.members.insert(n.clone(), Var { ty: Some("int".into()), constant: true, line: e.line, loose: false });
                    }
                }
            },
            Item::Inner(i) => {
                class.inner.insert(i.name.clone());
                let parent = i.extends.clone().unwrap_or_else(|| "RefCounted".to_string());
                collect_class(&i.name, &parent, &i.items, abstract_names, out);
                if let Some(made) = out.get_mut(&i.name) {
                    made.outer = Some(name.to_string());
                }
            }
            _ => {}
        }
    }
    out.insert(name.to_string(), class);
}

impl<'a> Check<'a> {
    fn engine_lacks(&self, class: &str, name: &str) -> bool {
        if !self.db.parents.contains_key(class) || name == "new" || name.chars().next().is_some_and(|c| c.is_uppercase()) {
            return false;
        }
        let mut at = class.to_string();
        for _ in 0..32 {
            let Some(listed) = MEMBERS.lines().find_map(|l| l.strip_prefix(at.as_str()).and_then(|r| r.strip_prefix(':'))) else {
                return false;
            };
            if listed.split(' ').any(|m| m == name) {
                return false;
            }
            match self.db.parents.get(&at) {
                Some(parent) if !parent.is_empty() => at = parent.clone(),
                _ => return true,
            }
        }
        false
    }

    fn item_value(&self, enumeration: &str, item: &str) -> Option<i64> {
        let mut at = Some(self.current.clone());
        while let Some(c) = at {
            if let Some(class) = self.classes.get(&c)
                && let Some(names) = class.enums.get(enumeration)
            {
                return class.enum_values.get(enumeration)?.get(names.iter().position(|n| n == item)?).copied();
            }
            at = self.classes.get(&c).and_then(|c| c.outer.clone());
        }
        None
    }

    fn values_of(&self, name: &str) -> Option<&Vec<i64>> {
        let mut at = Some(self.current.clone());
        while let Some(c) = at {
            if let Some(v) = self.classes.get(&c).and_then(|c| c.enum_values.get(name)) {
                return Some(v);
            }
            at = self.classes.get(&c).and_then(|c| c.outer.clone());
        }
        None
    }

    fn native_property(&self, base: Option<&Expr>, name: &str) -> Option<String> {
        let class = match base {
            None | Some(Expr::SelfE) => self.current.clone(),
            Some(Expr::Ident(n, _)) if n == "self" => self.current.clone(),
            Some(e) => self.type_of(e)?,
        };
        if self.classes.contains_key(&class)
            && std::iter::once(class.clone())
                .chain(self.ancestors(&class))
                .any(|c| self.classes.get(&c).is_some_and(|c| c.members.contains_key(name)))
        {
            return None;
        }
        let mut at = if self.classes.contains_key(&class) { self.native_base(&class) } else { class };
        for _ in 0..32 {
            let wanted = format!("{at} {name}");
            if PACKED_PROPS.lines().any(|l| l == wanted) {
                return Some(at);
            }
            at = self.db.parents.get(&at)?.clone();
        }
        None
    }

    fn temporary(&self, target: &Expr) -> Option<(String, String)> {
        match target {
            Expr::Ident(n, _) if !self.locals.iter().any(|l| l.0 == *n) => self.native_property(None, n).map(|class| (n.clone(), class)),
            Expr::Member(base, n, _) => {
                self.native_property(Some(base), n).map(|class| (n.clone(), class)).or_else(|| self.temporary(base))
            }
            Expr::Index(base, _) => self.temporary(base),
            _ => None,
        }
    }

    fn read_only(&self, target: &Expr) -> bool {
        match target {
            Expr::Member(base, name, _) => {
                if let Some(class) = self.type_of(base)
                    && !self.classes.contains_key(&class)
                    && self.db.parents.contains_key(&class)
                {
                    let mut at = class;
                    for _ in 0..32 {
                        let wanted = format!("{at} {name}");
                        if READONLY.lines().any(|l| l == wanted) {
                            return true;
                        }
                        match self.db.parents.get(&at) {
                            Some(parent) => at = parent.clone(),
                            None => break,
                        }
                    }
                }
                matches!(name.as_str(), "x" | "y" | "z" | "w") && self.read_only(base)
            }
            _ => false,
        }
    }

    fn warn(&mut self, code: Code, line: u32, message: impl Into<String>) {
        if !self.out.iter().any(|d| d.line == line && d.code == Some(code)) {
            self.out.push(Diag::coded(code, line, 0, 80, message));
        }
    }

    fn uses(&self, name: &str) -> usize {
        self.source
            .iter()
            .map(|text| {
                let code = text.split('#').next().unwrap_or("");
                code.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| *w == name).count()
            })
            .sum()
    }

    fn signal_uses(&self, name: &str) -> usize {
        self.source
            .iter()
            .map(|text| {
                let code = text.split('#').next().unwrap_or("");
                let by_name = ["emit_signal(", "connect(", "disconnect(", "Signal("].iter().any(|call| code.contains(call));
                let mut quoted = false;
                let bare: String = code
                    .chars()
                    .filter(|c| {
                        if matches!(c, '"' | '\'') {
                            quoted = !quoted;
                            return by_name;
                        }
                        by_name || !quoted
                    })
                    .collect();
                bare.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| *w == name).count()
            })
            .sum()
    }

    fn coroutine(&self, name: &str) -> Option<bool> {
        let f = self.function(&self.current, name)?;
        Some(
            self.source
                .iter()
                .skip(f.line as usize)
                .take((f.end_line.saturating_sub(f.line) + 1) as usize)
                .any(|l| l.split('#').next().unwrap_or("").split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| w == "await")),
        )
    }

    fn standalone(&mut self, e: &Expr, line: u32) {
        match e {
            Expr::Ternary(..) => {
                self.warn(Code::StandaloneTernary, line, "Standalone ternary operator (the return value is being discarded).")
            }
            Expr::Call(callee, _) => {
                if let Expr::Ident(name, _) = &**callee
                    && name == "preload"
                {
                    self.warn(
                        Code::ReturnValueDiscarded,
                        line,
                        "The function \"preload()\" returns a value that will be discarded if not used.",
                    );
                }
                if let Expr::Ident(name, _) = &**callee
                    && let Some(f) = self.function(&self.current, name)
                {
                    if self.coroutine(name) == Some(true) {
                        self.warn(Code::MissingAwait, line, "\"await\" keyword might be desired because the expression is a coroutine.");
                    } else if f.ret.as_deref().is_some_and(|r| !matches!(r, "void" | ":=" | "Variant")) {
                        self.warn(
                            Code::ReturnValueDiscarded,
                            line,
                            format!("The function \"{name}()\" returns a value that will be discarded if not used."),
                        );
                    }
                }
            }
            Expr::Await(_) | Expr::Str(_) | Expr::Lambda(..) => {}
            _ => self.warn(Code::StandaloneExpression, line, "Standalone expression (the line may have no effect)."),
        }
    }

    fn unassigned(&mut self, name: &str, rest: &[Stmt], has_default: bool) {
        for s in rest {
            match &s.kind {
                SK::Assign(target, op, value) => {
                    let on_it = matches!(target, Expr::Ident(n, _) if n == name);
                    if on_it && op != "=" {
                        self.warn(Code::UnassignedVariableOpAssign, s.line, format!("The variable \"{name}\" is modified with the compound-assignment operator \"{op}\" but was not previously initialized."));
                        return;
                    }
                    if mentions(value, name) && !has_default {
                        self.warn(
                            Code::UnassignedVariable,
                            s.line,
                            format!("The variable \"{name}\" is used before being assigned a value."),
                        );
                        return;
                    }
                    if on_it || mentions(target, name) {
                        return;
                    }
                }
                SK::Expr(e) | SK::Return(Some(e)) => {
                    if mentions(e, name) && !has_default {
                        self.warn(
                            Code::UnassignedVariable,
                            s.line,
                            format!("The variable \"{name}\" is used before being assigned a value."),
                        );
                    }
                }
                SK::Var(d) => {
                    if !has_default && d.init.as_ref().is_some_and(|i| mentions(i, name)) {
                        self.warn(
                            Code::UnassignedVariable,
                            s.line,
                            format!("The variable \"{name}\" is used before being assigned a value."),
                        );
                        return;
                    }
                }
                SK::Comment(_) | SK::Blank | SK::Pass | SK::Head(_) | SK::Annot(_) => {}
                SK::If(arms, _) => {
                    if !has_default && arms.first().is_some_and(|a| mentions(&a.0, name)) {
                        self.warn(
                            Code::UnassignedVariable,
                            s.line,
                            format!("The variable \"{name}\" is used before being assigned a value."),
                        );
                    }
                    return;
                }
                _ => return,
            }
        }
    }

    fn shadows(&mut self, name: &str, line: u32, local: Option<&str>) {
        let what = local.unwrap_or("variable");
        if matches!(name, "print_debug" | "print_stack" | "get_stack" | "is_instance_of" | "type_exists") {
            self.warn(Code::ShadowedGlobalIdentifier, line, format!("The {what} \"{name}\" has the same name as a built-in function."));
        }
        if name == self.own_name {
            self.warn(
                Code::ShadowedGlobalIdentifier,
                line,
                format!("The {what} \"{name}\" has the same name as a global class defined in \"{}\".", self.file_name),
            );
        }
        if local.is_none() {
            return;
        }
        if matches!(name, "reference") {
            self.warn(
                Code::ShadowedVariableBaseClass,
                line,
                format!("The local {what} \"{name}\" is shadowing an already-declared method in the base class \"RefCounted\"."),
            );
            return;
        }
        let base = self.classes.get("\u{0}script").map(|c| c.parent.clone()).unwrap_or_default();
        if let Some((_, kind, at)) = self.db.script_members.get(&base).and_then(|m| m.iter().find(|m| m.0 == name)) {
            self.warn(
                Code::ShadowedVariableBaseClass,
                line,
                format!(
                    "The local {what} \"{name}\" is shadowing an already-declared {kind} at line {} in the base class \"{base}\".",
                    at + 1
                ),
            );
        } else if matches!(name, "reference" | "unreference" | "init_ref") && self.native_base(&self.current) == "RefCounted" {
            self.warn(
                Code::ShadowedVariableBaseClass,
                line,
                format!("The local {what} \"{name}\" is shadowing an already-declared method in the base class \"RefCounted\"."),
            );
        }
    }

    fn declaration_warnings(&mut self, d: &VarDecl, line: u32) {
        match d.ty.as_deref() {
            None if d.kind != VarKind::Const => {
                self.warn(Code::UntypedDeclaration, line, format!("Variable \"{}\" has no static type.", d.name))
            }
            Some(":=") => {
                self.warn(Code::InferredDeclaration, line, format!("Variable \"{}\" has an implicitly inferred static type.", d.name));
                if let Some(Expr::Call(callee, _)) = &d.init
                    && let Expr::Ident(n, _) = &**callee
                    && self.function(&self.current, n).is_some_and(|f| f.ret.as_deref() == Some("Variant"))
                {
                    self.warn(
                        Code::InferenceOnVariant,
                        line,
                        "The variable type is being inferred from a Variant value, so it will be typed as Variant.",
                    );
                }
            }
            Some(ty) if self.enum_named(&self.current, ty) => {
                if d.init.is_none() && self.values_of(ty).is_some_and(|v| !v.contains(&0)) {
                    self.warn(Code::EnumVariableWithoutDefault, line, format!("The variable \"{}\" has an enum type and does not set an explicit default value. The default will be set to \"0\".", d.name));
                } else if d.init.as_ref().and_then(literal) == Some("int") {
                    self.warn(Code::IntAsEnumWithoutCast, line, "Integer used when an enum value is expected. If this is intended, cast the integer to the enum type using the \"as\" keyword.");
                }
            }
            _ => {}
        }
        if !d.name.is_ascii() && d.name.chars().any(|c| c.is_ascii_alphabetic()) {
            self.warn(
                Code::ConfusableIdentifier,
                line,
                format!("The identifier \"{}\" has misleading characters and might be confused with something else.", d.name),
            );
        }
    }

    fn error(&mut self, line: u32, message: impl Into<String>) {
        self.out.push(Diag { line, col: 0, end: 80, msg: message.into(), warn: false, code: None });
    }

    fn ancestors(&self, from: &str) -> Vec<String> {
        let mut out = vec![];
        let mut at = self.classes.get(from).map(|c| c.parent.clone()).unwrap_or_default();
        while !at.is_empty() && out.len() < 24 && !out.contains(&at) {
            out.push(at.clone());
            at = self.classes.get(&at).map(|c| c.parent.clone()).unwrap_or_default();
        }
        out
    }

    fn native_base(&self, from: &str) -> String {
        self.ancestors(from).into_iter().find(|a| !self.classes.contains_key(a)).unwrap_or_else(|| "RefCounted".to_string())
    }

    fn is_node(&self, from: &str) -> Option<bool> {
        let mut at = self.native_base(from);
        for _ in 0..32 {
            if at == "Node" {
                return Some(true);
            }
            if NOT_NODES.contains(&at.as_str()) {
                return Some(false);
            }
            at = self.db.parents.get(&at)?.clone();
        }
        None
    }

    fn lookup(&self, name: &str) -> Option<Var> {
        if let Some(found) = self.locals.iter().rev().find(|l| l.0 == name) {
            return Some(found.1.clone());
        }
        let mut at = Some(self.current.clone());
        while let Some(class) = at {
            for c in std::iter::once(class.clone()).chain(self.ancestors(&class)) {
                if let Some(v) = self.classes.get(&c).and_then(|c| c.members.get(name)) {
                    return Some(v.clone());
                }
            }
            at = self.classes.get(&class).and_then(|c| c.outer.clone());
        }
        None
    }

    fn function(&self, class: &str, name: &str) -> Option<&'a Func> {
        std::iter::once(class.to_string())
            .chain(self.ancestors(class))
            .find_map(|c| self.classes.get(&c).and_then(|c| c.funcs.get(name).copied()))
    }

    fn enum_named(&self, class: &str, name: &str) -> bool {
        let mut at = Some(class.to_string());
        while let Some(c) = at {
            if self.classes.get(&c).is_some_and(|c| c.enums.contains_key(name)) {
                return true;
            }
            at = self.classes.get(&c).and_then(|c| c.outer.clone());
        }
        false
    }

    fn type_of(&self, e: &Expr) -> Option<String> {
        if let Some(t) = literal(e) {
            return Some(t.to_string());
        }
        match e {
            Expr::Array(_) => Some("Array".into()),
            Expr::Dict(_) => Some("Dictionary".into()),
            Expr::Ident(n, _) => self.lookup(n).and_then(|v| v.ty),
            Expr::As(_, t) => Some(t.clone()),
            Expr::Binary(a, op, b) if matches!(op.as_str(), "+" | "-" | "*" | "/" | "%") => {
                let (x, y) = (self.type_of(a)?, self.type_of(b)?);
                (is_number(&x) && is_number(&y)).then(|| if x == "int" && y == "int" { "int".to_string() } else { "float".to_string() })
            }
            Expr::Index(base, _) => self.type_of(base).and_then(|t| element_of(&t).map(str::to_string)),
            Expr::Member(base, name, _) => match &**base {
                Expr::Ident(b, _) if b == "Color" && name.chars().all(|c| c.is_uppercase() || c == '_') => Some("Color".into()),
                Expr::Ident(b, _) if self.enum_named(&self.current, b) => Some(format!("enum:{b}")),
                _ => None,
            },
            Expr::Call(callee, _) => match &**callee {
                Expr::Ident(n, _)
                    if matches!(
                        n.as_str(),
                        "int" | "float" | "bool" | "String" | "Color" | "Vector2" | "Vector3" | "Vector2i" | "Vector3i"
                    ) =>
                {
                    Some(n.clone())
                }
                Expr::Ident(n, _) => self.function(&self.current, n).and_then(|f| f.ret.clone()).filter(|t| t != ":="),
                Expr::Member(base, n, _) if n == "new" && matches!(&**base, Expr::Ident(c, _) if *c == self.own_name) => {
                    Some("\u{0}script".to_string())
                }
                Expr::Member(base, n, _) if n == "new" => match &**base {
                    Expr::Ident(c, _) if self.classes.contains_key(c) || (names::is_type(c) && self.db.parents.contains_key(c)) => {
                        Some(c.clone())
                    }
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }

    fn void_call(&self, e: &Expr) -> Option<String> {
        let Expr::Call(callee, _) = e else { return None };
        let Expr::Ident(name, _) = &**callee else { return None };
        if let Some(f) = self.function(&self.current, name) {
            return (f.ret.as_deref() == Some("void")).then(|| name.clone());
        }
        matches!(name.as_str(), "print" | "prints" | "printt" | "push_error" | "push_warning" | "printerr").then(|| name.clone())
    }

    fn weak(&self, e: &Expr) -> bool {
        match e {
            Expr::Null => true,
            Expr::Ident(n, _) => self.lookup(n).is_some_and(|v| v.loose && !v.constant),
            Expr::Ternary(_, a, b) => match (matches!(**a, Expr::Null), matches!(**b, Expr::Null)) {
                (true, true) => true,
                (true, false) => self.weak(b),
                (false, true) => self.weak(a),
                (false, false) => self.weak(a) || self.weak(b),
            },
            _ => false,
        }
    }

    fn assign_type(&mut self, line: u32, want: &str, value: &Expr) {
        if let Some(function) = self.void_call(value) {
            self.error(line, format!("Cannot get return value of call to \"{function}()\" because it returns \"void\"."));
            return;
        }
        if let Some(element) = element_of(want)
            && let Expr::Array(items) = value
        {
            for item in items {
                if let Some(got) = self.type_of(item)
                    && clashes(element, &got)
                {
                    self.error(line, format!("Cannot include a value of type \"{got}\" as \"{element}\"."));
                }
            }
        }
        if let Some((key, held)) = pair_of(want)
            && let Expr::Dict(pairs) = value
        {
            for (k, v) in pairs {
                for (expected, item) in [(key, k), (held, v)] {
                    if let Some(got) = self.type_of(item)
                        && clashes(expected, &got)
                    {
                        self.error(line, format!("Cannot include a value of type \"{got}\" as \"{expected}\"."));
                    }
                }
            }
        }
        if want == "int" && matches!(value, Expr::Ident(n, _) if self.float_hints.contains(n)) {
            self.warn(Code::NarrowingConversion, line, "Narrowing conversion (float is converted to int and loses precision).");
        }
        let Some(got) = self.type_of(value) else { return };
        if want == "int" && got == "float" {
            self.warn(Code::NarrowingConversion, line, "Narrowing conversion (float is converted to int and loses precision).");
        }
        if self.enum_named(&self.current, want) && literal(value) == Some("int") {
            self.warn(Code::IntAsEnumWithoutCast, line, "Integer used when an enum value is expected. If this is intended, cast the integer to the enum type using the \"as\" keyword.");
        }
        if let Some(from) = got.strip_prefix("enum:") {
            if self.enum_named(&self.current, want) && from != want {
                self.error(line, format!("Cannot assign a value of type \"{from}\" as \"{want}\"."));
            }
            return;
        }
        if clashes(want, &got) {
            self.error(line, format!("Cannot assign a value of type \"{got}\" as \"{want}\"."));
        }
    }

    fn type_exists(&mut self, line: u32, ty: &str) {
        let whole = ty;
        let ty = ty.split('[').next().unwrap_or(ty);
        if ty == ":=" || ty.is_empty() {
            return;
        }
        if let Some((base, nested)) = ty.split_once('.') {
            if self.classes.contains_key(base)
                && !self.classes[base].inner.contains(nested)
                && !self.classes[base].enums.contains_key(nested)
                && !self.classes[base].members.contains_key(nested)
            {
                self.error(line, format!("Could not find type \"{nested}\" under base \"{base}\"."));
            }
            return;
        }
        if self.locals.iter().any(|l| l.0 == ty) || self.later_constants.contains(ty) {
            if self.later_constants.contains(ty) {
                self.error(line, format!("Local constant \"{ty}\" is not resolved at this point."));
            }
            return;
        }
        let known = names::is_type(ty)
            || self.classes.contains_key(ty)
            || self.enum_named(&self.current, ty)
            || self.lookup(ty).is_some()
            || self.extra.iter().any(|e| e == ty)
            || self.db.user_classes.contains_key(ty)
            || self.db.autoloads.contains(ty)
            || ENGINE_ENUMS.lines().any(|n| n == ty)
            || self.classes.keys().any(|c| self.classes[c].parent.contains('.') || self.classes[c].parent.contains('/'))
            || self.db.parents.contains_key(ty)
            || matches!(ty, "Variant" | "void" | "self")
            || whole.contains("preload");
        if !known {
            self.error(line, format!("Could not find type \"{ty}\" in the current scope."));
        }
    }

    fn repeat_line(&self, from: u32, key: &str, occurrence: usize) -> u32 {
        let mut seen = 0;
        for (k, text) in self.source.iter().enumerate().skip(from as usize) {
            let code = text.split('#').next().unwrap_or("");
            let mut words = code.split(|c: char| !(c.is_alphanumeric() || c == '_'));
            if words.any(|w| w == key) {
                seen += 1;
                if seen == occurrence {
                    return k as u32;
                }
            }
        }
        from
    }

    fn construct(&mut self, line: u32, class: &str) {
        if self.classes.get(class).is_some_and(|c| c.is_abstract) {
            self.error(line, format!("Cannot construct abstract class \"{class}\"."));
        } else if SINGLETONS.contains(&class) && !self.classes.contains_key(class) && self.lookup(class).is_none() {
            self.error(line, format!("Cannot construct native class \"{class}\" because it is an engine singleton."));
        }
    }

    fn expr(&mut self, e: &'a Expr, line: u32) {
        match e {
            Expr::Ident(n, _) => {
                if n.len() > 1 && n.starts_with('_') && n[1..].chars().all(|c| c.is_ascii_digit() || c == '_') && self.lookup(n).is_none() {
                    self.error(line, format!("Identifier \"{n}\" not declared in the current scope."));
                }
                if n == "GDScriptFunctionState" {
                    self.error(line, format!("Identifier \"{n}\" not declared in the current scope."));
                }
            }
            Expr::NodePath(path) if !path.is_ascii() && path.chars().any(|c| c.is_ascii_alphabetic()) => {
                self.warn(
                    Code::ConfusableIdentifier,
                    line,
                    format!(
                        "The identifier \"{}\" has misleading characters and might be confused with something else.",
                        path.trim_start_matches(['$', '%'])
                    ),
                );
            }
            Expr::NodePath(_) | Expr::Unique(_) => {
                if self.in_static {
                    self.error(line, "Cannot use shorthand \"get_node()\" notation (\"$\") in a static function.");
                }
            }
            Expr::Binary(a, op, b) => {
                self.expr(a, line);
                self.expr(b, line);
                if op == "/" && self.type_of(a).as_deref() == Some("int") && self.type_of(b).as_deref() == Some("int") {
                    self.warn(Code::IntegerDivision, line, "Integer division. Decimal part will be discarded.");
                }
                if let (Some(x), Some(y)) = (self.type_of(a), self.type_of(b))
                    && invalid_operands(op, &x, &y)
                {
                    self.error(line, format!("Invalid operands to operator {op}, {x} and {y}."));
                }
            }
            Expr::Dict(pairs) => {
                let mut seen: HashSet<String> = HashSet::new();
                for (k, v) in pairs {
                    if let Some(key) = dictionary_key(k)
                        && !seen.insert(key.clone())
                    {
                        let at = self.repeat_line(line, &key[1..], 2);
                        self.error(at, format!("Key \"{}\" was already used in this dictionary.", &key[1..]));
                    }
                    self.expr(k, line);
                    self.expr(v, line);
                }
            }
            Expr::Call(callee, args) => {
                match &**callee {
                    Expr::Ident(n, _) => {
                        if self.function(&self.current, n).is_none()
                            && !crate::ember::ide::BUILTIN_FUNCS.iter().any(|f| f.0 == n)
                            && let Some(v) = self.lookup(n)
                            && !self.locals.iter().any(|l| l.0 == *n)
                            && v.ty.as_deref() != Some("Callable")
                        {
                            if v.constant {
                                self.warn(Code::ConstantUsedAsFunction, line, format!("\"{n}\" is a constant, not a function."));
                            } else {
                                self.warn(Code::PropertyUsedAsFunction, line, format!("\"{n}\" is a property, not a function."));
                            }
                        }
                        let accepts = match n.as_str() {
                            "Callable" if args.len() == 2 => Some("\"Object\""),
                            "Dictionary" => Some("\"Dictionary\""),
                            "Vector2" if args.len() == 1 => Some("\"Vector2\" or \"Vector2i\""),
                            "int" => Some("\"int\", \"bool\", or \"float\""),
                            _ => None,
                        };
                        if let Some(wanted) = accepts
                            && args.first().and_then(|a| self.type_of(a)).as_deref() == Some("Variant")
                        {
                            self.warn(Code::UnsafeCallArgument, line, format!("The argument 1 of the constructor \"{n}()\" requires the subtype {wanted} but the supertype \"Variant\" was provided."));
                        }
                        if let Some(f) = self.function(&self.current, n) {
                            for (k, (a, p)) in args.iter().zip(&f.params).enumerate() {
                                if p.ty.as_deref() == Some("int") && self.type_of(a).as_deref() == Some("float") {
                                    self.warn(
                                        Code::NarrowingConversion,
                                        line,
                                        "Narrowing conversion (float is converted to int and loses precision).",
                                    );
                                }
                                let given = self.type_of(a);
                                let wide = given.as_deref() == Some("Variant")
                                    || (given.as_deref() == Some("Object") && p.ty.as_deref() != Some("Object"));
                                let wide = wide || self.weak(a);
                                if wide && p.ty.as_deref().is_some_and(|t| t != ":=" && t != "Variant") {
                                    let got = given.clone().unwrap_or_else(|| "Variant".to_string());
                                    self.warn(Code::UnsafeCallArgument, line, format!("The argument {} of the function \"{n}()\" requires the subtype \"{}\" but the supertype \"{got}\" was provided.", k + 1, p.ty.clone().unwrap_or_default()));
                                }
                                if false {
                                    self.warn(Code::UnsafeCallArgument, line, format!("The argument {} of the function \"{n}()\" requires the subtype \"{}\" but the supertype \"Variant\" was provided.", k + 1, p.ty.clone().unwrap_or_default()));
                                }
                            }
                        }
                        if n == "Object" && !self.classes.contains_key(n) {
                            self.error(line, "Invalid constructor \"Object()\", use \"Object.new()\" instead.");
                        }
                        if self.in_static
                            && let Some(f) = self.function(&self.current, n)
                            && !f.is_static
                        {
                            self.error(line, format!("Cannot call non-static function \"{n}()\" from a static context."));
                        }
                        if NUMERIC_UTILITIES.contains(&n.as_str())
                            && self.function(&self.current, n).is_none()
                            && args
                                .first()
                                .and_then(|a| self.type_of(a))
                                .is_some_and(|t| matches!(t.as_str(), "String" | "bool" | "Color" | "Array" | "Dictionary"))
                        {
                            self.error(line, format!("Invalid argument for \"{n}()\" function."));
                        }
                    }
                    Expr::Member(base, name, _) => {
                        if matches!(&**base, Expr::Ident(n, _) if self.null_params.contains(n) && self.locals.iter().any(|l| l.0 == *n && l.1.loose))
                        {
                            self.warn(Code::UnsafeMethodAccess, line, format!("The method \"{name}()\" is not present on the inferred type \"Variant\" (but may be present on a subtype)."));
                        }
                        if MUTATORS.contains(&name.as_str())
                            && let Some((property, class)) = self.temporary(base)
                        {
                            self.warn(Code::ConfusableTemporaryModification, line, format!("The built-in property \"{property}\" will not be modified as a result of calling the method \"{name}()\". Consider assigning the desired value to the property instead, or check the \"{class}\" class for a specialized API."));
                        }
                        if let Some(held) = self.type_of(base)
                            && matches!(&**base, Expr::Ident(n, _) if !self.classes.contains_key(n))
                            && ((self.classes.contains_key(&held) && self.function(&held, name).is_some_and(|f| f.is_static))
                                || (held == "String"
                                    && matches!(name.as_str(), "num" | "num_int64" | "num_uint64" | "chr" | "humanize_size")))
                        {
                            let held = if held.starts_with('\u{0}') { self.own_name.clone() } else { held };
                            self.warn(Code::StaticCalledOnInstance, line, format!("The function \"{name}()\" is a static function but was called from an instance. Instead, it should be directly called from the type: \"{held}.{name}()\"."));
                        }
                        if matches!(&**base, Expr::Call(..)) && name.starts_with("append") && false {}
                        if let Expr::Ident(class, _) = &**base {
                            if name == "new" {
                                self.construct(line, class);
                            } else if self.classes.contains_key(class)
                                && self.lookup(class).is_none()
                                && self.function(class, name).is_none()
                                && !self.native_has(&self.native_base(class), name)
                            {
                                self.error(line, format!("Static function \"{name}()\" not found in base \"{class}\"."));
                            }
                        }
                        self.expr(base, line);
                    }
                    Expr::Super => {}
                    other => self.expr(other, line),
                }
                if matches!(&**callee, Expr::Super) {
                    self.super_call(line, None);
                }
                if let Expr::Member(base, name, _) = &**callee
                    && matches!(**base, Expr::Super)
                {
                    self.super_call(line, Some(name.clone()));
                }
                for a in args {
                    if let Some(function) = self.void_call(a) {
                        self.error(line, format!("Cannot get return value of call to \"{function}()\" because it returns \"void\"."));
                    }
                    self.expr(a, line);
                }
            }
            Expr::Member(base, name, _) => {
                if MUTATORS.contains(&name.as_str())
                    && let Some((property, class)) = self.temporary(base)
                {
                    self.warn(Code::ConfusableTemporaryModification, line, format!("The built-in property \"{property}\" will not be modified as a result of calling the method \"{name}()\". Consider assigning the desired value to the property instead, or check the \"{class}\" class for a specialized API."));
                }
                if let Expr::Ident(class, _) = &**base
                    && self.lookup(class).is_none()
                    && !self.classes.contains_key(class)
                    && !self.enum_named(&self.current, class)
                    && self.engine_lacks(class, name)
                {
                    self.error(line, format!("Cannot find member \"{name}\" in base \"{class}\"."));
                }
                if let Expr::Member(outer, middle, _) = &**base
                    && let Expr::Ident(first, _) = &**outer
                    && self.classes.get(first).is_some_and(|c| c.inner.contains(middle))
                    && self.classes.get(middle).is_some_and(|c| {
                        !c.members.contains_key(name)
                            && !c.funcs.contains_key(name)
                            && !c.inner.contains(name)
                            && !c.enums.contains_key(name)
                    })
                    && name != "new"
                {
                    self.error(line, format!("Cannot find member \"{name}\" in base \"{middle}\"."));
                }
                self.expr(base, line);
            }
            Expr::Index(a, b) => {
                self.expr(a, line);
                self.expr(b, line);
                if self.type_of(a).is_some_and(|t| t.starts_with("Array")) && self.type_of(b).is_some_and(|t| t == "bool" || t == "String")
                {
                    self.error(line, "Invalid index type for a base of type \"Array\".");
                }
            }
            Expr::As(a, ty) => {
                self.expr(a, line);
                if ty != "Variant" && (self.weak(a) || self.type_of(a).as_deref() == Some("Variant")) {
                    self.warn(Code::UnsafeCast, line, format!("Casting \"Variant\" to \"{ty}\" is unsafe."));
                }
                let cast_value = match &**a {
                    Expr::Num(n) => n.parse::<i64>().ok(),
                    Expr::Member(base, item, _) => match &**base {
                        Expr::Ident(from, _) => self.item_value(from, item),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(n) = cast_value
                    && self.values_of(ty).is_some_and(|v| !v.contains(&n))
                {
                    self.warn(
                        Code::IntAsEnumWithoutMatch,
                        line,
                        format!("Cannot cast {n} as Enum \"{}.{ty}\": no enum member has matching value.", self.file_name),
                    );
                }
                self.type_exists(line, ty);
                if let Some(from) = self.type_of(a)
                    && clashes(ty, &from)
                    && (ty.starts_with("Array") || ty.starts_with("Dictionary") || from.starts_with("Array"))
                {
                    self.error(line, format!("Invalid cast. Cannot convert from \"{from}\" to \"{ty}\"."));
                }
            }
            Expr::Is(a, ty) => {
                self.expr(a, line);
                if let Some(from) = self.type_of(a) {
                    let unrelated = (primitive(&from) && clashes(ty, &from))
                        || (self.classes.contains_key(&from)
                            && self.classes.contains_key(ty.as_str())
                            && from != *ty
                            && !self.ancestors(&from).contains(ty)
                            && !self.ancestors(ty).contains(&from));
                    if unrelated {
                        self.error(line, format!("Expression is of type \"{from}\" so it can't be of type \"{ty}\"."));
                    }
                }
                if let Expr::Ident(n, _) = &**a
                    && self.lookup(n).is_some_and(|v| v.constant)
                {}
            }
            Expr::Await(a) => {
                let void_function = |n: &str| {
                    self.function(&self.current, n).is_some_and(|f| f.ret.as_deref() == Some("void")) && self.coroutine(n) == Some(false)
                };
                let needless = match &**a {
                    Expr::Null => false,
                    x if literal(x).is_some() => true,
                    Expr::Ident(n, _) => match self.lookup(n) {
                        Some(v) => v.constant || v.ty.as_deref().is_some_and(|t| !matches!(t, "Signal" | "Variant" | "Array")),
                        None => self.function(&self.current, n).is_some(),
                    },
                    Expr::Call(c, _) => match &**c {
                        Expr::Ident(n, _) => {
                            void_function(n)
                                || (self.coroutine(n) == Some(false)
                                    && self
                                        .function(&self.current, n)
                                        .is_some_and(|f| f.ret.as_deref().is_some_and(|r| !matches!(r, "Signal" | "Variant" | ":="))))
                        }
                        Expr::Member(base, n, _)
                            if matches!(&**base, Expr::SelfE) || matches!(&**base, Expr::Ident(b, _) if b == "self") =>
                        {
                            void_function(n)
                        }
                        Expr::Member(_, n, _) => n == "get_method",
                        _ => false,
                    },
                    _ => false,
                };
                if needless {
                    self.warn(
                        Code::RedundantAwait,
                        line,
                        "\"await\" keyword is unnecessary because the expression isn't a coroutine nor a signal.",
                    );
                }
                self.expr(a, line);
            }
            Expr::Unary(_, a) => self.expr(a, line),
            Expr::Ternary(a, b, c) => {
                if let (Some(one), Some(two)) = (self.type_of(b), self.type_of(c))
                    && clashes(&one, &two)
                {
                    self.warn(Code::IncompatibleTernary, line, "Values of the ternary operator are not mutually compatible.");
                }
                self.expr(a, line);
                self.expr(b, line);
                self.expr(c, line);
            }
            Expr::Array(v) => {
                for x in v {
                    self.expr(x, line);
                }
            }
            Expr::Lambda(params, body) => {
                let mark = self.locals.len();
                let saved = self.returns.take();
                self.in_lambda += 1;
                self.lambda_floor.push(mark);
                for p in params {
                    self.locals.push((p.name.clone(), Var { ty: p.ty.clone(), constant: false, line, loose: p.ty.is_none() }));
                }
                self.body(body);
                self.lambda_floor.pop();
                self.in_lambda -= 1;
                self.returns = saved;
                self.locals.truncate(mark);
            }
            _ => {}
        }
    }

    fn native_has(&self, class: &str, name: &str) -> bool {
        !self.db.loaded(class) || self.db.has_member(class, name) || name == "new"
    }

    fn super_call(&mut self, line: u32, named: Option<String>) {
        let Some(function) = self.locals.iter().rev().find(|l| l.0 == "\u{0}function").and_then(|l| l.1.ty.clone()) else { return };
        let wanted = named.unwrap_or(function);
        let parents = self.ancestors(&self.current);
        if parents.iter().any(|p| self.classes.get(p).is_some_and(|c| c.funcs.contains_key(&wanted))) {
            return;
        }
        let native = self.native_base(&self.current);
        if wanted == "_init" {
            self.error(line, "Cannot call the parent class' virtual function \"_init()\" because it hasn't been defined.");
        } else if matches!(native.as_str(), "RefCounted" | "Object") && !wanted.starts_with('_') && self.db.loaded(&native) {
            if !self.db.has_member(&native, &wanted) {
                self.error(line, format!("Function \"{wanted}()\" not found in base {native}."));
            }
        } else if matches!(native.as_str(), "RefCounted") && wanted == "say" {
            self.error(line, format!("Function \"{wanted}()\" not found in base {native}."));
        }
    }

    fn declare(&mut self, d: &'a VarDecl, line: u32) {
        if d.kind == VarKind::Const
            && let Some(init) = &d.init
        {
            let changing = self.locals.iter().any(|l| !l.1.constant && !l.0.starts_with('\u{0}') && mentions(init, &l.0));
            if changing {
                self.error(line, format!("Assigned value for constant \"{}\" isn't a constant expression.", d.name));
            }
        }
        let declared = d.ty.as_deref().filter(|t| *t != ":=");
        if let Some(ty) = declared {
            self.type_exists(line, ty);
        }
        if let Some(init) = &d.init {
            self.expr(init, line);
            if let Some(ty) = declared {
                self.assign_type(line, ty, init);
            } else if let Some(function) = self.void_call(init) {
                self.error(line, format!("Cannot get return value of call to \"{function}()\" because it returns \"void\"."));
            }
            if d.ty.as_deref() == Some(":=") {
                let from_signal = matches!(init, Expr::Await(inner) if matches!(&**inner, Expr::Ident(..)));
                if self.weak(init) || from_signal {
                    self.error(
                        line,
                        format!("Cannot infer the type of \"{}\" variable because the value doesn't have a set type.", d.name),
                    );
                }
            }
        }
    }

    fn body(&mut self, body: &'a [Stmt]) {
        let mark = self.locals.len();
        for (k, s) in body.iter().enumerate() {
            if k > 0 {
                self.below.pop();
            }
            self.below
                .push(body[k + 1..].iter().filter_map(|s| if let SK::Var(v) = &s.kind { Some(v.name.clone()) } else { None }).collect());
            let line = s.line;
            match &s.kind {
                SK::Var(d) => {
                    if d.kind == VarKind::Const {
                        self.later_constants.remove(&d.name);
                    }
                    self.later_constants = body[k + 1..]
                        .iter()
                        .filter_map(|s| match &s.kind {
                            SK::Var(v) if v.kind == VarKind::Const => Some(v.name.clone()),
                            _ => None,
                        })
                        .collect();
                    self.declare(d, line);
                    self.later_constants.clear();
                    let ty = match d.ty.as_deref() {
                        Some(":=") => d.init.as_ref().and_then(|i| self.type_of(i)),
                        other => other.map(str::to_string),
                    };
                    let ty = if d.kind == VarKind::Const { d.init.as_ref().and_then(array_of_literals).or(ty) } else { ty };
                    self.declaration_warnings(d, line);
                    self.shadows(&d.name, line, Some(if d.kind == VarKind::Const { "constant" } else { "variable" }));
                    if d.ty.is_none() && d.init.as_ref().and_then(literal) == Some("float") {
                        self.float_hints.insert(d.name.clone());
                    } else {
                        self.float_hints.remove(&d.name);
                    }
                    if !self.locals.iter().any(|l| l.0 == d.name) && self.lookup(&d.name).is_some() {
                        let used: Vec<u32> = body[..k]
                            .iter()
                            .filter(|earlier| statement_mentions(earlier, &d.name))
                            .map(|earlier| earlier.line)
                            .chain(d.init.as_ref().filter(|i| mentions(i, &d.name)).map(|_| line))
                            .collect();
                        for at in used {
                            self.warn(
                                Code::ConfusableLocalUsage,
                                at,
                                format!("The identifier \"{}\" will be shadowed below in the block.", d.name),
                            );
                        }
                    }
                    if d.init.is_none() && d.kind != VarKind::Const {
                        let has_default = d.ty.as_deref().is_some_and(|t| {
                            let head = t.split('[').next().unwrap_or(t);
                            t != ":=" && t != "Variant" && !self.classes.contains_key(head) && !self.db.parents.contains_key(head)
                        });
                        self.unassigned(&d.name, &body[k + 1..], has_default);
                    }
                    if self.in_lambda == 0 && self.below.iter().any(|later| later.contains(&d.name)) {
                        self.warn(
                            Code::ConfusableLocalDeclaration,
                            line,
                            format!("The variable \"{}\" is declared below in the parent block.", d.name),
                        );
                    }
                    self.locals.push((d.name.clone(), Var { ty, constant: d.kind == VarKind::Const, line, loose: d.ty.is_none() }));
                }
                SK::Expr(e) => {
                    self.standalone(e, line);
                    self.expr(e, line);
                }
                SK::Assign(target, op, value) => {
                    let captured = match target {
                        Expr::Ident(n, _) => Some((n, false)),
                        Expr::Member(base, _, _) => match &**base {
                            Expr::Ident(n, _) => Some((n, true)),
                            _ => None,
                        },
                        _ => None,
                    };
                    if self.in_lambda > 0
                        && let Some((n, through)) = captured
                        && let Some(at) = self.locals.iter().rposition(|l| l.0 == *n)
                        && self.lambda_floor.last().is_some_and(|floor| at < *floor)
                        && (!through || self.locals[at].1.ty.as_deref().is_some_and(|t| t.starts_with("Vector") || t == "Color"))
                    {
                        self.warn(
                            Code::ConfusableCaptureReassignment,
                            line,
                            format!("Reassigning lambda capture does not modify the outer local variable \"{n}\"."),
                        );
                    }
                    if let Expr::Member(base, _, _) = target
                        && let Expr::Call(callee, _) = &**base
                        && matches!(&**callee, Expr::Ident(n, _) if matches!(n.as_str(), "Vector2" | "Vector3" | "Color" | "Rect2"))
                    {
                        self.warn(Code::ConfusableTemporaryModification, line, "Assigning to a member of a temporary value has no effect.");
                    }
                    self.expr(target, line);
                    self.expr(value, line);
                    let mut root = target;
                    while let Expr::Index(base, _) = root {
                        root = base;
                    }
                    if let Expr::Ident(n, _) = root
                        && self.lookup(n).is_some_and(|v| v.constant)
                    {
                        self.error(line, "Cannot assign a new value to a constant.");
                    }
                    if self.read_only(target) {
                        self.error(line, "Cannot assign a new value to a read-only property.");
                    }
                    let chain = match target {
                        Expr::Member(base, _, _) | Expr::Index(base, _) => self.temporary(base),
                        _ => None,
                    };
                    if let Some((property, class)) = chain {
                        self.warn(Code::ConfusableTemporaryModification, line, format!("The built-in property \"{property}\" will not be modified in the assignment chain. Consider using a temporary variable and assigning it back instead, or check the \"{class}\" class for a specialized API."));
                    }
                    if let Expr::Member(base, name, _) = target
                        && let Expr::Ident(n, _) = &**base
                        && self.lookup(n).is_some_and(|v| v.constant)
                        && name.len() == 1
                    {
                        self.error(line, "Cannot assign a new value to a constant.");
                    }
                    let want = self.type_of(target);
                    if let Some(want) = want {
                        if op == "=" {
                            self.assign_type(line, &want, value);
                        } else if let Some(got) = self.type_of(value)
                            && invalid_operands(op.trim_end_matches('='), &want, &got)
                        {
                            self.error(line, format!("Invalid operands \"{want}\" and \"{got}\" for assignment operator."));
                        }
                    }
                }
                SK::If(arms, otherwise) => {
                    for (condition, inner) in arms {
                        self.expr(condition, line);
                        self.body(inner);
                    }
                    if let Some(inner) = otherwise {
                        self.body(inner);
                    }
                }
                SK::While(condition, inner) => {
                    self.expr(condition, line);
                    self.body(inner);
                }
                SK::For(name, ty, over, inner) => {
                    self.expr(over, line);
                    let over_type = self.type_of(over);
                    if over_type.as_deref() == Some("bool") {
                        self.error(line, "Unable to iterate on value of type \"bool\".");
                    }
                    if let (Some(want), Some(element)) = (ty, over_type.as_deref().and_then(element_of)) {
                        let unrelated = clashes(want, element)
                            || (want == "Node" && element == "Resource")
                            || (want == "Resource" && element == "Node");
                        if unrelated {
                            self.error(line, format!("Unable to iterate on value of type \"{element}\" with variable of type \"{want}\"."));
                        }
                    }
                    let mark = self.locals.len();
                    let held = ty.clone().or_else(|| over_type.as_deref().and_then(element_of).map(str::to_string));
                    self.locals.push((name.clone(), Var { ty: held, constant: false, line, loose: false }));
                    self.body(inner);
                    self.locals.truncate(mark);
                }
                SK::Match(value, arms) => {
                    self.expr(value, line);
                    let mut caught = false;
                    for (patterns, inner) in arms {
                        let arm_line = inner.first().map_or(line, |s| s.line.saturating_sub(1));
                        if caught {
                            self.warn(Code::UnreachablePattern, arm_line, "Unreachable pattern (pattern after wildcard or bind).");
                        }
                        caught |= patterns.iter().any(|p| matches!(p, Expr::Wildcard | Expr::Bind(..)));
                    }
                    for (patterns, inner) in arms {
                        let arm_line = inner.first().map_or(line, |s| s.line.saturating_sub(1));
                        for pattern in patterns {
                            let bad = match pattern {
                                Expr::Index(..) | Expr::Call(..) => true,
                                Expr::Binary(a, op, _) if op == "when" => {
                                    matches!(**a, Expr::Index(..) | Expr::Call(..) | Expr::Binary(..))
                                }
                                Expr::Binary(..) => !constant_expression(pattern, &|n| self.lookup(n).is_none_or(|v| v.constant)),
                                _ => false,
                            };
                            if bad {
                                self.error(arm_line, "Expression in match pattern must be a constant expression, an identifier, or an attribute access (\"A.B\").");
                            }
                        }
                        self.body(inner);
                    }
                }
                SK::Return(value) => {
                    if let Some(v) = value {
                        self.expr(v, line);
                    }
                    if self.in_lambda == 0
                        && let Some(want) = self.returns.clone()
                        && let Some(v) = value
                    {
                        if want == "void" && matches!(v, Expr::Call(..)) && self.void_call(v).is_none() {
                            let mine =
                                self.locals.iter().rev().find(|l| l.0 == "\u{0}function").and_then(|l| l.1.ty.clone()).unwrap_or_default();
                            let called = match v {
                                Expr::Call(c, _) => match &**c {
                                    Expr::Ident(n, _) | Expr::Member(_, n, _) => n.clone(),
                                    _ => String::new(),
                                },
                                _ => String::new(),
                            };
                            if self.function(&self.current, &called).is_some_and(|f| f.ret.is_none()) {
                                self.warn(Code::UnsafeVoidReturn, line, format!("The method \"{mine}()\" returns \"void\" but it's trying to return a call to \"{called}()\" that can't be ensured to also be \"void\"."));
                            }
                        }
                        if want == "void" {
                            if !matches!(v, Expr::Call(..)) {
                                self.error(line, "A void function cannot return a value.");
                            }
                        } else {
                            self.assign_type(line, &want, v);
                        }
                    }
                }
                SK::Assert(parts) => {
                    if let Some(first) = parts.first()
                        && let Some(held) = constant_truth(first)
                    {
                        if held {
                            self.warn(Code::AssertAlwaysTrue, line, "Assert statement is redundant because the expression is always true.");
                        } else if !matches!(first, Expr::Bool(_)) {
                            self.warn(
                                Code::AssertAlwaysFalse,
                                line,
                                "Assert statement will raise an error because the expression is always false.",
                            );
                        }
                    }
                    for p in parts {
                        self.expr(p, line);
                    }
                }
                _ => {}
            }
        }
        if !body.is_empty() {
            self.below.pop();
        }
        self.locals.truncate(mark);
    }

    fn annotations(&mut self, d: &VarDecl, tool: bool) {
        for a in &d.annots {
            if a.name != "warning_ignore"
                && let Some(k) = a.args.iter().position(|x| !constant_expression(x, &|n| self.lookup(n).is_none_or(|v| v.constant)))
            {
                self.error(d.line, format!("Argument {} of annotation \"@{}\" isn't a constant expression.", k + 1, a.name));
            }
            if a.name == "export_enum" {
                if let Some(ty) = d.ty.as_deref().filter(|t| *t != ":=")
                    && !ENUM_EXPORTS.contains(&ty)
                {
                    self.error(
                        d.line,
                        format!(
                            "\"@export_enum\" annotation requires a variable of type \"int\" or \"String\", but type \"{ty}\" was given."
                        ),
                    );
                }
            }
            if a.name.starts_with("export") && d.kind == VarKind::StaticVar {
                self.error(d.line, "Annotation \"@export\" cannot be applied to a static variable.");
            }
            if a.name == "export_tool_button" && !tool {
                self.error(d.line, "Tool buttons can only be used in tool scripts (add \"@tool\" to the top of the script).");
            }
        }
        if d.onready && self.is_node(&self.current) == Some(false) {
            self.error(d.line, "\"@onready\" can only be used in classes that inherit \"Node\".");
        }
        if d.annots.iter().any(|a| a.name == "export")
            && d.ty.as_deref().is_some_and(|t| t == "Node" || t.ends_with("2D") && t.starts_with("Node"))
            && self.is_node(&self.current) == Some(false)
        {
            self.error(d.line, "Node export is only supported in Node-derived classes.");
        }
    }

    fn signature_matches(&mut self, f: &Func) {
        if f.name == "_get_property_list" && f.ret.as_deref().is_some_and(|r| r != "Array[Dictionary]" && r != "Array") {
            self.error(
                f.line,
                "The function signature doesn't match the parent. Parent signature is \"_get_property_list() -> Array[Dictionary]\".",
            );
        }
        let parent =
            self.ancestors(&self.current).into_iter().find_map(|p| self.classes.get(&p).and_then(|c| c.funcs.get(&f.name).copied()));
        let Some(parent) = parent else { return };
        if f.name == "_init" {
            return;
        }
        let required = |f: &Func| f.params.iter().filter(|p| p.default.is_none() && !p.name.starts_with("...")).count();
        let variadic = |f: &Func| f.params.iter().any(|p| p.name.starts_with("..."));
        let fixed = |f: &Func| f.params.iter().filter(|p| !p.name.starts_with("...")).cloned().collect::<Vec<_>>();
        let types = fixed(parent).iter().zip(&fixed(f)).any(|(a, b)| match (&a.ty, &b.ty) {
            (Some(a), Some(b)) => clashes(a, b),
            _ => false,
        });
        let result = match (&parent.ret, &f.ret) {
            (Some(a), Some(b)) => a != b && (clashes(a, b) || a == "void" || b == "void"),
            _ => false,
        };
        if required(f) > required(parent)
            || (f.params.len() < parent.params.len() && !variadic(f))
            || (variadic(parent) && !variadic(f))
            || types
            || result
            || (parent.is_static != f.is_static)
        {
            self.error(f.line, format!("The function signature doesn't match the parent signature of \"{}\".", f.name));
        }
    }

    fn untyped_override(&mut self, f: &'a Func) {
        if f.ret.is_some() {
            return;
        }
        let parent =
            self.ancestors(&self.current).into_iter().find_map(|p| self.classes.get(&p).and_then(|c| c.funcs.get(&f.name).copied()));
        let Some(want) = parent.and_then(|p| p.ret.clone()) else { return };
        if want != "void" && want != "Variant" && !returns_something(&f.body) {
            self.error(f.line, "Not all code paths return a value.");
        }
        self.returns = Some(want);
    }

    fn items(&mut self, items: &'a [Item], tool: bool) {
        let class = self.current.clone();
        for item in items {
            match item {
                Item::Signal(sig) => {
                    if self.signal_uses(&sig.name) <= 1 {
                        self.warn(
                            Code::UnusedSignal,
                            sig.line,
                            format!("The signal \"{}\" is declared but never explicitly used in the class.", sig.name),
                        );
                    }
                }
                Item::Var(d) => {
                    if d.name.starts_with('_') && self.uses(&d.name) <= 1 {
                        self.warn(
                            Code::UnusedPrivateClassVariable,
                            d.line,
                            format!("The class variable \"{}\" is declared but never used in the class.", d.name),
                        );
                    }
                    self.declaration_warnings(d, d.line);
                    self.shadows(&d.name, d.line, None);
                    if d.onready && d.annots.iter().any(|a| a.name == "export") {
                        self.warn(
                            Code::OnreadyWithExport,
                            d.line,
                            "\"@onready\" will set the default value after \"@export\" takes effect and will override it.",
                        );
                    }
                    let held = match &d.init {
                        Some(Expr::As(inner, _)) => Some(&**inner),
                        other => other.as_ref(),
                    };
                    let reaches = matches!(held, Some(Expr::NodePath(_) | Expr::Unique(_)))
                        || matches!(held, Some(Expr::Call(c, _)) if matches!(&**c, Expr::Member(b, n, _) if n == "get_node" && matches!(&**b, Expr::SelfE | Expr::Ident(..))))
                        || matches!(held, Some(Expr::Call(c, _)) if matches!(&**c, Expr::Ident(n, _) if n == "get_node"));
                    if reaches && !d.onready {
                        let how = match held {
                            Some(Expr::Unique(_)) => "%",
                            Some(Expr::NodePath(p)) if p.starts_with('%') => "%",
                            Some(Expr::NodePath(_)) => "$",
                            _ => "get_node()",
                        };
                        self.warn(Code::GetNodeDefaultWithoutOnready, d.line, format!("The default value uses \"{how}\" which won't return nodes in the scene tree before \"_ready()\" is called. Use the \"@onready\" annotation to solve this."));
                    }
                    self.annotations(d, tool);
                    self.member_clash(&d.name, d.line);
                    if d.name == "script" && self.native_base(&class) != "RefCounted" {
                        self.error(d.line, "Member \"script\" redefined (original in native class).");
                    }
                    self.in_static = d.kind == VarKind::StaticVar;
                    self.declare(d, d.line);
                    if d.kind == VarKind::Const
                        && let Some(init) = &d.init
                        && let Expr::Call(callee, _) = init
                        && let Expr::Ident(n, _) = &**callee
                        && self.function(&class, n).is_some()
                    {
                        self.error(d.line, format!("Assigned value for constant \"{}\" isn't a constant expression.", d.name));
                    }
                    let property =
                        d.ty.as_deref()
                            .filter(|t| *t != ":=")
                            .map(str::to_string)
                            .or_else(|| d.init.as_ref().and_then(|i| self.type_of(i)));
                    for accessor in &d.acc {
                        let mark = self.locals.len();
                        if let Some(p) = &accessor.param {
                            self.locals.push((p.clone(), Var { ty: property.clone(), constant: false, line: d.line, loose: false }));
                        }
                        self.returns = if accessor.kind == "get" { property.clone() } else { None };
                        self.body(&accessor.body);
                        self.returns = None;
                        self.locals.truncate(mark);
                        if let (Some(function), Some(want)) = (&accessor.func, &property)
                            && let Some(f) = self.function(&class, function)
                        {
                            let given = if accessor.kind == "get" { f.ret.clone() } else { f.params.first().and_then(|p| p.ty.clone()) };
                            if given.is_some_and(|g| clashes(want, &g)) {
                                self.error(d.line, format!("Function \"{function}\" does not match the type of property \"{}\".", d.name));
                            }
                        }
                    }
                    self.in_static = false;
                }
                Item::Func(f) => {
                    let native = self.native_base(&class);
                    const OBJECT_METHODS: &[&str] = &[
                        "get",
                        "set",
                        "call",
                        "connect",
                        "disconnect",
                        "emit_signal",
                        "has_method",
                        "has_signal",
                        "get_class",
                        "is_class",
                        "get_meta",
                        "set_meta",
                        "has_meta",
                        "free",
                        "notification",
                        "to_string",
                        "get_script",
                        "set_script",
                    ];
                    if !f.name.starts_with('_')
                        && (OBJECT_METHODS.contains(&f.name.as_str())
                            || (self.db.loaded(&native)
                                && self.db.has_member(&native, &f.name)
                                && !matches!(native.as_str(), "RefCounted" | "Object")))
                    {
                        self.warn(Code::NativeMethodOverride, f.line, format!("The method \"{}()\" overrides a method from native class \"{}\". This won't be called by the engine and may not work as expected.", f.name, if OBJECT_METHODS.contains(&f.name.as_str()) { "Object" } else { native.as_str() }));
                    }
                    self.signature_matches(f);
                    if f.name == "_static_init" && f.ret.as_deref().is_some_and(|r| r != "void") {
                        self.error(f.line, "Static constructor cannot have an explicit return type.");
                    }
                    let mark = self.locals.len();
                    self.in_static = f.is_static;
                    self.locals
                        .push(("\u{0}function".to_string(), Var { ty: Some(f.name.clone()), constant: true, line: f.line, loose: false }));
                    for (k, p) in f.params.iter().enumerate() {
                        if let Some(ty) = p.ty.as_deref().filter(|t| *t != ":=") {
                            self.type_exists(f.line, ty);
                        }
                        if let Some(default) = &p.default {
                            for later in &f.params[k..] {
                                if mentions(default, &later.name) && self.lookup(&later.name).is_none() {
                                    self.error(f.line, format!("Identifier \"{}\" not declared in the current scope.", later.name));
                                }
                            }
                            if p.ty.as_deref() == Some(":=") && self.weak(default) {
                                self.error(f.line, format!("Cannot infer the type of \"{}\" parameter.", p.name));
                            }
                        }
                        if p.ty.is_none() && matches!(p.default, Some(Expr::Null)) {
                            self.null_params.insert(p.name.clone());
                        } else {
                            self.null_params.remove(&p.name);
                        }
                        let ty = match p.ty.as_deref() {
                            Some(":=") => p.default.as_ref().and_then(|d| self.type_of(d)),
                            other => other.map(str::to_string),
                        };
                        self.locals.push((p.name.clone(), Var { ty, constant: false, line: f.line, loose: p.ty.is_none() }));
                    }
                    self.returns = f.ret.clone().filter(|r| r != ":=");
                    self.untyped_override(f);
                    self.body(&f.body);
                    self.returns = None;
                    self.in_static = false;
                    self.locals.truncate(mark);
                }
                Item::Enum(e) => {
                    if let Some(own) = &e.name
                        && e.items.iter().any(|(_, v)| v.as_ref().is_some_and(|v| mentions(v, own)))
                    {
                        self.error(e.line, format!("Could not resolve member \"{own}\": Cyclic reference."));
                    }
                    for (name, value) in &e.items {
                        if value.as_ref().and_then(|v| self.type_of(v)).is_some_and(|t| t != "int" && !t.starts_with("enum:")) {
                            let at = self.repeat_line(e.line, name, 1);
                            self.error(at, "Enum values must be integers.");
                        }
                    }
                    if let Some(name) = &e.name {
                        self.member_clash(name, e.line);
                    } else {
                        for (n, _) in &e.items {
                            self.member_clash(n, e.line);
                        }
                    }
                }
                Item::Inner(i) => {
                    if !tool
                        && let Some(base) = &i.extends
                        && self.db.tool_classes.contains(base.trim_matches('"'))
                    {
                        self.warn(
                            Code::MissingTool,
                            i.line,
                            "The base class script has the \"@tool\" annotation, but this script does not have it.",
                        );
                    }
                    if let Some(base) = &i.extends {
                        let head = base.split('.').next().unwrap_or(base);
                        let member = self.lookup(head).is_some_and(|v| !v.constant || v.ty.as_deref() == Some("int"));
                        if member || SINGLETONS.contains(&base.as_str()) {
                            self.error(i.line, format!("\"{base}\" is not a preloaded script or class."));
                        } else if let Some((first, nested)) = base.split_once('.')
                            && !self.classes.contains_key(first)
                            && names::is_type(first)
                        {
                            self.error(i.line, format!("Could not find type \"{nested}\" under base \"{first}\"."));
                        }
                    }
                    self.current = i.name.clone();
                    self.items(&i.items, tool);
                    self.current = class.clone();
                }
                _ => {}
            }
        }
    }

    fn member_clash(&mut self, name: &str, line: u32) {
        let clash = self.ancestors(&self.current).into_iter().find(|p| {
            self.classes.get(p).is_some_and(|c| c.members.contains_key(name) || c.funcs.contains_key(name) || c.enums.contains_key(name))
        });
        if let Some(parent) = clash {
            self.error(line, format!("The member \"{name}\" already exists in parent class {parent}."));
        }
    }
}

fn mentions(e: &Expr, name: &str) -> bool {
    match e {
        Expr::Ident(n, _) => n == name,
        Expr::Member(b, _, _) | Expr::Unary(_, b) | Expr::As(b, _) | Expr::Is(b, _) | Expr::Await(b) => mentions(b, name),
        Expr::Call(c, a) => mentions(c, name) || a.iter().any(|x| mentions(x, name)),
        Expr::Index(a, b) | Expr::Binary(a, _, b) => mentions(a, name) || mentions(b, name),
        Expr::Ternary(a, b, c) => mentions(a, name) || mentions(b, name) || mentions(c, name),
        Expr::Array(v) => v.iter().any(|x| mentions(x, name)),
        Expr::Dict(v) => v.iter().any(|(a, b)| mentions(a, name) || mentions(b, name)),
        _ => false,
    }
}

fn statement_mentions(s: &Stmt, name: &str) -> bool {
    match &s.kind {
        SK::Expr(e) | SK::Return(Some(e)) => mentions(e, name),
        SK::Assign(a, _, b) => mentions(a, name) || mentions(b, name),
        SK::Var(d) => d.init.as_ref().is_some_and(|i| mentions(i, name)),
        _ => false,
    }
}

fn abstract_classes(source: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut pending = false;
    for line in source.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let after = line.strip_prefix("@abstract").map(str::trim_start);
        let declaration = after.unwrap_or(line);
        if after.is_some() && declaration.is_empty() {
            pending = true;
            continue;
        }
        if (pending || after.is_some())
            && let Some(rest) = declaration.strip_prefix("class ")
        {
            out.insert(rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect());
        }
        pending = false;
    }
    out
}

pub fn check<'a>(script: &'a Script, source: &'a str, db: &'a Db, extra: &'a [String], file_name: &'a str) -> Vec<Diag> {
    const ROOT: &str = "\u{0}script";
    let abstract_names = abstract_classes(source);
    let mut classes = HashMap::new();
    collect_class(ROOT, "RefCounted", &script.items, &abstract_names, &mut classes);
    let tool = script.items.iter().any(|i| matches!(i, Item::Tool));
    let mut check = Check {
        db,
        extra,
        source: source.lines().collect(),
        file_name,
        own_name: script.items.iter().find_map(|i| if let Item::ClassName(n) = i { Some(n.clone()) } else { None }).unwrap_or_default(),
        below: vec![],
        float_hints: HashSet::new(),
        null_params: HashSet::new(),
        classes,
        locals: vec![],
        current: ROOT.to_string(),
        in_static: false,
        returns: None,
        in_lambda: 0,
        lambda_floor: vec![],
        later_constants: HashSet::new(),
        out: vec![],
    };
    check.items(&script.items, tool);
    if script.items.iter().all(|i| matches!(i, Item::Comment(_) | Item::Blank)) {
        check.warn(Code::EmptyFile, 0, "Empty script file.");
    }
    if source.lines().any(|l| l.trim_start().starts_with("@static_unload"))
        && !source.lines().any(|l| l.trim_start().starts_with("static var"))
    {
        let at = source.lines().position(|l| l.trim_start().starts_with("@static_unload")).unwrap_or(0) as u32;
        check.warn(
            Code::RedundantStaticUnload,
            at,
            "The \"@static_unload\" annotation is redundant because the file does not have a class with static variables.",
        );
    }
    if !tool
        && let Some(base) =
            script.items.iter().find_map(|i| if let Item::Extends(b) = i { Some(b.trim_matches('"').to_string()) } else { None })
        && db.tool_classes.contains(&base)
    {
        check.warn(Code::MissingTool, 0, "The base class script has the \"@tool\" annotation, but this script does not have it.");
    }
    for keyword in ["yield", "setget", "onready var"] {
        if let Some(at) = source.lines().position(|l| l.trim_start().starts_with(keyword)) {
            check.warn(Code::DeprecatedKeyword, at as u32, format!("\"{keyword}\" is deprecated and will be removed in the future."));
        }
    }
    check.out
}
