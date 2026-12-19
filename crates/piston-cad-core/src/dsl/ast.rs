#[derive(Clone, Debug)]
pub struct Program {
    pub stmts: Vec<Stmt>,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Assign {
        name: String,
        special: bool,
        expr: Expr,
        line: usize,
        column: usize,
    },
    Geometry(Geom),
}

#[derive(Clone, Debug)]
pub enum Geom {
    Block(Vec<Stmt>),
    Call {
        name: String,
        args: Vec<Arg>,
        child: Option<Box<Geom>>,
        line: usize,
        column: usize,
    },
    If {
        cond: Expr,
        then_branch: Box<Geom>,
        else_branch: Option<Box<Geom>>,
        line: usize,
        column: usize,
    },
    For {
        var: String,
        range: Expr,
        body: Box<Geom>,
        line: usize,
        column: usize,
    },
    Let {
        bindings: Vec<(String, Expr)>,
        body: Box<Geom>,
        line: usize,
        column: usize,
    },
}

#[derive(Clone, Debug)]
pub struct Arg {
    pub name: Option<String>,
    pub value: Expr,
}

#[derive(Clone, Debug)]
pub enum Expr {
    Number(f64),
    Bool(bool),
    Ident {
        name: String,
        special: bool,
        line: usize,
        column: usize,
    },
    Vector(Vec<Expr>),
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
        line: usize,
        column: usize,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
        line: usize,
        column: usize,
    },
    Call {
        name: String,
        args: Vec<Arg>,
        line: usize,
        column: usize,
    },
    Index {
        target: Box<Expr>,
        index: Box<Expr>,
        line: usize,
        column: usize,
    },
    Ternary {
        cond: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },
    Range {
        start: Box<Expr>,
        step: Option<Box<Expr>>,
        end: Box<Expr>,
    },
}

#[derive(Clone, Copy, Debug)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Clone, Copy, Debug)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}
