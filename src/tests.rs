use super::*;
use rayon::ThreadPoolBuilder;

const SCENARIOS: [Scenario; 4] = [
    Scenario::Equal,
    Scenario::Gradual,
    Scenario::TopHeavy,
    Scenario::OneFavorite,
];
const BRACKETS: [Bracket; 2] = [Bracket::Seeded, Bracket::Random];

fn config(bracket: Bracket, trials: u64) -> Config {
    Config {
        bracket,
        trials: NonZeroU64::new(trials).unwrap(),
        seed: 42,
    }
}

#[test]
fn seeded_draw_protects_top_seeds_and_contains_every_player() {
    let mut sorted = SEEDED_SLOTS;
    sorted.sort_unstable();
    assert_eq!(sorted, [0, 1, 2, 3, 4, 5, 6, 7]);
    let position = |player| SEEDED_SLOTS.iter().position(|&p| p == player).unwrap();
    assert_ne!(
        position(0) / 4,
        position(1) / 4,
        "top two meet only in the final"
    );
    let mut quarters = (0..4).map(|p| position(p) / 2).collect::<Vec<_>>();
    quarters.sort_unstable();
    assert_eq!(
        quarters,
        vec![0, 1, 2, 3],
        "top four have distinct quarterfinals"
    );
}

#[test]
fn random_draws_are_permutations_and_change_between_trials() {
    let mut draws = std::collections::HashSet::new();
    for trial in 0..100 {
        let mut rng = trial_rng(42, trial, Bracket::Random);
        let draw = draw_bracket(
            &Tournament::from_scenario(Scenario::Equal),
            Bracket::Random,
            &mut rng,
        );
        draws.insert(draw);
        let mut sorted = draw;
        sorted.sort_unstable();
        assert_eq!(sorted, [0, 1, 2, 3, 4, 5, 6, 7]);
    }
    assert!(draws.len() > 90);
}

#[test]
fn match_model_is_symmetric_and_uses_strength_ratios() {
    assert_eq!(match_probability(1.0, 1.0), 0.5);
    assert_eq!(match_probability(3.0, 1.0), 0.75);
    assert_eq!(match_probability(30.0, 10.0), 0.75);
    for a in [1.0, 3.0, 8.0] {
        for b in [1.0, 4.0, 10.0] {
            assert!((match_probability(a, b) + match_probability(b, a) - 1.0).abs() < 1e-12);
        }
    }
}

#[test]
fn sequential_and_parallel_are_identical_across_thread_counts() {
    for threads in [1, 2, 4] {
        let pool = ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        for scenario in SCENARIOS {
            for bracket in BRACKETS {
                for trials in [1, 37, 1_001] {
                    let mut cfg = config(bracket, trials);
                    for seed in [0, 42, u64::MAX] {
                        cfg.seed = seed;
                        let field = Tournament::from_scenario(scenario);
                        let sequential = simulate_sequential(&cfg, &field);
                        assert_eq!(sequential.total(), trials);
                        assert_eq!(
                            sequential,
                            pool.install(|| simulate_parallel(&cfg, &field)),
                            "{cfg:?}; {threads} workers"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn same_seed_repeats_and_different_seed_changes_results() {
    for bracket in BRACKETS {
        let mut cfg = config(bracket, 5_000);
        let field = Tournament::from_scenario(Scenario::Gradual);
        let first = simulate_sequential(&cfg, &field);
        assert_eq!(first, simulate_sequential(&cfg, &field));
        cfg.seed += 1;
        assert_ne!(first, simulate_sequential(&cfg, &field));
    }
}

// An independent oracle: recursively combine every possible winner of the two
// child subtrees. This computes exact probabilities without random sampling.
fn exact_probabilities(slots: &[usize], strengths: &[f64; PLAYER_COUNT]) -> [f64; PLAYER_COUNT] {
    let mut probabilities = [0.0; PLAYER_COUNT];
    if slots.len() == 1 {
        probabilities[slots[0]] = 1.0;
        return probabilities;
    }
    let middle = slots.len() / 2;
    let left = exact_probabilities(&slots[..middle], strengths);
    let right = exact_probabilities(&slots[middle..], strengths);
    for (a, &p_a) in left.iter().enumerate() {
        for (b, &p_b) in right.iter().enumerate() {
            let joint = p_a * p_b;
            probabilities[a] += joint * strengths[a] / (strengths[a] + strengths[b]);
            probabilities[b] += joint * strengths[b] / (strengths[a] + strengths[b]);
        }
    }
    probabilities
}

fn assert_close_to_exact(results: &Results, exact: &[f64; PLAYER_COUNT]) {
    let n = results.total() as f64;
    for (i, &p) in exact.iter().enumerate() {
        let estimate = results.wins[i] as f64 / n;
        let tolerance = 6.0 * (p * (1.0 - p) / n).sqrt() + 1.0 / n;
        assert!(
            (estimate - p).abs() < tolerance,
            "player {i}: observed {estimate}, expected {p}"
        );
    }
}

#[test]
fn equal_players_win_one_eighth_under_both_policies() {
    for bracket in BRACKETS {
        let results = simulate_sequential(
            &config(bracket, 100_000),
            &Tournament::from_scenario(Scenario::Equal),
        );
        assert_close_to_exact(&results, &[0.125; PLAYER_COUNT]);
    }
}

#[test]
fn lone_favorite_has_same_known_probability_in_either_bracket() {
    let favorite = (8.0_f64 / 9.0).powi(3);
    let mut expected = [(1.0 - favorite) / 7.0; PLAYER_COUNT];
    expected[0] = favorite;
    // In a fixed bracket the weaker players have different paths to the final,
    // so only the favorite has the same analytic probability under both rules.
    for bracket in BRACKETS {
        let results = simulate_sequential(
            &config(bracket, 100_000),
            &Tournament::from_scenario(Scenario::OneFavorite),
        );
        let observed = results.wins[0] as f64 / results.total() as f64;
        assert!((observed - favorite).abs() < 0.01);
        if bracket == Bracket::Random {
            assert_close_to_exact(&results, &expected);
        }
    }
}

#[test]
fn seeded_simulations_agree_with_exact_probability_tree() {
    for scenario in SCENARIOS {
        let exact = exact_probabilities(&SEEDED_SLOTS, &scenario.strengths());
        assert!((exact.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        let results = simulate_sequential(
            &config(Bracket::Seeded, 100_000),
            &Tournament::from_scenario(scenario),
        );
        assert_close_to_exact(&results, &exact);
    }
}
