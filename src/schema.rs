use crate::value::Value;
use std::fmt;

/// A validation error with path and message.
#[derive(Debug, Clone)]
pub struct ValidationError {
    pub path: String,
    pub message: String,
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

/// Validate a JSON value against a JSON Schema definition.
/// Returns Ok if valid, or a Vec of ValidationError.
pub fn validate(value: &Value, schema: &Value) -> Result<(), Vec<ValidationError>> {
    let mut errors = Vec::new();
    validate_internal(value, schema, "", &mut errors);
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

fn validate_internal(value: &Value, schema: &Value, path: &str, errors: &mut Vec<ValidationError>) {
    let obj = match schema {
        Value::Object(o) => o,
        _ => { errors.push(ValidationError { path: path.to_string(), message: "schema must be an object".to_string() }); return; }
    };

    // Type validation
    if let Some(type_val) = obj.get("type") {
        validate_type(value, type_val, path, errors);
    }

    // Properties validation
    if let Some(props) = obj.get("properties") {
        if let Value::Object(prop_map) = props {
            if let Value::Object(value_map) = value {
                for (key, prop_schema) in prop_map {
                    let child_path = if path.is_empty() { key.clone() } else { format!("{}.{}", path, key) };
                    if let Some(child_value) = value_map.get(key) {
                        validate_internal(child_value, prop_schema, &child_path, errors);
                    }
                }
            } else {
                // Value is not an object but schema has properties
            }
        }
    }

    // Required validation
    if let Some(required) = obj.get("required") {
        if let Value::Array(req_arr) = required {
            if let Value::Object(value_map) = value {
                for req_val in req_arr {
                    if let Some(name) = req_val.as_str() {
                        if !value_map.contains_key(name) {
                            errors.push(ValidationError {
                                path: path.to_string(),
                                message: format!("missing required property '{}'", name),
                            });
                        }
                    }
                }
            }
        }
    }

    // Items validation (arrays)
    if let Some(items_schema) = obj.get("items") {
        if let Value::Array(arr) = value {
            for (i, item) in arr.iter().enumerate() {
                let item_path = format!("{}[{}]", path, i);
                validate_internal(item, items_schema, &item_path, errors);
            }
        }
    }

    // Enum validation
    if let Some(enum_values) = obj.get("enum") {
        if let Value::Array(options) = enum_values {
            if !options.iter().any(|opt| value == opt) {
                errors.push(ValidationError {
                    path: path.to_string(),
                    message: format!("value {} not in enum", value),
                });
            }
        }
    }

    // Numeric constraints
    if let Some(min) = obj.get("minimum") {
        if let (Some(actual), Some(min_val)) = (value.as_f64(), min.as_f64()) {
            if actual < min_val {
                errors.push(ValidationError {
                    path: path.to_string(),
                    message: format!("value {} is less than minimum {}", actual, min_val),
                });
            }
        }
    }
    if let Some(max) = obj.get("maximum") {
        if let (Some(actual), Some(max_val)) = (value.as_f64(), max.as_f64()) {
            if actual > max_val {
                errors.push(ValidationError {
                    path: path.to_string(),
                    message: format!("value {} exceeds maximum {}", actual, max_val),
                });
            }
        }
    }

    // String constraints
    if let Value::String(s) = value {
        if let Some(min_len) = obj.get("minLength") {
            if let Some(min_val) = min_len.as_i64() {
                if s.len() < min_val as usize {
                    errors.push(ValidationError {
                        path: path.to_string(),
                        message: format!("string length {} is less than minLength {}", s.len(), min_val),
                    });
                }
            }
        }
        if let Some(max_len) = obj.get("maxLength") {
            if let Some(max_val) = max_len.as_i64() {
                if s.len() > max_val as usize {
                    errors.push(ValidationError {
                        path: path.to_string(),
                        message: format!("string length {} exceeds maxLength {}", s.len(), max_val),
                    });
                }
            }
        }
    }

    // Additional properties
    if let Some(add_props_val) = obj.get("additionalProperties") {
        if add_props_val.is_bool() && add_props_val.as_bool() == Some(false) {
            if let Value::Object(value_map) = value {
                if let Some(props_obj) = obj.get("properties") {
                    if let Value::Object(prop_keys) = props_obj {
                        for key in value_map.keys() {
                            if !prop_keys.contains_key(key) {
                                errors.push(ValidationError {
                                    path: path.to_string(),
                                    message: format!("additional property '{}' not allowed", key),
                                });
                            }
                        }
                    }
                }
            }
        }
    }
}

fn validate_type(value: &Value, type_val: &Value, path: &str, errors: &mut Vec<ValidationError>) {
    match type_val {
        Value::String(s) => {
            let valid = match s.as_str() {
                "null" => value.is_null(),
                "boolean" => value.is_bool(),
                "number" => value.is_number(),
                "integer" => value.as_i64().is_some(),
                "string" => value.is_string(),
                "array" => value.is_array(),
                "object" => value.is_object(),
                _ => { errors.push(ValidationError { path: path.to_string(), message: format!("unknown type: {}", s) }); return; }
            };
            if !valid {
                errors.push(ValidationError {
                    path: path.to_string(),
                    message: format!("expected type '{}', got {}", s, type_name(value)),
                });
            }
        }
        Value::Array(types) => {
            let mut matched = false;
            for t in types {
                if let Value::String(s) = t {
                    matched = match s.as_str() {
                        "null" => value.is_null(),
                        "boolean" => value.is_bool(),
                        "number" => value.is_number(),
                        "integer" => value.as_i64().is_some(),
                        "string" => value.is_string(),
                        "array" => value.is_array(),
                        "object" => value.is_object(),
                        _ => false,
                    };
                    if matched { break; }
                }
            }
            if !matched {
                let names: Vec<_> = types.iter().filter_map(|t| t.as_str()).map(|s| s.to_string()).collect();
                errors.push(ValidationError {
                    path: path.to_string(),
                    message: format!("expected type in [{}], got {}", names.join(", "), type_name(value)),
                });
            }
        }
        _ => {}
    }
}

fn type_name(value: &Value) -> &str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) => if n.is_integer() { "integer" } else { "number" },
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;
    use crate::Number;
    use std::collections::HashMap;

    fn schema(s: &str) -> Value { parse(s).unwrap() }

    #[test] fn test_type_string() {
        assert!(validate(&Value::String("hi".into()), &schema(r#"{"type":"string"}"#)).is_ok());
        assert!(validate(&Value::Number(42.into()), &schema(r#"{"type":"string"}"#)).is_err());
    }
    #[test] fn test_type_integer() {
        assert!(validate(&Value::Number(42.into()), &schema(r#"{"type":"integer"}"#)).is_ok());
        assert!(validate(&Value::Number(Number::Float(3.14)), &schema(r#"{"type":"integer"}"#)).is_err());
    }
    #[test] fn test_type_array() {
        let s = schema(r#"{"type":["string","null"]}"#);
        assert!(validate(&Value::String("hi".into()), &s).is_ok());
        assert!(validate(&Value::Null, &s).is_ok());
        assert!(validate(&Value::Number(42.into()), &s).is_err());
    }
    #[test] fn test_required() {
        let s = schema(r#"{"type":"object","required":["name"]}"#);
        let mut obj = HashMap::new();
        obj.insert("age".into(), Value::Number(30.into()));
        assert!(validate(&Value::Object(obj), &s).is_err());
    }
    #[test] fn test_properties() {
        let s = schema(r#"{"type":"object","properties":{"name":{"type":"string"},"age":{"type":"integer"}}}"#);
        let mut obj = HashMap::new();
        obj.insert("name".into(), Value::String("Alice".into()));
        obj.insert("age".into(), Value::Number(30.into()));
        assert!(validate(&Value::Object(obj), &s).is_ok());
    }
    #[test] fn test_enum() {
        let s = schema(r#"{"enum":["red","green","blue"]}"#);
        assert!(validate(&Value::String("red".into()), &s).is_ok());
        assert!(validate(&Value::String("yellow".into()), &s).is_err());
    }
    #[test] fn test_minimum_maximum() {
        let s = schema(r#"{"type":"number","minimum":0,"maximum":100}"#);
        assert!(validate(&Value::Number(50.into()), &s).is_ok());
        assert!(validate(&Value::Number((-1).into()), &s).is_err());
        assert!(validate(&Value::Number(101.into()), &s).is_err());
    }
    #[test] fn test_min_length() {
        let s = schema(r#"{"type":"string","minLength":3}"#);
        assert!(validate(&Value::String("hi".into()), &s).is_err());
        assert!(validate(&Value::String("hello".into()), &s).is_ok());
    }
    #[test] fn test_items() {
        let s = schema(r#"{"type":"array","items":{"type":"integer"}}"#);
        let arr = Value::Array(vec![Value::Number(1.into()), Value::Number(2.into())]);
        assert!(validate(&arr, &s).is_ok());
        let bad = Value::Array(vec![Value::Number(1.into()), Value::String("x".into())]);
        assert!(validate(&bad, &s).is_err());
    }
    #[test] fn test_additional_properties() {
        let s = schema(r#"{"type":"object","properties":{"name":{"type":"string"}},"additionalProperties":false}"#);
        let mut obj = HashMap::new();
        obj.insert("name".into(), Value::String("ok".into()));
        obj.insert("extra".into(), Value::Null);
        assert!(validate(&Value::Object(obj), &s).is_err());
    }
    #[test] fn test_max_length() {
        let s = schema(r#"{"type":"string","maxLength":5}"#);
        assert!(validate(&Value::String("hello".into()), &s).is_ok());
        assert!(validate(&Value::String("too long".into()), &s).is_err());
    }
    #[test] fn test_nested_schema() {
        let s = schema(r#"{"type":"object","properties":{"user":{"type":"object","properties":{"name":{"type":"string"}}}}}"#);
        let mut inner = HashMap::new();
        inner.insert("name".into(), Value::String("Alice".into()));
        let mut outer = HashMap::new();
        outer.insert("user".into(), Value::Object(inner));
        assert!(validate(&Value::Object(outer), &s).is_ok());
    }
}
