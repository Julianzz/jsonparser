use crate::error::JsonError;
use crate::value::Value;

/// A simple query engine for JSON values.
/// Supports dot notation, bracket notation, and simple filters.
pub struct Query;

impl Query {
    /// Query a JSON value using dot or bracket notation.
    /// Examples:
    /// - "name"                                   -> object field
    /// - "user.name"                              -> nested object field
    /// - "items.0"                                -> array index
    /// - "users[0].name"                          -> bracket notation for array
    /// - r#"data["key with space"]"#              -> bracket notation for special keys
    /// - r#"users[0]["name-with-dash"]"#          -> mixed notation
    pub fn query<'a>(value: &'a Value, path: &str) -> Result<Option<&'a Value>, JsonError> {
        if path.is_empty() {
            return Ok(Some(value));
        }
        let tokens = tokenize_path(path)?;
        Self::query_tokens(value, &tokens)
    }

    fn query_tokens<'a>(value: &'a Value, tokens: &[PathToken]) -> Result<Option<&'a Value>, JsonError> {
        if tokens.is_empty() {
            return Ok(Some(value));
        }
        let (head, tail) = tokens.split_first().unwrap();
        match head {
            PathToken::Key(key) => match value {
                Value::Object(obj) => match obj.get(key) {
                    Some(v) => Self::query_tokens(v, tail),
                    None => Ok(None),
                },
                _ => Ok(None),
            },
            PathToken::Index(index) => match value {
                Value::Array(arr) => match arr.get(*index) {
                    Some(v) => Self::query_tokens(v, tail),
                    None => Ok(None),
                },
                _ => Ok(None),
            },
        }
    }

    /// Filter array items where a field equals a value.
    /// Example: "items.name=test", "items.value=42"
    pub fn filter<'a>(value: &'a Value, filter: &str) -> Result<Vec<&'a Value>, JsonError> {
        let eq_pos = filter.find('=').ok_or_else(|| {
            JsonError::InvalidQuery("Filter must be in format: path.field=value".to_string())
        })?;
        let path = &filter[..eq_pos];
        let raw_value = &filter[eq_pos + 1..];

        // Strip exactly one layer of surrounding quotes
        let expected = strip_quotes(raw_value);

        let field = path.rfind('.').map(|i| &path[i + 1..]).unwrap_or(path);
        let parent_path = path.rfind('.').map(|i| &path[..i]).unwrap_or("");

        let parent = if parent_path.is_empty() {
            Some(value)
        } else {
            Self::query(value, parent_path)?
        };

        let mut results = Vec::new();
        if let Some(p) = parent {
            if let Value::Array(arr) = p {
                for item in arr {
                    if let Value::Object(obj) = item {
                        if let Some(field_value) = obj.get(field) {
                            if value_matches(expected, field_value) {
                                results.push(item);
                            }
                        }
                    }
                }
            }
        }
        Ok(results)
    }
}

#[derive(Debug)]
enum PathToken {
    Key(String),
    Index(usize),
}

fn tokenize_path(path: &str) -> Result<Vec<PathToken>, JsonError> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = path.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '.' => { i += 1; }
            '[' => {
                i += 1;
                let end = chars[i..].iter().position(|&c| c == ']')
                    .map(|p| i + p)
                    .ok_or_else(|| JsonError::InvalidQuery("Unclosed bracket".to_string()))?;
                let content: String = chars[i..end].iter().collect();
                if content.starts_with('"') || content.starts_with('\'') {
                    let key = strip_quotes(&content);
                    tokens.push(PathToken::Key(key.to_string()));
                } else {
                    let index: usize = content.parse()
                        .map_err(|_| JsonError::InvalidQuery(format!("Invalid bracket index: {}", content)))?;
                    tokens.push(PathToken::Index(index));
                }
                i = end + 1;
            }
            ch if ch.is_ascii_digit() => {
                // Numeric token: array index
                let start = i;
                while i < chars.len() && chars[i].is_ascii_digit() { i += 1; }
                let num: usize = chars[start..i].iter().collect::<String>().parse()
                    .map_err(|_| JsonError::InvalidQuery("Invalid index".to_string()))?;
                tokens.push(PathToken::Index(num));
            }
            ch if ch.is_alphanumeric() || ch == '_' || ch == '-' => {
                let start = i;
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '-') {
                    i += 1;
                }
                let key: String = chars[start..i].iter().collect();
                tokens.push(PathToken::Key(key));
            }
            ch if ch == '"' || ch == '\'' => {
                let quote = ch;
                let start = i + 1;
                let end = chars[start..].iter().position(|&c| c == quote)
                    .map(|p| start + p)
                    .ok_or_else(|| JsonError::InvalidQuery("Unclosed quote in path".to_string()))?;
                let key: String = chars[start..end].iter().collect();
                tokens.push(PathToken::Key(key));
                i = end + 1;
            }
            _ => return Err(JsonError::InvalidQuery(format!("Unexpected character in path: '{}'", chars[i]))),
        }
    }
    Ok(tokens)
}

fn strip_quotes(s: &str) -> &str {
    let bytes = s.as_bytes();
    if bytes.len() >= 2
        && (bytes[0] == b'"' || bytes[0] == b'\'')
        && bytes[0] == bytes[bytes.len() - 1]
    {
        &s[1..s.len() - 1]
    } else {
        s
    }
}

fn value_matches(expected: &str, actual: &Value) -> bool {
    match actual {
        Value::String(s) => s == expected,
        Value::Number(n) => {
            if let Ok(i) = expected.parse::<i64>() {
                n.as_i64() == Some(i)
            } else if let Ok(f) = expected.parse::<f64>() {
                (n.as_f64() - f).abs() < f64::EPSILON
            } else {
                false
            }
        }
        Value::Bool(b) => {
            expected.parse::<bool>().map(|v| *b == v).unwrap_or(false)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn sample_value() -> Value {
        let mut inner = HashMap::new();
        inner.insert("name".to_string(), Value::String("Alice".to_string()));
        inner.insert("age".to_string(), Value::Number(30.into()));

        let mut obj = HashMap::new();
        obj.insert("user".to_string(), Value::Object(inner));
        obj.insert("items".to_string(), Value::Array(vec![
            Value::String("a".to_string()),
            Value::String("b".to_string()),
        ]));
        Value::Object(obj)
    }

    #[test] fn test_query_simple_field() {
        let value = sample_value();
        assert!(Query::query(&value, "user").unwrap().is_some());
    }
    #[test] fn test_query_nested_field() {
        assert_eq!(Query::query(&sample_value(), "user.name").unwrap(), Some(&Value::String("Alice".to_string())));
    }
    #[test] fn test_query_array_index() {
        assert_eq!(Query::query(&sample_value(), "items.0").unwrap(), Some(&Value::String("a".to_string())));
    }
    #[test] fn test_query_bracket_array() {
        assert_eq!(Query::query(&sample_value(), "items[1]").unwrap(), Some(&Value::String("b".to_string())));
    }
    #[test] fn test_query_bracket_mixed() {
        assert_eq!(Query::query(&sample_value(), "items[0]").unwrap(), Some(&Value::String("a".to_string())));
    }
    #[test] fn test_query_quoted_key() {
        let mut obj = HashMap::new();
        obj.insert("key with spaces".to_string(), Value::Number(99.into()));
        let value = Value::Object(obj);
        assert_eq!(Query::query(&value, r#""key with spaces""#).unwrap(), Some(&Value::Number(99.into())));
        assert_eq!(Query::query(&value, r#"["key with spaces"]"#).unwrap(), Some(&Value::Number(99.into())));
    }
    #[test] fn test_query_dashed_key() {
        let mut inner = HashMap::new();
        inner.insert("name-with-dash".to_string(), Value::String("ok".to_string()));
        let mut obj = HashMap::new();
        obj.insert("user".to_string(), Value::Object(inner));
        let value = Value::Object(obj);
        assert_eq!(Query::query(&value, "user.name-with-dash").unwrap(), Some(&Value::String("ok".to_string())));
    }
    #[test] fn test_query_missing_field() {
        assert_eq!(Query::query(&sample_value(), "missing").unwrap(), None);
    }
    #[test] fn test_query_empty_path() {
        let value = sample_value();
        assert_eq!(Query::query(&value, "").unwrap(), Some(&value));
    }
    #[test] fn test_filter_array() {
        let mut item1 = HashMap::new(); item1.insert("name".to_string(), Value::String("test".to_string()));
        let mut item2 = HashMap::new(); item2.insert("name".to_string(), Value::String("other".to_string()));
        let mut obj = HashMap::new();
        obj.insert("items".to_string(), Value::Array(vec![Value::Object(item1), Value::Object(item2)]));
        let value = Value::Object(obj);
        let results = Query::filter(&value, "items.name=test").unwrap();
        assert_eq!(results.len(), 1);
    }
    #[test] fn test_filter_number() {
        let mut item1 = HashMap::new(); item1.insert("value".to_string(), Value::Number(10.into()));
        let mut item2 = HashMap::new(); item2.insert("value".to_string(), Value::Number(20.into()));
        let mut obj = HashMap::new();
        obj.insert("items".to_string(), Value::Array(vec![Value::Object(item1), Value::Object(item2)]));
        let value = Value::Object(obj);
        let results = Query::filter(&value, "items.value=20").unwrap();
        assert_eq!(results.len(), 1);
    }
    #[test] fn test_filter_bool() {
        let mut item1 = HashMap::new(); item1.insert("active".to_string(), Value::Bool(true));
        let mut item2 = HashMap::new(); item2.insert("active".to_string(), Value::Bool(false));
        let mut obj = HashMap::new();
        obj.insert("items".to_string(), Value::Array(vec![Value::Object(item1), Value::Object(item2)]));
        let value = Value::Object(obj);
        let results = Query::filter(&value, "items.active=true").unwrap();
        assert_eq!(results.len(), 1);
    }
    #[test] fn test_filter_empty_result() {
        let mut item1 = HashMap::new(); item1.insert("name".to_string(), Value::String("Alice".to_string()));
        let mut obj = HashMap::new();
        obj.insert("items".to_string(), Value::Array(vec![Value::Object(item1)]));
        let value = Value::Object(obj);
        assert_eq!(Query::filter(&value, "items.name=Bob").unwrap().len(), 0);
    }
    #[test] fn test_filter_invalid_format() {
        let v = sample_value();
        assert!(Query::filter(&v, "invalid").is_err());
        // "a=b=c" is valid: path="a", value="b=c"
        assert!(Query::filter(&v, "a=b=c").is_ok());
    }
    #[test] fn test_query_deeply_nested() {
        let mut deep = HashMap::new(); deep.insert("z".to_string(), Value::Number(99.into()));
        let mut mid = HashMap::new(); mid.insert("y".to_string(), Value::Object(deep));
        let mut obj = HashMap::new(); obj.insert("x".to_string(), Value::Object(mid));
        let value = Value::Object(obj);
        assert_eq!(Query::query(&value, "x.y.z").unwrap(), Some(&Value::Number(99.into())));
    }
}
