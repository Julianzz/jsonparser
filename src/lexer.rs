use crate::error::{JsonError, Location};
use crate::value::Number;

/// Token types for JSON lexing.
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    LeftBrace,
    RightBrace,
    LeftBracket,
    RightBracket,
    Colon,
    Comma,
    String(String),
    Number(Number),
    True,
    False,
    Null,
    Eof,
}

/// A lexer that tokenizes JSON input.
pub struct Lexer<'a> {
    input: &'a str,
    chars: std::str::Chars<'a>,
    current: Option<char>,
    position: usize,
    line: usize,
    column: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        let mut chars = input.chars();
        let current = chars.next();
        Lexer { input, chars, current, position: 0, line: 1, column: 1 }
    }

    pub fn line(&self) -> usize { self.line }
    pub fn column(&self) -> usize { self.column }
    fn loc(&self) -> Location { Location::new(self.line, self.column) }

    fn advance(&mut self) {
        if let Some(ch) = self.current {
            self.position += ch.len_utf8();
            if ch == '\n' { self.line += 1; self.column = 1; }
            else { self.column += 1; }
        }
        self.current = self.chars.next();
    }

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.current {
            // JSON only defines ASCII whitespace: space, tab, newline, carriage return
            if matches!(ch, ' ' | '\t' | '\n' | '\r') { self.advance(); } else { break; }
        }
    }

    fn read_string(&mut self) -> Result<String, JsonError> {
        let mut result = String::new();
        loop {
            match self.current {
                Some('"') => { self.advance(); return Ok(result); }
                Some('\\') => {
                    self.advance();
                    match self.current {
                        Some('"') => { result.push('"'); self.advance(); }
                        Some('\\') => { result.push('\\'); self.advance(); }
                        Some('/') => { result.push('/'); self.advance(); }
                        Some('b') => { result.push('\u{0008}'); self.advance(); }
                        Some('f') => { result.push('\u{000C}'); self.advance(); }
                        Some('n') => { result.push('\n'); self.advance(); }
                        Some('r') => { result.push('\r'); self.advance(); }
                        Some('t') => { result.push('\t'); self.advance(); }
                        Some('u') => {
                            self.advance();
                            let hex = self.read_hex_escape()?;
                            result.push(hex);
                        }
                        other => {
                            return Err(JsonError::InvalidEscape(
                                other.map(|c| c.to_string()).unwrap_or_else(|| "EOF".to_string()),
                                self.loc(),
                            ));
                        }
                    }
                }
                Some(ch) => { result.push(ch); self.advance(); }
                None => return Err(JsonError::UnterminatedString(self.loc())),
            }
        }
    }

    fn read_hex_escape(&mut self) -> Result<char, JsonError> {
        let mut hex = String::with_capacity(4);
        for _ in 0..4 {
            match self.current {
                Some(c) if c.is_ascii_hexdigit() => { hex.push(c); self.advance(); }
                _ => return Err(JsonError::InvalidHexEscape(self.loc())),
            }
        }
        let code = u32::from_str_radix(&hex, 16)
            .map_err(|_| JsonError::InvalidHexEscape(self.loc()))?;
        char::from_u32(code).ok_or(JsonError::InvalidHexEscape(self.loc()))
    }

    fn read_number(&mut self) -> Result<Number, JsonError> {
        let start = self.position;
        if let Some('-') = self.current { self.advance(); }

        // Integer part: detect leading zero
        let leading_zero = self.current == Some('0');
        match self.current {
            Some('0') => { self.advance(); }
            Some(c) if c.is_ascii_digit() => {
                self.advance();
                while let Some(c) = self.current {
                    if c.is_ascii_digit() { self.advance(); } else { break; }
                }
            }
            _ => return Err(JsonError::InvalidNumber(self.loc())),
        }
        // If leading zero and next char is a digit (not . or e/E), it's invalid
        if leading_zero {
            if let Some(c) = self.current {
                if c.is_ascii_digit() {
                    return Err(JsonError::LeadingZero(self.loc()));
                }
            }
        }

        let mut is_float = false;
        if let Some('.') = self.current {
            is_float = true;
            self.advance();
            match self.current {
                Some(c) if c.is_ascii_digit() => {
                    self.advance();
                    while let Some(c) = self.current {
                        if c.is_ascii_digit() { self.advance(); } else { break; }
                    }
                }
                _ => return Err(JsonError::InvalidNumber(self.loc())),
            }
        }
        if let Some('e') | Some('E') = self.current {
            is_float = true;
            self.advance();
            if let Some('+') | Some('-') = self.current { self.advance(); }
            match self.current {
                Some(c) if c.is_ascii_digit() => {
                    self.advance();
                    while let Some(c) = self.current {
                        if c.is_ascii_digit() { self.advance(); } else { break; }
                    }
                }
                _ => return Err(JsonError::InvalidNumber(self.loc())),
            }
        }

        let end = self.position;
        let num_str = &self.input[start..end];
        if is_float {
            let f: f64 = num_str.parse().map_err(|_| JsonError::InvalidNumber(self.loc()))?;
            Ok(Number::Float(f))
        } else {
            let i: i64 = num_str.parse().map_err(|_| {
                // Too large for i64
                JsonError::InvalidNumber(self.loc())
            })?;
            Ok(Number::Integer(i))
        }
    }

    /// Get the next token.
    pub fn next_token(&mut self) -> Result<Token, JsonError> {
        self.skip_whitespace();
        match self.current {
            None => Ok(Token::Eof),
            Some('{') => { self.advance(); Ok(Token::LeftBrace) }
            Some('}') => { self.advance(); Ok(Token::RightBrace) }
            Some('[') => { self.advance(); Ok(Token::LeftBracket) }
            Some(']') => { self.advance(); Ok(Token::RightBracket) }
            Some(':') => { self.advance(); Ok(Token::Colon) }
            Some(',') => { self.advance(); Ok(Token::Comma) }
            Some('"') => { self.advance(); let s = self.read_string()?; Ok(Token::String(s)) }
            Some(c) if c == '-' || c.is_ascii_digit() => {
                let n = self.read_number()?;
                Ok(Token::Number(n))
            }
            Some(c) if c.is_alphabetic() => {
                let start = self.position;
                let start_loc = self.loc();
                while let Some(c) = self.current {
                    if c.is_alphabetic() { self.advance(); } else { break; }
                }
                let end = self.position;
                let word = &self.input[start..end];
                match word {
                    "true" => Ok(Token::True),
                    "false" => Ok(Token::False),
                    "null" => Ok(Token::Null),
                    _ => Err(JsonError::UnexpectedToken(word.to_string(), start_loc)),
                }
            }
            Some(c) => Err(JsonError::UnexpectedCharacter(c, self.loc())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(input: &str) -> Result<Vec<Token>, JsonError> {
        let mut lexer = Lexer::new(input);
        let mut result = Vec::new();
        loop {
            let tok = lexer.next_token()?;
            if tok == Token::Eof { break; }
            result.push(tok);
        }
        Ok(result)
    }

    #[test] fn test_empty_object() { assert_eq!(tokens("{}").unwrap(), vec![Token::LeftBrace, Token::RightBrace]); }
    #[test] fn test_empty_array() { assert_eq!(tokens("[]").unwrap(), vec![Token::LeftBracket, Token::RightBracket]); }
    #[test] fn test_string() { assert_eq!(tokens("\"hello\"").unwrap(), vec![Token::String("hello".to_string())]); }
    #[test] fn test_number_integer() { assert_eq!(tokens("42").unwrap(), vec![Token::Number(Number::Integer(42))]); }
    #[test] fn test_number_float() { assert_eq!(tokens("3.14").unwrap(), vec![Token::Number(Number::Float(3.14))]); }
    #[test] fn test_number_negative() { assert_eq!(tokens("-10").unwrap(), vec![Token::Number(Number::Integer(-10))]); }
    #[test] fn test_number_exponent() {
        assert_eq!(tokens("1e10").unwrap(), vec![Token::Number(Number::Float(1e10))]);
        assert_eq!(tokens("1.5E-3").unwrap(), vec![Token::Number(Number::Float(1.5E-3))]);
    }
    #[test] fn test_number_leading_zero() {
        assert!(tokens("01").is_err());
        assert!(tokens("0123").is_err());
        assert!(tokens("0").is_ok()); // single zero is fine
        assert!(tokens("0.5").is_ok()); // 0 with fractional is fine
    }
    #[test] fn test_keywords() {
        assert_eq!(tokens("true").unwrap(), vec![Token::True]);
        assert_eq!(tokens("false").unwrap(), vec![Token::False]);
        assert_eq!(tokens("null").unwrap(), vec![Token::Null]);
    }
    #[test] fn test_punctuation() {
        assert_eq!(tokens("{:,}").unwrap(), vec![Token::LeftBrace, Token::Colon, Token::Comma, Token::RightBrace]);
    }
    #[test] fn test_complex() {
        let input = r#"{"name": "test", "value": 123, "flag": true}"#;
        let toks = tokens(input).unwrap();
        assert_eq!(toks.len(), 13);
        assert_eq!(toks[0], Token::LeftBrace);
        assert_eq!(toks[4], Token::Comma);
    }
    #[test] fn test_string_escape() {
        assert_eq!(tokens(r#""hello\nworld""#).unwrap(), vec![Token::String("hello\nworld".to_string())]);
    }
    #[test] fn test_invalid_escape() { assert!(tokens(r#""hello\x""#).is_err()); }
    #[test] fn test_unterminated_string() { assert!(tokens("\"hello").is_err()); }
}
