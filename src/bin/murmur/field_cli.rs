use clap::Subcommand;
use counterfactual::{
    Result, ballot,
    field::{self, Response, Spec},
    price_test::PriceTest,
};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

#[derive(Subcommand)]
pub(super) enum FieldCommand {
    /// Generate four price comparisons from a two-offer brief
    Design {
        /// JSON brief, e.g. examples/helmet-price-test.json
        brief: PathBuf,
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Export a self-contained participant questionnaire
    Ballot {
        design: PathBuf,
        #[arg(short, long)]
        out: PathBuf,
    },
    /// Count returned choices and evaluate a model on held-out respondents
    Analyze {
        design: PathBuf,
        /// Returned JSON files, or directories containing only response JSON files
        #[arg(required = true)]
        responses: Vec<PathBuf>,
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
}

fn read_json<T: DeserializeOwned>(path: &Path, limit: usize) -> Result<T> {
    let meta = fs::metadata(path)?;
    if !meta.is_file() || meta.len() > limit as u64 {
        return Err(format!("expected a regular file up to {limit} bytes").into());
    }
    let f = File::open(path)?;
    let mut bytes = Vec::new();
    f.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err("file exceeds size limit".into());
    }
    Ok(serde_json::from_slice(&bytes)?)
}

fn read_named<T: DeserializeOwned>(path: &Path, limit: usize) -> Result<T> {
    read_json(path, limit).map_err(|e| format!("{}: {e}", path.display()).into())
}

fn load_responses(paths: Vec<PathBuf>) -> Result<Vec<Response>> {
    let mut files = Vec::new();
    let mut add = |path: PathBuf| -> Result<()> {
        if files.len() == field::MAX_RESPONSES {
            return Err("too many response files".into());
        }
        files.push(path);
        Ok(())
    };
    for path in paths {
        if path.is_dir() {
            for entry in fs::read_dir(path)? {
                let entry = entry?;
                if entry.file_type()?.is_file()
                    && entry
                        .path()
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|s| s.eq_ignore_ascii_case("json"))
                {
                    add(entry.path())?;
                }
            }
        } else {
            add(path)?;
        }
    }
    files.sort();
    files.iter().map(|p| read_named(p, 16 * 1024)).collect()
}

fn json_output<T: Serialize>(value: &T, out: Option<&Path>) -> Result<()> {
    let write = |mut w: &mut dyn Write| -> Result<()> {
        serde_json::to_writer_pretty(&mut w, value)?;
        writeln!(w)?;
        Ok(())
    };
    match out {
        Some(path) => super::write_atomic(path, write),
        None => write(&mut io::stdout().lock()),
    }
}

pub(super) fn run(command: FieldCommand) -> Result<()> {
    match command {
        FieldCommand::Design { brief, out } => {
            let input: PriceTest = read_named(&brief, 64 * 1024)?;
            json_output(&input.design()?, out.as_deref())
        }
        FieldCommand::Ballot { design, out } => {
            let spec: Spec = read_named(&design, 2 * 1024 * 1024)?;
            let html = ballot::render(&spec)?;
            super::write_atomic(&out, |w| Ok(w.write_all(html.as_bytes())?))?;
            eprintln!(
                "Questionnaire saved to {}. Participants return their downloaded answer files to you.",
                out.display()
            );
            Ok(())
        }
        FieldCommand::Analyze {
            design,
            responses,
            out,
        } => {
            let spec: Spec = read_named(&design, 2 * 1024 * 1024)?;
            let responses = load_responses(responses)?;
            let report = field::analyze(&spec, &responses)?;
            if out.is_some() {
                eprintln!(
                    "Analyzed {} response files across {} choice tasks.",
                    responses.len(),
                    spec.tasks.len()
                );
            }
            json_output(&report, out.as_deref())
        }
    }
}
