//! Microgame: "Mind Auction" (Lowest Unique Number).
//! 4 quick psychological rounds! Everyone secretly picks 1, 2, 3, or 4 on their phone.
//! Matching numbers CANCEL OUT (0 pts)! The LOWEST UNIQUE number wins +80 pts!

use std::collections::{HashMap, HashSet};

use crate::games::{Microgame, TvEntry, TvSpotlight, TvView};
use crate::net::{Choice, PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const TOTAL_TURNS: usize = 4;
const PICK_SECS: f32 = 4.2;
const REVEAL_SECS: f32 = 1.6;
const MAX_ROUND_SECS: f32 = 25.0;

pub struct UniqueBid {
    turn: usize,
    turn_elapsed: f32,
    reveal_timer: f32,
    expected_players: HashSet<PlayerId>,
    picks: HashMap<PlayerId, usize>, // 0..4 => number 1..=4
    last_gain: HashMap<PlayerId, i32>,
    last_winner_num: Option<usize>,
    total_pts: HashMap<PlayerId, i32>,
}

impl UniqueBid {
    pub fn new() -> Self {
        Self {
            turn: 0,
            turn_elapsed: 0.0,
            reveal_timer: 0.0,
            expected_players: HashSet::new(),
            picks: HashMap::new(),
            last_gain: HashMap::new(),
            last_winner_num: None,
            total_pts: HashMap::new(),
        }
    }

    fn button_choices() -> Vec<Choice> {
        let colors = ["#e74c3c", "#3498db", "#2ecc71", "#f39c12"];
        (0..4)
            .map(|i| Choice {
                id: i.to_string(),
                label: (i + 1).to_string(),
                color: Some(colors[i].to_string()),
            })
            .collect()
    }

    fn resolve_turn(&mut self) {
        let mut counts = [0usize; 4];
        for &choice in self.picks.values() {
            if choice < 4 {
                counts[choice] += 1;
            }
        }
        let lowest_unique = (0..4).find(|&n| counts[n] == 1);
        self.last_winner_num = lowest_unique;
        self.last_gain.clear();

        for (id, &choice) in &self.picks {
            let gain = if Some(choice) == lowest_unique {
                60
            } else if choice < 4 && counts[choice] == 1 {
                25
            } else {
                0
            };
            self.last_gain.insert(id.clone(), gain);
            *self.total_pts.entry(id.clone()).or_insert(0) += gain;
        }
    }
}

impl Default for UniqueBid {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for UniqueBid {
    fn name(&self) -> &'static str {
        "MIND AUCTION"
    }

    fn phone_mode(&self) -> &'static str {
        "buttons"
    }

    fn duration_secs(&self) -> f32 {
        MAX_ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.turn = 0;
        self.turn_elapsed = 0.0;
        self.reveal_timer = 0.0;
        self.picks.clear();
        self.last_gain.clear();
        self.last_winner_num = None;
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
            "Pick the LOWEST UNIQUE number (duplicates cancel out!)",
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
                self.turn_elapsed = 0.0;
                self.picks.clear();
                self.last_gain.clear();
                self.last_winner_num = None;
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
        outbox.broadcast(ServerMsg::wait("Auction closed! Check the TV."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.total_pts
            .iter()
            .map(|(id, &pts)| (id.clone(), pts))
            .collect()
    }

    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let spotlight = if self.reveal_timer > 0.0 {
            let text = match self.last_winner_num {
                Some(n) => format!("WINNING NUMBER: {}!", n + 1),
                None => "EVERYONE CANCELLED OUT!".to_string(),
            };
            TvSpotlight {
                text,
                text_rgb: (0.98, 0.85, 0.20),
                bg_rgb: (0.14, 0.24, 0.34),
            }
        } else {
            TvSpotlight {
                text: "PICK 1, 2, 3, OR 4!".to_string(),
                text_rgb: (1.0, 1.0, 1.0),
                bg_rgb: (0.20, 0.14, 0.34),
            }
        };

        let max_possible = (TOTAL_TURNS as f32) * 60.0;
        let entries = players
            .iter()
            .map(|p| {
                let pts = self.total_pts.get(&p.id).copied().unwrap_or(0);
                let (status, active, cancelled) = if self.reveal_timer > 0.0 {
                    match (self.picks.get(&p.id), self.last_gain.get(&p.id).copied()) {
                        (Some(&c), Some(g)) if g >= 60 => {
                            (format!("Picked {}  — WINNER (+60)!", c + 1), true, false)
                        }
                        (Some(&c), Some(g)) if g > 0 => {
                            (format!("Picked {}  — UNIQUE (+{g})", c + 1), true, false)
                        }
                        (Some(&c), _) => (format!("Picked {}  — CANCELLED!", c + 1), false, true),
                        _ => ("No pick".to_string(), false, true),
                    }
                } else if self.picks.contains_key(&p.id) {
                    (format!("{pts} pts   (LOCKED)"), true, false)
                } else {
                    (format!("{pts} pts   (Choosing...)"), false, false)
                };
                TvEntry {
                    name: p.name.clone(),
                    color_rgb: p.color_rgb,
                    status,
                    progress: (pts as f32 / max_possible).clamp(0.0, 1.0),
                    active,
                    eliminated: cancelled,
                }
            })
            .collect();

        TvView {
            headline: format!(
                "MIND AUCTION  ({}/{})",
                (self.turn + 1).min(TOTAL_TURNS),
                TOTAL_TURNS
            ),
            subtext: "Lowest UNIQUE number wins +80 pts — duplicates cancel out!".to_string(),
            banner_rgb: (0.30, 0.16, 0.44),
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
    fn unique_bid_cancels_duplicates_and_rewards_lowest_unique() {
        let mut game = UniqueBid::new();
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
            PlayerSnapshot {
                id: "p3".into(),
                name: "Cara".into(),
                color_rgb: (0.0, 1.0, 0.0),
                color_hex: "#00ff00",
                connected: true,
            },
        ];

        game.on_enter(&players, &mut outbox);
        // p1 & p2 both pick 1 (choice 0) -> cancelled! p3 picks 2 (choice 1) -> lowest unique (+80)!
        game.on_input(&"p1".into(), &json!({"choice": 0}), &mut outbox);
        game.on_input(&"p2".into(), &json!({"choice": 0}), &mut outbox);
        game.on_input(&"p3".into(), &json!({"choice": 1}), &mut outbox);
        game.update(0.1, &mut outbox);

        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert_eq!(scores["p1"], 0);
        assert_eq!(scores["p2"], 0);
        assert_eq!(scores["p3"], 60);
    }
}
