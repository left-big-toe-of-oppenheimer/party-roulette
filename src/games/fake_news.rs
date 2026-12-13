//! Microgame: "Fake News" (Lie & Spot the Truth).
//! Phase 1: TV shows a bizarre real trivia fill-in-the-blank; phones type a convincing lie.
//! Phase 2: All lies + the real truth are shuffled; players vote for the truth!
//! Phase 3: Reveal the truth! +80 pts for spotting truth, +50 pts per friend you fool!

use std::collections::{HashMap, HashSet};

use rand::RngExt;
use rand::seq::SliceRandom;

use crate::games::{Microgame, PlayerStatDelta, TvEntry, TvSpotlight, TvView};
use crate::net::{Choice, PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const WRITE_SECS: f32 = 20.0;
const VOTE_SECS: f32 = 14.0;
const REVEAL_SECS: f32 = 5.0;
const MAX_ROUND_SECS: f32 = 41.0;
const TRUTH_ID: &str = "__TRUTH__";

const TRIVIA: &[(&str, &str)] = &[
    ("In 1932, Australia famously lost a war against ____.", "Emus"),
    ("Before erasers were invented, people used ____ to erase pencil marks.", "Bread"),
    ("A group of flamingos is officially called a ____.", "Flamboyance"),
    ("The national animal of Scotland is the ____.", "Unicorn"),
    ("In 1998, a town in Alaska elected a ____ as its honorary mayor.", "Cat"),
    ("Ketchup was sold in the 1830s as a ____.", "Medicine"),
    ("Bananas are technically classified as ____.", "Berries"),
    ("The inventor of the Pringles can is buried in a ____.", "Pringles can"),
    ("Oxford University is older than the ____.", "Aztec Empire"),
    ("Cows have ____ and get stressed when separated from them.", "Best friends"),
    ("In Switzerland, it is illegal to own just one ____.", "Guinea pig"),
    ("Astronauts grow up to 2 inches taller in space because of ____.", "Zero gravity"),
    ("The first item ever scanned with a barcode was a pack of ____.", "Chewing gum"),
    ("A bolt of lightning is five times hotter than the ____.", "Surface of the sun"),
    ("Otters hold hands while sleeping so they don't ____.", "Float away"),
    ("Honey never ____, even after 3,000 years.", "Spoils"),
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Writing { remaining: f32 },
    Voting { remaining: f32 },
    Revealing { elapsed: f32 },
}

pub struct FakeNews {
    prompt: String,
    truth: String,
    phase: Phase,
    players: Vec<PlayerSnapshot>,
    expected_players: HashSet<PlayerId>,
    lies: HashMap<PlayerId, String>,
    /// Shuffled (option_id, display_text) shown during Voting.
    ballot: Vec<(String, String)>,
    votes: HashMap<PlayerId, String>, // voter -> option_id
}

impl FakeNews {
    pub fn new() -> Self {
        let (p, t) = TRIVIA[rand::rng().random_range(0..TRIVIA.len())];
        Self {
            prompt: p.to_string(),
            truth: t.to_string(),
            phase: Phase::Writing {
                remaining: WRITE_SECS,
            },
            players: Vec::new(),
            expected_players: HashSet::new(),
            lies: HashMap::new(),
            ballot: Vec::new(),
            votes: HashMap::new(),
        }
    }

    fn enter_voting(&mut self, outbox: &mut Outbox) {
        self.phase = Phase::Voting {
            remaining: VOTE_SECS,
        };
        let mut ballot: Vec<(String, String)> = vec![(TRUTH_ID.to_string(), self.truth.clone())];
        for (author, lie) in &self.lies {
            if !lie.eq_ignore_ascii_case(&self.truth) {
                ballot.push((author.clone(), lie.clone()));
            }
        }
        ballot.shuffle(&mut rand::rng());
        self.ballot = ballot;

        for voter in &self.players {
            let options: Vec<Choice> = self
                .ballot
                .iter()
                .filter(|(opt_id, _)| opt_id != &voter.id)
                .map(|(opt_id, text)| Choice {
                    id: opt_id.clone(),
                    label: text.clone(),
                    color: None,
                })
                .collect();
            outbox.send_to(
                voter.id.clone(),
                ServerMsg::vote("Pick the REAL truth!", options),
            );
        }
    }

    fn fooled_by(&self, author: &str) -> u32 {
        self.votes
            .iter()
            .filter(|(voter, choice)| voter.as_str() != author && choice.as_str() == author)
            .count() as u32
    }
}

impl Default for FakeNews {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for FakeNews {
    fn name(&self) -> &'static str {
        "FAKE NEWS"
    }

    fn phone_mode(&self) -> &'static str {
        "text"
    }

    fn duration_secs(&self) -> f32 {
        MAX_ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.phase = Phase::Writing {
            remaining: WRITE_SECS,
        };
        self.players = players.to_vec();
        self.expected_players = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();
        self.lies.clear();
        self.ballot.clear();
        self.votes.clear();

        outbox.broadcast(ServerMsg::text(format!(
            "Write a FAKE answer to fool your friends:\n{}",
            self.prompt
        )));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, outbox: &mut Outbox) {
        match self.phase {
            Phase::Writing { .. } => {
                if self.lies.contains_key(id) {
                    return;
                }
                let Some(raw) = json.get("text").and_then(|v| v.as_str()) else {
                    return;
                };
                let cleaned: String = raw
                    .trim()
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(32)
                    .collect();
                if cleaned.is_empty() {
                    return;
                }
                self.lies.insert(id.clone(), cleaned);
            }
            Phase::Voting { .. } => {
                if self.votes.contains_key(id) {
                    return;
                }
                let Some(choice) = json.get("choice").and_then(|v| v.as_str()) else {
                    return;
                };
                if choice == id.as_str() {
                    return; // cannot vote for own lie
                }
                if !self.ballot.iter().any(|(opt_id, _)| opt_id == choice) {
                    return;
                }
                self.votes.insert(id.clone(), choice.to_string());
                outbox.send_to(id.clone(), ServerMsg::wait("Vote locked in! Look at the TV."));
            }
            Phase::Revealing { .. } => {}
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected_players.remove(id);
    }

    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        match &mut self.phase {
            Phase::Writing { remaining } => {
                *remaining -= dt;
                let all_in = !self.expected_players.is_empty()
                    && self
                        .expected_players
                        .iter()
                        .all(|id| self.lies.contains_key(id));
                if all_in || *remaining <= 0.0 {
                    self.enter_voting(outbox);
                }
                false
            }
            Phase::Voting { remaining } => {
                *remaining -= dt;
                let all_voted = !self.expected_players.is_empty()
                    && self
                        .expected_players
                        .iter()
                        .all(|id| self.votes.contains_key(id));
                if all_voted || *remaining <= 0.0 {
                    self.phase = Phase::Revealing { elapsed: 0.0 };
                    outbox.broadcast(ServerMsg::wait("Truth reveal! Look at the TV!"));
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
        self.players
            .iter()
            .map(|p| {
                let mut pts = 0;
                if self.votes.get(&p.id).map(String::as_str) == Some(TRUTH_ID) {
                    pts += 100;
                }
                pts += ((self.fooled_by(&p.id) as i32) * 40).min(120);
                (p.id.clone(), pts)
            })
            .collect()
    }

    fn stats_deltas(&self) -> Vec<PlayerStatDelta> {
        self.players
            .iter()
            .map(|p| PlayerStatDelta {
                id: p.id.clone(),
                fooled_count: self.fooled_by(&p.id),
                ..Default::default()
            })
            .collect()
    }

    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        match self.phase {
            Phase::Writing { remaining } => {
                let done = self.lies.len();
                let total = self.expected_players.len().max(players.len());
                let entries = players
                    .iter()
                    .map(|p| {
                        let submitted = self.lies.contains_key(&p.id);
                        TvEntry {
                            name: p.name.clone(),
                            color_rgb: p.color_rgb,
                            status: if submitted {
                                "LIE READY!".to_string()
                            } else {
                                "Typing a lie...".to_string()
                            },
                            progress: if submitted { 1.0 } else { 0.12 },
                            active: submitted,
                            eliminated: false,
                        }
                    })
                    .collect();

                TvView {
                    headline: "FAKE NEWS — WRITE A LIE!".to_string(),
                    subtext: format!(
                        "Type a convincing fake answer on your phone ({done}/{total}, {:.0}s left)",
                        remaining.max(0.0)
                    ),
                    banner_rgb: (0.44, 0.16, 0.34),
                    spotlight: Some(TvSpotlight {
                        text: self.prompt.clone(),
                        text_rgb: (1.0, 1.0, 1.0),
                        bg_rgb: (0.22, 0.12, 0.28),
                    }),
                    entries,
                    gallery: Vec::new(),
                    arena: None,
                }
            }
            Phase::Voting { remaining } => {
                let voted = self.votes.len();
                let total = self.expected_players.len().max(players.len());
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
                                "Spotting the truth...".to_string()
                            },
                            progress: if has_voted { 1.0 } else { 0.15 },
                            active: has_voted,
                            eliminated: false,
                        }
                    })
                    .collect();

                TvView {
                    headline: "SPOT THE REAL TRUTH!".to_string(),
                    subtext: format!(
                        "Vote on your phone! ({voted}/{total} voted, {:.0}s left)",
                        remaining.max(0.0)
                    ),
                    banner_rgb: (0.18, 0.28, 0.52),
                    spotlight: Some(TvSpotlight {
                        text: self.prompt.clone(),
                        text_rgb: (0.98, 0.85, 0.20),
                        bg_rgb: (0.12, 0.16, 0.30),
                    }),
                    entries,
                    gallery: Vec::new(),
                    arena: None,
                }
            }
            Phase::Revealing { .. } => {
                let entries = players
                    .iter()
                    .map(|p| {
                        let got_truth =
                            self.votes.get(&p.id).map(String::as_str) == Some(TRUTH_ID);
                        let fooled = self.fooled_by(&p.id);
                        let lie_txt = self
                            .lies
                            .get(&p.id)
                            .map(|s| format!("\"{s}\""))
                            .unwrap_or_else(|| "(no lie)".to_string());
                        let mut parts = vec![lie_txt];
                        if got_truth {
                            parts.push("TRUTH +80".to_string());
                        }
                        if fooled > 0 {
                            parts.push(format!("FOOLED {fooled} (+{})", fooled * 50));
                        }
                        TvEntry {
                            name: p.name.clone(),
                            color_rgb: p.color_rgb,
                            status: parts.join("  |  "),
                            progress: if got_truth || fooled > 0 { 1.0 } else { 0.15 },
                            active: got_truth || fooled > 0,
                            eliminated: false,
                        }
                    })
                    .collect();

                TvView {
                    headline: "THE TRUTH REVEALED!".to_string(),
                    subtext: self.prompt.clone(),
                    banner_rgb: (0.14, 0.46, 0.28),
                    spotlight: Some(TvSpotlight {
                        text: format!("TRUTH: {}", self.truth),
                        text_rgb: (1.0, 1.0, 1.0),
                        bg_rgb: (0.14, 0.62, 0.34),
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

    #[test]
    fn fake_news_rewards_truth_and_fooling_friends() {
        let mut game = FakeNews::new();
        game.truth = "Emus".into();
        let mut outbox = Outbox::default();
        let players = vec![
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
        ];

        game.on_enter(&players, &mut outbox);
        game.on_input(&"p1".into(), &json!({"text": "Kangaroos"}), &mut outbox);
        game.on_input(&"p2".into(), &json!({"text": "Koalas"}), &mut outbox);
        game.update(0.1, &mut outbox);
        assert!(matches!(game.phase, Phase::Voting { .. }));

        // p1 picks truth (+100), p2 falls for p1's lie (+40 to p1!)
        game.on_input(&"p1".into(), &json!({"choice": TRUTH_ID}), &mut outbox);
        game.on_input(&"p2".into(), &json!({"choice": "p1"}), &mut outbox);
        game.update(0.1, &mut outbox);
        assert!(matches!(game.phase, Phase::Revealing { .. }));

        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert_eq!(scores["p1"], 140);
        assert_eq!(scores["p2"], 0);
    }
}
