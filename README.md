# jsonparse

A Rust JSON parser and CLI query tool. Parses standard JSON, JSON5, validates schemas, applies patches — all from scratch with no `serde` dependency.

## Quick start

```bash
# Build
cargo build

# Parse and pretty-print
echo '{"name":"Alice","age":30}' | jsonparse

# Query by path
echo '{"user":{"name":"Bob"}}' | jsonparse user.name   # -> "Bob"

# Query by bracket notation
echo '{"items":["a","b"]}' | jsonparse items[0]         # -> "a"

# Filter with comparison operators
echo '{"items":[{"age":20},{"age":15}]}' | jsonparse 'items.age>18'

# Filter with AND/OR
echo '{"items":[{"a":1,"b":2},{"a":3,"b":4}]}' | jsonparse 'items.a=1 OR items.b=4'

# Read from file
jsonparse --file data.json user.name

# Raw output (no quotes around strings)
echo '{"name":"Alice"}' | jsonparse -r name             # -> Alice

# JSON5 input (comments, unquoted keys, trailing commas)
jsonparse --file config.json5
```

## Features

### Parsers
- **Standard JSON** — recursive descent parser, all types, unicode escapes, depth limit (256)
- **JSON5** — comments (`//`, `/* */`), unquoted keys, single-quoted strings, hex numbers, trailing commas, `Infinity`/`NaN`, `.5`/`5.`

### Query engine
- Dot notation: `user.name`, `items.0`
- Bracket notation: `users[0]`, `data["key with space"]`
- Comparison operators: `=`, `!=`, `>`, `<`, `>=`, `<=`
- Logical operators: `AND`, `OR`
- String lexicographic comparison

### Output
- Colored pretty-print (default) or plain with `--no-color`
- Sorted keys by default, `--sort-keys` to enable, `pretty_print_opts(value, indent, false)` for insertion order
- Raw output (`-r`) for piping

### RFC 6902 JSON Patch
```rust
use jsonparse::{parse, apply_patch};
let mut value = parse(r#"{"a":1}"#).unwrap();
let patch = parse(r#"[{"op":"replace","path":"/a","value":42}]"#).unwrap();
apply_patch(&mut value, &patch).unwrap();
assert_eq!(value.get("a").unwrap().as_i64(), Some(42));
```

### JSON Schema validation
```rust
use jsonparse::{parse, validate_schema};
let schema = parse(r#"{"type":"string","minLength":3}"#).unwrap();
assert!(validate_schema(&Value::String("hi".into()), &schema).is_err());
assert!(validate_schema(&Value::String("hello".into()), &schema).is_ok());
```

### Other
- NDJSON via `-l` / `--lines`
- Streaming lexer via `Lexer::new(input)`
- `Number` type preserves integer precision: `Number::Integer(i64)` / `Number::Float(f64)`
- `Value` derives `Eq`
- Mutable value access: `as_array_mut()`, `get_mut()`, etc.

## CLI reference

```
echo '...' | jsonparse [OPTIONS] [QUERY]
jsonparse --file PATH [OPTIONS] [QUERY]
```

| Flag | Description |
|------|-------------|
| `-h`, `--help` | Show help |
| `-f`, `--file PATH` | Read from file instead of stdin |
| `-r`, `--raw-output` | Output strings without quotes |
| `--no-color` | Disable colored output |
| `--sort-keys` | Sort object keys in output (default) |
| `-l`, `--lines` | Parse as JSON Lines (NDJSON) |

## Library API

```rust
use jsonparse::{parse, parse_json5, pretty_print, Query, apply_patch, validate_schema, Number, Value};

// Parse
let v = parse(r#"{"hello":"world"}"#)?;
let v = parse_json5("{hello:'world'}")?;

// Query
let result = Query::query(&v, "hello")?;

// Filter
let results = Query::filter(&v, "items.age>18 AND items.active=true")?;

// Pretty-print
println!("{}", pretty_print(&v, 2));

// JSON Patch (RFC 6902)
apply_patch(&mut v, &patch)?;

// JSON Schema
validate_schema(&v, &schema)?;
```

## Architecture

```
jsonparse/
├── src/
│   ├── value.rs    # Value enum, Number (Integer/Float), escape_string
│   ├── lexer.rs    # Standard JSON tokenizer (Lexer, Token)
│   ├── parser.rs   # Recursive descent parser (MAX_DEPTH=256)
│   ├── query.rs    # Path queries, filter engine (comparison, AND/OR)
│   ├── json5.rs    # JSON5 lexer + parser
│   ├── patch.rs    # RFC 6902 JSON Patch (add/remove/replace/move/copy/test)
│   ├── schema.rs   # JSON Schema validation
│   ├── error.rs    # Error types with line:column locations
│   ├── lib.rs      # Public API re-exports, pretty_print
│   ├── cli.rs      # CLI logic
│   └── main.rs     # CLI entrypoint
├── benches/        # 7 criterion benchmarks
├── fuzz/           # cargo-fuzz target
└── tests/          # 23 CLI integration tests
```

## Development

```bash
cargo test                    # 148 tests (125 unit + 23 integration)
cargo test --lib -- query     # run query module tests
cargo bench                   # run benchmarks
cargo +nightly fuzz run parse_fuzz  # fuzz parser
```

## Dependencies

Runtime: `anyhow`, `thiserror`, `colored`. Dev: `criterion`, `assert_cmd`, `predicates`, `tempfile`. No `serde`/`serde_json`.
