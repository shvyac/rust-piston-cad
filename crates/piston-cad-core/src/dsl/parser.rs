use super::ast::*;
use super::lexer::{Token, TokenKind};
use crate::error::{CadError, CadResult};

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    pub fn parse_program(&mut self) -> CadResult<Program> {
        let mut stmts = Vec::new();
        while !self.is_eof() {
            if self.check(&TokenKind::Semi) {
                self.advance();
                continue;
            }
            stmts.push(self.parse_stmt()?);
        }
        Ok(Program { stmts })
    }

    fn parse_stmt(&mut self) -> CadResult<Stmt> {
        if self.is_assignment_start() {
            let (name, special, line, column) = self.parse_name()?;
            self.expect(&TokenKind::Eq, "expected '=' in assignment")?;
            let expr = self.parse_expr()?;
            self.expect(&TokenKind::Semi, "expected ';' after assignment")?;
            return Ok(Stmt::Assign {
                name,
                special,
                expr,
                line,
                column,
            });
        }
        Ok(Stmt::Geometry(self.parse_geom()?))
    }

    fn is_assignment_start(&self) -> bool {
        match &self.peek().kind {
            TokenKind::Ident(_) | TokenKind::Special(_) => {
                matches!(self.peek_n(1).kind, TokenKind::Eq)
            }
            _ => false,
        }
    }

    fn parse_geom(&mut self) -> CadResult<Geom> {
        if self.check_ident("if") {
            return self.parse_if();
        }
        if self.check_ident("for") {
            return self.parse_for();
        }
        if self.check_ident("let") {
            return self.parse_let();
        }
        if self.check(&TokenKind::LBrace) {
            self.advance();
            let mut stmts = Vec::new();
            while !self.check(&TokenKind::RBrace) && !self.is_eof() {
                if self.check(&TokenKind::Semi) {
                    self.advance();
                    continue;
                }
                stmts.push(self.parse_stmt()?);
            }
            self.expect(&TokenKind::RBrace, "expected '}'")?;
            return Ok(Geom::Block(stmts));
        }
        self.parse_call_geom()
    }

    fn parse_if(&mut self) -> CadResult<Geom> {
        let tok = self.advance();
        self.expect(&TokenKind::LParen, "expected '(' after if")?;
        let cond = self.parse_expr()?;
        self.expect(&TokenKind::RParen, "expected ')' after if condition")?;
        let then_branch = self.parse_geom()?;
        let else_branch = if self.check_ident("else") {
            self.advance();
            Some(Box::new(self.parse_geom()?))
        } else {
            None
        };
        Ok(Geom::If {
            cond,
            then_branch: Box::new(then_branch),
            else_branch,
            line: tok.line,
            column: tok.column,
        })
    }

    fn parse_for(&mut self) -> CadResult<Geom> {
        let tok = self.advance();
        self.expect(&TokenKind::LParen, "expected '(' after for")?;
        let (var, _, _, _) = self.parse_ident_name()?;
        self.expect(&TokenKind::Eq, "expected '=' in for loop")?;
        let range = self.parse_expr()?;
        self.expect(&TokenKind::RParen, "expected ')' after for range")?;
        let body = self.parse_geom()?;
        Ok(Geom::For {
            var,
            range,
            body: Box::new(body),
            line: tok.line,
            column: tok.column,
        })
    }

    fn parse_let(&mut self) -> CadResult<Geom> {
        let tok = self.advance();
        self.expect(&TokenKind::LParen, "expected '(' after let")?;
        let mut bindings = Vec::new();
        if !self.check(&TokenKind::RParen) {
            loop {
                let (name, _, _, _) = self.parse_ident_name()?;
                self.expect(&TokenKind::Eq, "expected '=' in let binding")?;
                let expr = self.parse_expr()?;
                bindings.push((name, expr));
                if self.check(&TokenKind::Comma) {
                    self.advance();
                    continue;
                }
                break;
            }
        }
        self.expect(&TokenKind::RParen, "expected ')' after let bindings")?;
        let body = self.parse_geom()?;
        Ok(Geom::Let {
            bindings,
            body: Box::new(body),
            line: tok.line,
            column: tok.column,
        })
    }

    fn parse_call_geom(&mut self) -> CadResult<Geom> {
        let tok = self.peek().clone();
        let name = match &tok.kind {
            TokenKind::Ident(s) => s.clone(),
            _ => {
                return Err(CadError::new(
                    "expected a geometry statement",
                    tok.line,
                    tok.column,
                ))
            }
        };
        self.advance();
        let args = if self.check(&TokenKind::LParen) {
            self.parse_args()?
        } else {
            Vec::new()
        };
        let child = if self.starts_geom() {
            Some(Box::new(self.parse_geom()?))
        } else {
            if self.check(&TokenKind::Semi) {
                self.advance();
            }
            None
        };
        Ok(Geom::Call {
            name,
            args,
            child,
            line: tok.line,
            column: tok.column,
        })
    }

    fn starts_geom(&self) -> bool {
        matches!(
            self.peek().kind,
            TokenKind::Ident(_) | TokenKind::LBrace
        )
    }

    fn parse_args(&mut self) -> CadResult<Vec<Arg>> {
        self.expect(&TokenKind::LParen, "expected '('")?;
        let mut args = Vec::new();
        if self.check(&TokenKind::RParen) {
            self.advance();
            return Ok(args);
        }
        loop {
            let name = if let TokenKind::Ident(s) = &self.peek().kind {
                if matches!(self.peek_n(1).kind, TokenKind::Eq) {
                    let n = s.clone();
                    self.advance();
                    self.advance();
                    Some(n)
                } else {
                    None
                }
            } else {
                None
            };
            let value = self.parse_expr()?;
            args.push(Arg { name, value });
            if self.check(&TokenKind::Comma) {
                self.advance();
                if self.check(&TokenKind::RParen) {
                    break;
                }
                continue;
            }
            break;
        }
        self.expect(&TokenKind::RParen, "expected ')' after arguments")?;
        Ok(args)
    }

    fn parse_expr(&mut self) -> CadResult<Expr> {
        self.parse_ternary()
    }

    fn parse_ternary(&mut self) -> CadResult<Expr> {
        let cond = self.parse_or()?;
        if self.check(&TokenKind::Question) {
            self.advance();
            let then_expr = self.parse_expr()?;
            self.expect(&TokenKind::Colon, "expected ':' in ternary")?;
            let else_expr = self.parse_expr()?;
            return Ok(Expr::Ternary {
                cond: Box::new(cond),
                then_expr: Box::new(then_expr),
                else_expr: Box::new(else_expr),
            });
        }
        Ok(cond)
    }

    fn parse_or(&mut self) -> CadResult<Expr> {
        let mut left = self.parse_and()?;
        while self.check(&TokenKind::Or) {
            let tok = self.advance();
            let right = self.parse_and()?;
            left = Expr::Binary {
                op: BinaryOp::Or,
                left: Box::new(left),
                right: Box::new(right),
                line: tok.line,
                column: tok.column,
            };
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> CadResult<Expr> {
        let mut left = self.parse_cmp()?;
        while self.check(&TokenKind::And) {
            let tok = self.advance();
            let right = self.parse_cmp()?;
            left = Expr::Binary {
                op: BinaryOp::And,
                left: Box::new(left),
                right: Box::new(right),
                line: tok.line,
                column: tok.column,
            };
        }
        Ok(left)
    }

    fn parse_cmp(&mut self) -> CadResult<Expr> {
        let mut left = self.parse_add()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::EqEq => BinaryOp::Eq,
                TokenKind::NotEq => BinaryOp::Ne,
                TokenKind::Lt => BinaryOp::Lt,
                TokenKind::Le => BinaryOp::Le,
                TokenKind::Gt => BinaryOp::Gt,
                TokenKind::Ge => BinaryOp::Ge,
                _ => break,
            };
            let tok = self.advance();
            let right = self.parse_add()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                line: tok.line,
                column: tok.column,
            };
        }
        Ok(left)
    }

    fn parse_add(&mut self) -> CadResult<Expr> {
        let mut left = self.parse_mul()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Plus => BinaryOp::Add,
                TokenKind::Minus => BinaryOp::Sub,
                _ => break,
            };
            let tok = self.advance();
            let right = self.parse_mul()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                line: tok.line,
                column: tok.column,
            };
        }
        Ok(left)
    }

    fn parse_mul(&mut self) -> CadResult<Expr> {
        let mut left = self.parse_pow()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Star => BinaryOp::Mul,
                TokenKind::Slash => BinaryOp::Div,
                TokenKind::Percent => BinaryOp::Mod,
                _ => break,
            };
            let tok = self.advance();
            let right = self.parse_pow()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                line: tok.line,
                column: tok.column,
            };
        }
        Ok(left)
    }

    fn parse_pow(&mut self) -> CadResult<Expr> {
        let left = self.parse_unary()?;
        if self.check(&TokenKind::Caret) {
            let tok = self.advance();
            let right = self.parse_pow()?;
            return Ok(Expr::Binary {
                op: BinaryOp::Pow,
                left: Box::new(left),
                right: Box::new(right),
                line: tok.line,
                column: tok.column,
            });
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> CadResult<Expr> {
        if self.check(&TokenKind::Minus) {
            let tok = self.advance();
            let expr = self.parse_unary()?;
            return Ok(Expr::Unary {
                op: UnaryOp::Neg,
                expr: Box::new(expr),
                line: tok.line,
                column: tok.column,
            });
        }
        if self.check(&TokenKind::Plus) {
            self.advance();
            return self.parse_unary();
        }
        if self.check(&TokenKind::Not) {
            let tok = self.advance();
            let expr = self.parse_unary()?;
            return Ok(Expr::Unary {
                op: UnaryOp::Not,
                expr: Box::new(expr),
                line: tok.line,
                column: tok.column,
            });
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> CadResult<Expr> {
        let mut expr = self.parse_primary()?;
        loop {
            if self.check(&TokenKind::LBracket) {
                let tok = self.advance();
                let index = self.parse_expr()?;
                self.expect(&TokenKind::RBracket, "expected ']'")?;
                expr = Expr::Index {
                    target: Box::new(expr),
                    index: Box::new(index),
                    line: tok.line,
                    column: tok.column,
                };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> CadResult<Expr> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Number(n) => {
                self.advance();
                Ok(Expr::Number(n))
            }
            TokenKind::Ident(name) if name == "true" => {
                self.advance();
                Ok(Expr::Bool(true))
            }
            TokenKind::Ident(name) if name == "false" => {
                self.advance();
                Ok(Expr::Bool(false))
            }
            TokenKind::Ident(name) => {
                self.advance();
                if self.check(&TokenKind::LParen) {
                    let args = self.parse_args()?;
                    Ok(Expr::Call {
                        name,
                        args,
                        line: tok.line,
                        column: tok.column,
                    })
                } else {
                    Ok(Expr::Ident {
                        name,
                        special: false,
                        line: tok.line,
                        column: tok.column,
                    })
                }
            }
            TokenKind::Special(name) => {
                self.advance();
                Ok(Expr::Ident {
                    name,
                    special: true,
                    line: tok.line,
                    column: tok.column,
                })
            }
            TokenKind::LParen => {
                self.advance();
                let expr = self.parse_expr()?;
                self.expect(&TokenKind::RParen, "expected ')'")?;
                Ok(expr)
            }
            TokenKind::LBracket => self.parse_vector_or_range(),
            _ => Err(CadError::new("expected expression", tok.line, tok.column)),
        }
    }

    fn parse_vector_or_range(&mut self) -> CadResult<Expr> {
        self.expect(&TokenKind::LBracket, "expected '['")?;
        if self.check(&TokenKind::RBracket) {
            self.advance();
            return Ok(Expr::Vector(Vec::new()));
        }
        let first = self.parse_expr()?;
        if self.check(&TokenKind::Colon) {
            self.advance();
            let second = self.parse_expr()?;
            if self.check(&TokenKind::Colon) {
                self.advance();
                let third = self.parse_expr()?;
                self.expect(&TokenKind::RBracket, "expected ']' after range")?;
                return Ok(Expr::Range {
                    start: Box::new(first),
                    step: Some(Box::new(second)),
                    end: Box::new(third),
                });
            }
            self.expect(&TokenKind::RBracket, "expected ']' after range")?;
            return Ok(Expr::Range {
                start: Box::new(first),
                step: None,
                end: Box::new(second),
            });
        }
        let mut items = vec![first];
        while self.check(&TokenKind::Comma) {
            self.advance();
            if self.check(&TokenKind::RBracket) {
                break;
            }
            items.push(self.parse_expr()?);
        }
        self.expect(&TokenKind::RBracket, "expected ']'")?;
        Ok(Expr::Vector(items))
    }

    fn parse_name(&mut self) -> CadResult<(String, bool, usize, usize)> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Ident(s) => {
                self.advance();
                Ok((s, false, tok.line, tok.column))
            }
            TokenKind::Special(s) => {
                self.advance();
                Ok((s, true, tok.line, tok.column))
            }
            _ => Err(CadError::new("expected name", tok.line, tok.column)),
        }
    }

    fn parse_ident_name(&mut self) -> CadResult<(String, bool, usize, usize)> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Ident(s) => {
                self.advance();
                Ok((s, false, tok.line, tok.column))
            }
            _ => Err(CadError::new("expected identifier", tok.line, tok.column)),
        }
    }

    fn check_ident(&self, name: &str) -> bool {
        matches!(&self.peek().kind, TokenKind::Ident(s) if s == name)
    }

    fn check(&self, kind: &TokenKind) -> bool {
        std::mem::discriminant(&self.peek().kind) == std::mem::discriminant(kind)
            && match (kind, &self.peek().kind) {
                (TokenKind::Ident(a), TokenKind::Ident(b)) => a == b,
                (TokenKind::Special(a), TokenKind::Special(b)) => a == b,
                _ => true,
            }
    }

    fn expect(&mut self, kind: &TokenKind, msg: &str) -> CadResult<Token> {
        if self.check(kind) {
            Ok(self.advance())
        } else {
            let tok = self.peek();
            Err(CadError::new(msg, tok.line, tok.column))
        }
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn peek_n(&self, n: usize) -> &Token {
        let i = (self.pos + n).min(self.tokens.len() - 1);
        &self.tokens[i]
    }

    fn advance(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        tok
    }

    fn is_eof(&self) -> bool {
        matches!(self.peek().kind, TokenKind::Eof)
    }
}
