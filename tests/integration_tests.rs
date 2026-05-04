use assert_cmd::Command;
use predicates::prelude::*;

#[test] fn test_cli_parse_and_pretty_print() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.write_stdin(r#"{"name": "Alice", "age": 30}"#);
    cmd.assert().success()
        .stdout(predicate::str::contains("\"name\":")).stdout(predicate::str::contains("\"Alice\""));
}
#[test] fn test_cli_query_simple() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("name"); cmd.write_stdin(r#"{"name": "Bob", "value": 42}"#);
    cmd.assert().success().stdout(predicate::str::contains("Bob"));
}
#[test] fn test_cli_query_nested() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("user.name"); cmd.write_stdin(r#"{"user": {"name": "Charlie", "age": 25}}"#);
    cmd.assert().success().stdout(predicate::str::contains("Charlie"));
}
#[test] fn test_cli_query_array_index() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("items.1"); cmd.write_stdin(r#"{"items": ["first", "second", "third"]}"#);
    cmd.assert().success().stdout(predicate::str::contains("second"));
}
#[test] fn test_cli_query_bracket() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("items[0]"); cmd.write_stdin(r#"{"items": ["first", "second"]}"#);
    cmd.assert().success().stdout(predicate::str::contains("first"));
}
#[test] fn test_cli_filter() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("items.name=test"); cmd.write_stdin(r#"{"items":[{"name":"test","value":1},{"name":"other","value":2}]}"#);
    cmd.assert().success().stdout(predicate::str::contains("test"));
}
#[test] fn test_cli_empty_input() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.write_stdin(""); cmd.assert().failure().stderr(predicate::str::contains("No input provided"));
}
#[test] fn test_cli_invalid_json() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.write_stdin("not json"); cmd.assert().failure().stderr(predicate::str::contains("Failed to parse JSON"));
}
#[test] fn test_cli_complex_json() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.write_stdin(r#"{"users":[{"id":1}],"meta":{"total":1}}"#);
    cmd.assert().success().stdout(predicate::str::contains("\"users\":")).stdout(predicate::str::contains("\"meta\":"));
}
#[test] fn test_cli_query_null() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("missing"); cmd.write_stdin(r#"{"name":"test"}"#);
    cmd.assert().success().stdout(predicate::str::contains("null"));
}
#[test] fn test_cli_help() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("--help"); cmd.assert().success().stdout(predicate::str::contains("USAGE"));
}
#[test] fn test_cli_unicode() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.write_stdin(r#"{"message": "Hello 世界"}"#);
    cmd.assert().success().stdout(predicate::str::contains("Hello 世界"));
}
#[test] fn test_cli_filter_empty_result() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("items.name=nonexistent"); cmd.write_stdin(r#"{"items":[{"name":"test"}]}"#);
    cmd.assert().success().stdout(predicate::str::contains("[")).stdout(predicate::str::contains("]"));
}
#[test] fn test_cli_filter_bool() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("items.active=true"); cmd.write_stdin(r#"{"items":[{"active":true,"name":"A"},{"active":false,"name":"B"}]}"#);
    cmd.assert().success().stdout(predicate::str::contains("A"));
}
#[test] fn test_cli_deeply_nested() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("a.b.c.d"); cmd.write_stdin(r#"{"a":{"b":{"c":{"d":99}}}}"#);
    cmd.assert().success().stdout(predicate::str::contains("99"));
}
#[test] fn test_cli_no_color() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("--no-color"); cmd.write_stdin(r#"{"name":"test"}"#);
    cmd.assert().success().stdout(predicate::str::contains("test"));
}
#[test] fn test_cli_raw_output_string() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("-r"); cmd.arg("name"); cmd.write_stdin(r#"{"name":"Alice"}"#);
    cmd.assert().success();
}
#[test] fn test_cli_file_input() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("--file"); cmd.arg("Cargo.toml");
    cmd.assert().failure().stderr(predicate::str::contains("Failed to parse JSON"));
}
#[test] fn test_cli_ndjson() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("-l"); cmd.write_stdin(r#"{"a":1}
{"b":2}"#);
    cmd.assert().success().stdout(predicate::str::contains("1")).stdout(predicate::str::contains("2"));
}
#[test] fn test_cli_leading_zero_error() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.write_stdin("{\"a\":01}");
    cmd.assert().failure().stderr(predicate::str::contains("Leading zeros"));
}
#[test] fn test_cli_sort_keys() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("--sort-keys"); cmd.write_stdin(r#"{"b":2,"a":1}"#);
    cmd.assert().success();
}
#[test] fn test_cli_comparison_gt() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("items.age>18"); cmd.write_stdin(r#"{"items":[{"age":20},{"age":15}]}"#);
    cmd.assert().success().stdout(predicate::str::contains("20"));
}
#[test] fn test_cli_filter_or() {
    let mut cmd = Command::cargo_bin("jsonparse").unwrap();
    cmd.arg("items.tag=rust OR items.tag=go");
    cmd.write_stdin(r#"{"items":[{"tag":"rust"},{"tag":"go"},{"tag":"py"}]}"#);
    cmd.assert().success().stdout(predicate::str::contains("rust")).stdout(predicate::str::contains("go"));
}
