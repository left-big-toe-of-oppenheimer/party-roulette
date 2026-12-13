//! Microgame: "Blind Timer" (Human Stopwatch).
//! TV announces a target duration (e.g. 5.00s). Players press & HOLD their phone
//! button and RELEASE when they think they've hit the exact target — no clock shown!
//! Closest player wins big!

use std::collections::{HashMap, HashSet};

use rand::RngExt;

use crate::games::{Microgame, PlayerStatDelta, TvEntry, TvSpotlight, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const PLAY_SECS: f32 = 14.0;
const REVEAL_SECS: f32 = 4.2;
const MAX_ROUND_SECS: f32 = 19.5;
const TARGETS: [f32; 4] = [4.0, 5.0, 6.0, 7.0];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Counting { remaining: f32 },
    Revealing { elapsed: f32 },
}

#[derive(Debug, Clone, Copy)]
enum PlayerTimer {
    Idle,
    Holding(f32),
    Locked(f32),
}

pub struct BlindTimer {
    target_secs: f32,
    phase: Phase,
    expected_players: HashSet<PlayerId>,
    timers: HashMap<PlayerId, PlayerTimer>,
}

impl BlindTimer {
    pub fn new() -> Self {
        let target_secs = TARGETS[rand::rng().random_range(0..TARGETS.len())];
        Self {
            target_secs,
            phase: Phase::Counting {
                remaining: PLAY_SECS,
            },
            expected_players: HashSet::new(),
            timers: HashMap::new(),
        }
    }

    fn locked_time(&self, id: &str) -> Option<f32> {
        match self.timers.get(id) {
            Some(PlayerTimer::Locked(t)) => Some(*t),
            Some(PlayerTimer::Holding(t)) => Some(*t),
            _ => None,
        }
    }

    fn best_error(&self) -> Option<f32> {
        self.timers
            .keys()
            .filter_map(|id| self.locked_time(id))
            .map(|t| (t - self.target_secs).abs())
            .reduce(f32::min)
    }
}

impl Default for BlindTimer {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for BlindTimer {
    fn name(&self) -> &'static str {
        "BLIND TIMER"
    }

    fn phone_mode(&self) -> &'static str {
        "hold"
    }

    fn duration_secs(&self) -> f32 {
        MAX_ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.phase = Phase::Counting {
            remaining: PLAY_SECS,
        };
        self.timers.clear();
        self.expected_players = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();

        for p in players {
            self.timers.insert(p.id.clone(), PlayerTimer::Idle);
        }

        outbox.broadcast(ServerMsg::hold(
            format!(
                "Hold for EXACTLY {:.2} seconds, then release!",
                self.target_secs
            ),
            "HOLD & COUNT!",
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, outbox: &mut Outbox) {
        if !matches!(self.phase, Phase::Counting { .. }) {
            return;
        }
        let Some(down) = json.get("down").and_then(|v| v.as_bool()) else {
            return;
        };
        let state = self.timers.entry(id.clone()).or_insert(PlayerTimer::Idle);
        match (*state, down) {
            (PlayerTimer::Idle, true) => {
                *state = PlayerTimer::Holding(0.0);
            }
            (PlayerTimer::Holding(t), false) => {
                *state = PlayerTimer::Locked(t);
                outbox.send_to(
                    id.clone(),
                    ServerMsg::wait("LOCKED IN!\nWait for the TV reveal..."),
                );
            }
            _ => {}
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected_players.remove(id);
        if let Some(PlayerTimer::Holding(t)) = self.timers.get(id).copied() {
            self.timers.insert(id.clone(), PlayerTimer::Locked(t));
        }
    }

    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        match &mut self.phase {
            Phase::Counting { remaining } => {
                *remaining -= dt;
                for state in self.timers.values_mut() {
                    if let PlayerTimer::Holding(t) = state {
                        *t += dt;
                    }
                }
                let all_locked = !self.expected_players.is_empty()
                    && self
                        .expected_players
                        .iter()
                        .all(|id| matches!(self.timers.get(id), Some(PlayerTimer::Locked(_))));
                if all_locked || *remaining <= 0.0 {
                    // Lock anyone still holding at timeout
                    for state in self.timers.values_mut() {
                        if let PlayerTimer::Holding(t) = *state {
                            *state = PlayerTimer::Locked(t);
                        }
                    }
                    self.phase = Phase::Revealing { elapsed: 0.0 };
                    outbox.broadcast(ServerMsg::wait("Reveal time! Look at the TV!"));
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

    fn bot_hint(&self) -> crate::games::BotHint {
        crate::games::BotHint::Hold {
            should_hold: matches!(self.phase, Phase::Counting { .. }),
            target_secs: Some(self.target_secs),
        }
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let best_err = self.best_error();
        self.timers
            .keys()
            .map(|id| {
                let Some(t) = self.locked_time(id) else {
                    return (id.clone(), 0);
                };
                let err = (t - self.target_secs).abs();
                let mut pts = (120.0 - err * 45.0).round().clamp(10.0, 120.0) as i32;
                if let Some(best) = best_err
                    && (err - best).abs() < 0.015
                {
                    pts += 50;
                }
                (id.clone(), pts)
            })
            .collect()
    }

    fn stats_deltas(&self) -> Vec<PlayerStatDelta> {
        self.timers
            .keys()
            .filter_map(|id| {
                let t = self.locked_time(id)?;
                let err_ms = ((t - self.target_secs).abs() * 1000.0).round() as u32;
                Some(PlayerStatDelta {
                    id: id.clone(),
                    best_timing_err_ms: Some(err_ms),
                    ..Default::default()
                })
            })
            .collect()
    }

    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        match self.phase {
            Phase::Counting { remaining } => {
                let entries = players
                    .iter()
                    .map(|p| {
                        let (status, progress, active) = match self.timers.get(&p.id) {
                            Some(PlayerTimer::Holding(_)) => {
                                ("HOLDING... (??.??s)".to_string(), 0.55, true)
                            }
                            Some(PlayerTimer::Locked(_)) => ("LOCKED IN!".to_string(), 1.0, false),
                            _ => ("Press & hold to start...".to_string(), 0.05, false),
                        };
                        TvEntry {
                            name: p.name.clone(),
                            color_rgb: p.color_rgb,
                            status,
                            progress,
                            active,
                            eliminated: false,
                        }
                    })
                    .collect();

                TvView {
                    headline: "BLIND TIMER".to_string(),
                    subtext: format!(
                        "Count in your head & release at the exact target! ({:.0}s left)",
                        remaining.max(0.0)
                    ),
                    banner_rgb: (0.20, 0.22, 0.48),
                    spotlight: Some(TvSpotlight {
                        text: format!("TARGET: {:.2}s", self.target_secs),
                        text_rgb: (0.98, 0.85, 0.20),
                        bg_rgb: (0.12, 0.14, 0.30),
                    }),
                    entries,
                    gallery: Vec::new(),
                    arena: None,
                }
            }
            Phase::Revealing { .. } => {
                let best_err = self.best_error();
                let entries = players
                    .iter()
                    .map(|p| {
                        if let Some(t) = self.locked_time(&p.id) {
                            let err = (t - self.target_secs).abs();
                            let is_best = best_err.is_some_and(|b| (err - b).abs() < 0.015);
                            let status = if is_best {
                                format!("{t:.2}s  (off by {err:.2}s)  — CLOSEST!")
                            } else {
                                format!("{t:.2}s  (off by {err:.2}s)")
                            };
                            let accuracy = (1.0 - (err / self.target_secs)).clamp(0.05, 1.0);
                            TvEntry {
                                name: p.name.clone(),
                                color_rgb: p.color_rgb,
                                status,
                                progress: accuracy,
                                active: is_best,
                                eliminated: false,
                            }
                        } else {
                            TvEntry {
                                name: p.name.clone(),
                                color_rgb: p.color_rgb,
                                status: "Didn't hold!".to_string(),
                                progress: 0.0,
                                active: false,
                                eliminated: true,
                            }
                        }
                    })
                    .collect();

                TvView {
                    headline: "STOPWATCH REVEAL!".to_string(),
                    subtext: format!("Target was {:.2} seconds!", self.target_secs),
                    banner_rgb: (0.16, 0.44, 0.36),
                    spotlight: Some(TvSpotlight {
                        text: format!("TARGET: {:.2}s", self.target_secs),
                        text_rgb: (1.0, 1.0, 1.0),
                        bg_rgb: (0.12, 0.30, 0.24),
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
    fn blind_timer_rewards_closest_release() {
        let mut game = BlindTimer::new();
        game.target_secs = 5.0;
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
        game.on_input(&"p1".into(), &json!({"down": true}), &mut outbox);
        game.on_input(&"p2".into(), &json!({"down": true}), &mut outbox);

        game.update(3.5, &mut outbox);
        game.on_input(&"p2".into(), &json!({"down": false}), &mut outbox); // 3.5s (off by 1.5s)

        game.update(1.45, &mut outbox);
        game.on_input(&"p1".into(), &json!({"down": false}), &mut outbox); // 4.95s (off by 0.05s)

        game.update(0.05, &mut outbox);
        assert!(matches!(game.phase, Phase::Revealing { .. }));

        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert!(scores["p1"] > scores["p2"]);
    }
}
