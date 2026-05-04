use anyhow::{Context, Result};
use colored::*;
use std::io::{self, Read};

use jsonparse::{parse, pretty_print, Query, Value};

pub fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();

    // Skip the program name, filter out cargo's `--` separator
    let user_args: Vec<&String> = args.iter().skip(1).filter(|a| *a != "--").collect();

    if !user_args.is_empty() && (user_args[0] == "-h" || user_args[0] == "--help") {
        print_help();
        return Ok(());
    }

    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .context("Failed to read from stdin")?;

    if input.trim().is_empty() {
        eprintln!("{}", "Error: No input provided".red());
        eprintln!("Usage: echo '{{...}}' | jsonparse [query]");
        std::process::exit(1);
    }

    let value = parse(&input).context("Failed to parse JSON")?;

    let query = user_args.get(0);

    if let Some(q) = query {
        let q = q.trim();
        if q.contains('=') {
            let results = Query::filter(&value, q)
                .context(format!("Invalid filter query: {}", q))?;
            print_filtered_results(&results)?;
        } else {
            let result = Query::query(&value, q)
                .context(format!("Invalid query path: {}", q))?;
            match result {
                Some(v) => print_value(v)?,
                None => {
                    println!("{}", "null".bright_black());
                }
            }
        }
    } else {
        print_value(&value)?;
    }

    Ok(())
}

fn print_help() {
    println!("{}", "jsonparse - A JSON parser and query tool".bold().underline());
    println!();
    println!("{}", "USAGE:".bold());
    println!("  echo '{{...}}' | jsonparse [QUERY]");
    println!();
    println!("{}", "QUERIES:".bold());
    println!("  path               Dot-separated path (e.g., user.name, items.0)");
    println!("  field=value        Filter array items where field equals value");
    println!();
    println!("{}", "EXAMPLES:".bold());
    println!("  echo '{{\"name\":\"Alice\"}}' | jsonparse");
    println!("  echo '{{\"user\":{{\"name\":\"Bob\"}}}}' | jsonparse user.name");
    println!("  echo '{{\"items\":[{{\"x\":1}},{{\"x\":2}}]}}' | jsonparse 'items.x=1'");
    println!();
    println!("  {} No query = pretty-print the entire JSON", "Note:".italic());
}

fn print_value(value: &Value) -> Result<()> {
    let output = pretty_print(value, 2);
    let colored_output = colorize_json(&output);
    println!("{}", colored_output);
    Ok(())
}

fn print_filtered_results(results: &Vec<&Value>) -> Result<()> {
    if results.is_empty() {
        println!("{}", "[]".white());
        return Ok(());
    }
    if results.len() == 1 {
        print_value(results[0])?;
    } else {
        println!("{}", "[".white());
        for (i, v) in results.iter().enumerate() {
            let output = pretty_print(v, 2);
            let colored = colorize_json(&output);
            for line in colored.lines() {
                println!("  {}", line);
            }
            if i < results.len() - 1 {
                println!("{},", "".white());
            }
        }
        println!("{}", "]".white());
    }
    Ok(())
}

fn colorize_json(input: &str) -> String {
    let mut output = String::new();
    for line in input.lines() {
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        let indent_str = " ".repeat(indent);

        if trimmed.starts_with('"') && trimmed.contains("\":") {
            if let Some(pos) = trimmed.find("\":") {
                let key = &trimmed[..pos + 2];
                let rest = &trimmed[pos + 2..];
                let colored_key = key.blue().to_string();
                let colored_rest = colorize_value(rest.trim_start());
                output.push_str(&format!("{}{} {}", indent_str, colored_key, colored_rest));
            } else {
                output.push_str(&format!("{}{}", indent_str, colorize_value(trimmed)));
            }
        } else if trimmed == "[" || trimmed == "]" || trimmed == "{" || trimmed == "}" {
            output.push_str(&format!("{}{}", indent_str, trimmed.white()));
        } else if trimmed == "," {
            output.push_str(&format!("{}{}", indent_str, trimmed.white()));
        } else {
            output.push_str(&format!("{}{}", indent_str, colorize_value(trimmed)));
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
        // Strings are already escaped by pretty_print, just colorize
        format!("{}{}", trimmed.green(), suffix.white())
    } else if trimmed.parse::<f64>().is_ok() {
        format!("{}{}", trimmed.cyan(), suffix.white())
    } else {
        format!("{}{}", trimmed.white(), suffix.white())
    }
}
