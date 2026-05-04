use thiserror::Error;

/// Errors that can occur during JSON parsing.
#[derive(Error, Debug, Clone, PartialEq)]
pub enum JsonError {
    #[error("Unexpected character '{0}' at {1}")]
    UnexpectedCharacter(char, Location),

    #[error("Unexpected token '{0}' at {1}")]
    UnexpectedToken(String, Location),

    #[error("Unterminated string at {0}")]
    UnterminatedString(Location),

    #[error("Invalid escape sequence '\\{0}' at {1}")]
    InvalidEscape(String, Location),

    #[error("Invalid hex escape at {0}")]
    InvalidHexEscape(Location),

    #[error("Invalid number at {0}")]
    InvalidNumber(Location),

    #[error("Leading zeros not allowed at {0}")]
    LeadingZero(Location),

    #[error("Unexpected end of input at {0}")]
    UnexpectedEndOfInput(Location),

    #[error("Expected '{expected}' but found '{found}' at {location}")]
    ExpectedToken {
        expected: String,
        found: String,
        location: Location,
    },

    #[error("Maximum nesting depth exceeded at {0}")]
    MaxDepthExceeded(Location),

    #[error("Invalid query path: {0}")]
    InvalidQuery(String),
}

/// Location in source text (line:column, 1-indexed).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Location {
    pub line: usize,
    pub column: usize,
}

impl Location {
    pub fn new(line: usize, column: usize) -> Self {
        Location { line, column }
    }
}

impl std::fmt::Display for Location {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.line, self.column)
    }
}
