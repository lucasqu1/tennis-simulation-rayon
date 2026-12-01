use std::{num::NonZeroU64, path::PathBuf};

use rayon::ThreadPoolBuilder;
use serde_json::{Value, json};
use tennis_sim::{Bracket, Config, Tournament, simulate_parallel, simulate_sequential};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("data/tournaments/2026")
        .join(name)
}

fn input() -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture("australian-open.json")).unwrap())
        .unwrap()
}

fn config(bracket: Bracket) -> Config {
    Config {
        bracket,
        trials: NonZeroU64::new(2_003).unwrap(),
        seed: 42,
    }
}

#[test]
fn all_four_imports_are_reproducible_with_every_policy() {
    for threads in [1, 4] {
        let pool = ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        for name in [
            "australian-open.json",
            "roland-garros.json",
            "wimbledon.json",
            "us-open.json",
        ] {
            let field = Tournament::from_path(fixture(name)).unwrap();
            for bracket in [Bracket::Historical, Bracket::Seeded, Bracket::Random] {
                let cfg = config(bracket);
                let seq = simulate_sequential(&cfg, &field);
                assert_eq!(seq.total(), cfg.trials.get());
                assert_eq!(
                    seq,
                    pool.install(|| simulate_parallel(&cfg, &field)),
                    "{name} {bracket:?}"
                );
            }
        }
    }
}

#[test]
fn malformed_tournament_data_is_rejected() {
    let original = input();
    let mut cases = Vec::new();
    for strength in [json!(0), json!(-1), json!(1e308), Value::Null] {
        let mut value = original.clone();
        value["players"][0]["strength"] = strength;
        cases.push(value);
    }
    for slots in [
        json!([0, 1, 2, 3, 4, 5, 6, 6]),
        json!([0, 1, 2, 3, 4, 5, 6, 8]),
        json!([0, 1]),
    ] {
        let mut value = original.clone();
        value["historical_slots"] = slots;
        cases.push(value);
    }
    let mut value = original.clone();
    value["players"].as_array_mut().unwrap().pop();
    cases.push(value);
    let mut value = original.clone();
    value["players"][1]["name"] = json!(" carlos alcaraz ");
    cases.push(value);
    let mut value = original.clone();
    value["players"][0]["rank"] = json!(0);
    cases.push(value);
    let mut value = original.clone();
    value["players"][0]["name"] = json!("Bad\nName");
    cases.push(value);
    let mut value = original.clone();
    value["actual_results"]["winners"][0] = json!(7);
    cases.push(value);
    let mut value = original.clone();
    value["actual_results"]["winners"][4] = json!(1); // eliminated in QF
    cases.push(value);
    let mut value = original.clone();
    value["actual_results"]["statuses"][0] = json!("typo");
    cases.push(value);
    let mut value = original.clone();
    value["strength_modle"] = json!("misspelled");
    cases.push(value);
    for value in cases {
        assert!(
            Tournament::from_json(&value.to_string()).is_err(),
            "accepted {value}"
        );
    }
    assert!(Tournament::from_json("not JSON").is_err());
}

#[test]
fn recorded_results_and_metadata_do_not_influence_simulations() {
    let mut value = input();
    let original = Tournament::from_json(&value.to_string()).unwrap();
    // A different but valid observed bracket: the left player always advances.
    value["actual_results"]["winners"] = json!([0, 2, 4, 6, 0, 4, 0]);
    value["actual_results"]["statuses"] = json!(vec!["walkover"; 7]);
    value["name"] = json!("Changed metadata");
    let altered = Tournament::from_json(&value.to_string()).unwrap();
    value.as_object_mut().unwrap().remove("actual_results");
    let without_results = Tournament::from_json(&value.to_string()).unwrap();
    for bracket in [Bracket::Historical, Bracket::Seeded, Bracket::Random] {
        let expected = simulate_sequential(&config(bracket), &original);
        assert_eq!(expected, simulate_sequential(&config(bracket), &altered));
        assert_eq!(
            expected,
            simulate_sequential(&config(bracket), &without_results)
        );
    }
}

#[test]
fn theoretical_seeding_uses_strength_not_file_order_or_world_rank() {
    let field = Tournament::from_path(fixture("australian-open.json")).unwrap();
    // Strength order: Alcaraz, Sinner, Zverev, Djokovic, Musetti, de Minaur,
    // Shelton, Tien. Map those eight seeds into (1,8),(4,5),(2,7),(3,6).
    assert_eq!(field.seeded_slots(), [0, 3, 5, 4, 7, 6, 2, 1]);
    assert_eq!(field.historical_slots(), [0, 1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn historical_bracket_uses_imported_slots_and_agrees_with_exact_probabilities() {
    fn exact(slots: &[usize], strengths: &[f64; 8]) -> [f64; 8] {
        let mut result = [0.0; 8];
        if slots.len() == 1 {
            result[slots[0]] = 1.0;
        } else {
            let half = slots.len() / 2;
            let left = exact(&slots[..half], strengths);
            let right = exact(&slots[half..], strengths);
            for (a, pa) in left.iter().enumerate() {
                for (b, pb) in right.iter().enumerate() {
                    result[a] += pa * pb * strengths[a] / (strengths[a] + strengths[b]);
                    result[b] += pa * pb * strengths[b] / (strengths[a] + strengths[b]);
                }
            }
        }
        result
    }
    let mut value = input();
    value.as_object_mut().unwrap().remove("actual_results");
    // Nonidentity order catches accidentally hardcoding the input array order.
    value["historical_slots"] = json!([0, 7, 2, 5, 1, 3, 4, 6]);
    let field = Tournament::from_json(&value.to_string()).unwrap();
    let cfg = Config {
        trials: NonZeroU64::new(100_000).unwrap(),
        ..config(Bracket::Historical)
    };
    let simulated = simulate_sequential(&cfg, &field);
    let expected = exact(&field.historical_slots(), &field.strengths());
    for (i, p) in expected.iter().enumerate() {
        let observed = simulated.wins[i] as f64 / 100_000.0;
        assert!((observed - p).abs() < 6.0 * (p * (1.0 - p) / 100_000.0).sqrt() + 0.00001);
    }
}
