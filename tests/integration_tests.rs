use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn test_cli_parse_and_pretty_print() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.write_stdin(r#"{"name": "Alice", "age": 30}"#);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("\"name\":"))
        .stdout(predicate::str::contains("\"Alice\""))
        .stdout(predicate::str::contains("\"age\":"))
        .stdout(predicate::str::contains("30"));
}

#[test]
fn test_cli_query_simple() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("name");
    cmd.write_stdin(r#"{"name": "Bob", "value": 42}"#);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Bob"));
}

#[test]
fn test_cli_query_nested() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("user.name");
    cmd.write_stdin(r#"{"user": {"name": "Charlie", "age": 25}}"#);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Charlie"));
}

#[test]
fn test_cli_query_array_index() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("items.1");
    cmd.write_stdin(r#"{"items": ["first", "second", "third"]}"#);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("second"));
}

#[test]
fn test_cli_filter() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("items.name=test");
    cmd.write_stdin(r#"{"items": [{"name": "test", "value": 1}, {"name": "other", "value": 2}]}"#);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("\"name\":"))
        .stdout(predicate::str::contains("test"))
        .stdout(predicate::str::contains("1"));
}

#[test]
fn test_cli_empty_input() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.write_stdin("");
    cmd.assert()
        .failure()
        .stderr(predicate::str::contains("No input provided"));
}

#[test]
fn test_cli_invalid_json() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.write_stdin("not json");
    cmd.assert()
        .failure()
        .stderr(predicate::str::contains("Failed to parse JSON"));
}

#[test]
fn test_cli_complex_json() {
    let input = r#"{
        "users": [
            {"id": 1, "name": "Alice", "active": true},
            {"id": 2, "name": "Bob", "active": false}
        ],
        "meta": {
            "total": 2,
            "page": 1
        }
    }"#;

    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.write_stdin(input);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("\"users\""))
        .stdout(predicate::str::contains("\"meta\""));
}

#[test]
fn test_cli_query_null() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("missing");
    cmd.write_stdin(r#"{"name": "test"}"#);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("null"));
}

#[test]
fn test_cli_help() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("--help");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("USAGE"))
        .stdout(predicate::str::contains("QUERIES"));
}

#[test]
fn test_cli_nested_array() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.write_stdin(r#"{"matrix": [[1, 2], [3, 4]]}"#);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("1"))
        .stdout(predicate::str::contains("2"))
        .stdout(predicate::str::contains("3"))
        .stdout(predicate::str::contains("4"));
}

#[test]
fn test_cli_unicode() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.write_stdin(r#"{"message": "Hello 世界"}"#);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Hello 世界"));
}

#[test]
fn test_cli_filter_empty_result() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("items.name=nonexistent");
    cmd.write_stdin(r#"{"items": [{"name": "test", "value": 1}]}"#);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("["))
        .stdout(predicate::str::contains("]"));
}

#[test]
fn test_cli_filter_bool() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("items.active=true");
    cmd.write_stdin(r#"{"items": [{"active": true, "name": "A"}, {"active": false, "name": "B"}]}"#);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("\"name\":"))
        .stdout(predicate::str::contains("A"));
}

#[test]
fn test_cli_special_chars_string() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.write_stdin(r#"{"text": "hello
world"}"#);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("hello"))
        .stdout(predicate::str::contains("world"));
}

#[test]
fn test_cli_deeply_nested() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("a.b.c.d");
    cmd.write_stdin(r#"{"a": {"b": {"c": {"d": 99}}}}"#);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("99"));
}
