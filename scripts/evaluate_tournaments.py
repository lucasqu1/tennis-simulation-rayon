#!/usr/bin/env python3
"""Run imported quarterfinal fields and score their actual completed matches.

Rust performs every tournament simulation. This standard-library-only script
records CSV output, checks mode equality, and evaluates the fixed match model
against actual matchups. Historical results never determine simulated winners.
"""

import argparse
import csv
import hashlib
import io
import json
import platform
import subprocess
from datetime import datetime
from pathlib import Path

from evaluate import ROOT, capture, positive_int, write_csv


def evaluate_matches(tournament):
    """Return one row per observed match, including explicitly excluded matches."""
    actual = tournament.get("actual_results")
    if actual is None:
        return []
    players = tournament["players"]
    slots = list(tournament["historical_slots"])
    predictions = []
    next_match = 0
    for remaining, round_name in ((8, "QF"), (4, "SF"), (2, "F")):
        for match_index in range(remaining // 2):
            a, b = slots[2 * match_index:2 * match_index + 2]
            winner = actual["winners"][next_match]
            status = actual["statuses"][next_match]
            assert winner in (a, b)
            pa = players[a]["strength"] / (players[a]["strength"] + players[b]["strength"])
            winner_probability = pa if winner == a else 1.0 - pa
            completed = status == "completed"
            # A 50/50 prediction earns half credit for classification accuracy.
            credit = 0.5 if pa == 0.5 else float(winner_probability > 0.5)
            predictions.append({
                "field": tournament["name"], "round": round_name, "match_in_round": match_index + 1,
                "player_a": players[a]["name"], "player_b": players[b]["name"],
                "probability_a": f"{pa:.9f}", "actual_winner": players[winner]["name"],
                "winner_probability": f"{winner_probability:.9f}", "status": status,
                "included_in_accuracy": str(completed).lower(),
                "correct_pick_credit": credit if completed else "",
                "brier_score": f"{(1.0 - winner_probability) ** 2:.9f}" if completed else "",
            })
            slots[match_index] = winner
            next_match += 1
    return predictions


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input-dir", type=Path, default=ROOT / "data/tournaments/2026")
    parser.add_argument("--out-dir", type=Path, default=ROOT / "results/slams-2026")
    parser.add_argument("--trials", type=positive_int, default=1_000_000)
    parser.add_argument("--threads", type=positive_int, default=4)
    parser.add_argument("--seed", type=int, default=42)
    args = parser.parse_args()
    if not 0 <= args.seed <= 2**64 - 1:
        parser.error("seed must fit in an unsigned 64-bit integer")
    event_order = {name: i for i, name in enumerate(("australian-open", "roland-garros", "wimbledon", "us-open"))}
    files = sorted(args.input_dir.glob("*.json"), key=lambda p: (event_order.get(p.stem, 99), p.name))
    if not files:
        parser.error("input directory contains no JSON files")

    subprocess.run(["cargo", "build", "--release", "--locked"], cwd=ROOT, check=True)
    cargo = json.loads(capture(["cargo", "metadata", "--no-deps", "--format-version", "1", "--locked"]))
    binary = Path(cargo["target_directory"]) / "release" / ("tennis-sim.exe" if platform.system() == "Windows" else "tennis-sim")
    args.out_dir.mkdir(parents=True, exist_ok=True)
    all_rows, all_matches, summaries, inputs = [], [], [], []

    for file in files:
        tournament = json.loads(file.read_text())
        print(f"Simulating {tournament['name']}: {args.trials:,} trials per policy and mode", flush=True)
        output = capture([
            str(binary), "--tournament", str(file.resolve()), "--bracket", "all",
            "--trials", str(args.trials), "--seed", str(args.seed),
            "--mode", "compare", "--threads", str(args.threads), "--format", "csv",
        ])
        rows = list(csv.DictReader(io.StringIO(output)))
        assert len(rows) == 48
        wins_by_policy = {}
        for policy in ("historical", "seeded", "random"):
            by_mode = {}
            for mode in ("sequential", "parallel"):
                group = [row for row in rows if row["bracket"] == policy and row["mode"] == mode]
                assert [int(row["player_id"]) for row in group] == list(range(1, 9))
                wins = [int(row["wins"]) for row in group]
                assert sum(wins) == args.trials
                by_mode[mode] = wins
            assert by_mode["sequential"] == by_mode["parallel"]
            wins_by_policy[policy] = by_mode["sequential"]
        all_rows.extend(rows)
        write_csv(args.out_dir / f"{file.stem}.csv", rows)
        matches = evaluate_matches(tournament)
        all_matches.extend(matches)
        completed = [row for row in matches if row["included_in_accuracy"] == "true"]
        actual = tournament.get("actual_results")
        champion = actual["winners"][6] if actual else None
        historical = wins_by_policy["historical"]
        best = max(historical)
        summary = {
            "field": tournament["name"], "ranking_date": tournament.get("ranking_date", ""),
            "actual_champion": tournament["players"][champion]["name"] if actual else "",
            "most_likely_champion": " / ".join(tournament["players"][i]["name"] for i, wins in enumerate(historical) if wins == best),
            "historical_champion_percentage": f"{100 * historical[champion] / args.trials:.4f}" if actual else "",
            "seeded_champion_percentage": f"{100 * wins_by_policy['seeded'][champion] / args.trials:.4f}" if actual else "",
            "random_champion_percentage": f"{100 * wins_by_policy['random'][champion] / args.trials:.4f}" if actual else "",
            "completed_matches": len(completed), "excluded_matches": len(matches) - len(completed),
            "correct_pick_credit": sum(row["correct_pick_credit"] for row in completed),
            "accuracy_percentage": f"{100 * sum(row['correct_pick_credit'] for row in completed) / len(completed):.4f}" if completed else "",
            "brier_score": f"{sum(float(row['brier_score']) for row in completed) / len(completed):.6f}" if completed else "",
            "coinflip_brier_score": "0.250000" if completed else "",
        }
        summaries.append(summary)
        inputs.append({"file": file.name, "sha256": hashlib.sha256(file.read_bytes()).hexdigest(), "sources": tournament.get("sources", [])})

    write_csv(args.out_dir / "championships.csv", all_rows)
    write_csv(args.out_dir / "summary.csv", summaries)
    if all_matches:
        write_csv(args.out_dir / "match_predictions.csv", all_matches)
    completed = [row for row in all_matches if row["included_in_accuracy"] == "true"]
    manifest = {
        "recorded_at": datetime.now().astimezone().isoformat(), "platform": platform.platform(),
        "rustc": capture(["rustc", "--version"]), "profile": "release", "trials": args.trials,
        "seed": args.seed, "parallel_threads": args.threads, "policies": ["historical", "seeded", "random"],
        "sequential_parallel_counts_match": True, "inputs": inputs,
        "cargo_lock_sha256": hashlib.sha256((ROOT / "Cargo.lock").read_bytes()).hexdigest(),
        "completed_matches": len(completed), "excluded_matches": len(all_matches) - len(completed),
        "pooled_accuracy": sum(row["correct_pick_credit"] for row in completed) / len(completed) if completed else None,
        "pooled_brier_score": sum(float(row["brier_score"]) for row in completed) / len(completed) if completed else None,
        "evaluation": "Actual completed matchups with strengths frozen at the ranking snapshot. Retirements and walkovers excluded. No tuning on these outcomes.",
        "timing": "One warmed measurement per mode and policy; these timings are not a repeated benchmark.",
    }
    (args.out_dir / "environment.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n")
    print()
    for row in summaries:
        print(f"{row['field']}: actual champion {row['actual_champion']}, simulated historical-draw title chance {row['historical_champion_percentage']}%; completed-match picks {row['correct_pick_credit']:g}/{row['completed_matches']}")
    if completed:
        print(f"Pooled completed-match accuracy: {100 * manifest['pooled_accuracy']:.2f}%; Brier: {manifest['pooled_brier_score']:.6f} (50/50 baseline: 0.25)")
    print(f"Wrote reproducible inputs manifest, championship counts, and match evaluation to {args.out_dir}")


if __name__ == "__main__":
    main()
