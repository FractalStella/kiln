#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style { Gd, Cs }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Pos { pub line: u32, pub col: u32 }

#[derive(Clone, Debug, PartialEq)]
pub struct Annot { pub name: String, pub args: Vec<Expr> }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VarKind { Var, Const, StaticVar }

#[derive(Clone, Debug, PartialEq)]
pub struct Accessor { pub kind: String, pub param: Option<String>, pub body: Vec<Stmt>, pub func: Option<String> }

#[derive(Clone, Debug, PartialEq)]
pub struct VarDecl { pub name: String, pub ty: Option<String>, pub init: Option<Expr>, pub kind: VarKind, pub annots: Vec<Annot>, pub onready: bool, pub line: u32, pub col: u32, pub trail: Option<String>, pub acc: Vec<Accessor> }

#[derive(Clone, Debug, PartialEq)]
pub struct Param { pub name: String, pub ty: Option<String>, pub default: Option<Expr> }

#[derive(Clone, Debug, PartialEq)]
pub struct Func { pub name: String, pub params: Vec<Param>, pub ret: Option<String>, pub body: Vec<Stmt>, pub is_static: bool, pub annots: Vec<Annot>, pub line: u32, pub end_line: u32, pub col: u32 }

#[derive(Clone, Debug, PartialEq)]
pub struct Sig { pub name: String, pub params: Vec<Param>, pub line: u32, pub col: u32 }

#[derive(Clone, Debug, PartialEq)]
pub struct EnumDecl { pub name: Option<String>, pub items: Vec<(String, Option<Expr>)>, pub line: u32 }

#[derive(Clone, Debug, PartialEq)]
pub struct Inner { pub name: String, pub extends: Option<String>, pub items: Vec<Item>, pub line: u32 }

#[derive(Clone, Debug, PartialEq)]
pub enum Item { Comment(String), Blank, Extends(String), ClassName(String), CsName(String), Tool, Annot(Annot), Var(VarDecl), Func(Func), Signal(Sig), Enum(EnumDecl), Inner(Inner) }

#[derive(Clone, Debug, PartialEq)]
pub struct Stmt { pub kind: SK, pub line: u32, pub trail: Option<String> }

#[derive(Clone, Debug, PartialEq)]
pub enum SK {
    Comment(String), Blank, Annot(Annot), Expr(Expr), Var(VarDecl), Assign(Expr, String, Expr),
    If(Vec<(Expr, Vec<Stmt>)>, Option<Vec<Stmt>>), While(Expr, Vec<Stmt>), For(String, Option<String>, Expr, Vec<Stmt>),
    Match(Expr, Vec<(Vec<Expr>, Vec<Stmt>)>), Return(Option<Expr>), Break, Continue, Pass, Assert(Vec<Expr>), Breakpoint,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(String), Str(String), Bool(bool), Null, SelfE, Super,
    Ident(String, Pos), Member(Box<Expr>, String, Pos), Call(Box<Expr>, Vec<Expr>), Index(Box<Expr>, Box<Expr>),
    Unary(String, Box<Expr>), Binary(Box<Expr>, String, Box<Expr>), Ternary(Box<Expr>, Box<Expr>, Box<Expr>),
    Array(Vec<Expr>), Dict(Vec<(Expr, Expr)>), Lambda(Vec<Param>, Vec<Stmt>), As(Box<Expr>, String), Is(Box<Expr>, String), Await(Box<Expr>),
    NodePath(String), Unique(String), Wildcard, Bind(String, Pos), Rest,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Script { pub items: Vec<Item> }

#[derive(Clone, Debug, PartialEq)]
pub struct Diag { pub line: u32, pub col: u32, pub end: u32, pub msg: String, pub warn: bool, pub code: Option<super::warnings::Code> }
impl Diag {
    pub fn err(line: u32, col: u32, msg: impl Into<String>) -> Diag { Diag { line, col, end: col + 1, msg: msg.into(), warn: false, code: None } }
    pub fn code_name(&self) -> Option<String> {
        if let Some(code) = self.code {
            return Some(code.name().to_string());
        }
        let inner: &str = self.msg.trim_end().strip_suffix(')')?.rsplit_once(" (")?.1;
        (inner.len() > 2 && inner.chars().all(|character| character.is_ascii_uppercase() || character == '_')).then(|| inner.to_string())
    }
    pub fn display(&self) -> String { match self.code { Some(code) => format!("{} ({})", self.msg, code.name()), None => self.msg.clone() } }
    pub fn coded(code: super::warnings::Code, line: u32, col: u32, end: u32, msg: impl Into<String>) -> Diag { Diag { line, col, end, msg: msg.into(), warn: true, code: Some(code) } }
}
