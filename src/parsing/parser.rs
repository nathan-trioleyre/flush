use super::typing::*;
use crate::error::{FlushError, Result};
use crate::lexing::typing::*;
use std::path::PathBuf;

pub struct Parser<'a> {
    pub(super) tokens: Vec<Token<'a>>,
    pub(super) file_path: PathBuf,
    pub(super) statements: Vec<Statement<'a>>,
    pub(super) position: usize,
}

#[allow(unreachable_patterns)]
impl<'a> Parser<'a> {
    pub fn new(tokens: Vec<Token<'a>>, file_path: PathBuf) -> Self {
        Self {
            tokens,
            file_path,
            statements: vec![],
            position: 0,
        }
    }

    pub(super) fn previous(&self) -> Token<'a> {
        self.tokens[self.position - 1].clone()
    }

    pub(super) fn current(&self) -> Token<'a> {
        self.tokens[self.position].clone()
    }

    pub(super) fn advance(&mut self) -> Option<Token<'a>> {
        if self.is_at_end() {
            return None;
        }

        self.position += 1;
        Some(self.previous().clone())
    }

    pub(super) fn expect(&mut self, expected: TokenKind<'a>) -> Result<Token<'a>> {
        if self.is_at_end() {
            return Err(FlushError(
                self.file_path.clone(),
                self.previous().line,
                format!("Expected {:?}, found nothing", expected),
            ));
        }

        self.position += 1;

        let next = self.previous().clone();

        if next.kind != expected {
            return Err(FlushError(
                self.file_path.clone(),
                next.line,
                format!("Expected {:?}, found {:?}", expected, next.kind),
            ));
        }

        Ok(next)
    }

    pub(super) fn is_at_end(&self) -> bool {
        self.position == self.tokens.len()
    }

    pub fn parse(&mut self) -> Result<Vec<Statement<'a>>> {
        while !self.is_at_end() {
            let statement = self.parse_statement()?;
            self.statements.push(statement);
        }

        Ok(std::mem::take(&mut self.statements))
    }
}
