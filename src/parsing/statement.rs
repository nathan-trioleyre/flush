use crate::error::{FlushError, Result};
use crate::lexing::typing::TokenKind;
use crate::parsing::parser::Parser;
use crate::parsing::typing::{Expr, Statement};

impl<'a> Parser<'a> {
    pub(super) fn parse_statement(&mut self) -> Result<Statement<'a>> {
        Ok(match self.advance().unwrap().kind {
            TokenKind::If => self.parse_control_flow()?,
            TokenKind::Def => self.parse_def()?,
            TokenKind::Return => Statement::Return(self.parse_expr()?),
            TokenKind::While => self.parse_while()?,
            TokenKind::For => self.parse_for()?,
            TokenKind::Break => Statement::Break,
            TokenKind::Load => self.parse_load()?,
            unknow => {
                self.position -= 1;

                match self.parse_expr() {
                    Ok(Expr::Var(var)) => {
                        if self.is_at_end() {
                            Statement::Expr(Expr::Var(var))
                        } else {
                            if self.advance().unwrap().kind == TokenKind::Assign {
                                self.parse_var_set(var)?
                            } else {
                                self.position -= 1;
                                Statement::Expr(Expr::Var(var))
                            }
                        }
                    }
                    Ok(Expr::Index(expr, index)) => {
                        if self.is_at_end() {
                            Statement::Expr(Expr::Index(expr, index))
                        } else {
                            if self.advance().unwrap().kind == TokenKind::Assign {
                                self.parse_index_set(*expr, *index)?
                            } else {
                                self.position -= 1;
                                Statement::Expr(Expr::Index(expr, index))
                            }
                        }
                    }
                    Ok(expr) => Statement::Expr(expr),
                    x => {
                        println!("{:?}", x);
                        return Err(FlushError(
                            self.file_path.clone(),
                            self.previous().line,
                            format!("Unknow statement {:?}", unknow),
                        ));
                    }
                }
            }
        })
    }

    pub(super) fn parse_control_flow(&mut self) -> Result<Statement<'a>> {
        self.expect(TokenKind::LParen)?;

        let condition = self.parse_expr()?;

        self.expect(TokenKind::RParen)?;
        self.expect(TokenKind::LBrace)?;

        let mut if_body: Vec<Box<Statement<'a>>> = vec![];
        let mut else_body: Vec<Box<Statement<'a>>> = vec![];

        while !self.is_at_end() && self.current().kind != TokenKind::RBrace {
            if_body.push(Box::new(self.parse_statement()?));
        }

        self.expect(TokenKind::RBrace)?;

        if self.is_at_end() {
            return Ok(Statement::If(condition, if_body, vec![]));
        }

        if self.advance().unwrap().kind == TokenKind::Else {
            self.expect(TokenKind::LBrace)?;

            while !self.is_at_end() && self.current().kind != TokenKind::RBrace {
                else_body.push(Box::new(self.parse_statement()?));
            }

            self.expect(TokenKind::RBrace)?;
        } else {
            self.position -= 1;
        }

        Ok(Statement::If(condition, if_body, else_body))
    }

    pub(super) fn parse_def(&mut self) -> Result<Statement<'a>> {
        let id = match self.advance() {
            Some(token) => match token.kind {
                TokenKind::Ident(id) => id,
                kind => {
                    return Err(FlushError(
                        self.file_path.clone(),
                        token.line,
                        format!("Expected Identifier, found {:?}", kind),
                    ))
                }
            },
            _ => {
                return Err(FlushError(
                    self.file_path.clone(),
                    self.previous().line,
                    "Expected Identifier, found nothing".to_string(),
                ))
            }
        };

        let token = match self.advance() {
            Some(token) => token,
            None => {
                return Err(FlushError(
                    self.file_path.clone(),
                    self.previous().line,
                    "Expected Equal, found nothing".to_string(),
                ))
            }
        };

        Ok(match token.kind {
            TokenKind::Assign => Statement::VarDef(id, self.parse_expr()?),
            TokenKind::LParen => self.parse_func_def(id)?,
            unexpected => {
                return Err(FlushError(
                    self.file_path.clone(),
                    token.line,
                    format!("Unexpected token {:?}", unexpected),
                ))
            }
        })
    }

    pub(super) fn parse_func_def(&mut self, id: &'a str) -> Result<Statement<'a>> {
        let mut args: Vec<&'a str> = vec![];

        while !self.is_at_end() && self.current().kind != TokenKind::RParen {
            match self.advance().unwrap().kind {
                TokenKind::Ident(id) => args.push(id),
                unexpected => {
                    return Err(FlushError(
                        self.file_path.clone(),
                        self.previous().line,
                        format!("Unexpected token {:?}", unexpected),
                    ))
                }
            };

            if self.current().kind == TokenKind::RParen {
                break;
            }

            self.expect(TokenKind::Comma)?;
        }

        self.expect(TokenKind::RParen)?;
        self.expect(TokenKind::LBrace)?;

        let mut body: Vec<Statement<'a>> = vec![];

        while !self.is_at_end() {
            let current = match self.advance() {
                Some(token) => token,
                None => {
                    return Err(FlushError(
                        self.file_path.clone(),
                        self.previous().line,
                        "Unfinished function body".to_string(),
                    ))
                }
            };

            self.position -= 1;

            if current.kind == TokenKind::RBrace {
                break;
            }

            body.push(self.parse_statement()?);
        }

        self.expect(TokenKind::RBrace)?;

        Ok(Statement::FuncDef(id, args, body))
    }

    pub(super) fn parse_while(&mut self) -> Result<Statement<'a>> {
        self.expect(TokenKind::LParen)?;

        let condition = self.parse_expr()?;

        self.expect(TokenKind::RParen)?;
        self.expect(TokenKind::LBrace)?;

        let mut body: Vec<Box<Statement<'a>>> = vec![];

        while !self.is_at_end() && self.current().kind != TokenKind::RBrace {
            body.push(Box::new(self.parse_statement()?));
        }

        self.expect(TokenKind::RBrace)?;

        Ok(Statement::While(condition, body))
    }

    pub(super) fn parse_for(&mut self) -> Result<Statement<'a>> {
        self.expect(TokenKind::LParen)?;

        let id = match self.parse_expr()? {
            Expr::Var(id) => id,
            unexpected => {
                return Err(FlushError(
                    self.file_path.clone(),
                    self.previous().line,
                    format!("Expected Identifier, found {:?}", unexpected),
                ))
            }
        };

        self.expect(TokenKind::In)?;

        let iterator = self.parse_expr()?;

        self.expect(TokenKind::RParen)?;
        self.expect(TokenKind::LBrace)?;

        let mut body: Vec<Box<Statement<'a>>> = vec![];

        while !self.is_at_end() && self.current().kind != TokenKind::RBrace {
            body.push(Box::new(self.parse_statement()?));
        }

        self.expect(TokenKind::RBrace)?;

        Ok(Statement::For(id, iterator, body))
    }

    pub(super) fn parse_load(&mut self) -> Result<Statement<'a>> {
        let raw_file_path = match self.parse_expr()? {
            Expr::String(path) => path,
            unexpected => {
                return Err(FlushError(
                    self.file_path.clone(),
                    self.previous().line,
                    format!("Expected String, found {:?}", unexpected),
                ))
            }
        };

        Ok(Statement::Load(raw_file_path))
    }

    pub(super) fn parse_var_set(&mut self, var: &'a str) -> Result<Statement<'a>> {
        let value = self.parse_expr()?;

        Ok(Statement::VarSet(var, value))
    }

    pub(super) fn parse_index_set(&mut self, expr: Expr<'a>, index: Expr<'a>) -> Result<Statement<'a>> {
        let value = self.parse_expr()?;

        Ok(Statement::IndexSet(expr, index, value))
    }
}
