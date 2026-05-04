use crate::error::{JsonError, Location};
use crate::value::{Number, Value};
use std::collections::HashMap;

/// A JSON5 lexer — extends standard JSON with comments, unquoted keys, single-quoted strings,
/// hex numbers, leading/trailing decimal points, explicit + sign, Infinity/NaN.
pub struct Json5Lexer<'a> {
    input: &'a str,
    chars: std::str::Chars<'a>,
    current: Option<char>,
    position: usize,
    line: usize,
    column: usize,
}

impl<'a> Json5Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        let mut chars = input.chars();
        let current = chars.next();
        Self { input, chars, current, position: 0, line: 1, column: 1 }
    }
    fn loc(&self) -> Location { Location::new(self.line, self.column) }
    fn advance(&mut self) {
        if let Some(ch) = self.current {
            self.position += ch.len_utf8();
            if ch == '\n' { self.line += 1; self.column = 1; }
            else { self.column += 1; }
        }
        self.current = self.chars.next();
    }
    fn skip_whitespace_and_comments(&mut self) -> Result<(), JsonError> {
        loop {
            match self.current {
                Some(ch) if ch.is_whitespace() => { self.advance(); }
                Some('/') => {
                    self.advance();
                    match self.current {
                        Some('/') => { while self.current.is_some() && self.current != Some('\n') { self.advance(); } }
                        Some('*') => {
                            self.advance();
                            loop {
                                match self.current {
                                    None => return Err(JsonError::UnexpectedCharacter('/', self.loc())),
                                    Some('*') => { self.advance(); if self.current == Some('/') { self.advance(); break; } }
                                    _ => { self.advance(); }
                                }
                            }
                        }
                        _ => { return Err(JsonError::UnexpectedCharacter('/', self.loc())); }
                    }
                }
                _ => break,
            }
        }
        Ok(())
    }

    fn read_string(&mut self, delim: char) -> Result<String, JsonError> {
        let mut result = String::new();
        loop {
            match self.current {
                Some(ch) if ch == delim => { self.advance(); return Ok(result); }
                Some('\\') => {
                    self.advance();
                    match self.current {
                        Some(c) if c == delim => { result.push(c); self.advance(); }
                        Some('\\') => { result.push('\\'); self.advance(); }
                        Some('b') => { result.push('\u{0008}'); self.advance(); }
                        Some('f') => { result.push('\u{000C}'); self.advance(); }
                        Some('n') => { result.push('\n'); self.advance(); }
                        Some('r') => { result.push('\r'); self.advance(); }
                        Some('t') => { result.push('\t'); self.advance(); }
                        Some('u') => {
                            self.advance();
                            result.push(self.read_hex_escape()?);
                        }
                        Some('x') => {
                            self.advance();
                            result.push(self.read_hex_byte()?);
                        }
                        Some('0') => { result.push('\0'); self.advance(); }
                        Some('v') => { result.push('\u{000B}'); self.advance(); }
                        Some(c) => { result.push(c); self.advance(); }
                        None => return Err(JsonError::UnterminatedString(self.loc())),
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
        let code = u32::from_str_radix(&hex, 16).map_err(|_| JsonError::InvalidHexEscape(self.loc()))?;
        char::from_u32(code).ok_or(JsonError::InvalidHexEscape(self.loc()))
    }

    fn read_hex_byte(&mut self) -> Result<char, JsonError> {
        let mut hex = String::with_capacity(2);
        for _ in 0..2 {
            match self.current {
                Some(c) if c.is_ascii_hexdigit() => { hex.push(c); self.advance(); }
                _ => return Err(JsonError::InvalidHexEscape(self.loc())),
            }
        }
        let code = u8::from_str_radix(&hex, 16).map_err(|_| JsonError::InvalidHexEscape(self.loc()))?;
        Ok(code as char)
    }

    fn read_number(&mut self) -> Result<Token, JsonError> {
        let start = self.position;
        let sign_was_plus = self.current == Some('+');
        if sign_was_plus || self.current == Some('-') { self.advance(); }

        // Handle hex: 0x or 0X
        if self.current == Some('0') && matches!(self.peek(), Some('x') | Some('X')) {
            self.advance(); self.advance();
            let mut hex = String::new();
            while let Some(c) = self.current {
                if c.is_ascii_hexdigit() { hex.push(c); self.advance(); } else { break; }
            }
            let val = u64::from_str_radix(&hex, 16).map_err(|_| JsonError::InvalidNumber(self.loc()))?;
            return Ok(Token::Number(Number::Integer(val as i64)));
        }

        // Handle Infinity / NaN
        if matches!(self.current, Some(c) if c.is_alphabetic()) {
            let ident_start = self.position;
            while let Some(c) = self.current {
                if c.is_alphanumeric() { self.advance(); } else { break; }
            }
            let ident = &self.input[ident_start..self.position];
            let negative = !sign_was_plus && self.input.as_bytes().get(start) == Some(&b'-');
            match ident {
                "Infinity" => {
                    let val = if negative { f64::NEG_INFINITY } else { f64::INFINITY };
                    return Ok(Token::Number(Number::Float(val)));
                }
                "NaN" => {
                    if negative { return Err(JsonError::InvalidNumber(self.loc())); }
                    return Ok(Token::Number(Number::Float(f64::NAN)));
                }
                _ => return Err(JsonError::InvalidNumber(self.loc())),
            }
        }

        let mut is_float = false;

        // Leading decimal point: .5
        if self.current == Some('.') {
            is_float = true; self.advance();
            match self.current {
                Some(c) if c.is_ascii_digit() => {
                    while let Some(c) = self.current {
                        if c.is_ascii_digit() { self.advance(); } else { break; }
                    }
                }
                _ => return Err(JsonError::InvalidNumber(self.loc())),
            }
        } else {
            // Integer part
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
            // Fractional part
            if self.current == Some('.') {
                is_float = true; self.advance();
                while let Some(c) = self.current {
                    if c.is_ascii_digit() { self.advance(); } else { break; }
                }
            }
        }

        // Exponent part
        if self.current == Some('e') || self.current == Some('E') {
            is_float = true; self.advance();
            if self.current == Some('+') || self.current == Some('-') { self.advance(); }
            match self.current {
                Some(c) if c.is_ascii_digit() => {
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
            Ok(Token::Number(Number::Float(f)))
        } else {
            let i: i64 = num_str.parse().map_err(|_| JsonError::InvalidNumber(self.loc()))?;
            Ok(Token::Number(Number::Integer(i)))
        }
    }

    fn peek(&self) -> Option<char> {
        let mut chars = self.chars.clone();
        chars.next()
    }

    pub fn next_token(&mut self) -> Result<Token, JsonError> {
        self.skip_whitespace_and_comments()?;
        match self.current {
            None => Ok(Token::Eof),
            Some('{') => { self.advance(); Ok(Token::LeftBrace) }
            Some('}') => { self.advance(); Ok(Token::RightBrace) }
            Some('[') => { self.advance(); Ok(Token::LeftBracket) }
            Some(']') => { self.advance(); Ok(Token::RightBracket) }
            Some(':') => { self.advance(); Ok(Token::Colon) }
            Some(',') => { self.advance(); Ok(Token::Comma) }
            Some('"') => { self.advance(); let s = self.read_string('"')?; Ok(Token::String(s)) }
            Some('\'') => { self.advance(); let s = self.read_string('\'')?; Ok(Token::String(s)) }
            Some(c) if c == '.' || c.is_ascii_digit() || c == '+' || c == '-' => self.read_number(),
            Some(c) if c == '$' || c == '_' || c.is_alphabetic() => {
                let start = self.position;
                while let Some(c) = self.current {
                    if c.is_alphanumeric() || c == '_' || c == '$' { self.advance(); } else { break; }
                }
                let word = &self.input[start..self.position];
                match word {
                    "true" => Ok(Token::True),
                    "false" => Ok(Token::False),
                    "null" => Ok(Token::Null),
                    "Infinity" => Ok(Token::Number(Number::Float(f64::INFINITY))),
                    "NaN" => Ok(Token::Number(Number::Float(f64::NAN))),
                    _ => Ok(Token::String(word.to_string())), // Unquoted key
                }
            }
            Some(c) => Err(JsonError::UnexpectedCharacter(c, self.loc())),
        }
    }
}

/// Token types — same as standard lexer but we use this struct directly.
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    LeftBrace, RightBrace, LeftBracket, RightBracket,
    Colon, Comma, String(String), Number(Number),
    True, False, Null, Eof,
}

/// A JSON5 parser — uses Json5Lexer, allows trailing commas and unquoted keys.
pub struct Json5Parser<'a> {
    lexer: Json5Lexer<'a>,
    current: Token,
}

impl<'a> Json5Parser<'a> {
    pub fn new(input: &'a str) -> Result<Self, JsonError> {
        let mut lexer = Json5Lexer::new(input);
        let current = lexer.next_token()?;
        Ok(Self { lexer, current })
    }

    fn advance(&mut self) -> Result<(), JsonError> { self.current = self.lexer.next_token()?; Ok(()) }

    fn expect(&mut self, expected: Token) -> Result<(), JsonError> {
        if std::mem::discriminant(&self.current) == std::mem::discriminant(&expected) {
            self.advance()?; Ok(())
        } else {
            Err(JsonError::ExpectedToken {
                expected: format!("{:?}", expected), found: format!("{:?}", self.current),
                location: Location::new(self.lexer.line, self.lexer.column),
            })
        }
    }

    pub fn parse(&mut self) -> Result<Value, JsonError> {
        let value = self.parse_value()?;
        if self.current != Token::Eof {
            return Err(JsonError::UnexpectedToken(format!("{:?}", self.current),
                Location::new(self.lexer.line, self.lexer.column)));
        }
        Ok(value)
    }

    fn parse_value(&mut self) -> Result<Value, JsonError> {
        match &self.current.clone() {
            Token::Null => { self.advance()?; Ok(Value::Null) }
            Token::True => { self.advance()?; Ok(Value::Bool(true)) }
            Token::False => { self.advance()?; Ok(Value::Bool(false)) }
            Token::Number(n) => { let v = *n; self.advance()?; Ok(Value::Number(v)) }
            Token::String(s) => { let v = s.clone(); self.advance()?; Ok(Value::String(v)) }
            Token::LeftBracket => self.parse_array(),
            Token::LeftBrace => self.parse_object(),
            _ => Err(JsonError::UnexpectedToken(format!("{:?}", self.current),
                Location::new(self.lexer.line, self.lexer.column))),
        }
    }

    fn parse_array(&mut self) -> Result<Value, JsonError> {
        self.expect(Token::LeftBracket)?;
        let mut values = Vec::new();
        if self.current != Token::RightBracket {
            loop {
                values.push(self.parse_value()?);
                if self.current == Token::Comma {
                    self.advance()?;
                    // Trailing comma: next token is ]
                    if self.current == Token::RightBracket { break; }
                } else { break; }
            }
        }
        self.expect(Token::RightBracket)?;
        Ok(Value::Array(values))
    }

    fn parse_object(&mut self) -> Result<Value, JsonError> {
        self.expect(Token::LeftBrace)?;
        let mut map = HashMap::new();
        if self.current != Token::RightBrace {
            loop {
                let key = match &self.current {
                    Token::String(s) => { let k = s.clone(); self.advance()?; k }
                    _ => return Err(JsonError::ExpectedToken {
                        expected: "String".to_string(), found: format!("{:?}", self.current),
                        location: Location::new(self.lexer.line, self.lexer.column),
                    }),
                };
                self.expect(Token::Colon)?;
                let value = self.parse_value()?;
                map.insert(key, value);
                if self.current == Token::Comma {
                    self.advance()?;
                    if self.current == Token::RightBrace { break; }
                } else { break; }
            }
        }
        self.expect(Token::RightBrace)?;
        Ok(Value::Object(map))
    }
}

pub fn parse_json5(input: &str) -> Result<Value, JsonError> {
    let mut parser = Json5Parser::new(input)?;
    parser.parse()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vf(f: f64) -> Value { Value::Number(Number::Float(f)) }
    fn vi(i: i64) -> Value { Value::Number(Number::Integer(i)) }
    fn vs(s: &str) -> Value { Value::String(s.to_string()) }

    #[test] fn test_single_line_comment() {
        let input = "// comment\n42";
        assert_eq!(parse_json5(input).unwrap(), vi(42));
    }
    #[test] fn test_block_comment() {
        assert_eq!(parse_json5("/* hi */42").unwrap(), vi(42));
        assert_eq!(parse_json5("42/*hi*/").unwrap(), vi(42));
    }
    #[test] fn test_trailing_comma_array() {
        let v = parse_json5("[1,2,]").unwrap();
        assert_eq!(v.as_array().unwrap().len(), 2);
    }
    #[test] fn test_trailing_comma_object() {
        let v = parse_json5(r#"{"a":1,"b":2,}"#).unwrap();
        assert_eq!(v.as_object().unwrap().len(), 2);
    }
    #[test] fn test_unquoted_keys() {
        let v = parse_json5("{a:1, b:2, c_d:3, $special:4, _priv:5}").unwrap();
        assert_eq!(v.get("a").unwrap(), &vi(1));
        assert_eq!(v.get("$special").unwrap(), &vi(4));
    }
    #[test] fn test_single_quoted_string() {
        assert_eq!(parse_json5("'hello'").unwrap(), vs("hello"));
        assert_eq!(parse_json5("'hello\\'world'").unwrap(), vs("hello'world"));
    }
    #[test] fn test_hex_number() {
        assert_eq!(parse_json5("0xFF").unwrap(), vi(255));
        assert_eq!(parse_json5("0x1A").unwrap(), vi(26));
    }
    #[test] fn test_explicit_plus() {
        assert_eq!(parse_json5("+42").unwrap(), vi(42));
    }
    #[test] fn test_decimal_point_variants() {
        assert_eq!(parse_json5(".5").unwrap(), vf(0.5));
        assert_eq!(parse_json5("5.").unwrap(), vf(5.0));
    }
    #[test] fn test_infinity_nan() {
        let v = parse_json5("Infinity").unwrap();
        assert!(v.as_f64().unwrap().is_infinite() && v.as_f64().unwrap() > 0.0);
        assert!(parse_json5("-Infinity").unwrap().as_f64().unwrap().is_infinite());
    }
    #[test] fn test_mixed() {
        let input = r#"{
  // user profile
  name: "Alice",
  age: 30,
  tags: ['rust', 'json5',],
  meta: { $id: 'x-1', },  // trailing
}"#;
        let v = parse_json5(input).unwrap();
        assert_eq!(v.get("name").unwrap(), &vs("Alice"));
        assert_eq!(v.get("age").unwrap(), &vi(30));
        assert_eq!(v.get("meta").unwrap().get("$id").unwrap(), &vs("x-1"));
    }
    #[test] fn test_hex_escape_in_string() {
        assert_eq!(parse_json5(r#""\x41\x42""#).unwrap(), vs("AB"));
    }
    #[test] fn test_empty_object_trailing() {
        let v = parse_json5("{}").unwrap();
        assert!(v.is_object());
        assert_eq!(v.as_object().unwrap().len(), 0);
    }
}
