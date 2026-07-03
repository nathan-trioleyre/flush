use crate::parsing::typing::{Expr, Statement, BinOp};
use crate::hash::FastHashMap;

pub struct Optimizer;

impl Optimizer {
    pub fn optimize_program<'a>(statements: Vec<Statement<'a>>) -> Vec<Statement<'a>> {
        let mut optimized = vec![];
        for stmt in statements {
            if let Some(opt_stmt) = Self::optimize_statement(stmt) {
                optimized.push(opt_stmt);
            }
        }
        optimized
    }

    fn optimize_statement<'a>(stmt: Statement<'a>) -> Option<Statement<'a>> {
        match stmt {
            Statement::If(cond, if_body, else_body) => {
                let opt_cond = Self::optimize_expr(cond);
                let opt_if = Self::optimize_program(*Statement::unwrap_block(if_body));
                let opt_else = Self::optimize_program(*Statement::unwrap_block(else_body));

                match opt_cond {
                    Expr::Boolean(true) => {
                        Some(Statement::If(
                            Expr::Boolean(true),
                            Statement::wrap_block(opt_if),
                            Statement::wrap_block(vec![]),
                        ))
                    }
                    Expr::Boolean(false) => {
                        Some(Statement::If(
                            Expr::Boolean(false),
                            Statement::wrap_block(vec![]),
                            Statement::wrap_block(opt_else),
                        ))
                    }
                    cond => Some(Statement::If(
                        cond,
                        Statement::wrap_block(opt_if),
                        Statement::wrap_block(opt_else),
                    ))
                }
            }
            Statement::VarDef(id, expr) => {
                Some(Statement::VarDef(id, Self::optimize_expr(expr)))
            }
            Statement::FuncDef(name, args, body) => {
                let opt_body = Self::optimize_program(body);
                Some(Statement::FuncDef(name, args, opt_body))
            }
            Statement::VarSet(id, expr) => {
                Some(Statement::VarSet(id, Self::optimize_expr(expr)))
            }
            Statement::IndexSet(coll, idx, val) => {
                Some(Statement::IndexSet(
                    Self::optimize_expr(coll),
                    Self::optimize_expr(idx),
                    Self::optimize_expr(val),
                ))
            }
            Statement::Return(expr) => {
                Some(Statement::Return(Self::optimize_expr(expr)))
            }
            Statement::While(cond, body) => {
                let opt_cond = Self::optimize_expr(cond);
                let opt_body = Self::optimize_program(*Statement::unwrap_block(body));
                match opt_cond {
                    Expr::Boolean(false) => {
                        None
                    }
                    cond => Some(Statement::While(cond, Statement::wrap_block(opt_body)))
                }
            }
            Statement::For(id, expr, body) => {
                let opt_expr = Self::optimize_expr(expr);
                let opt_body = Self::optimize_program(*Statement::unwrap_block(body));
                Some(Statement::For(id, opt_expr, Statement::wrap_block(opt_body)))
            }
            Statement::Expr(expr) => {
                Some(Statement::Expr(Self::optimize_expr(expr)))
            }
            other => Some(other),
        }
    }

    fn optimize_expr<'a>(expr: Expr<'a>) -> Expr<'a> {
        match expr {
            Expr::BinOp(op, left, right) => {
                let opt_left = Self::optimize_expr(*left);
                let opt_right = Self::optimize_expr(*right);

                match (&opt_left, &opt_right) {
                    (Expr::Int(l), Expr::Int(r)) => match op {
                        BinOp::Add => Expr::Int(l + r),
                        BinOp::Sub => Expr::Int(l - r),
                        BinOp::Mul => Expr::Int(l * r),
                        BinOp::Div => Expr::Int(l / r),
                        BinOp::FloorDiv => Expr::Int(l / r),
                        BinOp::Mod => Expr::Int(l % r),
                        BinOp::Pow => Expr::Int(l.pow(*r as u32)),
                        BinOp::Lt => Expr::Boolean(l < r),
                        BinOp::Gt => Expr::Boolean(l > r),
                        BinOp::Eq => Expr::Boolean(l == r),
                        BinOp::Ne => Expr::Boolean(l != r),
                        BinOp::Le => Expr::Boolean(l <= r),
                        BinOp::Ge => Expr::Boolean(l >= r),
                    },
                    (Expr::Float(l), Expr::Float(r)) => match op {
                        BinOp::Add => Expr::Float(l + r),
                        BinOp::Sub => Expr::Float(l - r),
                        BinOp::Mul => Expr::Float(l * r),
                        BinOp::Div => Expr::Float(l / r),
                        BinOp::FloorDiv => Expr::Float((l / r).floor()),
                        BinOp::Mod => Expr::Float(l % r),
                        BinOp::Pow => Expr::Float(l.powf(*r)),
                        BinOp::Lt => Expr::Boolean(l < r),
                        BinOp::Gt => Expr::Boolean(l > r),
                        BinOp::Eq => Expr::Boolean(l == r),
                        BinOp::Ne => Expr::Boolean(l != r),
                        BinOp::Le => Expr::Boolean(l <= r),
                        BinOp::Ge => Expr::Boolean(l >= r),
                    },
                    (Expr::String(l), Expr::String(r)) => match op {
                        BinOp::Lt => Expr::Boolean(l < r),
                        BinOp::Gt => Expr::Boolean(l > r),
                        BinOp::Eq => Expr::Boolean(l == r),
                        BinOp::Ne => Expr::Boolean(l != r),
                        BinOp::Le => Expr::Boolean(l <= r),
                        BinOp::Ge => Expr::Boolean(l >= r),
                        _ => Expr::BinOp(op, Box::new(opt_left), Box::new(opt_right)),
                    },
                    _ => Expr::BinOp(op, Box::new(opt_left), Box::new(opt_right)),
                }
            }
            Expr::Call(id, args) => {
                let mut opt_args = vec![];
                for arg in args {
                    opt_args.push(Box::new(Self::optimize_expr(*arg)));
                }
                Expr::Call(id, opt_args)
            }
            Expr::List(elements) => {
                let mut opt_elements = vec![];
                for elem in elements {
                    opt_elements.push(Box::new(Self::optimize_expr(*elem)));
                }
                Expr::List(opt_elements)
            }
            Expr::Dictionnary(dict) => {
                let mut opt_dict = FastHashMap::default();
                for (k, v) in dict {
                    opt_dict.insert(k, Box::new(Self::optimize_expr(*v)));
                }
                Expr::Dictionnary(opt_dict)
            }
            Expr::Index(coll, idx) => {
                Expr::Index(Box::new(Self::optimize_expr(*coll)), Box::new(Self::optimize_expr(*idx)))
            }
            other => other,
        }
    }
}

impl<'a> Statement<'a> {
    fn unwrap_block(block: Vec<Box<Statement<'a>>>) -> Box<Vec<Statement<'a>>> {
        Box::new(block.into_iter().map(|b| *b).collect())
    }
    fn wrap_block(block: Vec<Statement<'a>>) -> Vec<Box<Statement<'a>>> {
        block.into_iter().map(Box::new).collect()
    }
}
