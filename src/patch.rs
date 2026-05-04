use crate::value::Value;

/// Errors that can occur during JSON Patch operations.
#[derive(Debug, Clone)]
pub enum JsonPatchError {
    InvalidOperation(String),
    InvalidPath(String),
    PathNotFound(String),
    TestFailed { path: String, expected: Value, actual: Value },
    MissingField(String),
}

impl std::fmt::Display for JsonPatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidOperation(s) => write!(f, "Invalid operation: {}", s),
            Self::InvalidPath(s) => write!(f, "Invalid path: {}", s),
            Self::PathNotFound(s) => write!(f, "Path not found: {}", s),
            Self::TestFailed { path, expected, actual } =>
                write!(f, "Test failed at {}: expected {} got {}", path, expected, actual),
            Self::MissingField(s) => write!(f, "Missing field in operation: {}", s),
        }
    }
}

/// Parse a JSON Pointer path (RFC 6901).
/// "/foo/0/bar" -> vec!["foo", "0", "bar"]
/// "~0" is ~, "~1" is /
fn parse_pointer(path: &str) -> Result<Vec<String>, JsonPatchError> {
    if path.is_empty() { return Ok(vec![]); }
    if !path.starts_with('/') { return Err(JsonPatchError::InvalidPath(path.to_string())); }
    path[1..].split('/')
        .map(|seg| seg.replace("~1", "/").replace("~0", "~"))
        .map(|s| Ok(s))
        .collect()
}

/// Resolve a JSON Pointer path within a value (mutable).
fn resolve_mut<'a>(value: &'a mut Value, segments: &[String]) -> Result<&'a mut Value, JsonPatchError> {
    let mut current = value;
    for seg in segments {
        current = match current {
            Value::Object(obj) => {
                obj.get_mut(seg).ok_or_else(|| JsonPatchError::PathNotFound(format!("/{}", segments.join("/"))))?
            }
            Value::Array(arr) => {
                let idx: usize = seg.parse().map_err(|_| JsonPatchError::InvalidPath(seg.clone()))?;
                arr.get_mut(idx).ok_or_else(|| JsonPatchError::PathNotFound(format!("/{}", segments.join("/"))))?
            }
            _ => return Err(JsonPatchError::PathNotFound(format!("/{}", segments.join("/")))),
        };
    }
    Ok(current)
}

/// Resolve a JSON Pointer path within a value (immutable).
fn resolve_ref<'a>(value: &'a Value, segments: &[String]) -> Result<&'a Value, JsonPatchError> {
    let mut current = value;
    for seg in segments {
        current = match current {
            Value::Object(obj) => obj.get(seg).ok_or_else(|| JsonPatchError::PathNotFound(format!("/{}", segments.join("/"))))?,
            Value::Array(arr) => {
                let idx: usize = seg.parse().map_err(|_| JsonPatchError::InvalidPath(seg.clone()))?;
                arr.get(idx).ok_or_else(|| JsonPatchError::PathNotFound(format!("/{}", segments.join("/"))))?
            }
            _ => return Err(JsonPatchError::PathNotFound(format!("/{}", segments.join("/")))),
        };
    }
    Ok(current)
}

/// Apply a JSON Patch (RFC 6902) to a JSON value.
pub fn apply_patch(value: &mut Value, patch: &Value) -> Result<(), JsonPatchError> {
    let ops = patch.as_array().ok_or_else(|| JsonPatchError::InvalidOperation("patch must be an array".to_string()))?;

    for op_val in ops {
        let obj = op_val.as_object().ok_or_else(|| JsonPatchError::InvalidOperation("each operation must be an object".to_string()))?;
        let op_name = obj.get("op").and_then(|v| v.as_str()).ok_or_else(|| JsonPatchError::MissingField("op".to_string()))?;
        let path = obj.get("path").and_then(|v| v.as_str()).ok_or_else(|| JsonPatchError::MissingField("path".to_string()))?;
        let segments = parse_pointer(path)?;

        match op_name {
            "add" => {
                let add_value = obj.get("value").ok_or_else(|| JsonPatchError::MissingField("value".to_string()))?.clone();
                if segments.is_empty() {
                    *value = add_value;
                } else {
                    let parent_segs = &segments[..segments.len() - 1];
                    let last = &segments[segments.len() - 1];

                    if parent_segs.is_empty() {
                        // Direct child of root
                        apply_add(value, last, add_value)?;
                    } else {
                        let parent = resolve_mut(value, parent_segs)?;
                        apply_add(parent, last, add_value)?;
                    }
                }
            }
            "remove" => {
                if segments.is_empty() { return Err(JsonPatchError::InvalidPath("cannot remove root".to_string())); }
                let parent_segs = &segments[..segments.len() - 1];
                let last = &segments[segments.len() - 1];
                if parent_segs.is_empty() {
                    apply_remove(value, last)?;
                } else {
                    let parent = resolve_mut(value, parent_segs)?;
                    apply_remove(parent, last)?;
                }
            }
            "replace" => {
                let replace_value = obj.get("value").ok_or_else(|| JsonPatchError::MissingField("value".to_string()))?.clone();
                let target = resolve_mut(value, &segments)?;
                *target = replace_value;
            }
            "move" => {
                let from = obj.get("from").and_then(|v| v.as_str()).ok_or_else(|| JsonPatchError::MissingField("from".to_string()))?;
                let from_segs = parse_pointer(from)?;
                // Copy the value
                let moved_value = resolve_ref(value, &from_segs)?.clone();
                // Remove from source
                if from_segs.is_empty() { return Err(JsonPatchError::InvalidPath("cannot move root".to_string())); }
                let from_parent = &from_segs[..from_segs.len() - 1];
                let from_last = &from_segs[from_segs.len() - 1];
                if from_parent.is_empty() {
                    apply_remove(value, from_last)?;
                } else {
                    let parent = resolve_mut(value, from_parent)?;
                    apply_remove(parent, from_last)?;
                }
                // Add at target
                if segments.is_empty() { *value = moved_value; }
                else {
                    let parent = &segments[..segments.len() - 1];
                    let last = &segments[segments.len() - 1];
                    if parent.is_empty() { apply_add(value, last, moved_value)?; }
                    else { let p = resolve_mut(value, parent)?; apply_add(p, last, moved_value)?; }
                }
            }
            "copy" => {
                let from = obj.get("from").and_then(|v| v.as_str()).ok_or_else(|| JsonPatchError::MissingField("from".to_string()))?;
                let from_segs = parse_pointer(from)?;
                let copied = resolve_ref(value, &from_segs)?.clone();
                if segments.is_empty() { *value = copied; }
                else {
                    let parent = &segments[..segments.len() - 1];
                    let last = &segments[segments.len() - 1];
                    if parent.is_empty() { apply_add(value, last, copied)?; }
                    else { let p = resolve_mut(value, parent)?; apply_add(p, last, copied)?; }
                }
            }
            "test" => {
                let test_value = obj.get("value").ok_or_else(|| JsonPatchError::MissingField("value".to_string()))?;
                let actual = resolve_ref(value, &segments)?;
                if actual != test_value {
                    return Err(JsonPatchError::TestFailed {
                        path: path.to_string(),
                        expected: test_value.clone(),
                        actual: actual.clone(),
                    });
                }
            }
            _ => return Err(JsonPatchError::InvalidOperation(format!("unknown op: {}", op_name))),
        }
    }
    Ok(())
}

fn apply_add(parent: &mut Value, key: &str, val: Value) -> Result<(), JsonPatchError> {
    match parent {
        Value::Object(obj) => { obj.insert(key.to_string(), val); Ok(()) }
        Value::Array(arr) => {
            if key == "-" { arr.push(val); }
            else {
                let idx: usize = key.parse().map_err(|_| JsonPatchError::InvalidPath(key.to_string()))?;
                if idx > arr.len() { return Err(JsonPatchError::PathNotFound(format!("index {} out of bounds", idx))); }
                arr.insert(idx, val);
            }
            Ok(())
        }
        _ => Err(JsonPatchError::InvalidPath(format!("cannot add to non-container at key {}", key))),
    }
}

fn apply_remove(parent: &mut Value, key: &str) -> Result<(), JsonPatchError> {
    match parent {
        Value::Object(obj) => {
            obj.remove(key).ok_or_else(|| JsonPatchError::PathNotFound(key.to_string()))?;
            Ok(())
        }
        Value::Array(arr) => {
            let idx: usize = key.parse().map_err(|_| JsonPatchError::InvalidPath(key.to_string()))?;
            if idx >= arr.len() { return Err(JsonPatchError::PathNotFound(format!("index {} out of bounds", idx))); }
            arr.remove(idx);
            Ok(())
        }
        _ => Err(JsonPatchError::InvalidPath(format!("cannot remove from non-container at key {}", key))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn patch(input: &str, patch_str: &str) -> Result<Value, String> {
        let mut value = parse(input).map_err(|e| format!("{}", e))?;
        let patch_val = parse(patch_str).map_err(|e| format!("{}", e))?;
        apply_patch(&mut value, &patch_val).map_err(|e| format!("{}", e))?;
        Ok(value)
    }

    #[test] fn test_add_root() {
        let v = patch("{}", r#"[{"op":"add","path":"/a","value":1}]"#).unwrap();
        assert_eq!(v.get("a").unwrap().as_i64(), Some(1));
    }
    #[test] fn test_add_nested() {
        let v = patch(r#"{"x":{"y":{}}}"#, r#"[{"op":"add","path":"/x/y/z","value":99}]"#).unwrap();
        assert_eq!(v.get("x").unwrap().get("y").unwrap().get("z").unwrap().as_i64(), Some(99));
    }
    #[test] fn test_remove() {
        let v = patch(r#"{"a":1,"b":2}"#, r#"[{"op":"remove","path":"/a"}]"#).unwrap();
        assert!(v.get("a").is_none());
        assert_eq!(v.get("b").unwrap().as_i64(), Some(2));
    }
    #[test] fn test_replace() {
        let v = patch(r#"{"a":1}"#, r#"[{"op":"replace","path":"/a","value":42}]"#).unwrap();
        assert_eq!(v.get("a").unwrap().as_i64(), Some(42));
    }
    #[test] fn test_test_ok() {
        let mut v = parse(r#"{"a":1}"#).unwrap();
        let p = parse(r#"[{"op":"test","path":"/a","value":1}]"#).unwrap();
        assert!(apply_patch(&mut v, &p).is_ok());
    }
    #[test] fn test_test_fail() {
        let mut v = parse(r#"{"a":1}"#).unwrap();
        let p = parse(r#"[{"op":"test","path":"/a","value":2}]"#).unwrap();
        assert!(apply_patch(&mut v, &p).is_err());
    }
    #[test] fn test_move_op() {
        let v = patch(r#"{"a":1,"b":2}"#, r#"[{"op":"move","from":"/a","path":"/c"}]"#).unwrap();
        assert!(v.get("a").is_none());
        assert_eq!(v.get("c").unwrap().as_i64(), Some(1));
    }
    #[test] fn test_copy_op() {
        let v = patch(r#"{"a":1}"#, r#"[{"op":"copy","from":"/a","path":"/b"}]"#).unwrap();
        assert_eq!(v.get("a").unwrap().as_i64(), Some(1));
        assert_eq!(v.get("b").unwrap().as_i64(), Some(1));
    }
    #[test] fn test_array_add() {
        let v = patch(r#"{"arr":[1,2]}"#, r#"[{"op":"add","path":"/arr/1","value":99}]"#).unwrap();
        let arr = v.get("arr").unwrap().as_array().unwrap();
        assert_eq!(arr[1].as_i64(), Some(99));
    }
    #[test] fn test_array_remove() {
        let v = patch(r#"{"arr":[1,2,3]}"#, r#"[{"op":"remove","path":"/arr/1"}]"#).unwrap();
        let arr = v.get("arr").unwrap().as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0].as_i64(), Some(1));
        assert_eq!(arr[1].as_i64(), Some(3));
    }
    #[test] fn test_pointer_escape() {
        let v = patch(r#"{"a/b":0}"#, r#"[{"op":"replace","path":"/a~1b","value":99}]"#).unwrap();
        assert_eq!(v.get("a/b").unwrap().as_i64(), Some(99));
    }
    #[test] fn test_add_array_dash() {
        let v = patch(r#"{"arr":[1]}"#, r#"[{"op":"add","path":"/arr/-","value":2}]"#).unwrap();
        let arr = v.get("arr").unwrap().as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[1].as_i64(), Some(2));
    }
    #[test] fn test_invalid_op() {
        let mut v = parse(r#"{"a":1}"#).unwrap();
        let p = parse(r#"[{"op":"unknown","path":"/a"}]"#).unwrap();
        assert!(apply_patch(&mut v, &p).is_err());
    }
}
