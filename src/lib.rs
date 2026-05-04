pub mod error;
pub mod lexer;
pub mod parser;
pub mod query;
pub mod value;

pub use error::{JsonError, Location};
pub use parser::parse;
pub use query::Query;
pub use value::Value;

/// Pretty-print a JSON value with indentation and colors.
pub fn pretty_print(value: &Value, indent: usize) -> String {
    let mut output = String::new();
    pretty_print_internal(value, indent, 0, &mut output);
    output
}

fn pretty_print_internal(value: &Value, indent: usize, depth: usize, output: &mut String) {
    let indent_str = " ".repeat(indent * depth);
    match value {
        Value::Null => {
            output.push_str(&format!("{}null", indent_str));
        }
        Value::Bool(b) => {
            output.push_str(&format!("{}{}", indent_str, b));
        }
        Value::Number(n) => {
            if n.fract() == 0.0 {
                output.push_str(&format!("{}{:.0}", indent_str, n));
            } else {
                output.push_str(&format!("{}{}", indent_str, n));
            }
        }
        Value::String(s) => {
            output.push_str(&format!("{}\"{}\"", indent_str, value::escape_string(s)));
        }
        Value::Array(arr) => {
            if arr.is_empty() {
                output.push_str(&format!("{}[]", indent_str));
                return;
            }
            output.push_str(&format!("{}[\n", indent_str));
            for (i, v) in arr.iter().enumerate() {
                pretty_print_internal(v, indent, depth + 1, output);
                if i < arr.len() - 1 {
                    output.push(',');
                }
                output.push('\n');
            }
            output.push_str(&format!("{}]", " ".repeat(indent * depth)));
        }
        Value::Object(obj) => {
            if obj.is_empty() {
                output.push_str(&format!("{}{{}}", indent_str));
                return;
            }
            let mut keys: Vec<_> = obj.keys().collect();
            keys.sort();
            output.push_str(&format!("{}{{\n", indent_str));
            for (i, k) in keys.iter().enumerate() {
                let v = obj.get(*k).unwrap();
                output.push_str(&format!("{}\"{}\": ", " ".repeat(indent * (depth + 1)), k));
                if v.is_array() || v.is_object() {
                    output.push('\n');
                    pretty_print_internal(v, indent, depth + 1, output);
                } else {
                    pretty_print_internal(v, indent, 0, output);
                }
                if i < keys.len() - 1 {
                    output.push(',');
                }
                output.push('\n');
            }
            output.push_str(&format!("{}}}", " ".repeat(indent * depth)));
        }
    }
}

/// Pretty-print a JSON value with colors for terminal output.
pub fn pretty_print_colored(value: &Value, indent: usize) -> String {
    pretty_print_colored_internal(value, indent, 0)
}

fn pretty_print_colored_internal(value: &Value, indent: usize, depth: usize) -> String {
    use colored::*;
    let indent_str = " ".repeat(indent * depth);
    match value {
        Value::Null => format!("{}null", indent_str).bright_black().to_string(),
        Value::Bool(b) => format!("{}{}", indent_str, b).yellow().to_string(),
        Value::Number(n) => {
            if n.fract() == 0.0 {
                format!("{}{:.0}", indent_str, n).cyan().to_string()
            } else {
                format!("{}{}", indent_str, n).cyan().to_string()
            }
        }
        Value::String(s) => format!("{}\"{}\"", indent_str, value::escape_string(s)).green().to_string(),
        Value::Array(arr) => {
            if arr.is_empty() {
                return format!("{}[]", indent_str).white().to_string();
            }
            let mut parts = vec![format!("{}[", indent_str).white().to_string()];
            for (i, v) in arr.iter().enumerate() {
                let item = pretty_print_colored_internal(v, indent, depth + 1);
                let suffix = if i < arr.len() - 1 {
                    ",".white().to_string()
                } else {
                    String::new()
                };
                parts.push(format!("{}{}", item, suffix));
            }
            parts.push(format!("{}]", " ".repeat(indent * depth)).white().to_string());
            parts.join("\n")
        }
        Value::Object(obj) => {
            if obj.is_empty() {
                return format!("{}{{", indent_str).white().to_string()
                    + &format!("}}")
                    .white()
                    .to_string();
            }
            let mut keys: Vec<_> = obj.keys().collect();
            keys.sort();
            let mut parts = vec![format!("{}{{", indent_str).white().to_string()];
            for (i, k) in keys.iter().enumerate() {
                let v = obj.get(*k).unwrap();
                let key_str = format!("{}\"{}\": ", " ".repeat(indent * (depth + 1)), k)
                    .blue()
                    .to_string();
                let val_str = if v.is_array() || v.is_object() {
                    format!("\n{}", pretty_print_colored_internal(v, indent, depth + 1))
                } else {
                    pretty_print_colored_internal(v, indent, 0)
                };
                let suffix = if i < keys.len() - 1 {
                    ",".white().to_string()
                } else {
                    String::new()
                };
                parts.push(format!("{}{}{}", key_str, val_str, suffix));
            }
            parts.push(format!("{}}}", " ".repeat(indent * depth)).white().to_string());
            parts.join("\n")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn test_pretty_print_null() {
        assert_eq!(pretty_print(&Value::Null, 2), "null");
    }

    #[test]
    fn test_pretty_print_bool() {
        assert_eq!(pretty_print(&Value::Bool(true), 2), "true");
        assert_eq!(pretty_print(&Value::Bool(false), 2), "false");
    }

    #[test]
    fn test_pretty_print_number() {
        assert_eq!(pretty_print(&Value::Number(42.0), 2), "42");
        assert_eq!(pretty_print(&Value::Number(3.14), 2), "3.14");
    }

    #[test]
    fn test_pretty_print_string() {
        assert_eq!(pretty_print(&Value::String("hello".to_string()), 2), "\"hello\"");
    }

    #[test]
    fn test_pretty_print_empty_array() {
        assert_eq!(pretty_print(&Value::Array(vec![]), 2), "[]");
    }

    #[test]
    fn test_pretty_print_array() {
        let arr = Value::Array(vec![Value::Number(1.0), Value::Number(2.0)]);
        let printed = pretty_print(&arr, 2);
        assert!(printed.contains("["));
        assert!(printed.contains("  1"));
        assert!(printed.contains("  2"));
        assert!(printed.contains("]"));
    }

    #[test]
    fn test_pretty_print_empty_object() {
        assert_eq!(
            pretty_print(&Value::Object(HashMap::new()), 2),
            "{}"
        );
    }

    #[test]
    fn test_pretty_print_object() {
        let mut obj = HashMap::new();
        obj.insert("name".to_string(), Value::String("test".to_string()));
        obj.insert("value".to_string(), Value::Number(42.0));
        let printed = pretty_print(&Value::Object(obj), 2);
        assert!(printed.contains("\"name\":"));
        assert!(printed.contains("\"test\""));
        assert!(printed.contains("\"value\":"));
        assert!(printed.contains("42"));
    }

    #[test]
    fn test_pretty_print_nested() {
        let mut inner = HashMap::new();
        inner.insert("x".to_string(), Value::Number(1.0));
        let mut obj = HashMap::new();
        obj.insert("point".to_string(), Value::Object(inner));
        let printed = pretty_print(&Value::Object(obj), 2);
        assert!(printed.contains("\"point\":"));
        assert!(printed.contains("\"x\":"));
    }
}
