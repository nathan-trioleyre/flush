use crate::error::{FlushError, Result};
use crate::lexing::typing::{TokenKind, Op};
use crate::parsing::parser::Parser;
use crate::parsing::typing::{Expr, BinOp};
use crate::hash::FastHashMap;

impl<'a> Parser<'a> {
    pub(super) fn parse_primary_expr(&mut self) -> Result<Expr<'a>> {
        let next = match self.advance() {
            Some(token) => token,
            unexpected => {
                return Err(FlushError(
                    self.file_path.clone(),
                    self.previous().line,
                    format!("Expected Expression, found {:?}", unexpected),
                ))
            }
        };

        let expr = match next.kind {
            TokenKind::LParen => {
                let expr = self.parse_expr()?;
                self.expect(TokenKind::RParen)?;
                expr
            }
            TokenKind::String(string) => {
                if self.is_at_end() {
                    return Ok(Expr::String(string));
                }

                match self.advance().unwrap().kind {
                    TokenKind::LBracket => self.parse_index(Expr::String(string))?,
                    _ => {
                        self.position -= 1;
                        Expr::String(string)
                    }
                }
            }
            TokenKind::Int(int) => Expr::Int(int),
            TokenKind::Float(float) => Expr::Float(float),
            TokenKind::Boolean(boolean) => Expr::Boolean(boolean),
            TokenKind::Ident(id) => {
                if self.is_at_end() {
                    return Ok(Expr::Var(id));
                }

                match self.advance().unwrap().kind {
                    TokenKind::LParen => self.parse_func_call(id)?,
                    TokenKind::LBracket => self.parse_index(Expr::Var(id))?,
                    _ => {
                        self.position -= 1;
                        Expr::Var(id)
                    }
                }
            }
            TokenKind::LBracket => self.parse_list()?,
            TokenKind::LBrace => self.parse_dict()?,
            TokenKind::Op(op) => {
                if self.is_at_end() {
                    return Err(FlushError(
                        self.file_path.clone(),
                        self.previous().line,
                        "Expected Number, found nothing".to_string(),
                    ));
                }

                let expr = self.parse_number()?;

                match expr {
                    Expr::Int(int) => {
                        if Op::Sub == op {
                            return Ok(Expr::Int(-int));
                        }
                        return Err(FlushError(
                            self.file_path.clone(),
                            self.previous().line,
                            format!("Expected Expression, found {:?}", op),
                        ));
                    }
                    Expr::Float(float) => {
                        if Op::Sub == op {
                            return Ok(Expr::Float(-float));
                        }

                        return Err(FlushError(
                            self.file_path.clone(),
                            self.previous().line,
                            format!("Expected Expression, found {:?}", op),
                        ));
                    }
                    _ => unreachable!(),
                }
            }
            unexpected => {
                return Err(FlushError(
                    self.file_path.clone(),
                    next.line,
                    format!("Expected Expression, found {:?}", unexpected),
                ))
            }
        };

        Ok(expr)
    }

    pub(super) fn parse_expr(&mut self) -> Result<Expr<'a>> {
        self.parse_expr_with_precedence(0)
    }

    pub(super) fn parse_expr_with_precedence(&mut self, min_precedence: u8) -> Result<Expr<'a>> {
        let mut lhs = self.parse_primary_expr()?;

        while !self.is_at_end() {
            let next_token = self.current();
            if let TokenKind::Op(ref op) = next_token.kind {
                let precedence = self.op_precedence(op);
                if precedence < min_precedence {
                    break;
                }

                self.advance(); // consume the operator

                let next_min_precedence = if *op == Op::Pow {
                    precedence
                } else {
                    precedence + 1
                };

                let rhs = self.parse_expr_with_precedence(next_min_precedence)?;
                lhs = Expr::BinOp(
                    match op {
                        Op::Add => BinOp::Add,
                        Op::Sub => BinOp::Sub,
                        Op::Mul => BinOp::Mul,
                        Op::Div => BinOp::Div,
                        Op::FloorDiv => BinOp::FloorDiv,
                        Op::Mod => BinOp::Mod,
                        Op::Pow => BinOp::Pow,
                        Op::Lt => BinOp::Lt,
                        Op::Gt => BinOp::Gt,
                        Op::Eq => BinOp::Eq,
                        Op::Ne => BinOp::Ne,
                        Op::Le => BinOp::Le,
                        Op::Ge => BinOp::Ge,
                    },
                    Box::new(lhs),
                    Box::new(rhs),
                );
            } else {
                break;
            }
        }

        Ok(lhs)
    }

    pub(super) fn op_precedence(&self, op: &Op) -> u8 {
        match op {
            Op::Lt | Op::Gt | Op::Eq | Op::Ne | Op::Le | Op::Ge => 1,
            Op::Add | Op::Sub => 2,
            Op::Mul | Op::Div | Op::FloorDiv | Op::Mod => 3,
            Op::Pow => 4,
        }
    }

    pub(super) fn parse_list(&mut self) -> Result<Expr<'a>> {
        let mut expressions: Vec<Box<Expr<'a>>> = vec![];

        while !self.is_at_end() && self.current().kind != TokenKind::RBracket {
            expressions.push(Box::new(self.parse_expr()?));

            if self.current().kind == TokenKind::RBracket {
                break;
            }

            self.expect(TokenKind::Comma)?;
        }

        self.expect(TokenKind::RBracket)?;

        if !self.is_at_end() {
            if self.advance().unwrap().kind == TokenKind::LBracket {
                return Ok(self.parse_index(Expr::List(expressions))?);
            }

            self.position -= 1;
        }

        Ok(Expr::List(expressions))
    }

    pub(super) fn parse_index(&mut self, expr: Expr<'a>) -> Result<Expr<'a>> {
        let index = self.parse_expr()?;

        self.expect(TokenKind::RBracket)?;

        Ok(Expr::Index(Box::new(expr), Box::new(index)))
    }

    pub(super) fn parse_dict(&mut self) -> Result<Expr<'a>> {
        let mut dict: FastHashMap<&'a str, Box<Expr<'a>>> = FastHashMap::default();

        while !self.is_at_end() && self.current().kind != TokenKind::RBrace {
            let key = match self.parse_expr()? {
                Expr::String(key) => key,
                unexpected => {
                    return Err(FlushError(
                        self.file_path.clone(),
                        self.previous().line,
                        format!("Expected String, found {:?}", unexpected),
                    ))
                }
            };

            self.expect(TokenKind::Colon)?;

            dict.insert(key, Box::from(self.parse_expr()?));

            if self.current().kind == TokenKind::RBrace {
                break;
            }

            self.expect(TokenKind::Comma)?;
        }

        self.advance();

        if !self.is_at_end() {
            if self.advance().unwrap().kind == TokenKind::LBracket {
                return Ok(self.parse_index(Expr::Dictionnary(dict))?);
            }

            self.position -= 1;
        }

        Ok(Expr::Dictionnary(dict))
    }

    pub(super) fn parse_number(&mut self) -> Result<Expr<'a>> {
        Ok(match self.parse_expr()? {
            Expr::Int(int) => Expr::Int(int),
            Expr::Float(float) => Expr::Float(float),
            unexpected => {
                return Err(FlushError(
                    self.file_path.clone(),
                    self.previous().line,
                    format!("Expected Number, found {:?}", unexpected),
                ))
            }
        })
    }

    pub(super) fn parse_func_call(&mut self, id: &'a str) -> Result<Expr<'a>> {
        let mut args: Vec<Box<Expr<'a>>> = vec![];

        while !self.is_at_end() && self.current().kind != TokenKind::RParen {
            args.push(Box::new(self.parse_expr()?));

            if self.current().kind == TokenKind::RParen {
                break;
            }

            self.expect(TokenKind::Comma)?;
        }

        self.expect(TokenKind::RParen)?;

        if !self.is_at_end() {
            if self.advance().unwrap().kind == TokenKind::LBracket {
                return Ok(self.parse_index(Expr::Call(id, args))?);
            }

            self.position -= 1;
        }

        Ok(Expr::Call(id, args))
    }
}
