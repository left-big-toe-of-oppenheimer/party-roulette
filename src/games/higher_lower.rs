//! Microgame: "Higher or Lower" (5-Round Risk & Streak Betting).
//! TV shows a number (1..=100). Phones pick whether the next number will be
//! HIGHER (+30), LOWER (+30), BIG HIGHER (+65 if +20 or more), or BIG LOWER (+65 if -20 or more).

use std::collections::{HashMap, HashSet};

use rand::RngExt;

use crate::games::{Microgame, TvEntry, TvSpotlight, TvView};
use crate::net::{Choice, PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const TOTAL_TURNS: usize = 5;
const PICK_SECS: f32 = 3.8;
const REVEAL_SECS: f32 = 1.1;
const MAX_ROUND_SECS: f32 = 26.0;

pub struct HigherLower {
    turn: usize,
    current_num: i32,
    next_num: i32,
    turn_elapsed: f32,
    reveal_timer: f32,
    expected_players: HashSet<PlayerId>,
    picks: HashMap<PlayerId, usize>,
    last_gain: HashMap<PlayerId, i32>,
    total_pts: HashMap<PlayerId, i32>,
}

impl HigherLower {
    pub fn new() -> Self {
        let mut rng = rand::rng();
        let current_num = rng.random_range(25..=75);
        let next_num = Self::roll_different(current_num);
        Self {
            turn: 0,
            current_num,
            next_num,
            turn_elapsed: 0.0,
            reveal_timer: 0.0,
            expected_players: HashSet::new(),
            picks: HashMap::new(),
            last_gain: HashMap::new(),
            total_pts: HashMap::new(),
        }
    }

    fn roll_different(prev: i32) -> i32 {
        let mut rng = rand::rng();
        loop {
            let n = rng.random_range(1..=100);
            if n != prev {
                return n;
            }
        }
    }

    fn button_choices() -> Vec<Choice> {
        vec![
            Choice {
                id: "0".into(),
                label: "HIGHER (+25)".into(),
                color: Some("#2ecc71".into()),
            },
            Choice {
                id: "1".into(),
                label: "LOWER (+25)".into(),
                color: Some("#e74c3c".into()),
            },
            Choice {
                id: "2".into(),
                label: "BIG +20 (+50)".into(),
                color: Some("#f39c12".into()),
            },
            Choice {
                id: "3".into(),
                label: "BIG -20 (+50)".into(),
                color: Some("#9b59b6".into()),
            },
        ]
    }

    fn resolve_turn(&mut self) {
        let diff = self.next_num - self.current_num;
        self.last_gain.clear();
        for (id, &pick) in &self.picks {
            let gain = match pick {
                0 if diff > 0 => 25,
                1 if diff < 0 => 25,
                2 if diff >= 20 => 50,
                3 if diff <= -20 => 50,
                _ => 0,
            };
            self.last_gain.insert(id.clone(), gain);
            *self.total_pts.entry(id.clone()).or_insert(0) += gain;
        }
    }
}

impl Default for HigherLower {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for HigherLower {
    fn name(&self) -> &'static str {
        "HIGHER OR LOWER"
    }

    fn phone_mode(&self) -> &'static str {
        "buttons"
    }

    fn duration_secs(&self) -> f32 {
        MAX_ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.turn = 0;
        self.current_num = rand::rng().random_range(25..=75);
        self.next_num = Self::roll_different(self.current_num);
        self.turn_elapsed = 0.0;
        self.reveal_timer = 0.0;
        self.picks.clear();
        self.last_gain.clear();
        self.total_pts.clear();
        self.expected_players = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();

        for p in players {
            self.total_pts.insert(p.id.clone(), 0);
        }

        outbox.broadcast(ServerMsg::buttons(
            "Will the next number (1-100) be HIGHER or LOWER?",
            Self::button_choices(),
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if self.reveal_timer > 0.0 || self.picks.contains_key(id) {
            return;
        }
        let Some(choice) = json.get("choice").and_then(|v| v.as_u64()) else {
            return;
        };
        if choice < 4 {
            self.picks.insert(id.clone(), choice as usize);
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected_players.remove(id);
    }

    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        if self.reveal_timer > 0.0 {
            self.reveal_timer -= dt;
            if self.reveal_timer <= 0.0 {
                self.turn += 1;
                if self.turn >= TOTAL_TURNS {
                    return true;
                }
                self.current_num = self.next_num;
                self.next_num = Self::roll_different(self.current_num);
                self.turn_elapsed = 0.0;
                self.picks.clear();
                self.last_gain.clear();
            }
            return false;
        }

        self.turn_elapsed += dt;
        let all_picked = !self.expected_players.is_empty()
            && self
                .expected_players
                .iter()
                .all(|id| self.picks.contains_key(id));
        if all_picked || self.turn_elapsed >= PICK_SECS {
            self.resolve_turn();
            self.reveal_timer = REVEAL_SECS;
        }
        false
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Bets settled! Check the TV."));
    }

    fn bot_hint(&self) -> crate::games::BotHint {
        if self.reveal_timer > 0.0 {
            return crate::games::BotHint::None;
        }
        // Expected-value optimal pick (no peeking at next_num!):
        let pick = if self.current_num <= 28 {
            2 // BIG +20
        } else if self.current_num >= 72 {
            3 // BIG -20
        } else if self.current_num <= 50 {
            0 // HIGHER
        } else {
            1 // LOWER
        };
        crate::games::BotHint::Choice {
            correct: pick,
            num_options: 4,
            round_token: self.turn,
        }
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.total_pts
            .iter()
            .map(|(id, &pts)| (id.clone(), pts))
            .collect()
    }

    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let spotlight = if self.reveal_timer > 0.0 {
            let dir = if self.next_num > self.current_num {
                "HIGHER!"
            } else {
                "LOWER!"
            };
            let bg = if self.next_num > self.current_num {
                (0.12, 0.45, 0.24)
            } else {
                (0.54, 0.14, 0.18)
            };
            TvSpotlight {
                text: format!("{} -> {}  ({dir})", self.current_num, self.next_num),
                text_rgb: (1.0, 1.0, 1.0),
                bg_rgb: bg,
            }
        } else {
            TvSpotlight {
                text: format!("NUMBER: {}", self.current_num),
                text_rgb: (0.98, 0.85, 0.20),
                bg_rgb: (0.14, 0.16, 0.30),
            }
        };

        let max_possible = (TOTAL_TURNS as f32) * 50.0;
        let entries = players
            .iter()
            .map(|p| {
                let pts = self.total_pts.get(&p.id).copied().unwrap_or(0);
                let (status, active, wrong) = if self.reveal_timer > 0.0 {
                    match self.last_gain.get(&p.id).copied() {
                        Some(g) if g > 0 => (format!("{pts} pts   (+{g}!)"), true, false),
                        Some(_) => (format!("{pts} pts   (MISS!)"), false, true),
                        None => (format!("{pts} pts"), false, false),
                    }
                } else if self.picks.contains_key(&p.id) {
                    (format!("{pts} pts   (LOCKED)"), true, false)
                } else {
                    (format!("{pts} pts"), false, false)
                };
                TvEntry {
                    name: p.name.clone(),
                    color_rgb: p.color_rgb,
                    status,
                    progress: (pts as f32 / max_possible).clamp(0.0, 1.0),
                    active,
                    eliminated: wrong,
                }
            })
            .collect();

        TvView {
            headline: format!(
                "HIGHER OR LOWER  ({}/{})",
                (self.turn + 1).min(TOTAL_TURNS),
                TOTAL_TURNS
            ),
            subtext: "Guess if the next 1-100 number is higher or lower!".to_string(),
            banner_rgb: (0.26, 0.18, 0.46),
            spotlight: Some(spotlight),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn higher_lower_rewards_exact_and_bold_bets() {
        let mut game = HigherLower::new();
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
        game.current_num = 30;
        game.next_num = 65; // +35!

        game.on_input(&"p1".into(), &json!({"choice": 2}), &mut outbox); // BIG +20 -> +50
        game.on_input(&"p2".into(), &json!({"choice": 0}), &mut outbox); // HIGHER -> +25
        game.update(0.1, &mut outbox);

        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert_eq!(scores["p1"], 50);
        assert_eq!(scores["p2"], 25);
    }
}
