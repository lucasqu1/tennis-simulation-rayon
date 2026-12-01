## 1. Question and project scope — 1 minute

- How does a seeded bracket change each player's chance of winning an eight-player tournament?
- How does that effect depend on the distribution of player strengths?
- Can Rayon speed up the experiment without changing any championship counts?

Show the seeded bracket diagram from the README. Explain that the application simulates entire match outcomes rather than individual tennis points.

## 2. Model and scenarios — 1 minute

Show `P(A wins) = strength_A / (strength_A + strength_B)`.

Use strength 8 versus strength 1 as a quick example: the stronger player wins with probability 8/9. Introduce the equal, gradual, top-heavy, and one-favorite scenarios. Explain why equal strengths and a single favorite are useful controls with known answers.

Mention that the fully seeded arrangement is the project's chosen policy. The four built-in scenarios are fictional; imported tournaments use actual quarterfinal fields and historical ranking points as a baseline strength measure.

## 3. Short CLI demonstration — 1 minute

Build before presenting so compilation does not use demo time:

```sh
cargo build --release --locked
```

Run from the project directory:

```sh
./target/release/tennis-sim --scenario gradual --trials 100000 --seed 42 --mode compare --threads 4
```

Point out the per-player counts, two bracket policies, timings, and `Counts match exactly.` message. Use `results/example.txt` as a backup if a live demo is inconvenient. Timing numbers will vary.

An alternative demo showing the real-data extension:

```sh
./target/release/tennis-sim --tournament data/tournaments/2026/wimbledon.json --trials 100000 --threads 4
```

Show how the eight players, actual draw, and ranking-point strengths come from the JSON file. Use `--bracket all` to compare that draw with the two theoretical policies.

## 4. Teach Rayon and ownership — 2 minutes

Open `simulate_parallel` in `src/lib.rs` and walk through the actual code:

- `into_par_iter()` exposes independent tournament indices to Rayon.
- Each task borrows the same immutable configuration and strength array.
- Each tournament owns its RNG and bracket.
- `fold()` creates local championship counters; there is no contended shared counter.
- `reduce()` merges the counter arrays using integer addition.

Explain the difference from a sequential fold: Rayon can produce several partial accumulators, so a final reduction combines them. Ownership lets those arrays move between tasks, while `Send` and `Sync` express which values and references may cross thread boundaries.

This is the main teaching section for classmates who have not used Rayon. Use the [official iterator documentation](https://docs.rs/rayon/1.11.0/rayon/iter/trait.ParallelIterator.html) as a reference, but explain the code in your own words.

## 5. Reproducibility and correctness — 1 minute

Describe the potential bug: assigning one RNG to each worker ties random draws to the scheduler. Adding workers can then change results.

Show `trial_rng`: the experiment determines the key, and the trial number determines the stream. A trial gets the same stream wherever it runs. Integer reduction also avoids floating-point addition-order differences.

Mention the 19 Rust tests and 3 Python tests, especially exact agreement across workers, independent probability-tree checks, and the check that actual results cannot influence simulation outcomes. Agreement between two implementations alone would not catch a bug in shared tournament logic.

## 6. Championship results — 1.5 minutes

Show the README's seed-1 scenario table and, if space permits, the complete gradual-strength table or a chart made from `results/outcomes.csv`.

Key observations from the recorded experiment:

- In the gradual scenario, seed 1 wins 33.555% of seeded tournaments versus 27.147% of random tournaments.
- In the top-heavy scenario, the top two players together win 83.158% versus 76.297%.
- Equal strengths imply exactly 12.5% per player in theory.
- One favorite implies exactly `(8/9)^3`, about 70.233%, for that player under both policies. Differences in sampled estimates are noise; the weaker players can still be affected by their positions.

Give the sample size and RNG seed. Clarify that these are conclusions about the stated model. Separate Monte Carlo uncertainty from whether the model is realistic.

For a presentation focused on real tournaments, replace part of this section with the four-Slam table in the README. The baseline favored the winner in 19 of 24 completed matches; three retirements and one walkover were excluded. The Brier score was 0.159551, compared with 0.25 for a 50/50 forecast. Explain that match evaluation uses actual matchups and frozen historical strengths, while championship probabilities come from the tournament simulations. Four events are a small case study, and no model parameters were fitted.

## 7. Performance results — 1 minute

Show the README timing table or use `results/benchmark_summary.csv` to make a graph.

- At one million trials, four workers gave approximately 3.46x seeded and 3.45x random speedups in the recorded run.
- At 100 trials, useful work takes only tens of microseconds, and overhead can dominate.
- Measurements use release mode, five repetitions, medians, and alternating execution-mode order.
- They exclude startup, thread-pool construction, warmup, and output. Raw runs show variability, including slower parallel outliers.

Explain why a single wall-clock measurement or a debug build would be a weak basis for a performance conclusion.

## 8. Reflection and next step — 0.5 minutes

Replace these prompts with your own experience before presenting:

- Which Rust ownership or borrowing decision was difficult to understand or implement?
- What did you find surprising, frustrating, or enjoyable about Rayon or reproducibility?
- What would you change if you had another week?

Close with the instructor's real-match calibration suggestion: the project now imports and evaluates real tournaments, but the ranking-point model is still untuned. Fit strengths using earlier matches, evaluate on later events, then rerun the bracket experiment.

## Possible questions to prepare for

- Why does the one-favorite control have the same exact probability in either bracket?
- Why are integer reductions reproducible when floating-point reductions may not be?
- Why does the seeded policy not improve every player's championship chance?
- Does the simulator reproduce official tennis seeding rules? It implements the explicitly defined eight-seed policy.
- Does a 3.46x speedup mean the entire CLI invocation is 3.46x faster? The benchmark measures the simulation with workers already initialized.
- How would real data change the model, and how would you avoid using future results to estimate past strengths?
