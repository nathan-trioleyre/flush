use super::typing::*;
use crate::error::{FlushError, Result};
use std::path::PathBuf;

pub struct Lexer<'a> {
    program: &'a str,
    file_path: PathBuf,
    tokens: Vec<Token<'a>>,
    position: usize,
    line: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(program: &'a str, file_path: PathBuf) -> Self {
        Self {
            program,
            file_path,
            tokens: vec![],
            position: 0,
            line: 1,
        }
    }

    fn current(&self) -> Option<char> {
        self.program[self.position..].chars().next()
    }

    fn advance(&mut self) -> Option<char> {
        let c = self.current()?;
        self.position += c.len_utf8();
        Some(c)
    }

    fn is_at_end(&self) -> bool {
        self.position >= self.program.len()
    }

    fn push_token(&mut self, kind: TokenKind<'a>) {
        self.tokens.push(Token {
            line: self.line,
            kind,
        });
    }

    fn skip_comment(&mut self) {
        while !self.is_at_end() && self.advance() != Some('\n') {}
        self.line += 1;
    }

    fn parse_string(&mut self) -> Result<()> {
        let start = self.position;

        while !self.is_at_end() && self.current() != Some('"') {
            if self.current() == Some('\n') {
                return Err(FlushError(
                    self.file_path.clone(),
                    self.line,
                    "Illegal newline in a string".to_string(),
                ));
            }
            self.advance();
        }

        if self.current() != Some('"') {
            return Err(FlushError(
                self.file_path.clone(),
                self.line,
                "Unterminated string".to_string(),
            ));
        }

        let val = &self.program[start..self.position];
        self.advance(); // consume closing quote
        self.push_token(TokenKind::String(val));

        Ok(())
    }

    fn parse_number(&mut self, first_char: char) {
        let start = self.position - first_char.len_utf8();

        while !self.is_at_end() {
            let c = match self.current() {
                Some(character) => character,
                None => break,
            };

            if c == '.' || c.is_ascii_digit() {
                self.advance();
            } else {
                break;
            }
        }

        let raw_number = &self.program[start..self.position];
        match raw_number.parse::<i32>() {
            Ok(int) => self.push_token(TokenKind::Int(int)),
            Err(_) => self.push_token(TokenKind::Float(raw_number.parse::<f64>().unwrap())),
        }
    }

    fn parse_identifier(&mut self, first_char: char) {
        let start = self.position - first_char.len_utf8();

        while !self.is_at_end() {
            let c = match self.current() {
                Some(character) => character,
                None => break,
            };

            if c == '_' || c.is_ascii_alphanumeric() {
                self.advance();
            } else {
                break;
            }
        }

        let identifier = &self.program[start..self.position];

        let token = match identifier {
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "def" => TokenKind::Def,
            "return" => TokenKind::Return,
            "while" => TokenKind::While,
            "for" => TokenKind::For,
            "in" => TokenKind::In,
            "break" => TokenKind::Break,
            "load" => TokenKind::Load,
            "true" => TokenKind::Boolean(true),
            "false" => TokenKind::Boolean(false),
            ident => TokenKind::Ident(ident),
        };

        self.push_token(token);
    }

    fn parse_token(&mut self) -> Result<()> {
        if let Some(character) = self.advance() {
            match character {
                '(' => self.push_token(TokenKind::LParen),
                ')' => self.push_token(TokenKind::RParen),
                '{' => self.push_token(TokenKind::LBrace),
                '}' => self.push_token(TokenKind::RBrace),
                '[' => self.push_token(TokenKind::LBracket),
                ']' => self.push_token(TokenKind::RBracket),
                ',' => self.push_token(TokenKind::Comma),
                ':' => self.push_token(TokenKind::Colon),
                '+' => self.push_token(TokenKind::Op(Op::Add)),
                '-' => self.push_token(TokenKind::Op(Op::Sub)),
                '*' => self.push_token(TokenKind::Op(Op::Mul)),
                '/' => {
                    if self.current() == Some('=') {
                        self.push_token(TokenKind::Op(Op::Ne));
                        self.advance();
                    } else if self.current() == Some('/') {
                        self.push_token(TokenKind::Op(Op::FloorDiv));
                        self.advance();
                    } else {
                        self.push_token(TokenKind::Op(Op::Div))
                    }
                }
                '%' => self.push_token(TokenKind::Op(Op::Mod)),
                '^' => self.push_token(TokenKind::Op(Op::Pow)),
                '<' => {
                    if self.current() == Some('=') {
                        self.push_token(TokenKind::Op(Op::Le));
                        self.advance();
                    } else {
                        self.push_token(TokenKind::Op(Op::Lt));
                    }
                }
                '>' => {
                    if self.current() == Some('=') {
                        self.push_token(TokenKind::Op(Op::Ge));
                        self.advance();
                    } else {
                        self.push_token(TokenKind::Op(Op::Gt));
                    }
                }
                '=' => {
                    if self.current() == Some('=') {
                        self.push_token(TokenKind::Op(Op::Eq));
                        self.advance();
                    } else {
                        self.push_token(TokenKind::Assign);
                    }
                }
                '"' => self.parse_string()?,
                '#' => self.skip_comment(),
                '\n' => self.line += 1,
                _ if character.is_ascii_digit() => self.parse_number(character),
                '_' | _ if character.is_ascii_alphanumeric() => self.parse_identifier(character),
                _ => (),
            };
        }

        Ok(())
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token<'a>>> {
        while !self.is_at_end() {
            self.parse_token()?;
        }

        Ok(std::mem::take(&mut self.tokens))
    }
}
