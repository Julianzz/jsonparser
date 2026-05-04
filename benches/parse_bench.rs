use criterion::{black_box, criterion_group, criterion_main, Criterion};
use jsonparse::parse;

fn bench_parse_simple(c: &mut Criterion) {
    c.bench_function("parse_simple_object", |b| {
        b.iter(|| parse(black_box(r#"{"name":"Alice","age":30,"active":true}"#)))
    });
}

fn bench_parse_array(c: &mut Criterion) {
    let input = format!("[{}]", (0..100).map(|i| i.to_string()).collect::<Vec<_>>().join(","));
    c.bench_function("parse_array_100", |b| {
        b.iter(|| parse(black_box(&input)))
    });
}

fn bench_parse_nested(c: &mut Criterion) {
    let input = r#"{"a":{"b":{"c":{"d":{"e":1}}}}}"#;
    c.bench_function("parse_nested_object", |b| {
        b.iter(|| parse(black_box(input)))
    });
}

fn bench_parse_large_string(c: &mut Criterion) {
    let s = "x".repeat(10000);
    let input = format!(r#"{{"data":"{}"}}"#, s);
    c.bench_function("parse_large_string_10k", |b| {
        b.iter(|| parse(black_box(&input)))
    });
}

fn bench_pretty_print(c: &mut Criterion) {
    let value = parse(r#"{"name":"Alice","age":30,"items":[1,2,3],"nested":{"a":1}}"#).unwrap();
    c.bench_function("pretty_print", |b| {
        b.iter(|| jsonparse::pretty_print(black_box(&value), 2))
    });
}

fn bench_query(c: &mut Criterion) {
    let value = parse(r#"{"user":{"profile":{"name":"Alice","age":30}}}"#).unwrap();
    c.bench_function("query_nested", |b| {
        b.iter(|| jsonparse::Query::query(black_box(&value), "user.profile.name"))
    });
}

criterion_group!(benches, bench_parse_simple, bench_parse_array, bench_parse_nested, bench_parse_large_string, bench_pretty_print, bench_query);
criterion_main!(benches);
