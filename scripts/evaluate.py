#!/usr/bin/env python3
"""Reproduce the draft experiments using only Python's standard library.

The Rust binary measures simulation time. Python handles repeated invocations,
alternates mode order, checks counts, and records raw data plus median timings.
"""

import argparse
import csv
import io
import json
import os
import platform
import statistics
import subprocess
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCENARIOS = ("equal", "gradual", "top-heavy", "one-favorite")


def positive_int(value):
    number = int(value)
    if number < 1:
        raise argparse.ArgumentTypeError("must be positive")
    return number


def capture(command):
    return subprocess.check_output(command, cwd=ROOT, text=True).strip()


def write_csv(path, rows):
    with path.open("w", newline="") as file:
        writer = csv.DictWriter(file, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)


def simulate(binary, scenario, trials, mode, seed, threads):
    text = capture([
        str(binary), "--scenario", scenario, "--trials", str(trials),
        "--mode", mode, "--seed", str(seed), "--threads", str(threads),
        "--bracket", "both", "--format", "csv",
    ])
    rows = list(csv.DictReader(io.StringIO(text)))
    expected_modes = ("sequential", "parallel") if mode == "compare" else (mode,)
    assert len(rows) == 8 * 2 * len(expected_modes)
    for bracket in ("seeded", "random"):
        counts = []
        for execution in expected_modes:
            group = [row for row in rows if row["bracket"] == bracket and row["mode"] == execution]
            assert [int(row["player_id"]) for row in group] == list(range(1, 9))
            wins = tuple(int(row["wins"]) for row in group)
            assert sum(wins) == trials
            counts.append(wins)
        assert all(wins == counts[0] for wins in counts)
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--threads", type=positive_int, default=4)
    parser.add_argument("--trials", type=positive_int, default=100_000,
                        help="outcome trials per scenario and bracket")
    parser.add_argument("--repeats", type=positive_int, default=5)
    parser.add_argument("--sizes", type=positive_int, nargs="+", default=[100, 10_000, 1_000_000])
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--out-dir", type=Path, default=ROOT / "results")
    args = parser.parse_args()
    if not 0 <= args.seed <= 2**64 - 1:
        parser.error("seed must fit in an unsigned 64-bit integer")
    if len(set(args.sizes)) != len(args.sizes):
        parser.error("benchmark sizes must be distinct")

    subprocess.run(["cargo", "build", "--release", "--locked"], cwd=ROOT, check=True)
    # Respect Cargo's configured target directory instead of assuming ./target.
    metadata = json.loads(capture(["cargo", "metadata", "--no-deps", "--format-version", "1", "--locked"]))
    binary = Path(metadata["target_directory"]) / "release" / ("tennis-sim.exe" if os.name == "nt" else "tennis-sim")
    args.out_dir.mkdir(parents=True, exist_ok=True)

    outcomes = []
    for scenario in SCENARIOS:
        print(f"Outcome experiment: {scenario}, {args.trials:,} trials", flush=True)
        outcomes.extend(simulate(binary, scenario, args.trials, "compare", args.seed, args.threads))
    write_csv(args.out_dir / "outcomes.csv", outcomes)

    timings = []
    for trials in args.sizes:
        for repeat in range(1, args.repeats + 1):
            print(f"Timing experiment: {trials:,} trials, repeat {repeat}/{args.repeats}", flush=True)
            modes = ["sequential", "parallel"] if repeat % 2 else ["parallel", "sequential"]
            baseline = {}
            for mode in modes:
                rows = simulate(binary, "gradual", trials, mode, args.seed, args.threads)
                for bracket in ("seeded", "random"):
                    group = [row for row in rows if row["bracket"] == bracket]
                    wins = tuple(row["wins"] for row in group)
                    if bracket in baseline:
                        assert wins == baseline[bracket], "mode changed championship counts"
                    baseline[bracket] = wins
                    timings.append({
                        "trials": trials, "bracket": bracket, "mode": mode,
                        "threads": group[0]["threads"], "repeat": repeat,
                        "seed": args.seed, "elapsed_seconds": group[0]["elapsed_seconds"],
                    })
    write_csv(args.out_dir / "benchmark_runs.csv", timings)

    summary = []
    for trials in args.sizes:
        for bracket in ("seeded", "random"):
            by_mode = {
                mode: [float(row["elapsed_seconds"]) for row in timings
                       if row["trials"] == trials and row["bracket"] == bracket and row["mode"] == mode]
                for mode in ("sequential", "parallel")
            }
            seq, par = by_mode["sequential"], by_mode["parallel"]
            seq_median, par_median = statistics.median(seq), statistics.median(par)
            summary.append({
                "trials": trials, "bracket": bracket, "parallel_threads": args.threads,
                "repeats": args.repeats, "sequential_median_seconds": f"{seq_median:.9f}",
                "parallel_median_seconds": f"{par_median:.9f}",
                "speedup": f"{seq_median / par_median:.4f}",
                "sequential_min_seconds": f"{min(seq):.9f}",
                "sequential_max_seconds": f"{max(seq):.9f}",
                "parallel_min_seconds": f"{min(par):.9f}",
                "parallel_max_seconds": f"{max(par):.9f}",
            })
    write_csv(args.out_dir / "benchmark_summary.csv", summary)

    environment = {
        "recorded_at": datetime.now().astimezone().isoformat(),
        "platform": platform.platform(), "architecture": platform.machine(),
        "logical_cpus_reported": os.cpu_count(), "python": platform.python_version(),
        "rustc": capture(["rustc", "--version"]), "cargo": capture(["cargo", "--version"]),
        "profile": "release", "parallel_threads": args.threads,
        "outcome_trials": args.trials, "benchmark_sizes": args.sizes,
        "benchmark_repeats": args.repeats, "seed": args.seed,
        "timing_scope": "Rust simulation only; parsing, pool creation, warmup, and output excluded",
        "warmup_trials": "min(requested trials, 1000) before each measurement",
        "mode_order": "sequential first on odd repeats, parallel first on even repeats",
        "bracket_order": "seeded then random within each invocation",
        "benchmark_scenario": "gradual",
        "note": "Timings depend on hardware, power settings, and competing workloads.",
    }
    if platform.system() == "Darwin":
        cpu = subprocess.run(["sysctl", "-n", "machdep.cpu.brand_string"], text=True, capture_output=True)
        environment["cpu_model"] = cpu.stdout.strip() if cpu.returncode == 0 else "unavailable"
    (args.out_dir / "environment.json").write_text(json.dumps(environment, indent=2) + "\n")
    print(f"Wrote outcome counts, raw timings, median timings, and environment to {args.out_dir}")


if __name__ == "__main__":
    main()
