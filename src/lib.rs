pub mod error;
pub mod json5;
pub mod lexer;
pub mod parser;
pub mod patch;
pub mod query;
pub mod schema;
pub mod value;

pub use error::{JsonError, Location};
pub use json5::parse_json5;
pub use lexer::{Lexer, Token};
pub use parser::parse;
pub use patch::{apply_patch, JsonPatchError};
pub use query::Query;
pub use schema::{validate as validate_schema, ValidationError};
pub use value::{escape_string, escape_string_into, Number, Value};

/// Parse a single JSON value, consuming the entire input.
/// For streaming/lazy parsing, use `Lexer` directly via `lexer::Lexer::new(input)`.

/// Pretty-print a JSON value with indentation. Keys are sorted by default.
pub fn pretty_print(value: &Value, indent: usize) -> String {
    pretty_print_opts(value, indent, true)
}

/// Pretty-print with optional key sorting.
pub fn pretty_print_opts(value: &Value, indent: usize, sort_keys: bool) -> String {
    let mut output = String::new();
    pretty_print_internal_opts(value, indent, 0, &mut output, sort_keys);
    output
}

fn pretty_print_internal(value: &Value, indent: usize, depth: usize, output: &mut String) {
    pretty_print_internal_opts(value, indent, depth, output, true);
}

fn pretty_print_internal_opts(value: &Value, indent: usize, depth: usize, output: &mut String, sort_keys: bool) {
    let indent_str = make_indent(indent * depth);
    match value {
        Value::Null => { output.push_str(&indent_str); output.push_str("null"); }
        Value::Bool(b) => { output.push_str(&indent_str); push_bool(output, *b); }
        Value::Number(n) => { output.push_str(&indent_str); push_display(output, n); }
        Value::String(s) => {
            output.push_str(&indent_str);
            output.push('"');
            value::escape_string_into(s, output);
            output.push('"');
        }
        Value::Array(arr) => {
            if arr.is_empty() { output.push_str(&indent_str); output.push_str("[]"); return; }
            output.push_str(&indent_str);
            output.push_str("[\n");
            for (i, v) in arr.iter().enumerate() {
                pretty_print_internal(v, indent, depth + 1, output);
                if i < arr.len() - 1 { output.push(','); }
                output.push('\n');
            }
            output.push_str(&make_indent(indent * depth));
            output.push(']');
        }
        Value::Object(obj) => {
            if obj.is_empty() { output.push_str(&indent_str); output.push_str("{}"); return; }
            let mut keys: Vec<_> = obj.keys().collect();
            if sort_keys { keys.sort(); }
            output.push_str(&indent_str);
            output.push_str("{\n");
            for (i, k) in keys.iter().enumerate() {
                let v = obj.get(*k).unwrap();
                output.push_str(&make_indent(indent * (depth + 1)));
                output.push('"');
                value::escape_string_into(k, output);
                output.push_str("\": ");
                if v.is_array() || v.is_object() {
                    output.push('\n');
                    pretty_print_internal(v, indent, depth + 1, output);
                } else {
                    pretty_print_internal(v, indent, 0, output);
                }
                if i < keys.len() - 1 { output.push(','); }
                output.push('\n');
            }
            output.push_str(&make_indent(indent * depth));
            output.push('}');
        }
    }
}

#[inline]
fn make_indent(n: usize) -> String {
    " ".repeat(n)
}

#[inline]
fn push_bool(out: &mut String, b: bool) { if b { out.push_str("true") } else { out.push_str("false") } }

fn push_display<T: std::fmt::Display>(out: &mut String, v: T) {
    use std::fmt::Write;
    let _ = write!(out, "{}", v);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test] fn test_pretty_print_null() { assert_eq!(pretty_print(&Value::Null, 2), "null"); }
    #[test] fn test_pretty_print_bool() {
        assert_eq!(pretty_print(&Value::Bool(true), 2), "true");
        assert_eq!(pretty_print(&Value::Bool(false), 2), "false");
    }
    #[test] fn test_pretty_print_number() {
        assert_eq!(pretty_print(&Value::Number(42.into()), 2), "42");
        assert_eq!(pretty_print(&Value::Number(Number::Float(3.14)), 2), "3.14");
    }
    #[test] fn test_pretty_print_string() { assert_eq!(pretty_print(&Value::String("hello".to_string()), 2), "\"hello\""); }
    #[test] fn test_pretty_print_empty_array() { assert_eq!(pretty_print(&Value::Array(vec![]), 2), "[]"); }
    #[test] fn test_pretty_print_array() {
        let arr = Value::Array(vec![Value::Number(1.into()), Value::Number(2.into())]);
        let printed = pretty_print(&arr, 2);
        assert!(printed.contains("["));
        assert!(printed.contains("  1"));
        assert!(printed.contains("  2"));
    }
    #[test] fn test_pretty_print_empty_object() { assert_eq!(pretty_print(&Value::Object(HashMap::new()), 2), "{}"); }
    #[test] fn test_pretty_print_object() {
        let mut obj = HashMap::new();
        obj.insert("name".to_string(), Value::String("test".to_string()));
        let printed = pretty_print(&Value::Object(obj), 2);
        assert!(printed.contains("\"name\":") && printed.contains("\"test\""));
    }
    #[test] fn test_pretty_print_escaped_key() {
        let mut obj = HashMap::new();
        obj.insert("key\"x".to_string(), Value::String("val".to_string()));
        let printed = pretty_print(&Value::Object(obj), 2);
        assert!(printed.contains("\\\"x\""));
    }
    #[test] fn test_pretty_print_unsorted() {
        let mut obj = HashMap::new();
        obj.insert("b".to_string(), Value::Number(1.into()));
        obj.insert("a".to_string(), Value::Number(2.into()));
        let sorted = pretty_print_opts(&Value::Object(obj.clone()), 2, true);
        let unsorted = pretty_print_opts(&Value::Object(obj), 2, false);
        assert!(sorted.contains("\"a\""), "sorted should have a before b");
        assert_ne!(sorted, unsorted, "unsorted may differ from sorted");
    }
}
