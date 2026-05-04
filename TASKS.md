# Performance Optimization Tasks

## Done ✅
- [x] Eliminate `Token::clone()` in `parse_value` — match on `&self.current` instead
- [x] `format!()` → `push_str` in pretty-print — avoid per-value allocation
- [x] ASCII whitespace check in lexer — `matches!` macro vs `ch.is_whitespace()`
- [x] `escape_string_into` — zero-copy string escaping to output buffer

## P0 — High Impact, Low Effort

### 1. String token borrow input (`lexer.rs`, `parser.rs`)
- **File**: `src/lexer.rs` line 13, `src/parser.rs` lines 62, 97
- **Expected**: 20-40% faster parsing for JSON with strings
- **Current**: `Token::String(String)` allocates a full String for every token
- **Fix**: Change to `Token::Str(&'input str)` to borrow from input. Parser clones only when building `Value::String`
- **Risk**: Token gets a lifetime, small API change

### 2. Lazy error formatting in parser (`parser.rs`)
- **File**: `src/parser.rs` lines 37-42, 48-51, 65
- **Expected**: 5-10% faster on success path
- **Current**: `format!("{:?}", ...)` runs even on successful parse (in `expect()`)
- **Fix**: Use discriminant check first, only format on actual mismatch
- **Risk**: None, pure optimization

## P1 — Medium Impact, Very Low Effort

### 3. HashMap pre-size with capacity (`parser.rs`)
- **File**: `src/parser.rs` line 93 (`let mut map = HashMap::new()`)
- **Expected**: 5-15% faster object parsing
- **Fix**: `HashMap::with_capacity(8)` — avoids first rehash for small objects
- **Risk**: None

### 4. Skip sort when not sorting (`lib.rs`)
- **File**: `src/lib.rs` line 57 (`if sort_keys { keys.sort() }`)
- **Expected**: 15-30% faster pretty-print when `sort_keys=false`
- **Current**: Always clones keys into Vec, only conditionally sorts
- **Fix**: When `!sort_keys`, iterate directly: `for (k, v) in obj.iter()`
- **Risk**: None

### 5. Avoid `" ".repeat(n)` in pretty-print hot loop (`lib.rs`)
- **File**: `src/lib.rs` lines 62 (key indent), 39 (value indent)
- **Expected**: 5-10% faster pretty-print
- **Fix**: Pre-compute indent string once per depth level, pass as `&str`
- **Risk**: None

## P2 — Higher Impact, More Code Change

### 6. Number parsing zero-copy (`lexer.rs`)
- **File**: `src/lexer.rs` lines 158-170 (`read_number`)
- **Expected**: 5-10% faster number-heavy JSON
- **Current**: `num_str.parse::<f64>()` scans and allocates
- **Fix**: Hand-rolled atof from bytes or `lexical` crate (no-std compatible)
- **Risk**: Float edge cases need thorough testing

### 7. Recursive descent → explicit stack (`parser.rs`)
- **File**: `src/parser.rs` (entire module)
- **Expected**: 10-20% faster parsing
- **Current**: Rust recursive calls have overhead
- **Fix**: `Vec<ParseFrame>` with explicit state machine for array/object parsing
- **Risk**: Significant code churn, easy to introduce bugs

### 8. Pretty-print: single-pass colorization (`lib.rs`, `cli.rs`)
- **File**: `src/lib.rs` + `src/cli.rs`
- **Expected**: 30-50% faster CLI output
- **Current**: `pretty_print()` → String, then `colorize_json()` scans it again
- **Fix**: Merge colorization into pretty_print as a single pass
- **Risk**: Medium code change

## P3 — Specialized

### 9. Parallel filter on large arrays (`query.rs`)
- **File**: `src/query.rs` lines 69-83
- **Expected**: 2-4x faster for 1000+ element arrays
- **Fix**: Use `rayon::par_iter()` to scan array elements
- **Requires**: Add `rayon` dependency
- **Risk**: Overhead dominates for small arrays (<100 elements)

### 10. Array pre-allocation from comma count (`parser.rs`)
- **File**: `src/parser.rs` line 91 (`let mut values = Vec::new()`)
- **Expected**: 5-10% faster large array parsing
- **Fix**: Quick scan ahead to count commas, `Vec::with_capacity(N+1)`
- **Risk**: Extra pass per array, only worth it for large arrays
