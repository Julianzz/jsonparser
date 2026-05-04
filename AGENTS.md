# AGENTS.md

Rust JSON parser library + CLI. Edition 2024.

## Architecture

```
lib crate (jsonparse)          bin crate (jsonparse)
├── value.rs   (Value, Number)  main.rs → cli.rs
├── lexer.rs   (Lexer, Token)   (uses lib via `jsonparse::`)
├── parser.rs  (parse, MAX_DEPTH=256)
├── query.rs   (Query: dot/bracket paths, comparison filters, AND/OR)
├── json5.rs   (parse_json5: comments, unquoted keys, hex, trailing commas)
├── patch.rs   (apply_patch: RFC 6902 add/remove/replace/move/copy/test)
├── schema.rs  (validate_schema: type/properties/required/items/enum/min-max)
├── error.rs   (JsonError, Location)
└── lib.rs     (re-exports, pretty_print/pretty_print_opts)
```

## Commands

```bash
cargo test                    # all 135 tests (115 lib + 20 integration)
cargo test --lib              # lib tests only
cargo test --lib -- query     # run query module tests
cargo test integration_tests  # CLI integration tests (needs binary build first)
cargo bench                   # 7 criterion benchmarks
cargo +nightly fuzz run parse_fuzz   # fuzz parser (needs nightly toolchain)
```

## Custom types — get these right

`Number` is a custom enum, NOT `f64`:
```rust
use jsonparse::{Number, Value};
let n = Value::Number(Number::Integer(42));  // or: 42.into()
let f = Value::Number(Number::Float(3.14));
```

Tests often need `use crate::Number;` — the compiler will tell you if missing.

`Value` derives `Eq` (via custom `Number` impl). Compare with `==`, not `PartialEq` workarounds.

## Edition 2024 match ergonomics

Match arms on `&Value` / `&mut Value` in Rust 2024 **auto-borrow** inner fields. Drop `ref` / `ref mut` modifiers — they're errors:
```rust
// Correct (2024):
match value { Value::Object(obj) => obj.get("key"), _ => None }
// Wrong (pre-2024 style):
match value { Value::Object(ref obj) => obj.get("key"), _ => None }
```

## Pretty-print

Keys sorted by default. Use `pretty_print_opts(value, indent, false)` to preserve insertion order.

## Integration tests

Uses `assert_cmd`. Must have built the binary at least once for `cargo test` to pass:
```bash
cargo build && cargo test
```

## Dependencies (minimal)

Runtime: `anyhow`, `thiserror`, `colored`. Dev: `criterion`, `assert_cmd`, `predicates`, `tempfile`.
No `serde` / `serde_json` — this is a from-scratch parser.
