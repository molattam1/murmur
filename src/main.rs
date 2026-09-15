use counterfactual::{Result, data::Dataset, evaluate, llm, simulate};
use std::{env, fs, path::Path};

fn read<T: serde::de::DeserializeOwned>(path: &str) -> Result<T> {
    if fs::metadata(path)?.len() > 100_000_000 {
        return Err("input exceeds 100 MB prototype limit".into());
    }
    Ok(serde_json::from_str(&fs::read_to_string(path)?)?)
}
fn save<T: serde::Serialize>(path: &str, value: &T) -> Result<()> {
    if let Some(parent) = Path::new(path)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, serde_json::to_string_pretty(value)? + "\n")?;
    eprintln!("Saved {path}");
    Ok(())
}
fn usage() {
    println!(
        "Relative-score evaluation uses llm-evaluate-scores with the same arguments as llm-evaluate.\n"
    );
    println!(
        "Counterfactual — auditable choice simulation\n\n  counterfactual simulate STUDY.json OUTPUT.json [DRAWS=10000] [SEED=42]\n  counterfactual evaluate DATASET.json OUTPUT.json [SEEDS=42,43,44,45,46]\n  counterfactual llm-evaluate DATASET.json OUTPUT.json ENDPOINT MODEL [LIMIT=42] [SEED=42]\n  counterfactual llm-study STUDY.json OUTPUT.json ENDPOINT MODEL [SEED=42]\n\nOffline by default. LLM commands explicitly call a local model using curl.\nSee README.md for reproducible demos and interpretation limits."
    );
}
fn run() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(command) = args.first() else {
        usage();
        return Ok(());
    };
    match command.as_str() {
        "--help" | "-h" | "help" if args.len() == 1 => usage(),
        "--version" if args.len() == 1 => println!("counterfactual {}", env!("CARGO_PKG_VERSION")),
        "simulate" if (3..=5).contains(&args.len()) => {
            let draws = args.get(3).map(|s| s.parse()).transpose()?.unwrap_or(10000);
            let seed = args.get(4).map(|s| s.parse()).transpose()?.unwrap_or(42);
            save(&args[2], &simulate::run(read(&args[1])?, draws, seed)?)?;
        }
        "evaluate" if (3..=4).contains(&args.len()) => {
            let seeds = args
                .get(3)
                .map(String::as_str)
                .unwrap_or("42,43,44,45,46")
                .split(',')
                .map(str::parse)
                .collect::<std::result::Result<Vec<u64>, _>>()?;
            if seeds.len() > 100 {
                return Err("at most 100 seeds allowed".into());
            }
            let data: Dataset = read(&args[1])?;
            save(&args[2], &evaluate::benchmark(&data, &seeds)?)?;
        }
        "llm-study" if (5..=6).contains(&args.len()) => {
            let seed = args.get(5).map(|s| s.parse()).transpose()?.unwrap_or(42);
            save(
                &args[2],
                &llm::study(read(&args[1])?, &args[3], &args[4], seed)?,
            )?;
        }
        "llm-evaluate" | "llm-evaluate-scores" if (5..=7).contains(&args.len()) => {
            let limit = args.get(5).map(|s| s.parse()).transpose()?.unwrap_or(42);
            let seed = args.get(6).map(|s| s.parse()).transpose()?.unwrap_or(42);
            save(
                &args[2],
                &llm::benchmark(
                    &read(&args[1])?,
                    &args[3],
                    &args[4],
                    seed,
                    limit,
                    command == "llm-evaluate-scores",
                )?,
            )?;
        }
        _ => {
            usage();
            return Err("invalid command or arguments".into());
        }
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}
