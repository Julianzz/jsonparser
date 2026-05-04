use crate::error::{JsonError, Location};
use crate::lexer::{Lexer, Token};
use crate::value::Value;
use std::collections::HashMap;

const MAX_DEPTH: usize = 256;

/// A recursive descent parser for JSON.
pub struct Parser<'a> {
    lexer: Lexer<'a>,
    current: Token,
    depth: usize,
}

impl<'a> Parser<'a> {
    pub fn new(input: &'a str) -> Result<Self, JsonError> {
        let mut lexer = Lexer::new(input);
        let current = lexer.next_token()?;
        Ok(Parser { lexer, current, depth: 0 })
    }

    fn advance(&mut self) -> Result<(), JsonError> {
        self.current = self.lexer.next_token()?;
        Ok(())
    }

    /// Get current location from lexer.
    fn loc(&self) -> Location {
        Location::new(self.lexer.line(), self.lexer.column())
    }

    fn expect(&mut self, expected: Token) -> Result<(), JsonError> {
        if std::mem::discriminant(&self.current) == std::mem::discriminant(&expected) {
            self.advance()?;
            Ok(())
        } else {
            Err(JsonError::ExpectedToken {
                expected: format!("{:?}", expected),
                found: format!("{:?}", self.current),
                location: self.loc(),
            })
        }
    }

    pub fn parse(&mut self) -> Result<Value, JsonError> {
        let value = self.parse_value()?;
        if self.current != Token::Eof {
            return Err(JsonError::UnexpectedToken(
                format!("{:?}", self.current),
                self.loc(),
            ));
        }
        Ok(value)
    }

    fn parse_value(&mut self) -> Result<Value, JsonError> {
        // Match by reference to avoid Token::clone on hot path
        match &self.current {
            Token::Null => { self.advance()?; Ok(Value::Null) }
            Token::True => { self.advance()?; Ok(Value::Bool(true)) }
            Token::False => { self.advance()?; Ok(Value::Bool(false)) }
            Token::Number(n) => { let val = *n; self.advance()?; Ok(Value::Number(val)) }
            Token::String(s) => { let val = s.clone(); self.advance()?; Ok(Value::String(val)) }
            Token::LeftBracket => self.parse_array(),
            Token::LeftBrace => self.parse_object(),
            _ => Err(JsonError::UnexpectedToken(format!("{:?}", self.current), self.loc())),
        }
    }

    fn parse_array(&mut self) -> Result<Value, JsonError> {
        self.expect(Token::LeftBracket)?;
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(JsonError::MaxDepthExceeded(self.loc()));
        }
        let mut values = Vec::new();
        if self.current != Token::RightBracket {
            loop {
                values.push(self.parse_value()?);
                if self.current == Token::Comma { self.advance()?; } else { break; }
            }
        }
        self.expect(Token::RightBracket)?;
        self.depth -= 1;
        Ok(Value::Array(values))
    }

    fn parse_object(&mut self) -> Result<Value, JsonError> {
        self.expect(Token::LeftBrace)?;
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(JsonError::MaxDepthExceeded(self.loc()));
        }
        let mut map = HashMap::new();
        if self.current != Token::RightBrace {
            loop {
                let key = match &self.current {
                    Token::String(s) => { let k = s.clone(); self.advance()?; k }
                    _ => return Err(JsonError::ExpectedToken {
                        expected: "String".to_string(),
                        found: format!("{:?}", self.current),
                        location: self.loc(),
                    }),
                };
                self.expect(Token::Colon)?;
                let value = self.parse_value()?;
                map.insert(key, value);
                if self.current == Token::Comma { self.advance()?; } else { break; }
            }
        }
        self.expect(Token::RightBrace)?;
        self.depth -= 1;
        Ok(Value::Object(map))
    }
}

pub fn parse(input: &str) -> Result<Value, JsonError> {
    let mut parser = Parser::new(input)?;
    parser.parse()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Number;

    #[test] fn test_parse_null() { assert_eq!(parse("null").unwrap(), Value::Null); }
    #[test] fn test_parse_bool() {
        assert_eq!(parse("true").unwrap(), Value::Bool(true));
        assert_eq!(parse("false").unwrap(), Value::Bool(false));
    }
    #[test] fn test_parse_number() {
        assert_eq!(parse("42").unwrap(), Value::Number(42.into()));
        assert_eq!(parse("-3.14").unwrap(), Value::Number(Number::Float(-3.14)));
        assert_eq!(parse("1e5").unwrap(), Value::Number(Number::Float(1e5)));
    }
    #[test] fn test_parse_string() { assert_eq!(parse("\"hello\"").unwrap(), Value::String("hello".to_string())); }
    #[test] fn test_parse_empty_array() { assert_eq!(parse("[]").unwrap(), Value::Array(vec![])); }
    #[test] fn test_parse_array() {
        assert_eq!(parse("[1, 2, 3]").unwrap(), Value::Array(vec![
            Value::Number(1.into()), Value::Number(2.into()), Value::Number(3.into()),
        ]));
    }
    #[test] fn test_parse_nested_array() {
        assert_eq!(parse("[[1, 2], [3, 4]]").unwrap(), Value::Array(vec![
            Value::Array(vec![Value::Number(1.into()), Value::Number(2.into())]),
            Value::Array(vec![Value::Number(3.into()), Value::Number(4.into())]),
        ]));
    }
    #[test] fn test_parse_empty_object() { assert_eq!(parse("{}").unwrap(), Value::Object(HashMap::new())); }
    #[test] fn test_parse_object() {
        let mut expected = HashMap::new();
        expected.insert("name".to_string(), Value::String("Alice".to_string()));
        expected.insert("age".to_string(), Value::Number(30.into()));
        assert_eq!(parse(r#"{"name": "Alice", "age": 30}"#).unwrap(), Value::Object(expected));
    }
    #[test] fn test_parse_nested_object() {
        let result = parse(r#"{"user": {"name": "Bob", "active": true}}"#).unwrap();
        assert_eq!(result.get("user").unwrap().get("name").unwrap(), &Value::String("Bob".to_string()));
    }
    #[test] fn test_parse_complex() {
        let input = r#"{"name":"Product","price":19.99,"tags":["elec","sale"],"available":true,"rating":null}"#;
        let value = parse(input).unwrap();
        assert_eq!(value.get("name").unwrap().as_str(), Some("Product"));
        assert_eq!(value.get("price").unwrap().as_f64(), Some(19.99));
        assert!(value.get("rating").unwrap().is_null());
    }
    #[test] fn test_parse_error_unexpected_token() { assert!(parse("{\"a\": }").is_err()); }
    #[test] fn test_parse_error_missing_comma() { assert!(parse("[1 2]").is_err()); }
    #[test] fn test_parse_error_trailing_comma() { assert!(parse("[1, 2,]").is_err()); }
    #[test] fn test_parse_error_unterminated_array() { assert!(parse("[1, 2").is_err()); }
    #[test] fn test_parse_error_unterminated_object() { assert!(parse("{\"a\": 1").is_err()); }
    #[test] fn test_parse_unicode_string() {
        assert_eq!(parse("\"hello \\u4e16\\u754c\"").unwrap(), Value::String("hello 世界".to_string()));
    }
    #[test] fn test_parse_special_chars_in_string() {
        assert_eq!(parse("\"hello\\nworld\"").unwrap(), Value::String("hello\nworld".to_string()));
        assert_eq!(parse("\"tab\\there\"").unwrap(), Value::String("tab\there".to_string()));
    }
    #[test] fn test_parse_large_number_precision() {
        let v = parse("9007199254740992").unwrap();
        assert_eq!(v, Value::Number(Number::Integer(9007199254740992)));
    }
    #[test] fn test_parse_leading_zero_error() {
        assert!(parse("01").is_err());
        assert!(parse("[01]").is_err());
    }
    #[test] fn test_parse_depth_limit() {
        // Build 300 nested arrays: require enough depth but not more than the limit
        let ok_input = "[".repeat(128) + "1" + &"]".repeat(128);
        assert!(parse(&ok_input).is_ok());
        let deep_input = "[".repeat(300) + "1" + &"]".repeat(300);
        assert!(parse(&deep_input).is_err());
    }
    #[test] fn test_parse_depth_limit_objects() {
        // Nested objects also respect depth limit
        let prefix: String = std::iter::repeat(r#"{"a":"#).take(128).collect();
        let suffix: String = std::iter::repeat("}").take(128).collect();
        let ok_input = format!("{}1{}", prefix, suffix);
        assert!(parse(&ok_input).is_ok());
    }
    #[test] fn test_parse_nested_object_in_array_depth() {
        // Object inside deeply nested array: depth checking works transitively
        let input = "[".repeat(128) + r#"{"k":1}"# + &"]".repeat(128);
        assert!(parse(&input).is_ok());
    }
    #[test] fn test_parse_empty_array_with_whitespace() {
        assert!(parse("[ ]").is_ok());
        assert!(parse("[  ]").is_ok());
        assert_eq!(parse("[ ]").unwrap(), Value::Array(vec![]));
    }
    #[test] fn test_parse_error_lone_minus() {
        assert!(parse("-").is_err());
        assert!(parse("[-]").is_err());
    }
    #[test] fn test_parse_error_unexpected_eof() {
        // Truncated input that triggers unexpected token at EOF
        assert!(parse(r#"{"a":1"#).is_err());
    }
    #[test] fn test_parse_deeply_nested() {
        let input = r#"{"a":{"b":{"c":{"d":1}}}}"#;
        let result = parse(input).unwrap();
        assert_eq!(result.get("a").unwrap().get("b").unwrap().get("c").unwrap().get("d").unwrap(),
            &Value::Number(1.into()));
    }
}
