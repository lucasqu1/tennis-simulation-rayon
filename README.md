# Tennis Tournament Simulation with Rayon

A Rust command-line application that estimates championship probabilities in eight-player tennis tournaments using Monte Carlo simulation. It compares seeded, random, and imported historical draws, and runs the same experiment sequentially and in parallel with Rayon. For identical inputs, both implementations produce exactly the same championship counts.

The project explores how bracket placement affects a player's chance of winning and how much parallel execution speeds up independent simulations. It includes four fictional strength scenarios, JSON inputs for the quarterfinals of the four 2026 men's Grand Slams, CSV exports, automated correctness checks, and recorded experiments. The imported tournaments use ranking points as an untuned baseline for player strength.

[Build and run](#build-and-run) · [CLI options](#cli-options) · [Tournament imports](#import-a-tournament-and-run-the-2026-slams) · [Model](#model-and-bracket-policies) · [Results](#evaluation-and-recorded-results) · [Tests](#correctness-checks)

## Build and run

Requirements: Rust and Cargo. The project uses Rust 2024 edition, and the recorded experiments used Rust 1.98.1. Python 3 is needed only for the evaluation scripts and their tests; they use the standard library and require no additional Python packages.

Clone the repository:

```sh
git clone https://github.com/lucasqu1/tennis-simulation-rayon.git
cd tennis-simulation-rayon
```

From the project directory, run the default comparison:

```sh
cargo run --release --locked -- \
  --scenario gradual --trials 100000 --seed 42 --mode compare --threads 4
```

Cargo downloads dependencies on the first build. `--locked` uses the dependency versions in `Cargo.lock`, and `--release` enables the optimized build used for the recorded benchmarks.

The command simulates 100,000 tournaments **per bracket policy, per implementation**: seeded and random brackets, each run sequentially and in parallel with four workers. It prints championship counts and percentages for all eight players, execution times, and `Counts match exactly.` for each policy. A mismatch produces an error and a nonzero exit status.

Championship counts are reproducible for the same inputs, code, and locked dependencies. Timings and speedups depend on the machine and other work running on it. Commands below also run from the project directory.

## CLI options

```sh
# Help and available arguments
cargo run --locked -- --help

# Equal-strength players, sequential execution only
cargo run --release --locked -- --scenario equal --mode sequential --trials 100000 --seed 7

# A random bracket with two Rayon workers
cargo run --release --locked -- --scenario top-heavy --bracket random --mode parallel --threads 2

# CSV output for a spreadsheet or plotting program
cargo run --release --locked -- --scenario gradual --trials 100000 --seed 42 --threads 4 --format csv > my-results.csv
```

| Argument | Default | Meaning |
| --- | --- | --- |
| `--scenario` | `gradual` without an import | `equal`, `gradual`, `top-heavy`, or `one-favorite` |
| `--tournament FILE` | None | Import eight players and a historical bracket; mutually exclusive with `--scenario` |
| `--trials` | `100000` | Positive number of tournaments for each policy |
| `--seed` | `42` | Unsigned 64-bit random seed; zero is valid |
| `--bracket` | `historical` with an import; otherwise `both` | `historical`, `seeded`, `random`, `both` (seeded + random), or `all` (all three); `historical` and `all` require `--tournament` |
| `--mode` | `compare` | `sequential`, `parallel`, or `compare` |
| `--threads` | Rayon default | Positive worker count, used by parallel runs |
| `--format` | `table` | Human-readable `table` or machine-readable `csv` |

CSV rows include the field name, bracket, execution mode, trial count, RNG seed, worker count, player ID, player name, strength, championship count, percentage, estimated standard error in percentage points, and elapsed seconds. `player_id` is the one-based position in the input array, independent of world rank or tournament seed.

In compare mode, championship rows appear once per execution mode. The same elapsed time is repeated on all eight rows of a run; it represents one measurement, so do not sum those copies. The original synthetic experiment files in `results/` retain the older `scenario` and `player_seed` column names; current exports use `field` and `player_id`.

## Import a tournament and run the 2026 Slams

The included JSON files supply the eight quarterfinalists, a historical draw, ranking-point strengths, and recorded match results for each event.

```sh
# Actual Wimbledon quarterfinal draw; check sequential versus parallel counts
cargo run --release --locked -- --tournament data/tournaments/2026/wimbledon.json --trials 1000000 --threads 4

# Compare the historical, theoretical seeded, and random brackets
cargo run --release --locked -- --tournament data/tournaments/2026/us-open.json --bracket all --threads 4
```

An import is one JSON file containing eight players, positive strengths, a permutation of their indices describing the historical draw, and a strength-model description. Sources, ranking date, surface, notes, and actual results can also be included. The [import format and source notes](data/tournaments/README.md) explain each field. Copy one of the four files to add another event; pass its path to `--tournament`.

The historical bracket preserves the actual quarterfinal pairings and semifinal paths. The theoretical seeded bracket sorts the eight players by descending strength and applies this project's seeding policy. Ties preserve file order. The random policy reshuffles the same eight players for each trial.

The imported baseline sets **strength equal to ranking points** from each event's opening-week snapshot, dated before the quarterfinals. It uses the existing match formula without fitting any parameters. Rank is recorded separately for context. Surface is metadata and does not change probabilities. These forecasts are conditional on the observed quarterfinalists reaching the last eight, not predictions made before the full 128-player tournament.

### Recorded historical results

The recorded run used release mode, one million trials per policy and execution mode, RNG seed 42, and four Rayon workers. Counts agreed exactly between execution modes for all twelve event/policy combinations. Each row below reports the actual champion's simulated championship probability under each policy, as saved in [summary.csv](results/slams-2026/summary.csv).

| Event | Actual champion | Historical draw | Theoretical seeded | Random draw | Correct picks in completed matches |
| --- | --- | ---: | ---: | ---: | ---: |
| Australian Open | Carlos Alcaraz | 34.3226% | 39.7019% | 32.9528% | 5 / 6 |
| Roland Garros | Alexander Zverev | 42.3136% | 46.7997% | 41.7602% | 4 / 5 |
| Wimbledon | Jannik Sinner | 52.6209% | 52.9752% | 46.3751% | 5 / 7 |
| US Open | Alexander Zverev | 48.4414% | 42.0750% | 38.1678% | 5 / 6 |

The historical draw was more favorable to the eventual US Open champion than the theoretical seeded arrangement under this model. This illustrates why the imported historical policy is distinct from the original fully seeded policy.

Match evaluation uses the **actual matchups**, including the real semifinals and final, with strengths frozen at the ranking snapshot. It is a separate calculation from the simulated championship frequencies. The model's favored player won **19 of 24 completed matches (79.17%)**. The mean binary Brier score was **0.159551**, versus **0.25** for always predicting 50/50; lower scores are better. For a given player, Brier score is `(predicted probability - actual outcome)^2`, averaged over matches; the outcome is 1 for a win and 0 for a loss. Exact 50/50 predictions receive half credit for classification accuracy. Individual predictions are saved in [match_predictions.csv](results/slams-2026/match_predictions.csv).

Three retirements and one walkover are explicitly excluded from completed-match accuracy and Brier score: Musetti–Djokovic at the Australian Open, Berrettini–Arnaldi and Arnaldi–Cobolli at Roland Garros, and Khachanov–Blockx at the US Open. The simulation still plays seven hypothetical matches per trial. It does not anticipate those disruptions or force the observed winners. The actual champion was also the most likely simulated champion in all four cases, but four events and 24 completed matches are too few to establish general predictive accuracy. Running more simulations reduces Monte Carlo noise; it does not add real observations.

The [run manifest](results/slams-2026/environment.json) records input hashes, source URLs, dependency-lock hash, and experiment settings. See [Reproduce the evaluation](#reproduce-the-evaluation) to run all four events together.

## Model and bracket policies

Each player has a positive numerical strength. The probability that player A beats player B is:

```text
P(A beats B) = strength_A / (strength_A + strength_B)
```

Equal strengths give a 50% chance. Strengths 8 and 1 give the stronger player an 8/9 chance. Only their ratio matters: multiplying every strength by the same positive number leaves all probabilities unchanged. One random draw decides an entire match. A tournament has three rounds and seven matches.

The built-in scenarios use fictional player names listed in descending strength order. Their array positions happen to match their theoretical seeds. Imported players can appear in any order; their IDs stay fixed while the seeded policy orders them by strength. Player ID, world rank, theoretical bracket seed, and command-line RNG seed are separate concepts.

| Scenario | Strengths for seeds 1–8 | Question |
| --- | --- | --- |
| `equal` | 1, 1, 1, 1, 1, 1, 1, 1 | Does the simulation recover equal championship chances? |
| `gradual` | 8, 7, 6, 5, 4, 3, 2, 1 | Who benefits when ability decreases gradually? |
| `top-heavy` | 10, 9, 3, 3, 2, 2, 1, 1 | How much does separating two favorites help them? |
| `one-favorite` | 8, 1, 1, 1, 1, 1, 1, 1 | Does placement matter when the favorite faces equivalent opponents? |

The seeded policy uses this fixed arrangement:

```text
Quarterfinals             Semifinals                  Final
1 versus 8 -----+
               +------ upper-half winner -----+
4 versus 5 -----+                              |
                                              +------ champion
2 versus 7 -----+                              |
               +------ lower-half winner -----+
3 versus 6 -----+
```

The top two seeds cannot meet before the final; the top four cannot meet before the semifinals. This is the project's chosen fully seeded bracket, not a reproduction of every professional tennis draw rule. There is no reseeding between rounds.

The random policy uniformly shuffles all eight players into the bracket before **each tournament**. It then uses the same tournament logic. All three policies use the same match probability model.

## Rust concepts explored

Rayon's parallel iterator API distributes the independent simulations across workers. In [src/lib.rs](src/lib.rs), `into_par_iter()` distributes trial indices, `fold()` accumulates private championship arrays, and `reduce()` combines those arrays. See the official [Rayon iterator documentation](https://docs.rs/rayon/1.11.0/rayon/iter/trait.ParallelIterator.html).

Ownership keeps the data flow simple. All tasks borrow the configuration and strengths immutably. Each trial owns its bracket and RNG. Each fold owns its `[u64; 8]` counters, which are moved into the reduction. No shared counter is mutated, so the simulation does not need a mutex or reference-counted ownership. Rayon requires shared references to be safe to share (`Sync`) and moved values to be safe to send (`Send`); these arrays and configuration types meet those requirements.

`clap` derives the argument parser and scenario choices. `NonZeroU64` and `NonZeroUsize` make zero trials and zero workers invalid at parsing time. Enums model the finite choices, and errors propagate with `Result` and `?`.

Tournament importing adds [Serde's `Deserialize` derive](https://serde.rs/derive.html). [src/tournament.rs](src/tournament.rs) reads JSON into typed structures, rejects unknown fields, and validates strengths, unique names, bracket permutations, and recorded winner progression before constructing an immutable `Tournament`. Rayon tasks borrow that validated tournament. The `csv` crate quotes imported names correctly, including commas or quotation marks.

### Why parallel execution stays reproducible

Using one RNG per worker would make results depend on how Rayon assigns trials. Instead:

1. The master seed and bracket policy determine a 32-byte ChaCha key.
2. Each tournament's numeric trial index becomes its ChaCha stream number.
3. That tournament owns its `ChaCha8Rng`, regardless of which worker executes it.
4. Only integer championship counts are reduced. Floating-point percentages are calculated after the reduction.

Bracket policies use different keys, so shuffling does not consume draws from the seeded experiment. Scenarios and imported fields reuse the same stream assignment to make changes in strengths easy to compare; the event name is not an RNG input. Sequential and parallel runs call the same single-tournament function. Actual results are stored for evaluation and are never read by that function.

The explicit generator comes from [rand_chacha](https://docs.rs/rand_chacha/0.9.0/rand_chacha/), which documents deterministic, portable generators. [rand](https://docs.rs/rand/0.9.2/rand/) supplies floating-point draws and shuffling. Keep the code and locked dependencies unchanged when reproducing counts; changing the RNG, shuffle implementation, or order of draws can change the experiment. Exact agreement across execution modes is checked on the same build and machine.

## Evaluation and recorded results

The synthetic experiments were recorded on an Apple M2 with eight logical CPUs, Rust 1.98.1, release builds, and four Rayon workers. The [environment record](results/environment.json) captures the toolchain, experiment settings, and timing method.

### Championship probabilities

The outcome experiment uses 100,000 trials for every scenario and policy, with RNG seed 42. Sequential and parallel counts matched exactly for every case. Full player counts and percentages are in [outcomes.csv](results/outcomes.csv).

Seed 1's observed championship percentages:

| Scenario | Seeded | Random | Seeded minus random |
| --- | ---: | ---: | ---: |
| Equal | 12.559% | 12.454% | +0.105 percentage points |
| Gradual | 33.555% | 27.147% | +6.408 percentage points |
| Top-heavy | 44.249% | 40.528% | +3.721 percentage points |
| One favorite | 70.214% | 69.967% | +0.247 percentage points |

The complete gradual-strength comparison makes the tradeoff clearer:

| Seed | Player | Strength | Seeded wins | Seeded % | Random wins | Random % |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 1 | Avery | 8 | 33,555 | 33.555 | 27,147 | 27.147 |
| 2 | Blake | 7 | 24,474 | 24.474 | 22,575 | 22.575 |
| 3 | Casey | 6 | 17,208 | 17.208 | 18,196 | 18.196 |
| 4 | Drew | 5 | 11,493 | 11.493 | 13,838 | 13.838 |
| 5 | Emery | 4 | 7,267 | 7.267 | 9,622 | 9.622 |
| 6 | Finley | 3 | 4,039 | 4.039 | 5,625 | 5.625 |
| 7 | Gray | 2 | 1,662 | 1.662 | 2,455 | 2.455 |
| 8 | Harper | 1 | 302 | 0.302 | 542 | 0.542 |

In this gradual scenario, the fixed seeded bracket benefits the strongest two players and reduces the other players' championship chances. In the top-heavy scenario, the top two win a combined 83.158% of seeded tournaments versus 76.297% of random tournaments. These conclusions describe the specified strengths and bracket, rather than a universal guarantee for every strength distribution.

There are also useful controls. With equal strengths, every player's exact championship probability is `(1/2)^3 = 12.5%`, regardless of placement. With one favorite, its exact probability is `(8/9)^3 = 70.233%` in either bracket because all seven opponents have the same strength. The observed differences in those two controls are sampling variation. In the one-favorite scenario, the weaker players can still have different probabilities in the fixed bracket: encountering the favorite in round one is different from potentially encountering it in the final.

For an estimated probability `p` from `N` trials, the estimated Monte Carlo standard error is `sqrt(p * (1 - p) / N)`. The CSV multiplies it by 100 to report percentage points. At 100,000 trials the maximum standard error is about 0.158 percentage points for one estimate. The maximum standard error for a difference between the two policy estimates is about 0.224 percentage points, assuming independent policy streams. This is simulation uncertainty, not evidence that the model fits real tennis. Normal approximations are unsuitable for rare outcomes with very small counts.

### Execution time

The benchmark uses the gradual scenario and seed 42, with five measurements per workload and execution mode. The table reports median **simulation time in milliseconds**; speedup is median sequential time divided by median parallel time.

| Trials per policy | Bracket | Sequential ms | Parallel ms, 4 workers | Speedup |
| ---: | --- | ---: | ---: | ---: |
| 100 | Seeded | 0.0210 | 0.0310 | 0.68x |
| 100 | Random | 0.0241 | 0.0203 | 1.18x |
| 10,000 | Seeded | 2.1082 | 0.6566 | 3.21x |
| 10,000 | Random | 2.3946 | 0.7342 | 3.26x |
| 1,000,000 | Seeded | 210.8148 | 60.8591 | 3.46x |
| 1,000,000 | Random | 241.3434 | 69.8907 | 3.45x |

For large batches, four workers reduced simulation time substantially in this run. For 100 trials, the absolute times are only tens of microseconds; scheduling overhead and noise are comparable to the useful work. The small random-bracket speedup should not be treated as a reliable general advantage.

Timing uses `Instant` inside the Rust program. It includes RNG initialization, random bracket shuffling when applicable, all matches, aggregation, and Rayon dispatch. It excludes compilation, argument parsing, thread-pool creation, warmup, and output. Each implementation warms up with `min(trials, 1000)` discarded trials before timing. Thus these are measurements with initialized workers, not complete command startup times.

The Python script alternates sequential-first and parallel-first order between repetitions. It always runs the seeded policy before the random policy within an invocation. Repeating the same seed measures runtime variation, not new statistical samples. [benchmark_runs.csv](results/benchmark_runs.csv) preserves every measured time; [benchmark_summary.csv](results/benchmark_summary.csv) includes medians, minima, and maxima. Some million-trial parallel runs were much slower than their median, so report both the method and variability when presenting the results.

### Reproduce the evaluation

Both scripts build the release binary and check that sequential and parallel counts match. These commands use the recorded experiment settings and write to separate directories:

```sh
# Synthetic scenarios and repeated runtime measurements
python3 scripts/evaluate.py \
  --trials 100000 --threads 4 --repeats 5 --seed 42 --out-dir results/new-run

# All four imported Grand Slams and completed-match evaluation
python3 scripts/evaluate_tournaments.py \
  --trials 1000000 --threads 4 --seed 42 --out-dir results/slams-new-run
```

`evaluate.py` writes `outcomes.csv`, `benchmark_runs.csv`, `benchmark_summary.csv`, and `environment.json`. Its `--sizes` option changes the benchmark workloads; `--threads` changes the Rayon worker count.

`evaluate_tournaments.py` writes per-event CSVs, combined championship counts, match predictions, a summary, and an input manifest. It accepts `--input-dir` for a different collection of tournament files. Its timings are single warmed measurements, so use the repeated synthetic benchmark when evaluating performance.

Without `--out-dir`, the scripts overwrite their outputs in `results/` and `results/slams-2026/`, respectively. The README tables describe the checked-in measurements; new runs do not update those tables automatically. Keep the inputs, code, seed, and `Cargo.lock` unchanged to reproduce championship counts. Execution times will vary.

## Correctness checks

Run the test suites, formatting check, and Clippy from the project directory:

```sh
cargo test --locked
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
python3 -m unittest discover -s scripts -p 'test_*.py'
```

The 19 Rust tests and 3 Python evaluation tests cover:

- Seeded placement contains every player once and protects the top seeds.
- Random draws are permutations and vary across trials.
- Match probabilities have the expected symmetry and strength ratios.
- Championship totals equal trial counts, including single-trial runs and uneven workloads.
- Sequential and parallel counts agree for all scenarios and policies, with 1, 2, and 4 workers and several seeds, including zero and `u64::MAX`.
- Repeated runs reproduce counts, while a changed seed changes the tested results.
- Equal-strength and one-favorite simulations agree with known probabilities.
- An independent recursive probability-tree calculation agrees with seeded simulations for every scenario, within six standard errors plus a rounding allowance.
- The CLI rejects invalid values and produces the expected comparison and CSV output.
- Imports reject invalid strengths, duplicate names, malformed brackets, impossible recorded winners, and misspelled fields. The CLI rejects conflicting input options and safely quotes CSV fields.
- All four imports give identical sequential/parallel counts under all three policies. A nonidentity historical draw agrees with an independent exact probability calculation.
- Changing or removing valid actual results cannot change simulated counts. Evaluation tests check known Brier scores, ties, and retirement/walkover exclusions.

The probability-tree oracle enumerates possible winners mathematically rather than calling the simulation's tournament loop. This helps catch a shared bug that merely comparing sequential and parallel implementations would miss. Statistical checks use fixed seeds and generous tolerances; they complement exact invariants rather than proving the generator's randomness.

## Limitations

The model assigns each player a fixed strength and draws one outcome for each match. It does not model points, sets, surface effects, fatigue, injuries, or changes in form. Ranking points are an uncalibrated strength proxy in the imported experiments. Their championship probabilities are conditional on the observed quarterfinal field.

The experiments demonstrate bracket effects and reproducible parallel simulation under these assumptions. Evaluating predictive performance would require a larger collection of tournaments and a strength model fitted and assessed on separate data. Increasing the trial count improves the precision of the simulation estimates, but does not address model bias or the small number of observed matches.

## Project structure

| Path | Purpose |
| --- | --- |
| [src/lib.rs](src/lib.rs) | Match model, bracket policies, trial RNGs, and sequential/parallel simulation |
| [src/main.rs](src/main.rs) | CLI arguments, timing, comparison checks, and table/CSV output |
| [src/tournament.rs](src/tournament.rs) | Typed tournament inputs and JSON validation |
| [src/tests.rs](src/tests.rs), [tests/](tests/) | Simulation unit tests and CLI/import integration tests |
| [data/tournaments/](data/tournaments/) | Tournament JSON files, input format, and data-source notes |
| [scripts/](scripts/) | Experiment runners and Python evaluation tests |
| [results/](results/) | Recorded championship counts, benchmarks, and experiment metadata |
| [PRESENTATION.md](PRESENTATION.md) | Presentation outline and demonstration commands |
