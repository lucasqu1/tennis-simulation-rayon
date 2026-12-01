use std::{
    error::Error,
    io::{self, BufWriter, Write},
    num::{NonZeroU64, NonZeroUsize},
    path::PathBuf,
    time::{Duration, Instant},
};

use clap::{Parser, ValueEnum};
use rayon::{ThreadPool, ThreadPoolBuilder};
use tennis_sim::{
    Bracket, Config, Results, Scenario, Tournament, simulate_parallel, simulate_sequential,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum Mode {
    Sequential,
    Parallel,
    Compare,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum BracketChoice {
    Seeded,
    Random,
    Both,
    Historical,
    All,
}

impl BracketChoice {
    fn policies(self) -> &'static [Bracket] {
        match self {
            Self::Seeded => &[Bracket::Seeded],
            Self::Random => &[Bracket::Random],
            Self::Both => &[Bracket::Seeded, Bracket::Random],
            Self::Historical => &[Bracket::Historical],
            Self::All => &[Bracket::Historical, Bracket::Seeded, Bracket::Random],
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Format {
    Table,
    Csv,
}

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Compare seeded and random eight-player tennis brackets"
)]
struct Args {
    /// Fictional strengths (defaults to gradual when no tournament is imported)
    #[arg(long, value_enum, conflicts_with = "tournament")]
    scenario: Option<Scenario>,

    /// Import an eight-player tournament from a JSON file
    #[arg(long, value_name = "FILE", conflicts_with = "scenario")]
    tournament: Option<PathBuf>,

    /// Number of tournaments per bracket policy (must be positive)
    #[arg(long, default_value = "100000")]
    trials: NonZeroU64,

    /// Master random seed; identical inputs reproduce championship counts
    #[arg(long, default_value_t = 42)]
    seed: u64,

    /// Defaults to historical for imported tournaments, otherwise both
    #[arg(long, value_enum)]
    bracket: Option<BracketChoice>,

    /// Compare runs both implementations and checks exact equality of counts
    #[arg(long, value_enum, default_value = "compare")]
    mode: Mode,

    /// Rayon workers; omitted uses Rayon's default (only used for parallel runs)
    #[arg(long)]
    threads: Option<NonZeroUsize>,

    /// CSV output can be redirected to a file; timing values vary between runs
    #[arg(long, value_enum, default_value = "table")]
    format: Format,
}

struct Run {
    mode: &'static str,
    threads: usize,
    counts: Results,
    elapsed: Duration,
}

fn measure(config: &Config, tournament: &Tournament, pool: Option<&ThreadPool>) -> Run {
    let run = |config: &Config| match pool {
        Some(pool) => pool.install(|| simulate_parallel(config, tournament)),
        None => simulate_sequential(config, tournament),
    };
    // Warm up each implementation outside the measurement. These tournaments
    // are discarded and do not contribute to the reported championship counts.
    let warmup = Config {
        trials: NonZeroU64::new(config.trials.get().min(1_000)).unwrap(),
        ..*config
    };
    std::hint::black_box(run(&warmup));
    let start = Instant::now();
    let counts = run(config);
    let elapsed = start.elapsed();
    Run {
        mode: if pool.is_some() {
            "parallel"
        } else {
            "sequential"
        },
        threads: pool.map_or(1, ThreadPool::current_num_threads),
        counts,
        elapsed,
    }
}

fn write_table(
    out: &mut impl Write,
    config: &Config,
    tournament: &Tournament,
    runs: &[Run],
) -> io::Result<()> {
    writeln!(out, "\n{} bracket", config.bracket.as_str())?;
    writeln!(
        out,
        "  ID  Player                      Strength         Wins   Champion %"
    )?;
    // In compare mode the arrays have already been checked for equality.
    let counts = &runs[0].counts;
    for (i, player) in tournament.players().iter().enumerate() {
        writeln!(
            out,
            "{:>4}  {:<26}  {:>8.1}  {:>11}   {:>9.3}%",
            i + 1,
            player.name,
            player.strength,
            counts.wins[i],
            100.0 * counts.wins[i] as f64 / config.trials.get() as f64
        )?;
    }
    writeln!(out, "Total: {} champions", counts.total())?;
    if config.bracket == Bracket::Historical
        && let Some(actual) = tournament.actual_results()
    {
        let champion = actual.winners[6];
        writeln!(
            out,
            "Actual champion: {} | simulated title probability: {:.3}%",
            tournament.players()[champion].name,
            100.0 * counts.wins[champion] as f64 / config.trials.get() as f64
        )?;
    }
    for run in runs {
        writeln!(
            out,
            "{}: {:.6} s ({} thread(s))",
            run.mode,
            run.elapsed.as_secs_f64(),
            run.threads
        )?;
    }
    if runs.len() == 2 {
        writeln!(
            out,
            "Counts match exactly. Speedup (sequential / parallel): {:.2}x",
            runs[0].elapsed.as_secs_f64() / runs[1].elapsed.as_secs_f64()
        )?;
    }
    Ok(())
}

fn write_csv(
    out: &mut impl Write,
    config: &Config,
    tournament: &Tournament,
    runs: &[Run],
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::WriterBuilder::new()
        .has_headers(false)
        .from_writer(out);
    for run in runs {
        for (i, player) in tournament.players().iter().enumerate() {
            let p = run.counts.wins[i] as f64 / config.trials.get() as f64;
            // Estimated Monte Carlo standard error in percentage points.
            let se_pp = 100.0 * (p * (1.0 - p) / config.trials.get() as f64).sqrt();
            writer.write_record([
                tournament.name().to_owned(),
                config.bracket.as_str().to_owned(),
                run.mode.to_owned(),
                config.trials.to_string(),
                config.seed.to_string(),
                run.threads.to_string(),
                (i + 1).to_string(),
                player.name.clone(),
                player.strength.to_string(),
                run.counts.wins[i].to_string(),
                format!("{:.6}", 100.0 * p),
                format!("{se_pp:.6}"),
                format!("{:.9}", run.elapsed.as_secs_f64()),
            ])?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    let tournament = match &args.tournament {
        Some(path) => Tournament::from_path(path).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{}: {error}", path.display()),
            )
        })?,
        None => Tournament::from_scenario(args.scenario.unwrap_or(Scenario::Gradual)),
    };
    let bracket_choice = args.bracket.unwrap_or(if args.tournament.is_some() {
        BracketChoice::Historical
    } else {
        BracketChoice::Both
    });
    if args.tournament.is_none()
        && matches!(
            bracket_choice,
            BracketChoice::Historical | BracketChoice::All
        )
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "historical/all brackets require --tournament FILE",
        )
        .into());
    }
    let pool = if args.mode != Mode::Sequential {
        let mut builder = ThreadPoolBuilder::new();
        if let Some(threads) = args.threads {
            builder = builder.num_threads(threads.get());
        }
        Some(builder.build()?)
    } else {
        None
    };
    let mut out = BufWriter::new(io::stdout().lock());
    match args.format {
        Format::Table => {
            writeln!(
                out,
                "Field: {} | trials per policy: {} | seed: {}\nStrength model: {}\nTiming excludes parsing, pool creation, warmup, and output.",
                tournament.name(),
                args.trials,
                args.seed,
                tournament.strength_model()
            )?;
            if let Some(date) = tournament.ranking_date() {
                writeln!(out, "Ranking snapshot: {date}")?;
            }
            if args.tournament.is_some() {
                let slots = tournament.historical_slots();
                writeln!(
                    out,
                    "Historical quarterfinals (first two feed one semifinal):"
                )?;
                for pair in slots.as_chunks::<2>().0 {
                    writeln!(
                        out,
                        "  {} vs {}",
                        tournament.players()[pair[0]].name,
                        tournament.players()[pair[1]].name
                    )?;
                }
                if !tournament.notes().is_empty() {
                    writeln!(out, "Notes: {}", tournament.notes())?;
                }
            }
        }
        Format::Csv => writeln!(
            out,
            "field,bracket,mode,trials,seed,threads,player_id,player,strength,wins,percentage,standard_error_pp,elapsed_seconds"
        )?,
    }

    for &bracket in bracket_choice.policies() {
        let config = Config {
            bracket,
            trials: args.trials,
            seed: args.seed,
        };
        let mut runs = Vec::new();
        if args.mode != Mode::Parallel {
            runs.push(measure(&config, &tournament, None));
        }
        if args.mode != Mode::Sequential {
            runs.push(measure(&config, &tournament, pool.as_ref()));
        }
        if runs
            .iter()
            .any(|run| run.counts.total() != args.trials.get())
        {
            return Err(io::Error::other("championship total does not equal trials").into());
        }
        if runs.len() == 2 && runs[0].counts != runs[1].counts {
            return Err(io::Error::other("sequential and parallel counts differ").into());
        }
        match args.format {
            Format::Table => write_table(&mut out, &config, &tournament, &runs)?,
            Format::Csv => write_csv(&mut out, &config, &tournament, &runs)?,
        }
    }
    out.flush()?;
    Ok(())
}
