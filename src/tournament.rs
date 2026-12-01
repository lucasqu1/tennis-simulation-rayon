//! JSON input is validated once, before any simulation or Rayon work begins.

use std::{collections::HashSet, error::Error, fs, io, num::NonZeroU32, path::Path};

use serde::Deserialize;

use crate::{PLAYER_COUNT, PLAYER_NAMES, SEEDED_SLOTS, Scenario};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Player {
    pub name: String,
    pub strength: f64,
    /// World rank at the input snapshot, not the player's array index.
    pub rank: Option<NonZeroU32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MatchStatus {
    Completed,
    Retirement,
    Walkover,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActualResults {
    /// Four quarterfinal winners, two semifinal winners, then the champion.
    /// All entries refer to the original player array, using zero-based indices.
    pub winners: [usize; 7],
    pub statuses: [MatchStatus; 7],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TournamentFile {
    name: String,
    players: [Player; PLAYER_COUNT],
    historical_slots: [usize; PLAYER_COUNT],
    strength_model: String,
    #[serde(default)]
    ranking_date: Option<String>,
    #[serde(default)]
    surface: Option<String>,
    #[serde(default)]
    sources: Vec<String>,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    actual_results: Option<ActualResults>,
}

/// A validated, immutable tournament. The private fields prevent callers from
/// accidentally changing a valid bracket or strength after construction.
#[derive(Clone, Debug)]
pub struct Tournament {
    data: TournamentFile,
    seeded_slots: [usize; PLAYER_COUNT],
}

impl Tournament {
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, Box<dyn Error>> {
        Self::from_json(&fs::read_to_string(path)?)
    }

    pub fn from_json(json: &str) -> Result<Self, Box<dyn Error>> {
        let data: TournamentFile = serde_json::from_str(json)?;
        Self::validate(&data)?;
        Ok(Self::new(data))
    }

    pub fn from_scenario(scenario: Scenario) -> Self {
        let strengths = scenario.strengths();
        Self::new(TournamentFile {
            name: scenario.as_str().to_owned(),
            players: std::array::from_fn(|i| Player {
                name: PLAYER_NAMES[i].to_owned(),
                strength: strengths[i],
                rank: None,
            }),
            historical_slots: SEEDED_SLOTS,
            strength_model: "fictional strengths".to_owned(),
            ranking_date: None,
            surface: None,
            sources: Vec::new(),
            notes: String::new(),
            actual_results: None,
        })
    }

    fn new(data: TournamentFile) -> Self {
        // A theoretical seeded bracket orders this particular field by strength.
        // Player identity remains its file index; a seed is not a world rank.
        let mut strength_order: [usize; PLAYER_COUNT] = std::array::from_fn(|i| i);
        strength_order.sort_by(|&a, &b| {
            data.players[b]
                .strength
                .total_cmp(&data.players[a].strength)
        });
        let seeded_slots = SEEDED_SLOTS.map(|seed| strength_order[seed]);
        Self { data, seeded_slots }
    }

    fn validate(data: &TournamentFile) -> io::Result<()> {
        let invalid = |message: &str| io::Error::new(io::ErrorKind::InvalidData, message);
        if data.name.trim().is_empty() || data.name.chars().any(char::is_control) {
            return Err(invalid(
                "tournament name must be nonempty and contain no control characters",
            ));
        }
        if data.strength_model.trim().is_empty() {
            return Err(invalid(
                "strength_model must describe how strengths were chosen",
            ));
        }
        let mut names = HashSet::new();
        for player in &data.players {
            if player.name.trim().is_empty() || player.name.chars().any(char::is_control) {
                return Err(invalid(
                    "player names must be nonempty and contain no control characters",
                ));
            }
            if !names.insert(player.name.trim().to_lowercase()) {
                return Err(invalid("player names must be unique"));
            }
            // This also guarantees that adding any two strengths cannot overflow.
            if !player.strength.is_finite()
                || player.strength <= 0.0
                || player.strength > f64::MAX / 2.0
            {
                return Err(invalid(
                    "strengths must be finite, positive, and at most f64::MAX / 2",
                ));
            }
        }
        let mut sorted = data.historical_slots;
        sorted.sort_unstable();
        if sorted != std::array::from_fn(|i| i) {
            return Err(invalid(
                "historical_slots must contain every index 0 through 7 exactly once",
            ));
        }
        if let Some(actual) = &data.actual_results {
            let mut slots = data.historical_slots;
            let mut next = 0;
            for remaining in [8, 4, 2] {
                for match_index in 0..remaining / 2 {
                    let winner = actual.winners[next];
                    if ![slots[2 * match_index], slots[2 * match_index + 1]].contains(&winner) {
                        return Err(invalid(
                            "an actual winner is not a participant in that match",
                        ));
                    }
                    slots[match_index] = winner;
                    next += 1;
                }
            }
        }
        Ok(())
    }

    pub fn name(&self) -> &str {
        &self.data.name
    }
    pub fn players(&self) -> &[Player; PLAYER_COUNT] {
        &self.data.players
    }
    pub fn strength_model(&self) -> &str {
        &self.data.strength_model
    }
    pub fn ranking_date(&self) -> Option<&str> {
        self.data.ranking_date.as_deref()
    }
    pub fn surface(&self) -> Option<&str> {
        self.data.surface.as_deref()
    }
    pub fn sources(&self) -> &[String] {
        &self.data.sources
    }
    pub fn notes(&self) -> &str {
        &self.data.notes
    }
    pub fn actual_results(&self) -> Option<&ActualResults> {
        self.data.actual_results.as_ref()
    }
    pub fn historical_slots(&self) -> [usize; PLAYER_COUNT] {
        self.data.historical_slots
    }
    pub fn seeded_slots(&self) -> [usize; PLAYER_COUNT] {
        self.seeded_slots
    }
    pub fn strengths(&self) -> [f64; PLAYER_COUNT] {
        std::array::from_fn(|i| self.data.players[i].strength)
    }
}
