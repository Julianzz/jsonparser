use crate::error::JsonError;
use crate::value::Value;

/// A simple query engine for JSON values.
/// Supports dot notation paths like "user.name" or array indices like "items.0".
pub struct Query;

impl Query {
    /// Query a JSON value using a dot-separated path.
    /// Examples:
    /// - "name" -> gets the "name" field
    /// - "user.name" -> gets the "name" field from the "user" object
    /// - "items.0" -> gets the first element of the "items" array
    pub fn query<'a>(value: &'a Value, path: &str) -> Result<Option<&'a Value>, JsonError> {
        if path.is_empty() {
            return Ok(Some(value));
        }
        let parts: Vec<&str> = path.split('.').collect();
        Self::query_parts(value, &parts)
    }

    fn query_parts<'a>(value: &'a Value, parts: &[&str]) -> Result<Option<&'a Value>, JsonError> {
        if parts.is_empty() {
            return Ok(Some(value));
        }
        let (head, tail) = parts.split_first().unwrap();
        match value {
            Value::Object(obj) => {
                match obj.get(*head) {
                    Some(v) => Self::query_parts(v, tail),
                    None => Ok(None),
                }
            }
            Value::Array(arr) => {
                match head.parse::<usize>() {
                    Ok(index) => {
                        match arr.get(index) {
                            Some(v) => Self::query_parts(v, tail),
                            None => Ok(None),
                        }
                    }
                    Err(_) => Err(JsonError::InvalidQuery(format!(
                        "Expected array index, got '{}'",
                        head
                    ))),
                }
            }
            _ => Ok(None),
        }
    }

    /// Query and return all values matching a simple filter.
    /// Currently supports: finding all array elements where a field equals a value.
    /// Example: filter "items" where "name" equals "test" -> "items.name=test"
    pub fn filter<'a>(value: &'a Value, filter: &str) -> Result<Vec<&'a Value>, JsonError> {
        let parts: Vec<&str> = filter.split('=').collect();
        if parts.len() != 2 {
            return Err(JsonError::InvalidQuery(
                "Filter must be in format: path.field=value".to_string(),
            ));
        }
        let path = parts[0];
        let expected = parts[1].trim_matches('"');
        let parent_path = path.rfind('.').map(|i| &path[..i]).unwrap_or("");
        let field = path.rfind('.').map(|i| &path[i + 1..]).unwrap_or(path);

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
                            let matches = match field_value {
                                Value::String(s) => s == expected,
                                Value::Number(n) => {
                                    if let Ok(num) = expected.parse::<f64>() {
                                        *n == num
                                    } else {
                                        false
                                    }
                                }
                                Value::Bool(b) => {
                                    if let Ok(val) = expected.parse::<bool>() {
                                        *b == val
                                    } else {
                                        false
                                    }
                                }
                                _ => false,
                            };
                            if matches {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn sample_value() -> Value {
        let mut inner = HashMap::new();
        inner.insert("name".to_string(), Value::String("Alice".to_string()));
        inner.insert("age".to_string(), Value::Number(30.0));

        let mut obj = HashMap::new();
        obj.insert("user".to_string(), Value::Object(inner));
        obj.insert(
            "items".to_string(),
            Value::Array(vec![
                Value::String("a".to_string()),
                Value::String("b".to_string()),
            ]),
        );
        Value::Object(obj)
    }

    #[test]
    fn test_query_simple_field() {
        let value = sample_value();
        assert_eq!(
            Query::query(&value, "user").unwrap(),
            Some(&Value::Object({
                let mut m = HashMap::new();
                m.insert("name".to_string(), Value::String("Alice".to_string()));
                m.insert("age".to_string(), Value::Number(30.0));
                m
            }))
        );
    }

    #[test]
    fn test_query_nested_field() {
        let value = sample_value();
        assert_eq!(
            Query::query(&value, "user.name").unwrap(),
            Some(&Value::String("Alice".to_string()))
        );
    }

    #[test]
    fn test_query_array_index() {
        let value = sample_value();
        assert_eq!(
            Query::query(&value, "items.0").unwrap(),
            Some(&Value::String("a".to_string()))
        );
        assert_eq!(
            Query::query(&value, "items.1").unwrap(),
            Some(&Value::String("b".to_string()))
        );
    }

    #[test]
    fn test_query_missing_field() {
        let value = sample_value();
        assert_eq!(Query::query(&value, "missing").unwrap(), None);
        assert_eq!(Query::query(&value, "user.missing").unwrap(), None);
    }

    #[test]
    fn test_query_empty_path() {
        let value = sample_value();
        assert_eq!(Query::query(&value, "").unwrap(), Some(&value));
    }

    #[test]
    fn test_filter_array() {
        let mut item1 = HashMap::new();
        item1.insert("name".to_string(), Value::String("test".to_string()));
        item1.insert("value".to_string(), Value::Number(1.0));

        let mut item2 = HashMap::new();
        item2.insert("name".to_string(), Value::String("other".to_string()));
        item2.insert("value".to_string(), Value::Number(2.0));

        let mut obj = HashMap::new();
        obj.insert(
            "items".to_string(),
            Value::Array(vec![Value::Object(item1), Value::Object(item2)]),
        );
        let value = Value::Object(obj);

        let results = Query::filter(&value, "items.name=test").unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].get("value").unwrap(), &Value::Number(1.0));
    }

    #[test]
    fn test_filter_number() {
        let mut item1 = HashMap::new();
        item1.insert("value".to_string(), Value::Number(10.0));

        let mut item2 = HashMap::new();
        item2.insert("value".to_string(), Value::Number(20.0));

        let mut obj = HashMap::new();
        obj.insert(
            "items".to_string(),
            Value::Array(vec![Value::Object(item1), Value::Object(item2)]),
        );
        let value = Value::Object(obj);

        let results = Query::filter(&value, "items.value=20").unwrap();
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn test_filter_bool() {
        let mut item1 = HashMap::new();
        item1.insert("active".to_string(), Value::Bool(true));

        let mut item2 = HashMap::new();
        item2.insert("active".to_string(), Value::Bool(false));

        let mut obj = HashMap::new();
        obj.insert(
            "items".to_string(),
            Value::Array(vec![Value::Object(item1), Value::Object(item2)]),
        );
        let value = Value::Object(obj);

        let results = Query::filter(&value, "items.active=true").unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].get("active").unwrap(), &Value::Bool(true));
    }

    #[test]
    fn test_filter_empty_result() {
        let mut item1 = HashMap::new();
        item1.insert("name".to_string(), Value::String("Alice".to_string()));

        let mut obj = HashMap::new();
        obj.insert(
            "items".to_string(),
            Value::Array(vec![Value::Object(item1)]),
        );
        let value = Value::Object(obj);

        let results = Query::filter(&value, "items.name=Bob").unwrap();
        assert_eq!(results.len(), 0);
    }

    #[test]
    fn test_filter_invalid_format() {
        let value = sample_value();
        assert!(Query::filter(&value, "invalid").is_err());
        assert!(Query::filter(&value, "a=b=c").is_err());
    }

    #[test]
    fn test_query_deeply_nested() {
        let mut deep = HashMap::new();
        deep.insert("z".to_string(), Value::Number(99.0));

        let mut mid = HashMap::new();
        mid.insert("y".to_string(), Value::Object(deep));

        let mut obj = HashMap::new();
        obj.insert("x".to_string(), Value::Object(mid));

        let value = Value::Object(obj);
        assert_eq!(
            Query::query(&value, "x.y.z").unwrap(),
            Some(&Value::Number(99.0))
        );
    }
}
