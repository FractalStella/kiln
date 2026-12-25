use super::{
    ast::*,
    ide::{BUILTIN_FUNCS, ClassInfo, Db, GLOBAL_CONSTS, SymKind, Syms, symbols},
    names, parse_lenient,
    warnings::{self, Code, Level, Levels},
};
use std::collections::{HashMap, HashSet};

pub struct LintOptions {
    pub levels: Levels,
    pub resource_path: Option<String>,
    pub style_hints: bool,
}

impl Default for LintOptions {
    fn default() -> LintOptions {
        LintOptions { levels: Levels::default(), resource_path: None, style_hints: false }
    }
}

pub fn lint(source: &str, style: Style, db: &Db, extra: &[String]) -> Vec<Diag> {
    lint_with(source, style, db, extra, &LintOptions::default())
}

pub fn lint_with(source: &str, style: Style, db: &Db, extra: &[String], options: &LintOptions) -> Vec<Diag> {
    let file_name = options.resource_path.as_deref().and_then(|p| p.rsplit('/').next()).unwrap_or("");
    let raw: Vec<Diag> = collect(source, style, db, extra, options.style_hints, file_name);
    apply_levels(raw, source, options)
}

fn apply_levels(mut diagnostics: Vec<Diag>, source: &str, options: &LintOptions) -> Vec<Diag> {
    let silenced: bool = !options.levels.enabled || options.resource_path.as_deref().is_some_and(|path| options.levels.is_excluded(path));
    let ignored: Vec<warnings::IgnoreRange> = warnings::ignore_ranges(source);
    diagnostics.retain_mut(|diagnostic| {
        let Some(code) = diagnostic.code else { return true };
        if silenced || ignored.iter().any(|range| range.covers(diagnostic.line, code)) {
            return false;
        }
        match options.levels.level(code) {
            Level::Ignore => false,
            Level::Warn => {
                diagnostic.warn = true;
                true
            }
            Level::Error => {
                diagnostic.warn = false;
                diagnostic.msg.push_str(" (Warning treated as error.)");
                true
            }
        }
    });
    diagnostics
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LocalKind {
    Variable,
    Constant,
    Parameter,
    LoopVariable,
    PatternBind,
}

struct Local {
    name: String,
    line: u32,
    col: u32,
    used: bool,
    kind: LocalKind,
}

struct MemberRef {
    name: String,
    kind_name: &'static str,
    line: u32,
}

const LAMBDA_NAME: &str = "<anonymous lambda>";
const EXTRA_BUILTIN_FUNCTIONS: [&str; 8] =
    ["char", "dict_to_inst", "get_stack", "inst_to_dict", "is_instance_of", "print_debug", "print_stack", "type_exists"];
const BUILTIN_TYPE_NAMES: [&str; 3] = ["int", "float", "bool"];

fn class_members(items: &[Item]) -> Vec<MemberRef> {
    let mut members: Vec<MemberRef> = Vec::new();
    for item in items {
        match item {
            Item::Var(variable) => members.push(MemberRef {
                name: variable.name.clone(),
                kind_name: if variable.kind == VarKind::Const { "constant" } else { "variable" },
                line: variable.line,
            }),
            Item::Func(function) => members.push(MemberRef { name: function.name.clone(), kind_name: "function", line: function.line }),
            Item::Signal(signal) => members.push(MemberRef { name: signal.name.clone(), kind_name: "signal", line: signal.line }),
            Item::Enum(declaration) => {
                if let Some(name) = &declaration.name {
                    members.push(MemberRef { name: name.clone(), kind_name: "enum", line: declaration.line });
                }
                for (value_name, _) in &declaration.items {
                    members.push(MemberRef { name: value_name.clone(), kind_name: "enum value", line: declaration.line });
                }
            }
            Item::Inner(inner) => members.push(MemberRef { name: inner.name.clone(), kind_name: "class", line: inner.line }),
            _ => {}
        }
    }
    members
}

fn native_member_kind(info: &ClassInfo, name: &str) -> Option<&'static str> {
    if info.methods.iter().any(|method| method.n == name) {
        Some("method")
    } else if info.signals.iter().any(|signal| signal.0 == name) {
        Some("signal")
    } else if info.props.iter().any(|property| property.0 == name) {
        Some("property")
    } else if info.consts.iter().any(|constant| constant == name) {
        Some("constant")
    } else {
        None
    }
}

fn word_column(line_text: &str, word: &str, after: usize) -> u32 {
    let characters: Vec<char> = line_text.chars().collect();
    let wanted: Vec<char> = word.chars().collect();
    let is_word_char = |character: char| character.is_alphanumeric() || character == '_';
    let mut start: usize = after;
    while start + wanted.len() <= characters.len() {
        let matches_here: bool = characters[start..start + wanted.len()] == wanted[..];
        let before_ok: bool = start == 0 || !is_word_char(characters[start - 1]);
        let after_ok: bool = start + wanted.len() == characters.len() || !is_word_char(characters[start + wanted.len()]);
        if matches_here && before_ok && after_ok {
            return start as u32;
        }
        start += 1;
    }
    0
}

struct Checker<'a> {
    out: Vec<Diag>,
    syms: &'a Syms,
    db: &'a Db,
    locals: Vec<Local>,
    consts: &'a HashSet<&'a str>,
    funcs: &'a HashMap<&'a str, &'a Func>,
    extra: &'a HashSet<&'a str>,
    style: Style,
    style_hints: bool,
    source_lines: Vec<&'a str>,
    function_name: String,
    members: Vec<MemberRef>,
    native_base: String,
    current_line: u32,
}

impl Checker<'_> {
    fn known(&self, name: &str) -> bool {
        self.locals.iter().any(|local| local.name == name)
            || self.syms.members.iter().any(|member| member.name == name)
            || name.is_empty()
            || names::is_type(name)
            || BUILTIN_FUNCS.iter().any(|function| function.0 == name)
            || GLOBAL_CONSTS.contains(&name)
            || names::is_utility_function(name)
            || names::is_global_const(name)
            || self.db.has_member(&self.syms.extends, name)
            || self.db.user_classes.contains_key(name)
            || self.db.autoloads.contains(name)
            || self.extra.contains(name)
            || !self.db.loaded(&self.syms.extends)
            || self.syms.class_name.as_deref() == Some(name)
    }

    fn use_local(&mut self, name: &str) {
        if let Some(local) = self.locals.iter_mut().rev().find(|local| local.name == name) {
            local.used = true;
        }
    }

    fn global_identifier_kind(&self, name: &str) -> Option<&'static str> {
        let is_function: bool = (BUILTIN_FUNCS.iter().any(|function| function.0 == name) && !BUILTIN_TYPE_NAMES.contains(&name))
            || names::is_utility_function(name)
            || EXTRA_BUILTIN_FUNCTIONS.contains(&name);
        if is_function {
            Some("built-in function")
        } else if self.db.parents.contains_key(name) {
            Some("native class")
        } else if names::is_type(name) || BUILTIN_TYPE_NAMES.contains(&name) {
            Some("built-in type")
        } else {
            None
        }
    }

    fn check_shadowing(&mut self, name: &str, line: u32, col: u32, context: &str) {
        let end: u32 = col + name.chars().count() as u32;
        if let Some(what) = self.global_identifier_kind(name) {
            self.out.push(Diag::coded(Code::ShadowedGlobalIdentifier, line, col, end, warnings::shadowed_global(context, name, what)));
            return;
        }
        if let Some(member) = self.members.iter().find(|member| member.name == name) {
            let message: String = warnings::shadowed_variable(context, name, member.kind_name, member.line + 1);
            self.out.push(Diag::coded(Code::ShadowedVariable, line, col, end, message));
            return;
        }
        for class in self.db.chain(&self.native_base) {
            self.db.want(&class);
            let Some(info) = self.db.info.get(&class) else { continue };
            if let Some(kind_name) = native_member_kind(info, name) {
                self.out.push(Diag::coded(
                    Code::ShadowedVariableBaseClass,
                    line,
                    col,
                    end,
                    warnings::shadowed_in_native_base(context, name, kind_name, &class),
                ));
                return;
            }
        }
    }

    fn push_local(&mut self, name: &str, line: u32, col: u32, kind: LocalKind, context: Option<&str>) {
        if let Some(context) = context {
            self.check_shadowing(name, line, col, context);
        }
        self.locals.push(Local { name: name.to_string(), line, col, used: false, kind });
    }

    fn expr(&mut self, expression: &Expr) {
        match expression {
            Expr::Ident(name, position) => {
                self.use_local(name);
                if !self.known(name) {
                    self.out.push(Diag {
                        line: position.line,
                        col: position.col,
                        end: position.col + name.chars().count() as u32,
                        msg: format!("Unknown identifier '{name}'"),
                        warn: true,
                        code: None,
                        faded: false,
                    });
                }
            }
            Expr::Member(base, _, _) => self.expr(base),
            Expr::Call(callee, arguments) => {
                if let Expr::Ident(name, position) = &**callee {
                    if let Some(function) = self.funcs.get(name.as_str()) {
                        let variadic: bool = function.params.last().is_some_and(|parameter| parameter.name.starts_with("..."));
                        let required: usize = function
                            .params
                            .iter()
                            .filter(|parameter| parameter.default.is_none() && !parameter.name.starts_with("..."))
                            .count();
                        if arguments.len() < required || (!variadic && arguments.len() > function.params.len()) {
                            let expected: String = if required == function.params.len() {
                                required.to_string()
                            } else {
                                format!("{required} to {}", function.params.len())
                            };
                            let plural: &str = if function.params.len() == 1 { "" } else { "s" };
                            self.out.push(Diag {
                                line: position.line,
                                col: position.col,
                                end: position.col + name.len() as u32,
                                msg: format!("'{}' takes {} argument{} but {} given", name, expected, plural, arguments.len()),
                                warn: false,
                                code: None,
                                faded: false,
                            });
                        }
                    }
                }
                self.expr(callee);
                for argument in arguments {
                    self.expr(argument);
                }
            }
            Expr::Index(first, second) | Expr::Binary(first, _, second) => {
                self.expr(first);
                self.expr(second);
            }
            Expr::Unary(_, inner) | Expr::As(inner, _) | Expr::Is(inner, _) | Expr::Await(inner) => self.expr(inner),
            Expr::Ternary(condition, then_branch, else_branch) => {
                self.expr(condition);
                self.expr(then_branch);
                self.expr(else_branch);
            }
            Expr::Array(items) => {
                for item in items {
                    self.expr(item);
                }
            }
            Expr::Dict(pairs) => {
                for (key, value) in pairs {
                    self.expr(key);
                    self.expr(value);
                }
            }
            Expr::Lambda(parameters, body) => {
                let mark: usize = self.locals.len();
                let outer_function: String = std::mem::replace(&mut self.function_name, LAMBDA_NAME.to_string());
                for parameter in parameters {
                    if let Some(default) = &parameter.default {
                        self.expr(default);
                    }
                }
                for parameter in parameters {
                    let line: u32 = self.current_line;
                    self.push_local(parameter.name.trim_start_matches("..."), line, 0, LocalKind::Parameter, Some("function parameter"));
                }
                self.stmts(body);
                self.pop_scope(mark);
                self.function_name = outer_function;
            }
            _ => {}
        }
    }

    fn pattern(&mut self, pattern: &Expr) {
        match pattern {
            Expr::Bind(name, position) => self.push_local(name, position.line, position.col, LocalKind::PatternBind, Some("pattern bind")),
            Expr::Array(items) => {
                for item in items {
                    self.pattern(item);
                }
            }
            Expr::Dict(pairs) => {
                for (key, value) in pairs {
                    if !matches!(key, Expr::Rest) {
                        self.expr(key);
                    }
                    self.pattern(value);
                }
            }
            Expr::Wildcard | Expr::Rest => {}
            other => self.expr(other),
        }
    }

    fn pop_scope(&mut self, mark: usize) {
        while self.locals.len() > mark {
            let Some(local) = self.locals.pop() else { break };
            if local.used || local.name.starts_with('_') {
                continue;
            }
            let end: u32 = local.col + local.name.chars().count() as u32;
            let diagnostic: Option<Diag> = match local.kind {
                LocalKind::Variable => {
                    Some(Diag::coded(Code::UnusedVariable, local.line, local.col, end, warnings::unused_variable(&local.name)))
                }
                LocalKind::Constant => {
                    Some(Diag::coded(Code::UnusedLocalConstant, local.line, local.col, end, warnings::unused_local_constant(&local.name)))
                }
                LocalKind::Parameter => Some(Diag::coded(
                    Code::UnusedParameter,
                    local.line,
                    local.col,
                    end,
                    warnings::unused_parameter(&self.function_name, &local.name),
                )),
                LocalKind::PatternBind => {
                    Some(Diag::coded(Code::UnusedVariable, local.line, local.col, end, warnings::unused_variable(&local.name)))
                }
                LocalKind::LoopVariable => None,
            };
            if let Some(diagnostic) = diagnostic {
                self.out.push(diagnostic);
            }
        }
    }

    fn stmts(&mut self, statements: &[Stmt]) {
        let mark: usize = self.locals.len();
        let mut after_return: bool = false;
        for statement in statements {
            self.current_line = statement.line;
            if after_return && !matches!(statement.kind, SK::Comment(_) | SK::Head(_) | SK::Blank) {
                self.out.push(Diag::coded(Code::UnreachableCode, statement.line, 0, 60, warnings::unreachable_code(&self.function_name)));
                after_return = false;
            }
            match &statement.kind {
                SK::Expr(expression) => self.expr(expression),
                SK::Var(declaration) => {
                    if let Some(initializer) = &declaration.init {
                        self.expr(initializer);
                    }
                    let (kind, context): (LocalKind, &str) = if declaration.kind == VarKind::Const {
                        (LocalKind::Constant, "constant")
                    } else {
                        (LocalKind::Variable, "variable")
                    };
                    self.push_local(&declaration.name, declaration.line, declaration.col, kind, Some(context));
                }
                SK::Assign(target, _, value) => {
                    if let Expr::Ident(name, position) = target {
                        if self.consts.contains(name.as_str()) && !self.locals.iter().any(|local| &local.name == name) {
                            self.out.push(Diag {
                                line: position.line,
                                col: position.col,
                                end: position.col + name.len() as u32,
                                msg: format!("Cannot assign to the constant '{name}'"),
                                warn: false,
                                code: None,
                                faded: false,
                            });
                        }
                    }
                    self.expr(target);
                    self.expr(value);
                }
                SK::If(arms, otherwise) => {
                    for (condition, body) in arms {
                        self.expr(condition);
                        let inner: usize = self.locals.len();
                        self.stmts(body);
                        self.pop_scope(inner);
                    }
                    if let Some(body) = otherwise {
                        let inner: usize = self.locals.len();
                        self.stmts(body);
                        self.pop_scope(inner);
                    }
                }
                SK::While(condition, body) => {
                    self.expr(condition);
                    let inner: usize = self.locals.len();
                    self.stmts(body);
                    self.pop_scope(inner);
                }
                SK::For(name, _, iterable, body) => {
                    self.expr(iterable);
                    let inner: usize = self.locals.len();
                    self.push_local(name, statement.line, 0, LocalKind::LoopVariable, Some("\"for\" iterator variable"));
                    self.stmts(body);
                    self.pop_scope(inner);
                }
                SK::Match(subject, arms) => {
                    self.expr(subject);
                    for (patterns, body) in arms {
                        let inner: usize = self.locals.len();
                        for pattern in patterns {
                            self.pattern(pattern);
                        }
                        self.stmts(body);
                        self.pop_scope(inner);
                    }
                }
                SK::Return(value) => {
                    if let Some(value) = value {
                        self.expr(value);
                    }
                    after_return = true;
                }
                SK::Assert(arguments) => {
                    for argument in arguments {
                        self.expr(argument);
                    }
                }
                _ => {}
            }
        }
        self.pop_scope(mark);
    }

    fn visit(&mut self, items: &[Item]) {
        for item in items {
            match item {
                Item::Var(variable) => {
                    self.current_line = variable.line;
                    if let Some(initializer) = &variable.init {
                        self.expr(initializer);
                    }
                    for accessor in &variable.acc {
                        if accessor.func.is_some() {
                            continue;
                        }
                        self.locals.clear();
                        self.locals.push(Local {
                            name: accessor.param.clone().unwrap_or_else(|| "value".into()),
                            line: variable.line,
                            col: 0,
                            used: true,
                            kind: LocalKind::Parameter,
                        });
                        self.stmts(&accessor.body);
                    }
                }
                Item::Func(function) => self.visit_function(function),
                Item::Inner(inner) => {
                    let outer_members: Vec<MemberRef> = std::mem::replace(&mut self.members, class_members(&inner.items));
                    let outer_base: String =
                        std::mem::replace(&mut self.native_base, inner.extends.clone().unwrap_or_else(|| "RefCounted".to_string()));
                    self.visit(&inner.items);
                    self.members = outer_members;
                    self.native_base = outer_base;
                }
                _ => {}
            }
        }
    }

    fn visit_function(&mut self, function: &Func) {
        self.locals.clear();
        self.function_name = function.name.clone();
        let is_abstract: bool = function.annots.iter().any(|annotation| annotation.name == "abstract");
        let header: &str = self.source_lines.get(function.line as usize).copied().unwrap_or("");
        let after_paren: usize = header.chars().position(|character| character == '(').unwrap_or(0);
        for parameter in &function.params {
            let parameter_name: &str = parameter.name.trim_start_matches("...");
            let col: u32 = word_column(header, parameter_name, after_paren);
            self.push_local(parameter_name, function.line, col, LocalKind::Parameter, Some("function parameter"));
            if is_abstract {
                if let Some(local) = self.locals.last_mut() {
                    local.used = true;
                }
            }
            if let Some(default) = &parameter.default {
                self.expr(default);
            }
        }
        self.stmts(&function.body);
        self.pop_scope(0);
        if let Some(return_type) = &function.ret {
            if return_type != "void" && !returns(&function.body) {
                self.out.push(Diag {
                    line: function.line,
                    col: function.col,
                    end: function.col + function.name.len() as u32,
                    msg: format!("'{}' should return a {} on every path", function.name, return_type),
                    warn: true,
                    code: None,
                    faded: false,
                });
            }
        }
        let has_uppercase: bool = function.name.chars().any(|character| character.is_uppercase());
        if self.style_hints && self.style == Style::Gd && has_uppercase && !function.name.starts_with('_') {
            self.out.push(Diag {
                line: function.line,
                col: function.col,
                end: function.col + function.name.len() as u32,
                msg: format!("Function names should be snake_case: '{}'", names::to_snake(&function.name)),
                warn: true,
                code: None,
                faded: false,
            });
        }
    }
}

fn report_duplicates(items: &[Item], out: &mut Vec<Diag>) {
    let mut seen: HashSet<String> = HashSet::new();
    for item in items {
        let declared: Option<(&str, u32, u32)> = match item {
            Item::Var(variable) => Some((variable.name.as_str(), variable.line, variable.col)),
            Item::Func(function) => Some((function.name.as_str(), function.line, function.col)),
            Item::Signal(signal) => Some((signal.name.as_str(), signal.line, signal.col)),
            Item::Inner(inner) => {
                report_duplicates(&inner.items, out);
                None
            }
            _ => None,
        };
        if let Some((name, line, col)) = declared {
            if !seen.insert(name.to_string()) {
                out.push(Diag {
                    line,
                    col,
                    end: col + name.len() as u32,
                    msg: format!("'{name}' is already declared in this script"),
                    warn: false,
                    code: None,
                    faded: false,
                });
            }
        }
    }
}

fn collect(source: &str, style: Style, db: &Db, extra: &[String], style_hints: bool, file_name: &str) -> Vec<Diag> {
    let mut out: Vec<Diag> = Vec::new();
    let (mut script, syntax) = parse_lenient(source, style);
    out.extend(syntax.into_iter().take(6));
    if style == Style::Cs {
        names::cs_to_gd(&mut script);
    }
    let syms: Syms = symbols(&script);
    let known_extra: HashSet<&str> = extra.iter().map(|name| name.as_str()).collect();
    report_duplicates(&script.items, &mut out);
    let consts: HashSet<&str> =
        syms.members.iter().filter(|member| member.kind == SymKind::Const).map(|member| member.name.as_str()).collect();
    let funcs: HashMap<&str, &Func> = script
        .items
        .iter()
        .filter_map(|item| if let Item::Func(function) = item { Some((function.name.as_str(), function)) } else { None })
        .collect();
    let mut checker: Checker = Checker {
        out,
        syms: &syms,
        db,
        locals: Vec::new(),
        consts: &consts,
        funcs: &funcs,
        extra: &known_extra,
        style,
        style_hints,
        source_lines: source.lines().collect(),
        function_name: String::new(),
        members: class_members(&script.items),
        native_base: syms.extends.clone(),
        current_line: 0,
    };
    checker.visit(&script.items);
    let mut out: Vec<Diag> = checker.out;
    let syntax_ok = !out.iter().any(|d| !d.warn && d.code.is_none());
    out.extend(super::types::check(&script, style, &syms, db));
    if style == Style::Gd && syntax_ok {
        for found in super::strict::check(&script, source, db, extra, file_name) {
            let error = !found.warn && found.code.is_none();
            let repeated = if error {
                out.iter().any(|d| !d.warn && d.code.is_none() && d.line == found.line)
            } else {
                out.iter().any(|d| d.line == found.line && d.code == found.code)
            };
            if !repeated {
                out.push(found);
            }
        }
    }
    out.sort_by_key(|diagnostic| (diagnostic.line, diagnostic.col));
    out
}

fn returns(body: &[Stmt]) -> bool {
    match body
        .iter()
        .rev()
        .find(|statement| !matches!(statement.kind, SK::Comment(_) | SK::Head(_) | SK::Blank))
        .map(|statement| &statement.kind)
    {
        Some(SK::Return(_)) => true,
        Some(SK::If(arms, Some(otherwise))) => arms.iter().all(|(_, arm)| returns(arm)) && returns(otherwise),
        Some(SK::Match(_, arms)) => {
            arms.iter().any(|(patterns, _)| patterns.iter().any(|pattern| matches!(pattern, Expr::Wildcard | Expr::Bind(..))))
                && arms.iter().all(|(_, arm)| returns(arm))
        }
        Some(SK::While(Expr::Bool(true), _)) => true,
        _ => false,
    }
}
