//! Eight-player, single-elimination tournaments. Player indices identify players
//! in their tournament's input array, independently of seed or world ranking.
//! Each trial owns its random generator; execution order cannot change its result.

use std::num::NonZeroU64;

use clap::ValueEnum;
use rand::{Rng, SeedableRng, seq::SliceRandom};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;

mod tournament;
pub use tournament::{ActualResults, MatchStatus, Player, Tournament};

pub const PLAYER_COUNT: usize = 8;
pub const PLAYER_NAMES: [&str; PLAYER_COUNT] = [
    "Avery", "Blake", "Casey", "Drew", "Emery", "Finley", "Gray", "Harper",
];

// Adjacent slots play each other. The first four slots form one semifinal half.
// In one-based seeds: (1,8), (4,5), (2,7), (3,6).
const SEEDED_SLOTS: [usize; PLAYER_COUNT] = [0, 7, 3, 4, 1, 6, 2, 5];

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Scenario {
    Equal,
    Gradual,
    TopHeavy,
    OneFavorite,
}

impl Scenario {
    /// Positive strengths in seed order; ties keep their listed order.
    pub fn strengths(self) -> [f64; PLAYER_COUNT] {
        match self {
            Self::Equal => [1.0; PLAYER_COUNT],
            Self::Gradual => [8.0, 7.0, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0],
            Self::TopHeavy => [10.0, 9.0, 3.0, 3.0, 2.0, 2.0, 1.0, 1.0],
            Self::OneFavorite => [8.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Equal => "equal",
            Self::Gradual => "gradual",
            Self::TopHeavy => "top-heavy",
            Self::OneFavorite => "one-favorite",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bracket {
    Seeded,
    Random,
    Historical,
}

impl Bracket {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Seeded => "seeded",
            Self::Random => "random",
            Self::Historical => "historical",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub bracket: Bracket,
    pub trials: NonZeroU64,
    pub seed: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Results {
    pub wins: [u64; PLAYER_COUNT],
}

impl Results {
    pub fn total(&self) -> u64 {
        self.wins.iter().sum()
    }

    fn record(mut self, champion: usize) -> Self {
        self.wins[champion] += 1;
        self
    }

    fn merge(mut self, other: Self) -> Self {
        for (ours, theirs) in self.wins.iter_mut().zip(other.wins) {
            *ours += theirs;
        }
        self
    }
}

fn match_probability(a: f64, b: f64) -> f64 {
    // Scenario construction and JSON validation ensure valid strengths.
    a / (a + b)
}

fn trial_rng(seed: u64, trial: u64, bracket: Bracket) -> ChaCha8Rng {
    let mut key = [0_u8; 32];
    key[..8].copy_from_slice(&seed.to_le_bytes());
    // Separate keys keep bracket shuffling from shifting the seeded experiment's
    // random draws. These bytes encode the experiment, not the worker thread.
    key[8] = match bracket {
        Bracket::Seeded => 0,
        Bracket::Random => 1,
        Bracket::Historical => 2,
    };
    let mut rng = ChaCha8Rng::from_seed(key);
    rng.set_stream(trial);
    rng
}

fn draw_bracket(
    tournament: &Tournament,
    bracket: Bracket,
    rng: &mut impl Rng,
) -> [usize; PLAYER_COUNT] {
    match bracket {
        Bracket::Seeded => tournament.seeded_slots(),
        Bracket::Historical => tournament.historical_slots(),
        Bracket::Random => {
            let mut slots = std::array::from_fn(|i| i);
            slots.shuffle(rng);
            slots
        }
    }
}

fn champion(
    config: &Config,
    tournament: &Tournament,
    strengths: &[f64; PLAYER_COUNT],
    trial: u64,
) -> usize {
    let mut rng = trial_rng(config.seed, trial, config.bracket);
    let mut slots = draw_bracket(tournament, config.bracket, &mut rng);
    let mut remaining = PLAYER_COUNT;
    while remaining > 1 {
        // The winners overwrite only slots whose previous values are no longer
        // needed. Eight players become four, then two, then one: seven matches.
        for match_index in 0..remaining / 2 {
            let a = slots[2 * match_index];
            let b = slots[2 * match_index + 1];
            slots[match_index] =
                if rng.random::<f64>() < match_probability(strengths[a], strengths[b]) {
                    a
                } else {
                    b
                };
        }
        remaining /= 2;
    }
    slots[0]
}

pub fn simulate_sequential(config: &Config, tournament: &Tournament) -> Results {
    let strengths = tournament.strengths();
    (0..config.trials.get()).fold(Results::default(), |counts, trial| {
        counts.record(champion(config, tournament, &strengths, trial))
    })
}

/// Uses the current Rayon pool. Call inside `ThreadPool::install` to select a
/// thread count. Immutable configuration is borrowed; each fold owns its counts.
pub fn simulate_parallel(config: &Config, tournament: &Tournament) -> Results {
    let strengths = tournament.strengths();
    (0..config.trials.get())
        .into_par_iter()
        .fold(Results::default, |counts, trial| {
            counts.record(champion(config, tournament, &strengths, trial))
        })
        // Integer addition is associative here, since all counts sum to trials
        // (a u64). Reduction order therefore cannot affect the final counts.
        .reduce(Results::default, Results::merge)
}

#[cfg(test)]
mod tests;
