use anyhow::{Context, Result};
use colored::*;
use std::io::{self, Read};

use jsonparse::{parse, pretty_print_opts, Query, Value};

pub fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let user_args: Vec<&String> = args.iter().skip(1).filter(|a| *a != "--").collect();

    let mut no_color = false;
    let mut raw_output = false;
    let mut sort_keys = false;
    let mut file_input: Option<&str> = None;
    let mut query: Option<&str> = None;

    let mut i = 0;
    while i < user_args.len() {
        match user_args[i].as_str() {
            "-h" | "--help" => { print_help(); return Ok(()); }
            "--no-color" => { no_color = true; i += 1; }
            "--sort-keys" => { sort_keys = true; i += 1; }
            "-r" | "--raw-output" => { raw_output = true; i += 1; }
            "-f" | "--file" => {
                i += 1;
                if i < user_args.len() { file_input = Some(user_args[i]); i += 1; }
                else { eprintln!("{}", "Error: --file requires a path argument".red()); std::process::exit(1); }
            }
            "-l" | "--lines" => {
                return handle_ndjson(no_color, raw_output, sort_keys);
            }
            arg if !arg.starts_with('-') => { query = Some(arg); i += 1; }
            _ => { eprintln!("{}: {}", "Unknown flag".red(), user_args[i]); std::process::exit(1); }
        }
    }

    let input = if let Some(path) = file_input {
        std::fs::read_to_string(path).context(format!("Failed to read file: {}", path))?
    } else {
        let mut s = String::new();
        io::stdin().read_to_string(&mut s).context("Failed to read from stdin")?;
        s
    };

    if input.trim().is_empty() {
        eprintln!("{}", "Error: No input provided".red());
        std::process::exit(1);
    }

    let value = parse(&input).context("Failed to parse JSON")?;

    if let Some(q) = query {
        let q = q.trim();
        // Detect filter: contains comparison operators or boolean AND/OR
        let is_filter = q.contains('=') || q.contains('>') || q.contains('<')
            || q.contains("!=") || q.contains(" AND ") || q.contains(" OR ");
        if is_filter {
            let results = Query::filter(&value, q).context(format!("Invalid filter: {}", q))?;
            print_filtered_results(&results, no_color, raw_output, sort_keys)?;
        } else {
            let result = Query::query(&value, q).context(format!("Invalid query: {}", q))?;
            match result {
                Some(v) => print_value(v, no_color, raw_output, sort_keys)?,
                None => { if !raw_output { println!("null"); } }
            }
        }
    } else {
        print_value(&value, no_color, raw_output, sort_keys)?;
    }
    Ok(())
}

fn handle_ndjson(no_color: bool, raw_output: bool, sort_keys: bool) -> Result<()> {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).context("Failed to read from stdin")?;
    let mut first = true;
    for line in input.lines() {
        let line = line.trim();
        if line.is_empty() { continue; }
        match parse(line) {
            Ok(value) => {
                if !first { println!(); }
                first = false;
                print_value(&value, no_color, raw_output, sort_keys)?;
            }
            Err(e) => {
                eprintln!("{}: {}", "Parse error".red(), e);
            }
        }
    }
    Ok(())
}

fn print_help() {
    println!("{}", "jsonparse - A JSON parser and query tool".bold().underline());
    println!();
    println!("{}", "USAGE:".bold());
    println!("  echo '{{...}}' | jsonparse [OPTIONS] [QUERY]");
    println!("  jsonparse --file data.json [OPTIONS] [QUERY]");
    println!();
    println!("{}", "OPTIONS:".bold());
    println!("  -h, --help        Show this help message");
    println!("  -f, --file PATH   Read JSON from file instead of stdin");
    println!("  -r, --raw-output  Output strings without quotes (like jq -r)");
    println!("  --no-color        Disable colored output");
    println!("  --sort-keys       Sort object keys in output (default)");
    println!("  -l, --lines       Parse input as JSON Lines (NDJSON)");
    println!();
    println!("{}", "QUERIES:".bold());
    println!("  path              Dot or bracket notation (e.g., user.name, items[0])");
    println!("  field=value       Filter array items where field equals value");
    println!();
    println!("{}", "EXAMPLES:".bold());
    println!("  echo '{{\"name\":\"Alice\"}}' | jsonparse");
    println!("  jsonparse --file data.json user.name");
    println!("  jsonparse --no-color -r user.name < data.json");
}

fn print_value(value: &Value, no_color: bool, raw_output: bool, sort_keys: bool) -> Result<()> {
    if raw_output {
        match value {
            Value::String(s) => { println!("{}", s); return Ok(()); }
            Value::Number(n) => { println!("{}", n); return Ok(()); }
            Value::Bool(b) => { println!("{}", b); return Ok(()); }
            Value::Null => { return Ok(()); }
            _ => {}
        }
    }
    let output = pretty_print_opts(value, 2, sort_keys);
    let display = if no_color { output } else { colorize_json(&output) };
    println!("{}", display);
    Ok(())
}

fn print_filtered_results(results: &Vec<&Value>, no_color: bool, raw_output: bool, sort_keys: bool) -> Result<()> {
    if results.is_empty() {
        if !raw_output { println!("[]"); }
        return Ok(());
    }
    if results.len() == 1 {
        print_value(results[0], no_color, raw_output, sort_keys)?;
    } else {
        if !raw_output { println!("["); }
        for (i, v) in results.iter().enumerate() {
            let output = pretty_print_opts(v, 2, sort_keys);
            let display = if no_color { output } else { colorize_json(&output) };
            for line in display.lines() {
                println!("  {}", line);
            }
            if i < results.len() - 1 && !raw_output { println!("  ,"); }
        }
        if !raw_output { println!("]"); }
    }
    Ok(())
}

/// Colorize JSON output. Uses pretty_print's output (already escaped) and applies
/// color based on position within object structure, not heuristic string matching.
fn colorize_json(input: &str) -> String {
    let mut output = String::new();
    let mut expecting_key = true;

    for line in input.lines() {
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        let indent_str = " ".repeat(indent);

        if trimmed.starts_with('"') {
            let has_colon = trimmed.contains("\":");

            if has_colon && expecting_key {
                // Object key: "key": ...
                if let Some(colon_pos) = trimmed.find("\":") {
                    let key_part = &trimmed[..colon_pos + 2];
                    let rest = &trimmed[colon_pos + 2..];
                    let rest_trimmed = rest.trim_start();
                    let rest_indent = rest.len() - rest_trimmed.len();
                    output.push_str(&format!("{}{}{} {}",
                        indent_str,
                        key_part.blue(),
                        " ".repeat(rest_indent),
                        colorize_value(rest_trimmed),
                    ));
                }
            } else {
                // String value (not a key)
                // Check if it's inside an object (previous line was key: value) or array
                // Detecting: if it's a standalone string line without colon after it
                output.push_str(&format!("{}{}", indent_str, colorize_value(trimmed)));
                expecting_key = trimmed.ends_with(',');
            }
        } else if trimmed == "[" || trimmed == "]" {
            output.push_str(&format!("{}{}", indent_str, trimmed.white()));
            expecting_key = trimmed == "[";
        } else if trimmed == "{" || trimmed == "}" {
            output.push_str(&format!("{}{}", indent_str, trimmed.white()));
            expecting_key = trimmed != "}";
        } else if trimmed == "," {
            output.push_str(&format!("{}{}", indent_str, trimmed.white()));
            expecting_key = true;
        } else if trimmed == "null" {
            output.push_str(&format!("{}{}", indent_str, trimmed.bright_black()));
            expecting_key = false;
        } else {
            output.push_str(&format!("{}{}", indent_str, colorize_value(trimmed)));
            expecting_key = false;
        }
        output.push('\n');
    }
    output.trim_end().to_string()
}

fn colorize_value(val: &str) -> String {
    let trimmed = val.trim_end_matches(',');
    let suffix = if val.ends_with(',') { "," } else { "" };

    if trimmed == "null" {
        format!("{}{}", trimmed.bright_black(), suffix.white())
    } else if trimmed == "true" || trimmed == "false" {
        format!("{}{}", trimmed.yellow(), suffix.white())
    } else if trimmed.starts_with('"') && trimmed.ends_with('"') {
        format!("{}{}", trimmed.green(), suffix.white())
    } else if trimmed.parse::<f64>().is_ok() || trimmed == "0" {
        format!("{}{}", trimmed.cyan(), suffix.white())
    } else {
        format!("{}{}", trimmed.white(), suffix.white())
    }
}
