mod field_cli;
mod server;

use clap::{Args, Parser, Subcommand};
use counterfactual::{
    Result, intake,
    market::Mode,
    study::{self, Overrides, SavedStudy, StudyReport},
};
use std::{
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

#[derive(Parser)]
#[command(
    name = "murmur",
    version,
    about = "Explore how an audience might choose your product",
    after_help = "First study: murmur study \"A folding bicycle for train commuters\"\nWeb studio:  murmur serve"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run a market simulation from a brief or files
    Study {
        /// Product or idea. Use - to read a UTF-8 brief from stdin.
        brief: Option<String>,
        /// Attach material. Repeat for up to four files.
        #[arg(short, long = "file", value_name = "PATH")]
        files: Vec<PathBuf>,
        /// Send the brief and files to the configured model to draft assumptions
        #[arg(long)]
        ai: bool,
        /// static, dynamic or hyperdynamic
        #[arg(long, default_value = "static")]
        mode: Mode,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        #[command(flatten)]
        options: ReportOptions,
    },
    /// Recompute an exported report locally, optionally changing assumptions
    Replay {
        report: PathBuf,
        /// static, dynamic or hyperdynamic
        #[arg(long)]
        mode: Option<Mode>,
        #[arg(long)]
        seed: Option<u64>,
        #[command(flatten)]
        options: ReportOptions,
    },
    /// Design a buyer study, export a questionnaire and evaluate returned choices
    Field {
        #[command(subcommand)]
        action: field_cli::FieldCommand,
    },
    /// Start the web studio on 127.0.0.1
    Serve {
        #[arg(long, default_value_t = 7878)]
        port: u16,
    },
}

#[derive(Args)]
struct ReportOptions {
    /// Override the assumed relative advantage (0 to 1)
    #[arg(long)]
    value: Option<f64>,
    /// Override the assumed difficulty of switching (0 to 1)
    #[arg(long)]
    friction: Option<f64>,
    /// Print the full report as JSON
    #[arg(long)]
    json: bool,
    /// Save the full JSON report to this path
    #[arg(short, long, value_name = "PATH")]
    out: Option<PathBuf>,
}

fn read_brief(brief: Option<String>) -> Result<String> {
    if brief.as_deref() != Some("-") {
        return Ok(brief.unwrap_or_default());
    }
    let mut buf = String::new();
    io::stdin()
        .take(intake::MAX_TEXT_BYTES as u64 + 1)
        .read_to_string(&mut buf)?;
    if buf.len() > intake::MAX_TEXT_BYTES {
        return Err("brief exceeds 32 KiB".into());
    }
    Ok(buf)
}

fn write_atomic(path: &Path, write: impl FnOnce(&mut dyn Write) -> Result<()>) -> Result<()> {
    let directory = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(directory)?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    write(&mut file)?;
    file.flush()?;
    file.persist(path)?;
    Ok(())
}

fn display(result: &StudyReport, opts: &ReportOptions) -> Result<()> {
    if let Some(path) = &opts.out {
        write_atomic(path, |mut w| {
            serde_json::to_writer_pretty(&mut w, result)?;
            writeln!(w)?;
            Ok(())
        })?;
        eprintln!("Saved {}", path.display());
    }
    let mut out = io::stdout().lock();
    if opts.json {
        serde_json::to_writer_pretty(&mut out, result)?;
        writeln!(out)?;
        return Ok(());
    }
    let r = &result.report;
    writeln!(out, "{}  ·  {} study", r.profile.title, r.mode)?;
    writeln!(out, "{}\n", r.profile.benefit)?;
    writeln!(out, "Audience      {}", r.profile.audience)?;
    writeln!(out, "Alternative   {}", r.profile.alternative)?;
    writeln!(
        out,
        "Profile       {}",
        result
            .source
            .model
            .as_deref()
            .unwrap_or("Offline assumptions")
    )?;
    writeln!(
        out,
        "Assumptions   Relative value {:.2} · Switching friction {:.2}",
        r.profile.relative_value, r.profile.friction
    )?;
    let last = r
        .points
        .last()
        .expect("a completed study has an observation");
    writeln!(
        out,
        "\nModeled choice share   {:.1}% at period {}   ({} paths, seed {})",
        last.share * 100.0,
        last.period,
        r.paths,
        r.seed
    )?;
    if r.paths > 1 {
        writeln!(
            out,
            "10th–90th percentile   {:.1}% – {:.1}%",
            last.low * 100.0,
            last.high * 100.0
        )?;
    }
    for seg in &r.segments {
        writeln!(
            out,
            "  {:<18} {:5.1}%   ({:.0}% of audience)",
            seg.name,
            seg.share * 100.0,
            seg.weight * 100.0
        )?;
    }
    writeln!(out, "\n{}\n{}\n", r.method, r.interpretation)?;
    writeln!(out, "What to test with customers")?;
    for step in &r.next_steps {
        writeln!(out, "  • {step}")?;
    }
    Ok(())
}

fn run() -> Result<()> {
    match Cli::parse().command {
        Command::Field { action } => field_cli::run(action),
        Command::Serve { port } => server::serve(port),
        Command::Study {
            brief,
            files,
            ai,
            mode,
            seed,
            options,
        } => {
            if files.len() > intake::MAX_ATTACHMENTS {
                return Err("up to four attachments are supported".into());
            }
            let brief = read_brief(brief)?;
            let attachments = files
                .iter()
                .map(|p| intake::from_path(p))
                .collect::<Result<Vec<_>>>()?;
            let request = study::Request {
                brief,
                attachments,
                ai,
                mode,
                seed,
                value: options.value,
                friction: options.friction,
            };
            display(&study::execute(request)?, &options)
        }
        Command::Replay {
            report,
            mode,
            seed,
            options,
        } => {
            let file = File::open(report)?;
            const MAX_REPORT_BYTES: u64 = 1024 * 1024;
            let mut bytes = Vec::new();
            file.take(MAX_REPORT_BYTES + 1).read_to_end(&mut bytes)?;
            if bytes.len() as u64 > MAX_REPORT_BYTES {
                return Err("report exceeds 1 MiB".into());
            }
            let saved: SavedStudy = serde_json::from_slice(&bytes)?;
            let run = saved.replay(
                mode,
                seed,
                Overrides {
                    value: options.value,
                    friction: options.friction,
                },
            )?;
            display(&run, &options)
        }
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("murmur: {error}");
        std::process::exit(1);
    }
}
