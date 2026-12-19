use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CadError {
    pub message: String,
    pub line: usize,
    pub column: usize,
}

impl CadError {
    pub fn new(message: impl Into<String>, line: usize, column: usize) -> Self {
        Self {
            message: message.into(),
            line,
            column,
        }
    }

    pub fn at(message: impl Into<String>) -> Self {
        Self::new(message, 1, 1)
    }
}

impl fmt::Display for CadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.line, self.column, self.message)
    }
}

impl std::error::Error for CadError {}

pub type CadResult<T> = Result<T, CadError>;
