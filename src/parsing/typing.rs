
#[derive(Clone, Debug, PartialEq)]
pub enum Statement<'a> {
    If(Expr<'a>, Vec<Box<Statement<'a>>>, Vec<Box<Statement<'a>>>), // if (...) { ... }
    VarDef(&'a str, Expr<'a>),                               // def user_id = ...
    FuncDef(&'a str, Vec<&'a str>, Vec<Statement<'a>>),       // def factorial(...) { ... }
    VarSet(&'a str, Expr<'a>),                               // user_id = ...
    IndexSet(Expr<'a>, Expr<'a>, Expr<'a>),                         // {}["name"] = marcello
    Return(Expr<'a>),                                       // return ...
    While(Expr<'a>, Vec<Box<Statement<'a>>>),                   // while (true) { ... }
    For(&'a str, Expr<'a>, Vec<Box<Statement<'a>>>),             // for (i in ...) { ... }
    Break,                                              // break
    Load(&'a str),                                       // load "..."
    Expr(Expr<'a>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr<'a> {
    String(&'a str),                          // "Hello, flush!"
    Int(i32),                                // -32
    Float(f64),                              // 18.25
    Boolean(bool),                           // false
    Var(&'a str),                             // userId
    Call(&'a str, Vec<Box<Expr<'a>>>),            // printLn(...)
    List(Vec<Box<Expr<'a>>>),                    // [1, 2, 3]
    Dictionnary(crate::hash::FastHashMap<&'a str, Box<Expr<'a>>>), // { "key": "value" }
    Index(Box<Expr<'a>>, Box<Expr<'a>>),             // [1, 2, 3, 4][0] or {"name": "flush"}["name"]
    BinOp(BinOp, Box<Expr<'a>>, Box<Expr<'a>>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum BinOp {
    Add,      // +
    Sub,      // -
    Mul,      // *
    Div,      // /
    FloorDiv, // //
    Mod,      // %
    Pow,      // ^
    Lt,       // <
    Gt,       // >
    Eq,       // ==
    Ne,       // /=
    Le,       // <=
    Ge,       // >=
}
