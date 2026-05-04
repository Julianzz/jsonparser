use thiserror::Error;

/// Errors that can occur during JSON parsing.
#[derive(Error, Debug, Clone, PartialEq)]
pub enum JsonError {
    #[error("Unexpected character '{0}' at position {1}")]
    UnexpectedCharacter(char, usize),

    #[error("Unexpected token '{0}' at position {1}")]
    UnexpectedToken(String, usize),

    #[error("Unterminated string at position {0}")]
    UnterminatedString(usize),

    #[error("Invalid escape sequence '\\{0}' at position {1}")]
    InvalidEscape(String, usize),

    #[error("Invalid hex escape at position {0}")]
    InvalidHexEscape(usize),

    #[error("Invalid number at position {0}")]
    InvalidNumber(usize),

    #[error("Unexpected end of input at position {0}")]
    UnexpectedEndOfInput(usize),

    #[error("Expected '{expected}' but found '{found}' at position {position}")]
    ExpectedToken { expected: String, found: String, position: usize },

    #[error("Invalid query path: {0}")]
    InvalidQuery(String),
}
