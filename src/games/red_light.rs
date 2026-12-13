//! Microgame: "Red Light, Green Light".
//! TV alternates GREEN / RED at random intervals. Players hold their phone
//! button during GREEN and must release on RED (after a brief reaction grace).
//! Anyone caught holding on RED is eliminated. Last standing / longest hold wins.

use std::collections::{HashMap, HashSet};

use rand::RngExt;

use crate::games::{Microgame, PlayerStatDelta, TvEntry, TvSpotlight, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const ROUND_SECS: f32 = 18.0;
const RED_GRACE_SECS: f32 = 0.45;
const FINISH_LINGER_SECS: f32 = 1.4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightPhase {
    Green,
    Red,
}

pub struct RedLight {
    light: LightPhase,
    switch_timer: f32,
    red_grace: f32,
    finish_linger: Option<f32>,
    initial_players: usize,
    holding: HashMap<PlayerId, bool>,
    held_secs: HashMap<PlayerId, f32>,
    eliminated: HashSet<PlayerId>,
}

impl RedLight {
    pub fn new() -> Self {
        Self {
            light: LightPhase::Green,
            switch_timer: 2.6,
            red_grace: 0.0,
            finish_linger: None,
            initial_players: 0,
            holding: HashMap::new(),
            held_secs: HashMap::new(),
            eliminated: HashSet::new(),
        }
    }

    fn next_green_duration() -> f32 {
        rand::rng().random_range(1.6..=3.6)
    }

    fn next_red_duration() -> f32 {
        rand::rng().random_range(1.4..=2.8)
    }

    fn eliminate(&mut self, id: &PlayerId, outbox: &mut Outbox) {
        if self.eliminated.insert(id.clone()) {
            self.holding.insert(id.clone(), false);
            outbox.send_to(
                id.clone(),
                ServerMsg::wait("ELIMINATED!\nCaught holding on RED!"),
            );
        }
    }

    fn alive_count(&self) -> usize {
        self.held_secs
            .keys()
            .filter(|id| !self.eliminated.contains(*id))
            .count()
    }
}

impl Default for RedLight {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for RedLight {
    fn name(&self) -> &'static str {
        "RED LIGHT, GREEN LIGHT"
    }

    fn phone_mode(&self) -> &'static str {
        "hold"
    }

    fn duration_secs(&self) -> f32 {
        ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.light = LightPhase::Green;
        self.switch_timer = rand::rng().random_range(2.2..=3.6);
        self.red_grace = 0.0;
        self.finish_linger = None;
        self.initial_players = players.len();
        self.holding.clear();
        self.held_secs.clear();
        self.eliminated.clear();

        for p in players {
            self.holding.insert(p.id.clone(), false);
            self.held_secs.insert(p.id.clone(), 0.0);
        }

        outbox.broadcast(ServerMsg::hold(
            "Hold on GREEN! Let go on RED!",
            "HOLD ON GREEN",
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, outbox: &mut Outbox) {
        if self.eliminated.contains(id) {
            return;
        }
        let Some(down) = json.get("down").and_then(|v| v.as_bool()) else {
            return;
        };
        self.held_secs.entry(id.clone()).or_insert(0.0);

        // Pressing down during RED (after grace) is an instant elimination.
        if down && self.light == LightPhase::Red && self.red_grace <= 0.0 {
            self.eliminate(id, outbox);
            return;
        }
        self.holding.insert(id.clone(), down);
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.holding.insert(id.clone(), false);
    }

    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(linger) = &mut self.finish_linger {
            *linger -= dt;
            return *linger <= 0.0;
        }

        self.switch_timer -= dt;
        if self.switch_timer <= 0.0 {
            match self.light {
                LightPhase::Green => {
                    self.light = LightPhase::Red;
                    self.red_grace = RED_GRACE_SECS;
                    self.switch_timer = Self::next_red_duration();
                }
                LightPhase::Red => {
                    self.light = LightPhase::Green;
                    self.red_grace = 0.0;
                    self.switch_timer = Self::next_green_duration();
                }
            }
        }

        match self.light {
            LightPhase::Green => {
                for (id, &is_down) in &self.holding {
                    if is_down && !self.eliminated.contains(id) {
                        *self.held_secs.entry(id.clone()).or_insert(0.0) += dt;
                    }
                }
            }
            LightPhase::Red => {
                self.red_grace = (self.red_grace - dt).max(0.0);
                if self.red_grace <= 0.0 {
                    let caught: Vec<PlayerId> = self
                        .holding
                        .iter()
                        .filter(|(id, is_down)| **is_down && !self.eliminated.contains(*id))
                        .map(|(id, _)| id.clone())
                        .collect();
                    for id in caught {
                        self.eliminate(&id, outbox);
                    }
                }
            }
        }

        // End early if everyone is eliminated, or if 1 survivor remains in a multiplayer game.
        let alive = self.alive_count();
        let everyone_out = self.initial_players > 0 && alive == 0;
        let last_standing = self.initial_players >= 2 && alive == 1;
        if everyone_out || last_standing {
            self.finish_linger = Some(FINISH_LINGER_SECS);
        }

        false
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Round over! Check the TV."));
    }

    fn bot_hint(&self) -> crate::games::BotHint {
        crate::games::BotHint::Hold {
            should_hold: matches!(self.light, LightPhase::Green),
            target_secs: None,
        }
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let best_survivor_hold = self
            .held_secs
            .iter()
            .filter(|(id, _)| !self.eliminated.contains(*id))
            .map(|(_, &s)| s)
            .fold(0.0_f32, f32::max);

        let any_survivor = self.alive_count() > 0;
        let best_overall_hold = self
            .held_secs
            .values()
            .copied()
            .fold(0.0_f32, f32::max);

        self.held_secs
            .iter()
            .map(|(id, &secs)| {
                let alive = !self.eliminated.contains(id);
                let mut pts = if alive {
                    80 + (secs * 10.0).round() as i32
                } else {
                    (secs * 6.0).round() as i32
                };

                if alive && best_survivor_hold > 0.05 && (secs - best_survivor_hold).abs() < 0.05 {
                    pts += 40;
                } else if !any_survivor
                    && best_overall_hold > 0.05
                    && (secs - best_overall_hold).abs() < 0.05
                {
                    pts += 35;
                }
                (id.clone(), pts.min(240))
            })
            .collect()
    }

    fn stats_deltas(&self) -> Vec<PlayerStatDelta> {
        self.held_secs
            .iter()
            .map(|(id, &secs)| PlayerStatDelta {
                id: id.clone(),
                hold_secs: secs,
                red_light_caught: u32::from(self.eliminated.contains(id)),
                ..Default::default()
            })
            .collect()
    }

    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let (banner_rgb, spotlight) = match self.light {
            LightPhase::Green => (
                (0.10, 0.48, 0.24),
                TvSpotlight {
                    text: "GREEN LIGHT — HOLD!".to_string(),
                    text_rgb: (1.0, 1.0, 1.0),
                    bg_rgb: (0.14, 0.72, 0.36),
                },
            ),
            LightPhase::Red => (
                (0.58, 0.12, 0.14),
                TvSpotlight {
                    text: "RED LIGHT — LET GO!".to_string(),
                    text_rgb: (1.0, 1.0, 1.0),
                    bg_rgb: (0.88, 0.20, 0.20),
                },
            ),
        };

        let entries = players
            .iter()
            .map(|p| {
                let held = self.held_secs.get(&p.id).copied().unwrap_or(0.0);
                let is_out = self.eliminated.contains(&p.id);
                let is_down = self.holding.get(&p.id).copied().unwrap_or(false);
                let status = if is_out {
                    format!("OUT ({held:.1}s)")
                } else if is_down {
                    format!("{held:.1}s  HOLDING")
                } else {
                    format!("{held:.1}s  SAFE")
                };
                TvEntry {
                    name: p.name.clone(),
                    color_rgb: if is_out { (0.35, 0.35, 0.40) } else { p.color_rgb },
                    status,
                    progress: (held / (ROUND_SECS * 0.65)).clamp(0.0, 1.0),
                    active: !is_out && is_down,
                    eliminated: is_out,
                }
            })
            .collect();

        TvView {
            headline: "RED LIGHT, GREEN LIGHT".to_string(),
            subtext: "Hold during GREEN, release on RED!".to_string(),
            banner_rgb,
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
        ]
    }

    #[test]
    fn red_light_eliminates_after_grace_and_rewards_survivor() {
        let mut game = RedLight::new();
        let mut outbox = Outbox::default();
        game.on_enter(&sample_players(), &mut outbox);

        // Force deterministic timing for test
        game.light = LightPhase::Green;
        game.switch_timer = 1.0;

        game.on_input(&"p1".into(), &json!({"down": true}), &mut outbox);
        game.on_input(&"p2".into(), &json!({"down": true}), &mut outbox);
        game.update(0.8, &mut outbox);

        // Flip to RED
        game.update(0.25, &mut outbox);
        assert_eq!(game.light, LightPhase::Red);

        // p1 releases during grace window; p2 keeps holding
        game.on_input(&"p1".into(), &json!({"down": false}), &mut outbox);
        game.update(RED_GRACE_SECS + 0.1, &mut outbox);

        assert!(!game.eliminated.contains("p1"));
        assert!(game.eliminated.contains("p2"));

        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert!(scores["p1"] > scores["p2"]);
    }
}
