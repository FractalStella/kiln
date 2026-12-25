#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Gd,
    Cs,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Pos {
    pub line: u32,
    pub col: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Annot {
    pub name: String,
    pub args: Vec<Expr>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VarKind {
    Var,
    Const,
    StaticVar,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Accessor {
    pub kind: String,
    pub param: Option<String>,
    pub body: Vec<Stmt>,
    pub func: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VarDecl {
    pub name: String,
    pub ty: Option<String>,
    pub init: Option<Expr>,
    pub kind: VarKind,
    pub annots: Vec<Annot>,
    pub onready: bool,
    pub line: u32,
    pub col: u32,
    pub trail: Option<String>,
    pub acc: Vec<Accessor>,
    pub mods: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: String,
    pub ty: Option<String>,
    pub default: Option<Expr>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Func {
    pub name: String,
    pub params: Vec<Param>,
    pub ret: Option<String>,
    pub body: Vec<Stmt>,
    pub is_static: bool,
    pub annots: Vec<Annot>,
    pub line: u32,
    pub end_line: u32,
    pub col: u32,
    pub mods: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sig {
    pub name: String,
    pub params: Vec<Param>,
    pub line: u32,
    pub col: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnumDecl {
    pub name: Option<String>,
    pub items: Vec<(String, Option<Expr>)>,
    pub line: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Inner {
    pub name: String,
    pub extends: Option<String>,
    pub items: Vec<Item>,
    pub line: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Comment(String),
    Blank,
    Extends(String),
    ClassName(String),
    CsName(String),
    Tool,
    Annot(Annot),
    Var(VarDecl),
    Func(Func),
    Signal(Sig),
    Enum(EnumDecl),
    Inner(Inner),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    pub kind: SK,
    pub line: u32,
    pub trail: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SK {
    Comment(String),
    Head(String),
    Blank,
    Annot(Annot),
    Expr(Expr),
    Var(VarDecl),
    Assign(Expr, String, Expr),
    If(Vec<(Expr, Vec<Stmt>)>, Option<Vec<Stmt>>),
    While(Expr, Vec<Stmt>),
    For(String, Option<String>, Expr, Vec<Stmt>),
    Match(Expr, Vec<(Vec<Expr>, Vec<Stmt>)>),
    Return(Option<Expr>),
    Break,
    Continue,
    Pass,
    Assert(Vec<Expr>),
    Breakpoint,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(String),
    Str(String),
    Bool(bool),
    Null,
    SelfE,
    Super,
    Ident(String, Pos),
    Member(Box<Expr>, String, Pos),
    Call(Box<Expr>, Vec<Expr>),
    Index(Box<Expr>, Box<Expr>),
    Unary(String, Box<Expr>),
    Binary(Box<Expr>, String, Box<Expr>),
    Ternary(Box<Expr>, Box<Expr>, Box<Expr>),
    Array(Vec<Expr>),
    Dict(Vec<(Expr, Expr)>),
    Lambda(Vec<Param>, Vec<Stmt>),
    As(Box<Expr>, String),
    Is(Box<Expr>, String),
    Await(Box<Expr>),
    NodePath(String),
    Unique(String),
    Multi(Box<Expr>),
    Wildcard,
    Bind(String, Pos),
    Rest,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Script {
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Diag {
    pub line: u32,
    pub col: u32,
    pub end: u32,
    pub msg: String,
    pub warn: bool,
    pub code: Option<super::warnings::Code>,
    /// Code that does nothing: drawn faint instead of underlined.
    pub faded: bool,
}
impl Diag {
    pub fn err(line: u32, col: u32, msg: impl Into<String>) -> Diag {
        Diag { line, col, end: col + 1, msg: msg.into(), warn: false, code: None, faded: false }
    }
    pub fn code_name(&self) -> Option<String> {
        if let Some(code) = self.code {
            return Some(code.name().to_string());
        }
        let inner: &str = self.msg.trim_end().strip_suffix(')')?.rsplit_once(" (")?.1;
        (inner.len() > 2 && inner.chars().all(|character| character.is_ascii_uppercase() || character == '_')).then(|| inner.to_string())
    }
    pub fn friendly(&self) -> Option<String> {
        let code: String = self.code_name()?;
        let name: String = self.msg.split('"').nth(1).unwrap_or("").to_string();
        let text: String = match code.as_str() {
            "SHADOWED_VARIABLE_BASE_CLASS" => format!("\"{name}\" is already a built-in property of this kind of node, so this name hides it. Rename it (for example \"{name}_value\") or ignore this warning."),
            "SHADOWED_VARIABLE" => format!("\"{name}\" is already used earlier in this script, so this one hides it. Rename one of them or ignore this warning."),
            "SHADOWED_GLOBAL_IDENTIFIER" => format!("\"{name}\" is also the name of something built into Godot, so this one hides it. Rename it or ignore this warning."),
            "UNUSED_VARIABLE" | "UNUSED_LOCAL_CONSTANT" => format!("\"{name}\" is created but never used. Delete it, or rename it \"_{name}\" if that is on purpose."),
            "UNUSED_PARAMETER" => format!("The parameter \"{name}\" is never used. Rename it \"_{name}\" if the function has to keep it."),
            "UNUSED_SIGNAL" => format!("The signal \"{name}\" is never sent from this script. Fine if another script sends it."),
            "UNUSED_PRIVATE_CLASS_VARIABLE" => format!("The variable \"{name}\" is never used. Delete it if you do not need it."),
            "INCOMPATIBLE_TERNARY" => "The two choices of this \"a if x else b\" are different kinds of value (for example a number and text), so what comes out is unclear. Make both the same kind.".to_string(),
            "INTEGER_DIVISION" => "Dividing two whole numbers drops the decimals (7 / 2 gives 3). Write 2.0 if you want 3.5.".to_string(),
            "NARROWING_CONVERSION" => "A number with decimals is turned into a whole number here, so the decimals are lost.".to_string(),
            "UNREACHABLE_CODE" => "This can never run, because something above it already ends the function.".to_string(),
            "RETURN_VALUE_DISCARDED" => "This function gives back a value but nothing uses it.".to_string(),
            "STANDALONE_EXPRESSION" => "This line calculates something but does nothing with the result.".to_string(),
            "UNSAFE_METHOD_ACCESS" | "UNSAFE_PROPERTY_ACCESS" | "UNSAFE_CALL_ARGUMENT" | "UNSAFE_CAST" => "Godot cannot be sure this is valid because the type is not known here. It usually works; add a type to the variable to be safe.".to_string(),
            "UNTYPED_DECLARATION" | "INFERENCE_ON_VARIANT" => "This variable has no type, so Godot cannot check it. Add one (like : int) if you want that.".to_string(),
            "UNASSIGNED_VARIABLE" => format!("\"{name}\" is used before it is given a value."),
            "MISSING_TOOL" => "This script extends a @tool script but is not a @tool itself, so it will not run in the editor.".to_string(),
            "ENUM_VARIABLE_WITHOUT_DEFAULT" => format!("\"{name}\" is an enum with no starting value, so it starts as the first one."),
            _ => return None,
        };
        Some(text)
    }
    pub fn display(&self) -> String {
        match self.code {
            Some(code) => format!("{} ({})", self.msg, code.name()),
            None => self.msg.clone(),
        }
    }
    /// Whether it is about the letter at this line and column (from 0).
    pub fn covers(&self, line: usize, col: usize) -> bool {
        self.line as usize == line && self.col as usize <= col && col <= self.end.max(self.col + 1) as usize
    }
    pub fn coded(code: super::warnings::Code, line: u32, col: u32, end: u32, msg: impl Into<String>) -> Diag {
        Diag { line, col, end, msg: msg.into(), warn: true, code: Some(code), faded: false }
    }
}
