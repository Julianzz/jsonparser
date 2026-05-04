use std::collections::HashMap;
use std::fmt;

/// NumericJSON value: either an exact integer or a float.
#[derive(Debug, Clone, Copy)]
pub enum Number {
    Integer(i64),
    Float(f64),
}

impl Number {
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Number::Integer(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> f64 {
        match self {
            Number::Integer(i) => *i as f64,
            Number::Float(f) => *f,
        }
    }

    pub fn is_integer(&self) -> bool {
        matches!(self, Number::Integer(_))
    }
}

impl PartialEq for Number {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Number::Integer(a), Number::Integer(b)) => a == b,
            // Compare via f64 for mixed types; beware NaN
            _ => self.as_f64() == other.as_f64(),
        }
    }
}

impl Eq for Number {}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Number::Integer(i) => write!(f, "{}", i),
            Number::Float(v) => {
                if v.fract() == 0.0 {
                    write!(f, "{:.0}", v)
                } else {
                    write!(f, "{}", v)
                }
            }
        }
    }
}

impl From<i64> for Number {
    fn from(i: i64) -> Self {
        Number::Integer(i)
    }
}

/// Represents a JSON value.
#[derive(Debug, Clone)]
pub enum Value {
    Null,
    Bool(bool),
    Number(Number),
    String(String),
    Array(Vec<Value>),
    Object(HashMap<String, Value>),
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Number(a), Value::Number(b)) => a == b,
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Array(a), Value::Array(b)) => a == b,
            (Value::Object(a), Value::Object(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for Value {}

impl Value {
    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }
    pub fn is_bool(&self) -> bool {
        matches!(self, Value::Bool(_))
    }
    pub fn is_number(&self) -> bool {
        matches!(self, Value::Number(_))
    }
    pub fn is_string(&self) -> bool {
        matches!(self, Value::String(_))
    }
    pub fn is_array(&self) -> bool {
        matches!(self, Value::Array(_))
    }
    pub fn is_object(&self) -> bool {
        matches!(self, Value::Object(_))
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Number(n) => n.as_i64(),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(n.as_f64()),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_array(&self) -> Option<&Vec<Value>> {
        match self {
            Value::Array(arr) => Some(arr),
            _ => None,
        }
    }
    pub fn as_array_mut(&mut self) -> Option<&mut Vec<Value>> {
        match self {
            Value::Array(arr) => Some(arr),
            _ => None,
        }
    }
    pub fn as_object(&self) -> Option<&HashMap<String, Value>> {
        match self {
            Value::Object(obj) => Some(obj),
            _ => None,
        }
    }
    pub fn as_object_mut(&mut self) -> Option<&mut HashMap<String, Value>> {
        match self {
            Value::Object(obj) => Some(obj),
            _ => None,
        }
    }
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.as_object().and_then(|obj| obj.get(key))
    }
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        self.as_object_mut().and_then(|obj| obj.get_mut(key))
    }
    pub fn get_index(&self, index: usize) -> Option<&Value> {
        self.as_array().and_then(|arr| arr.get(index))
    }
    pub fn get_index_mut(&mut self, index: usize) -> Option<&mut Value> {
        self.as_array_mut().and_then(|arr| arr.get_mut(index))
    }
}

pub fn escape_string(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    escape_string_into(s, &mut result);
    result
}

pub fn escape_string_into(s: &str, out: &mut String) {
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_control() => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04X}", ch as u32);
            }
            ch => out.push(ch),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Null => write!(f, "null"),
            Value::Bool(b) => write!(f, "{}", b),
            Value::Number(n) => write!(f, "{}", n),
            Value::String(s) => write!(f, "\"{}\"", escape_string(s)),
            Value::Array(arr) => {
                write!(f, "[")?;
                for (i, v) in arr.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", v)?;
                }
                write!(f, "]")
            }
            Value::Object(obj) => {
                write!(f, "{{")?;
                let mut first = true;
                let mut keys: Vec<_> = obj.keys().collect();
                keys.sort();
                for k in keys {
                    if !first {
                        write!(f, ", ")?;
                    }
                    first = false;
                    write!(f, "\"{}\": {}", escape_string(k), obj.get(k).unwrap())?;
                }
                write!(f, "}}")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_number_integer() {
        let n: Number = 42_i64.into();
        assert!(n.is_integer());
        assert_eq!(n.as_i64(), Some(42));
        assert_eq!(n.as_f64(), 42.0);
        assert_eq!(format!("{}", n), "42");
    }

    #[test]
    fn test_number_float() {
        let n = Number::Float(3.14);
        assert!(!n.is_integer());
        assert_eq!(n.as_i64(), None);
        assert_eq!(n.as_f64(), 3.14);
    }

    #[test]
    fn test_number_eq() {
        assert_eq!(Number::Integer(1), Number::Integer(1));
        assert_eq!(Number::Float(1.0), Number::Integer(1));
    }

    #[test]
    fn test_value_eq() {
        assert_eq!(Value::Null, Value::Null);
        assert_eq!(Value::Bool(true), Value::Bool(true));
        assert_ne!(Value::Bool(true), Value::Bool(false));
        assert_eq!(Value::Number(Number::Integer(42)), Value::Number(Number::Integer(42)));
        assert_eq!(Value::String("hi".into()), Value::String("hi".into()));
    }

    #[test]
    fn test_value_null() {
        let v = Value::Null;
        assert!(v.is_null());
        assert!(!v.is_bool());
    }

    #[test]
    fn test_value_bool() {
        let v = Value::Bool(true);
        assert!(!v.is_null());
        assert!(v.is_bool());
        assert_eq!(v.as_bool(), Some(true));
        assert_eq!(v.as_f64(), None);
    }

    #[test]
    fn test_value_number() {
        let v = Value::Number(42.into());
        assert!(v.is_number());
        assert_eq!(v.as_i64(), Some(42));
        assert_eq!(v.as_str(), None);
    }

    #[test]
    fn test_value_string() {
        let v = Value::String("hello".to_string());
        assert!(v.is_string());
        assert_eq!(v.as_str(), Some("hello"));
    }

    #[test]
    fn test_value_array() {
        let v = Value::Array(vec![Value::Number(1.into()), Value::Number(2.into())]);
        assert!(v.is_array());
        assert_eq!(v.as_array().unwrap().len(), 2);
        assert_eq!(v.get_index(0), Some(&Value::Number(1.into())));
        assert_eq!(v.get_index(2), None);
    }

    #[test]
    fn test_value_object() {
        let mut obj = HashMap::new();
        obj.insert("name".to_string(), Value::String("test".to_string()));
        let v = Value::Object(obj);
        assert!(v.is_object());
        assert_eq!(v.get("name"), Some(&Value::String("test".to_string())));
        assert_eq!(v.get("missing"), None);
    }

    #[test]
    fn test_value_mutable() {
        let mut v = Value::Array(vec![Value::Number(1.into())]);
        if let Some(arr) = v.as_array_mut() {
            arr.push(Value::Number(2.into()));
        }
        assert_eq!(v.get_index(1), Some(&Value::Number(2.into())));
    }

    #[test]
    fn test_display() {
        assert_eq!(format!("{}", Value::Null), "null");
        assert_eq!(format!("{}", Value::Bool(true)), "true");
        assert_eq!(format!("{}", Value::Number(42.into())), "42");
        assert_eq!(format!("{}", Value::String("hi".to_string())), "\"hi\"");
    }

    #[test]
    fn test_display_string_escape() {
        assert_eq!(
            format!("{}", Value::String("hello\nworld".to_string())),
            "\"hello\\nworld\""
        );
        assert_eq!(
            format!("{}", Value::String("a\"b".to_string())),
            "\"a\\\"b\""
        );
        assert_eq!(
            format!("{}", Value::String("x\\y".to_string())),
            "\"x\\\\y\""
        );
    }

    #[test]
    fn test_display_string_escape_control_chars() {
        assert_eq!(
            format!("{}", Value::String("a\u{0001}b".to_string())),
            "\"a\\u0001b\""
        );
        assert_eq!(
            format!("{}", Value::String("tab\there".to_string())),
            "\"tab\\there\""
        );
    }

    #[test]
    fn test_display_object_escape() {
        let mut obj = HashMap::new();
        obj.insert("key\"x".to_string(), Value::String("val\\y".to_string()));
        assert_eq!(
            format!("{}", Value::Object(obj)),
            "{\"key\\\"x\": \"val\\\\y\"}"
        );
    }
}
