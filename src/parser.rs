use crate::error::JsonError;
use crate::lexer::{Lexer, Token};
use crate::value::Value;
use std::collections::HashMap;

/// A recursive descent parser for JSON.
pub struct Parser<'a> {
    lexer: Lexer<'a>,
    current: Token,
    position: usize,
}

impl<'a> Parser<'a> {
    pub fn new(input: &'a str) -> Result<Self, JsonError> {
        let mut lexer = Lexer::new(input);
        let current = lexer.next_token()?;
        Ok(Parser {
            lexer,
            current,
            position: 0,
        })
    }

    /// Advance to the next token.
    fn advance(&mut self) -> Result<(), JsonError> {
        self.current = self.lexer.next_token()?;
        Ok(())
    }

    /// Expect the current token to be of a specific type.
    fn expect(&mut self, expected: Token) -> Result<(), JsonError> {
        if std::mem::discriminant(&self.current) == std::mem::discriminant(&expected) {
            self.advance()?;
            Ok(())
        } else {
            Err(JsonError::ExpectedToken {
                expected: format!("{:?}", expected),
                found: format!("{:?}", self.current),
                position: self.position,
            })
        }
    }

    /// Parse a JSON value.
    pub fn parse(&mut self) -> Result<Value, JsonError> {
        let value = self.parse_value()?;
        if self.current != Token::Eof {
            return Err(JsonError::UnexpectedToken(
                format!("{:?}", self.current),
                self.position,
            ));
        }
        Ok(value)
    }

    fn parse_value(&mut self) -> Result<Value, JsonError> {
        match &self.current.clone() {
            Token::Null => {
                self.advance()?;
                Ok(Value::Null)
            }
            Token::True => {
                self.advance()?;
                Ok(Value::Bool(true))
            }
            Token::False => {
                self.advance()?;
                Ok(Value::Bool(false))
            }
            Token::Number(n) => {
                let val = *n;
                self.advance()?;
                Ok(Value::Number(val))
            }
            Token::String(s) => {
                let val = s.clone();
                self.advance()?;
                Ok(Value::String(val))
            }
            Token::LeftBracket => self.parse_array(),
            Token::LeftBrace => self.parse_object(),
            _ => Err(JsonError::UnexpectedToken(
                format!("{:?}", self.current),
                self.position,
            )),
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
                } else {
                    break;
                }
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
                    Token::String(s) => {
                        let k = s.clone();
                        self.advance()?;
                        k
                    }
                    _ => {
                        return Err(JsonError::ExpectedToken {
                            expected: "String".to_string(),
                            found: format!("{:?}", self.current),
                            position: self.position,
                        })
                    }
                };
                self.expect(Token::Colon)?;
                let value = self.parse_value()?;
                map.insert(key, value);
                if self.current == Token::Comma {
                    self.advance()?;
                } else {
                    break;
                }
            }
        }
        self.expect(Token::RightBrace)?;
        Ok(Value::Object(map))
    }
}

/// Convenience function to parse a JSON string.
pub fn parse(input: &str) -> Result<Value, JsonError> {
    let mut parser = Parser::new(input)?;
    parser.parse()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_null() {
        assert_eq!(parse("null").unwrap(), Value::Null);
    }

    #[test]
    fn test_parse_bool() {
        assert_eq!(parse("true").unwrap(), Value::Bool(true));
        assert_eq!(parse("false").unwrap(), Value::Bool(false));
    }

    #[test]
    fn test_parse_number() {
        assert_eq!(parse("42").unwrap(), Value::Number(42.0));
        assert_eq!(parse("-3.14").unwrap(), Value::Number(-3.14));
        assert_eq!(parse("1e5").unwrap(), Value::Number(1e5));
    }

    #[test]
    fn test_parse_string() {
        assert_eq!(
            parse("\"hello\"").unwrap(),
            Value::String("hello".to_string())
        );
    }

    #[test]
    fn test_parse_empty_array() {
        assert_eq!(parse("[]").unwrap(), Value::Array(vec![]));
    }

    #[test]
    fn test_parse_array() {
        assert_eq!(
            parse("[1, 2, 3]").unwrap(),
            Value::Array(vec![
                Value::Number(1.0),
                Value::Number(2.0),
                Value::Number(3.0),
            ])
        );
    }

    #[test]
    fn test_parse_nested_array() {
        assert_eq!(
            parse("[[1, 2], [3, 4]]").unwrap(),
            Value::Array(vec![
                Value::Array(vec![Value::Number(1.0), Value::Number(2.0)]),
                Value::Array(vec![Value::Number(3.0), Value::Number(4.0)]),
            ])
        );
    }

    #[test]
    fn test_parse_empty_object() {
        assert_eq!(parse("{}").unwrap(), Value::Object(HashMap::new()));
    }

    #[test]
    fn test_parse_object() {
        let mut expected = HashMap::new();
        expected.insert("name".to_string(), Value::String("Alice".to_string()));
        expected.insert("age".to_string(), Value::Number(30.0));
        assert_eq!(parse(r#"{"name": "Alice", "age": 30}"#).unwrap(), Value::Object(expected));
    }

    #[test]
    fn test_parse_nested_object() {
        let result = parse(r#"{"user": {"name": "Bob", "active": true}}"#).unwrap();
        let user = result.get("user").unwrap();
        assert_eq!(user.get("name").unwrap(), &Value::String("Bob".to_string()));
        assert_eq!(user.get("active").unwrap(), &Value::Bool(true));
    }

    #[test]
    fn test_parse_complex() {
        let input = r#"{
            "name": "Product",
            "price": 19.99,
            "tags": ["electronics", "sale"],
            "specs": {
                "weight": 1.5,
                "dimensions": [10, 20, 30]
            },
            "available": true,
            "rating": null
        }"#;
        let result = parse(input);
        assert!(result.is_ok());
        let value = result.unwrap();
        assert_eq!(value.get("name").unwrap().as_str(), Some("Product"));
        assert_eq!(value.get("price").unwrap().as_f64(), Some(19.99));
        assert_eq!(value.get("available").unwrap().as_bool(), Some(true));
        assert!(value.get("rating").unwrap().is_null());
    }

    #[test]
    fn test_parse_error_unexpected_token() {
        assert!(parse("{\"a\": }").is_err());
    }

    #[test]
    fn test_parse_error_missing_comma() {
        assert!(parse("[1 2]").is_err());
    }

    #[test]
    fn test_parse_error_trailing_comma() {
        assert!(parse("[1, 2,]").is_err());
    }

    #[test]
    fn test_parse_error_unterminated_array() {
        assert!(parse("[1, 2").is_err());
    }

    #[test]
    fn test_parse_error_unterminated_object() {
        assert!(parse("{\"a\": 1").is_err());
    }

    #[test]
    fn test_parse_unicode_string() {
        assert_eq!(
            parse("\"hello \\u4e16\\u754c\"").unwrap(),
            Value::String("hello 世界".to_string())
        );
    }
}
