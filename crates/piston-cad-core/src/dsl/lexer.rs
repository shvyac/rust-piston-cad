use crate::error::{CadError, CadResult};

#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    Number(f64),
    Ident(String),
    Special(String),
    String(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    Eq,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Not,
    Question,
    Colon,
    Comma,
    Semi,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Dot,
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub column: usize,
}

pub fn lex(source: &str) -> CadResult<Vec<Token>> {
    let chars: Vec<char> = source.chars().collect();
    let mut i = 0;
    let mut line = 1;
    let mut col = 1;
    let mut tokens = Vec::new();

    let bump = |i: &mut usize, line: &mut usize, col: &mut usize, chars: &[char]| {
        if *i < chars.len() {
            if chars[*i] == '\n' {
                *line += 1;
                *col = 1;
            } else {
                *col += 1;
            }
            *i += 1;
        }
    };

    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            bump(&mut i, &mut line, &mut col, &chars);
            continue;
        }
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            while i < chars.len() && chars[i] != '\n' {
                bump(&mut i, &mut line, &mut col, &chars);
            }
            continue;
        }
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            let start_line = line;
            let start_col = col;
            bump(&mut i, &mut line, &mut col, &chars);
            bump(&mut i, &mut line, &mut col, &chars);
            let mut closed = false;
            while i < chars.len() {
                if chars[i] == '*' && i + 1 < chars.len() && chars[i + 1] == '/' {
                    bump(&mut i, &mut line, &mut col, &chars);
                    bump(&mut i, &mut line, &mut col, &chars);
                    closed = true;
                    break;
                }
                bump(&mut i, &mut line, &mut col, &chars);
            }
            if !closed {
                return Err(CadError::new("unterminated block comment", start_line, start_col));
            }
            continue;
        }

        let start_line = line;
        let start_col = col;

        if c.is_ascii_digit() || (c == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit()) {
            let mut s = String::new();
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                s.push(chars[i]);
                bump(&mut i, &mut line, &mut col, &chars);
            }
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                s.push(chars[i]);
                bump(&mut i, &mut line, &mut col, &chars);
                if i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
                    s.push(chars[i]);
                    bump(&mut i, &mut line, &mut col, &chars);
                }
                while i < chars.len() && chars[i].is_ascii_digit() {
                    s.push(chars[i]);
                    bump(&mut i, &mut line, &mut col, &chars);
                }
            }
            let n: f64 = s.parse().map_err(|_| {
                CadError::new(format!("invalid number '{s}'"), start_line, start_col)
            })?;
            tokens.push(Token {
                kind: TokenKind::Number(n),
                line: start_line,
                column: start_col,
            });
            continue;
        }

        if c == '$' {
            bump(&mut i, &mut line, &mut col, &chars);
            let mut s = String::new();
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                s.push(chars[i]);
                bump(&mut i, &mut line, &mut col, &chars);
            }
            if s.is_empty() {
                return Err(CadError::new("expected special variable name", start_line, start_col));
            }
            tokens.push(Token {
                kind: TokenKind::Special(s),
                line: start_line,
                column: start_col,
            });
            continue;
        }

        if c.is_ascii_alphabetic() || c == '_' {
            let mut s = String::new();
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                s.push(chars[i]);
                bump(&mut i, &mut line, &mut col, &chars);
            }
            tokens.push(Token {
                kind: TokenKind::Ident(s),
                line: start_line,
                column: start_col,
            });
            continue;
        }

        if c == '"' {
            bump(&mut i, &mut line, &mut col, &chars);
            let mut s = String::new();
            let mut closed = false;
            while i < chars.len() {
                if chars[i] == '"' {
                    bump(&mut i, &mut line, &mut col, &chars);
                    closed = true;
                    break;
                }
                if chars[i] == '\n' {
                    break;
                }
                s.push(chars[i]);
                bump(&mut i, &mut line, &mut col, &chars);
            }
            if !closed {
                return Err(CadError::new("unterminated string", start_line, start_col));
            }
            tokens.push(Token {
                kind: TokenKind::String(s),
                line: start_line,
                column: start_col,
            });
            continue;
        }

        let two = if i + 1 < chars.len() {
            Some((c, chars[i + 1]))
        } else {
            None
        };
        let kind = match two {
            Some(('=', '=')) => {
                bump(&mut i, &mut line, &mut col, &chars);
                bump(&mut i, &mut line, &mut col, &chars);
                TokenKind::EqEq
            }
            Some(('!', '=')) => {
                bump(&mut i, &mut line, &mut col, &chars);
                bump(&mut i, &mut line, &mut col, &chars);
                TokenKind::NotEq
            }
            Some(('<', '=')) => {
                bump(&mut i, &mut line, &mut col, &chars);
                bump(&mut i, &mut line, &mut col, &chars);
                TokenKind::Le
            }
            Some(('>', '=')) => {
                bump(&mut i, &mut line, &mut col, &chars);
                bump(&mut i, &mut line, &mut col, &chars);
                TokenKind::Ge
            }
            Some(('&', '&')) => {
                bump(&mut i, &mut line, &mut col, &chars);
                bump(&mut i, &mut line, &mut col, &chars);
                TokenKind::And
            }
            Some(('|', '|')) => {
                bump(&mut i, &mut line, &mut col, &chars);
                bump(&mut i, &mut line, &mut col, &chars);
                TokenKind::Or
            }
            _ => {
                bump(&mut i, &mut line, &mut col, &chars);
                match c {
                    '+' => TokenKind::Plus,
                    '-' => TokenKind::Minus,
                    '*' => TokenKind::Star,
                    '/' => TokenKind::Slash,
                    '%' => TokenKind::Percent,
                    '^' => TokenKind::Caret,
                    '=' => TokenKind::Eq,
                    '<' => TokenKind::Lt,
                    '>' => TokenKind::Gt,
                    '!' => TokenKind::Not,
                    '?' => TokenKind::Question,
                    ':' => TokenKind::Colon,
                    ',' => TokenKind::Comma,
                    ';' => TokenKind::Semi,
                    '(' => TokenKind::LParen,
                    ')' => TokenKind::RParen,
                    '{' => TokenKind::LBrace,
                    '}' => TokenKind::RBrace,
                    '[' => TokenKind::LBracket,
                    ']' => TokenKind::RBracket,
                    '.' => TokenKind::Dot,
                    _ => {
                        return Err(CadError::new(
                            format!("unexpected character '{c}'"),
                            start_line,
                            start_col,
                        ))
                    }
                }
            }
        };
        tokens.push(Token {
            kind,
            line: start_line,
            column: start_col,
        });
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        line,
        column: col,
    });
    Ok(tokens)
}
