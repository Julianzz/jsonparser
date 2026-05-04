use crate::error::JsonError;
use crate::value::Value;

/// A simple query engine for JSON values.
/// Supports dot notation, bracket notation, and filters with comparison operators.
pub struct Query;

impl Query {
    /// Query a JSON value using dot or bracket notation.
    pub fn query<'a>(value: &'a Value, path: &str) -> Result<Option<&'a Value>, JsonError> {
        if path.is_empty() { return Ok(Some(value)); }
        let tokens = tokenize_path(path)?;
        Self::query_tokens(value, &tokens)
    }

    fn query_tokens<'a>(value: &'a Value, tokens: &[PathToken]) -> Result<Option<&'a Value>, JsonError> {
        if tokens.is_empty() { return Ok(Some(value)); }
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

    /// Filter array items using comparison operators and logical AND/OR.
    /// Supported operators: =, !=, >, <, >=, <=
    /// Supported logic: AND, OR (space-separated conditions)
    ///
    /// Examples:
    /// - "items.age>18"           -> age is greater than 18
    /// - "items.price<=100"       -> price is less than or equal to 100
    /// - "items.active=true"      -> boolean equality
    /// - "items.name!=test"       -> not equal
    /// - "age>18 AND active=true" -> both conditions
    /// - "tag=rust OR tag=go"     -> either condition
    pub fn filter<'a>(value: &'a Value, filter: &str) -> Result<Vec<&'a Value>, JsonError> {
        let conditions = parse_conditions(filter)?;
        if conditions.is_empty() {
            return Err(JsonError::InvalidQuery("Empty filter".to_string()));
        }

        // Collect all matching items (union for OR, intersection for AND).
        // Strategy: for AND, accumulate candidates from each condition.
        // For OR, accumulate all matches from any condition.
        let mut results: Vec<&'a Value> = Vec::new();
        let mut first = true;

        for cond in &conditions {
            let partial = Self::apply_condition(value, cond)?;
            match cond.logic {
                LogicOp::And => {
                    if first {
                        results = partial;
                        first = false;
                    } else {
                        results.retain(|r| partial.contains(r));
                    }
                }
                LogicOp::Or => {
                    for r in partial {
                        if !results.contains(&r) {
                            results.push(r);
                        }
                    }
                    first = false;
                }
            }
        }
        Ok(results)
    }

    fn apply_condition<'a>(value: &'a Value, cond: &FilterCondition) -> Result<Vec<&'a Value>, JsonError> {
        let parent = if cond.parent_path.is_empty() {
            Some(value)
        } else {
            Self::query(value, &cond.parent_path)?
        };

        let mut results = Vec::new();
        if let Some(p) = parent {
            if let Value::Array(arr) = p {
                for item in arr {
                    if let Value::Object(obj) = item {
                        if let Some(field_value) = obj.get(&cond.field) {
                            if value_matches(&cond.op, &cond.value, field_value) {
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

/// Filter operators.
#[derive(Debug, Clone, PartialEq)]
pub enum FilterOp {
    Eq,
    NotEq,
    Gt,
    Lt,
    Gte,
    Lte,
}

/// Logic operator between conditions.
#[derive(Debug, Clone, PartialEq)]
enum LogicOp {
    And,
    Or,
}

/// A parsed filter condition.
#[derive(Debug, Clone)]
struct FilterCondition {
    parent_path: String,
    field: String,
    op: FilterOp,
    value: String,
    logic: LogicOp,
}

fn parse_conditions(filter: &str) -> Result<Vec<FilterCondition>, JsonError> {
    let mut conditions = Vec::new();
    let parts: Vec<&str> = filter.split_whitespace().collect();
    let mut logic = LogicOp::And;

    let mut i = 0;
    while i < parts.len() {
        let part = parts[i];
        // Handle AND/OR separators
        if part.eq_ignore_ascii_case("AND") {
            logic = LogicOp::And;
            i += 1;
            continue;
        }
        if part.eq_ignore_ascii_case("OR") {
            logic = LogicOp::Or;
            i += 1;
            continue;
        }

        // Parse condition: path.op=value or pathopvalue
        let (path_and_field, op, value) = parse_single_condition(part)?;

        // Split path from field: path is everything before last dot
        let field = path_and_field
            .rfind('.')
            .map(|p| &path_and_field[p + 1..])
            .unwrap_or(&path_and_field)
            .to_string();
        let parent_path = path_and_field
            .rfind('.')
            .map(|p| &path_and_field[..p])
            .unwrap_or("")
            .to_string();

        conditions.push(FilterCondition {
            parent_path,
            field,
            op,
            value,
            logic: logic.clone(),
        });
        logic = LogicOp::And; // Reset default
        i += 1;
    }

    if conditions.is_empty() {
        return Err(JsonError::InvalidQuery("No valid conditions found".to_string()));
    }
    Ok(conditions)
}

fn parse_single_condition(input: &str) -> Result<(String, FilterOp, String), JsonError> {
    // Find the comparison operator: !=, >=, <=, =, >, <
    // Check multi-char operators first
    for (pattern, op) in &[
        ("!=", FilterOp::NotEq),
        (">=", FilterOp::Gte),
        ("<=", FilterOp::Lte),
    ] {
        if let Some(pos) = input.find(pattern) {
            let path = input[..pos].to_string();
            let value = strip_quotes(&input[pos + pattern.len()..]).to_string();
            return Ok((path, op.clone(), value));
        }
    }
    for (pattern, op) in &[
        ("=", FilterOp::Eq),
        (">", FilterOp::Gt),
        ("<", FilterOp::Lt),
    ] {
        if let Some(pos) = input.find(pattern) {
            let path = input[..pos].to_string();
            let value = strip_quotes(&input[pos + pattern.len()..]).to_string();
            return Ok((path, op.clone(), value));
        }
    }
    Err(JsonError::InvalidQuery(format!("No comparison operator found in: {}", input)))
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
                    tokens.push(PathToken::Key(strip_quotes(&content).to_string()));
                } else {
                    tokens.push(PathToken::Index(
                        content.parse()
                            .map_err(|_| JsonError::InvalidQuery(format!("Invalid bracket index: {}", content)))?));
                }
                i = end + 1;
            }
            ch if ch.is_ascii_digit() => {
                let start = i;
                while i < chars.len() && chars[i].is_ascii_digit() { i += 1; }
                tokens.push(PathToken::Index(
                    chars[start..i].iter().collect::<String>().parse()
                        .map_err(|_| JsonError::InvalidQuery("Invalid index".to_string()))?));
            }
            ch if ch.is_alphanumeric() || ch == '_' || ch == '-' => {
                let start = i;
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '-') { i += 1; }
                tokens.push(PathToken::Key(chars[start..i].iter().collect()));
            }
            ch if ch == '"' || ch == '\'' => {
                let quote = ch;
                let start = i + 1;
                let end = chars[start..].iter().position(|&c| c == quote)
                    .map(|p| start + p)
                    .ok_or_else(|| JsonError::InvalidQuery("Unclosed quote in path".to_string()))?;
                tokens.push(PathToken::Key(chars[start..end].iter().collect()));
                i = end + 1;
            }
            _ => return Err(JsonError::InvalidQuery(format!("Unexpected character in path: '{}'", chars[i]))),
        }
    }
    Ok(tokens)
}

fn strip_quotes(s: &str) -> &str {
    let bytes = s.as_bytes();
    if bytes.len() >= 2 && (bytes[0] == b'"' || bytes[0] == b'\'') && bytes[0] == bytes[bytes.len() - 1] {
        &s[1..s.len() - 1]
    } else {
        s
    }
}

fn value_matches(op: &FilterOp, expected: &str, actual: &Value) -> bool {
    match actual {
        Value::String(s) => compare_str(op, expected, s),
        Value::Number(n) => {
            // Try parsing as i64 first, then f64 for floats
            if let Ok(i) = expected.parse::<i64>() {
                match compare_int_exact(op, i, n) {
                    Some(true) => return true,
                    Some(false) => return false,
                    None => {} // Float, fall through
                }
            }
            // Float comparison (also handles Integer-as-float)
            if let Ok(f) = expected.parse::<f64>() {
                compare_float(op, f, n.as_f64())
            } else {
                false
            }
        }
        Value::Bool(b) => {
            if let Ok(v) = expected.parse::<bool>() {
                match op {
                    FilterOp::Eq => *b == v,
                    FilterOp::NotEq => *b != v,
                    _ => false,
                }
            } else {
                false
            }
        }
        _ => matches!(op, FilterOp::Eq) && match actual {
            Value::Null => expected == "null",
            _ => false,
        },
    }
}

fn compare_str(op: &FilterOp, expected: &str, actual: &str) -> bool {
    match op {
        FilterOp::Eq => actual == expected,
        FilterOp::NotEq => actual != expected,
        FilterOp::Gt => actual.as_bytes() > expected.as_bytes(),
        FilterOp::Lt => actual.as_bytes() < expected.as_bytes(),
        FilterOp::Gte => actual.as_bytes() >= expected.as_bytes(),
        FilterOp::Lte => actual.as_bytes() <= expected.as_bytes(),
    }
}

/// Compare using i64 when both values are integers. Returns None if not applicable.
fn compare_int_exact(op: &FilterOp, expected: i64, actual: &crate::value::Number) -> Option<bool> {
    match actual {
        crate::value::Number::Integer(a) => Some(match op {
            FilterOp::Eq => *a == expected,
            FilterOp::NotEq => *a != expected,
            FilterOp::Gt => *a > expected,
            FilterOp::Lt => *a < expected,
            FilterOp::Gte => *a >= expected,
            FilterOp::Lte => *a <= expected,
        }),
        _ => None, // Float — can't compare with i64 op
    }
}

fn compare_float(op: &FilterOp, expected: f64, actual: f64) -> bool {
    match op {
        FilterOp::Eq => (actual - expected).abs() < f64::EPSILON,
        FilterOp::NotEq => !((actual - expected).abs() < f64::EPSILON),
        FilterOp::Gt => actual > expected,
        FilterOp::Lt => actual < expected,
        FilterOp::Gte => actual >= expected,
        FilterOp::Lte => actual <= expected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Number;
    use std::collections::HashMap;

    fn sample_value() -> Value {
        let mut inner = HashMap::new();
        inner.insert("name".to_string(), Value::String("Alice".to_string()));
        inner.insert("age".to_string(), Value::Number(30.into()));
        let mut obj = HashMap::new();
        obj.insert("user".to_string(), Value::Object(inner));
        obj.insert("items".to_string(), Value::Array(vec![
            Value::String("a".to_string()), Value::String("b".to_string()),
        ]));
        Value::Object(obj)
    }

    fn make_items(data: Vec<Vec<(&str, Value)>>) -> Value {
        let items: Vec<Value> = data.into_iter().map(|fields| {
            let mut obj = HashMap::new();
            for (k, v) in fields { obj.insert(k.to_string(), v); }
            Value::Object(obj)
        }).collect();
        let mut root = HashMap::new();
        root.insert("items".to_string(), Value::Array(items));
        Value::Object(root)
    }

    #[test] fn test_query_simple() { assert!(Query::query(&sample_value(), "user").unwrap().is_some()); }
    #[test] fn test_query_nested() { assert_eq!(Query::query(&sample_value(), "user.name").unwrap(), Some(&Value::String("Alice".to_string()))); }
    #[test] fn test_query_array_index() { assert_eq!(Query::query(&sample_value(), "items.0").unwrap(), Some(&Value::String("a".to_string()))); }
    #[test] fn test_query_bracket() { assert_eq!(Query::query(&sample_value(), "items[1]").unwrap(), Some(&Value::String("b".to_string()))); }
    #[test] fn test_query_quoted_key() {
        let mut obj = HashMap::new();
        obj.insert("key with spaces".to_string(), Value::Number(99.into()));
        assert_eq!(Query::query(&Value::Object(obj), r#""key with spaces""#).unwrap(), Some(&Value::Number(99.into())));
    }
    #[test] fn test_query_empty() {
        let v = sample_value();
        assert_eq!(Query::query(&v, "").unwrap(), Some(&v));
    }

    // Filter tests
    #[test] fn test_filter_eq() {
        let v = make_items(vec![
            vec![("name", Value::String("test".to_string())), ("val", Value::Number(1.into()))],
            vec![("name", Value::String("other".to_string())), ("val", Value::Number(2.into()))],
        ]);
        assert_eq!(Query::filter(&v, "items.name=test").unwrap().len(), 1);
    }
    #[test] fn test_filter_neq() {
        let v = make_items(vec![
            vec![("name", Value::String("a".to_string()))],
            vec![("name", Value::String("b".to_string()))],
        ]);
        assert_eq!(Query::filter(&v, "items.name!=a").unwrap().len(), 1);
    }
    #[test] fn test_filter_gt_int() {
        let v = make_items(vec![
            vec![("age", Value::Number(20.into()))],
            vec![("age", Value::Number(30.into()))],
            vec![("age", Value::Number(18.into()))],
        ]);
        assert_eq!(Query::filter(&v, "items.age>18").unwrap().len(), 2);
    }
    #[test] fn test_filter_gte_int() {
        let v = make_items(vec![
            vec![("age", Value::Number(18.into()))],
            vec![("age", Value::Number(20.into()))],
        ]);
        assert_eq!(Query::filter(&v, "items.age>=18").unwrap().len(), 2);
    }
    #[test] fn test_filter_lt_float() {
        let v = make_items(vec![
            vec![("price", Value::Number(Number::Float(9.99)))],
            vec![("price", Value::Number(Number::Float(19.99)))],
        ]);
        assert_eq!(Query::filter(&v, "items.price<10").unwrap().len(), 1);
    }
    #[test] fn test_filter_lte() {
        let v = make_items(vec![
            vec![("score", Value::Number(100.into()))],
            vec![("score", Value::Number(50.into()))],
        ]);
        assert_eq!(Query::filter(&v, "items.score<=50").unwrap().len(), 1);
    }
    #[test] fn test_filter_bool() {
        let v = make_items(vec![
            vec![("active", Value::Bool(true)), ("id", Value::Number(1.into()))],
            vec![("active", Value::Bool(false)), ("id", Value::Number(2.into()))],
        ]);
        assert_eq!(Query::filter(&v, "items.active=true").unwrap().len(), 1);
    }
    #[test] fn test_filter_bool_neq() {
        let v = make_items(vec![
            vec![("active", Value::Bool(true))],
            vec![("active", Value::Bool(false))],
        ]);
        assert_eq!(Query::filter(&v, "items.active!=true").unwrap().len(), 1);
    }
    #[test] fn test_filter_and() {
        let v = make_items(vec![
            vec![("age", Value::Number(25.into())), ("active", Value::Bool(true))],
            vec![("age", Value::Number(30.into())), ("active", Value::Bool(false))],
            vec![("age", Value::Number(20.into())), ("active", Value::Bool(true))],
        ]);
        assert_eq!(Query::filter(&v, "items.age>18 AND items.active=true").unwrap().len(), 2);
    }
    #[test] fn test_filter_or() {
        let v = make_items(vec![
            vec![("tag", Value::String("rust".to_string()))],
            vec![("tag", Value::String("go".to_string()))],
            vec![("tag", Value::String("python".to_string()))],
        ]);
        assert_eq!(Query::filter(&v, "items.tag=rust OR items.tag=go").unwrap().len(), 2);
    }
    #[test] fn test_filter_str_compare() {
        let v = make_items(vec![
            vec![("code", Value::String("A-001".to_string()))],
            vec![("code", Value::String("B-001".to_string()))],
        ]);
        // Lexicographic comparison
        assert_eq!(Query::filter(&v, "items.code>\"A\"").unwrap().len(), 2);
    }
    #[test] fn test_filter_empty() {
        let v = make_items(vec![
            vec![("name", Value::String("Alice".to_string()))],
        ]);
        assert_eq!(Query::filter(&v, "items.name=Bob").unwrap().len(), 0);
    }
    #[test] fn test_filter_or_overlap() {
        // OR with overlapping results should not duplicate
        let v = make_items(vec![
            vec![("tag", Value::String("rust".to_string())), ("val", Value::Number(1.into()))],
            vec![("tag", Value::String("go".to_string())), ("val", Value::Number(2.into()))],
        ]);
        let r = Query::filter(&v, "items.val>0 OR items.tag=rust").unwrap();
        assert_eq!(r.len(), 2);
    }
    #[test] fn test_filter_nonexistent_field() {
        let v = make_items(vec![vec![("name", Value::String("a".to_string()))]]);
        assert_eq!(Query::filter(&v, "items.nope=1").unwrap().len(), 0);
    }
    #[test] fn test_filter_int_float_mix() {
        // Filter with integer value matching float field
        let v = make_items(vec![
            vec![("val", Value::Number(Number::Float(10.0)))],
            vec![("val", Value::Number(Number::Float(20.0)))],
        ]);
        assert_eq!(Query::filter(&v, "items.val>15").unwrap().len(), 1);
    }
}
