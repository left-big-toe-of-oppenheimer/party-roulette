//! Microgame: "Who's Most Likely To".
//! TV displays a prompt from `assets/prompts.txt`, every phone shows buttons for
//! all other players, everyone votes once, then the TV reveals the vote bars with
//! a smooth fill animation and crowns the winner with the title.

use std::collections::{HashMap, HashSet};

use crate::games::{Microgame, PlayerStatDelta, TvEntry, TvSpotlight, TvView};
use crate::net::{Choice, PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const VOTING_SECS: f32 = 14.0;
const REVEAL_SECS: f32 = 4.5;
const BAR_ANIM_SECS: f32 = 1.6;
const MAX_ROUND_SECS: f32 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Voting { remaining: f32 },
    Revealing { elapsed: f32 },
}

pub struct MostLikely {
    prompt: String,
    phase: Phase,
    valid_targets: HashSet<PlayerId>,
    expected_voters: HashSet<PlayerId>,
    votes: HashMap<PlayerId, PlayerId>, // voter -> target
}

impl MostLikely {
    pub fn new(prompt: Option<String>) -> Self {
        Self {
            prompt: prompt.unwrap_or_else(|| {
                "Who is most likely to win Party Roulette tonight?".to_string()
            }),
            phase: Phase::Voting {
                remaining: VOTING_SECS,
            },
            valid_targets: HashSet::new(),
            expected_voters: HashSet::new(),
            votes: HashMap::new(),
        }
    }

    fn tally(&self) -> HashMap<PlayerId, u32> {
        let mut counts: HashMap<PlayerId, u32> = HashMap::new();
        for target in self.votes.values() {
            *counts.entry(target.clone()).or_insert(0) += 1;
        }
        counts
    }

    fn winners(&self, counts: &HashMap<PlayerId, u32>) -> HashSet<PlayerId> {
        let max_votes = counts.values().copied().max().unwrap_or(0);
        if max_votes == 0 {
            return HashSet::new();
        }
        counts
            .iter()
            .filter(|(_, c)| **c == max_votes)
            .map(|(id, _)| id.clone())
            .collect()
    }
}

impl Microgame for MostLikely {
    fn name(&self) -> &'static str {
        "WHO'S MOST LIKELY TO..."
    }

    fn phone_mode(&self) -> &'static str {
        "vote"
    }

    fn duration_secs(&self) -> f32 {
        MAX_ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.phase = Phase::Voting {
            remaining: VOTING_SECS,
        };
        self.votes.clear();
        self.valid_targets = players.iter().map(|p| p.id.clone()).collect();
        self.expected_voters = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();

        let allow_self = players.len() <= 1;
        for voter in players {
            let options: Vec<Choice> = players
                .iter()
                .filter(|candidate| allow_self || candidate.id != voter.id)
                .map(|candidate| Choice {
                    id: candidate.id.clone(),
                    label: candidate.name.clone(),
                    color: Some(candidate.color_hex.to_string()),
                })
                .collect();

            outbox.send_to(voter.id.clone(), ServerMsg::vote(self.prompt.clone(), options));
        }
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, outbox: &mut Outbox) {
        if !matches!(self.phase, Phase::Voting { .. }) {
            return;
        }
        if self.votes.contains_key(id) {
            return; // one vote per round
        }
        let Some(choice) = json.get("choice").and_then(|v| v.as_str()) else {
            return;
        };
        if !self.valid_targets.contains(choice) {
            return;
        }
        if self.valid_targets.len() > 1 && choice == id {
            return; // cannot vote for yourself in multiplayer
        }

        self.votes.insert(id.clone(), choice.to_string());
        outbox.send_to(
            id.clone(),
            ServerMsg::wait("Vote locked in!\nLook at the TV."),
        );
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected_voters.remove(id);
    }

    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        match &mut self.phase {
            Phase::Voting { remaining } => {
                *remaining -= dt;
                let all_voted = !self.expected_voters.is_empty()
                    && self
                        .expected_voters
                        .iter()
                        .all(|id| self.votes.contains_key(id));
                if all_voted || *remaining <= 0.0 {
                    self.phase = Phase::Revealing { elapsed: 0.0 };
                    outbox.broadcast(ServerMsg::wait("Votes are in! Watch the TV!"));
                }
                false
            }
            Phase::Revealing { elapsed } => {
                *elapsed += dt;
                *elapsed >= REVEAL_SECS
            }
        }
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Round over! Check the scoreboard."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let counts = self.tally();
        let winners = self.winners(&counts);
        let mut pts: HashMap<PlayerId, i32> = HashMap::new();

        for id in &self.valid_targets {
            pts.insert(id.clone(), 0);
        }
        // Title winner(s) get +100 pts.
        for w in &winners {
            *pts.entry(w.clone()).or_insert(0) += 100;
        }
        // Everyone who voted with the majority gets +65 pts.
        for (voter, target) in &self.votes {
            if winners.contains(target) {
                *pts.entry(voter.clone()).or_insert(0) += 65;
            }
        }
        pts.into_iter().collect()
    }

    fn stats_deltas(&self) -> Vec<PlayerStatDelta> {
        let counts = self.tally();
        counts
            .into_iter()
            .map(|(id, votes_received)| PlayerStatDelta {
                id,
                votes_received,
                ..Default::default()
            })
            .collect()
    }

    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        match self.phase {
            Phase::Voting { remaining } => {
                let voted_count = self.votes.len();
                let total = self.expected_voters.len().max(players.len());
                let entries = players
                    .iter()
                    .map(|p| {
                        let has_voted = self.votes.contains_key(&p.id);
                        TvEntry {
                            name: p.name.clone(),
                            color_rgb: p.color_rgb,
                            status: if has_voted {
                                "VOTED!".to_string()
                            } else {
                                "Thinking...".to_string()
                            },
                            progress: if has_voted { 1.0 } else { 0.08 },
                            active: has_voted,
                            eliminated: false,
                        }
                    })
                    .collect();

                TvView {
                    headline: "WHO'S MOST LIKELY TO...".to_string(),
                    subtext: format!(
                        "Vote on your phone!  ({voted_count}/{total} voted, {:.0}s left)",
                        remaining.max(0.0)
                    ),
                    banner_rgb: (0.28, 0.18, 0.48),
                    spotlight: Some(TvSpotlight {
                        text: self.prompt.clone(),
                        text_rgb: (1.0, 1.0, 1.0),
                        bg_rgb: (0.18, 0.14, 0.34),
                    }),
                    entries,
                    gallery: Vec::new(),
                    arena: None,
                }
            }
            Phase::Revealing { elapsed } => {
                let counts = self.tally();
                let winners = self.winners(&counts);
                let total_votes = self.votes.len().max(1) as f32;
                let anim = (elapsed / BAR_ANIM_SECS).clamp(0.0, 1.0);
                // Smooth ease-out curve for the vote bar reveal.
                let eased = 1.0 - (1.0 - anim).powi(3);

                let winner_names: Vec<&str> = players
                    .iter()
                    .filter(|p| winners.contains(&p.id))
                    .map(|p| p.name.as_str())
                    .collect();

                let spotlight_text = if elapsed < BAR_ANIM_SECS {
                    format!("{}\n(Counting votes...)", self.prompt)
                } else if winner_names.is_empty() {
                    "Nobody voted!".to_string()
                } else {
                    format!("CROWNED: {}!", winner_names.join(" & "))
                };

                let entries = players
                    .iter()
                    .map(|p| {
                        let c = counts.get(&p.id).copied().unwrap_or(0);
                        let is_winner = elapsed >= BAR_ANIM_SECS && winners.contains(&p.id);
                        let shown_votes = ((c as f32) * eased).round() as u32;
                        let suffix = if shown_votes == 1 { "vote" } else { "votes" };
                        TvEntry {
                            name: p.name.clone(),
                            color_rgb: p.color_rgb,
                            status: if is_winner {
                                format!("{c} {suffix}  — TITLE WINNER!")
                            } else {
                                format!("{shown_votes} {suffix}")
                            },
                            progress: ((c as f32) / total_votes) * eased,
                            active: is_winner,
                            eliminated: false,
                        }
                    })
                    .collect();

                TvView {
                    headline: "THE VOTES ARE IN!".to_string(),
                    subtext: self.prompt.clone(),
                    banner_rgb: (0.45, 0.24, 0.56),
                    spotlight: Some(TvSpotlight {
                        text: spotlight_text,
                        text_rgb: (0.98, 0.85, 0.20),
                        bg_rgb: (0.18, 0.14, 0.34),
                    }),
                    entries,
                    gallery: Vec::new(),
                    arena: None,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_players() -> Vec<PlayerSnapshot> {
        vec![
            PlayerSnapshot {
                id: "p1".into(),
                name: "Alice".into(),
                color_rgb: (1.0, 0.0, 0.0),
                color_hex: "#ff0000",
                connected: true,
            },
            PlayerSnapshot {
                id: "p2".into(),
                name: "Bob".into(),
                color_rgb: (0.0, 0.0, 1.0),
                color_hex: "#0000ff",
                connected: true,
            },
            PlayerSnapshot {
                id: "p3".into(),
                name: "Cara".into(),
                color_rgb: (0.0, 1.0, 0.0),
                color_hex: "#00ff00",
                connected: true,
            },
        ]
    }

    #[test]
    fn most_likely_enforces_single_vote_no_self_vote_and_reveals() {
        let mut game = MostLikely::new(Some("Test prompt?".into()));
        let mut outbox = Outbox::default();
        game.on_enter(&sample_players(), &mut outbox);

        // Self-vote rejected
        game.on_input(&"p1".into(), &json!({"choice": "p1"}), &mut outbox);
        assert!(!game.votes.contains_key("p1"));

        // Valid votes: p1 -> p2, p2 -> p3, p3 -> p2
        game.on_input(&"p1".into(), &json!({"choice": "p2"}), &mut outbox);
        game.on_input(&"p1".into(), &json!({"choice": "p3"}), &mut outbox); // duplicate ignored
        game.on_input(&"p2".into(), &json!({"choice": "p3"}), &mut outbox);
        game.on_input(&"p3".into(), &json!({"choice": "p2"}), &mut outbox);

        assert_eq!(game.votes["p1"], "p2");

        // Update transitions to Revealing
        assert!(!game.update(0.1, &mut outbox));
        assert!(matches!(game.phase, Phase::Revealing { .. }));

        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert_eq!(scores["p2"], 100); // crowned winner
        assert_eq!(scores["p1"], 65); // voted for winner
        assert_eq!(scores["p3"], 65); // voted for winner
    }
}
