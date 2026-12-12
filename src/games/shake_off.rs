//! Microgame: "Shake Off".
//! Players vigorously shake their phones (using DeviceMotion, or tapping the
//! fallback button) during a 12-second frenzy. Highest shake energy wins!

use std::collections::HashMap;

use crate::games::{Microgame, PlayerStatDelta, TvEntry, TvSpotlight, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const ROUND_SECS: f32 = 12.0;
const TARGET_ENERGY: f32 = 35.0;

pub struct ShakeOff {
    energy: HashMap<PlayerId, f32>,
    pulse: HashMap<PlayerId, f32>,
    elapsed: f32,
}

impl ShakeOff {
    pub fn new() -> Self {
        Self {
            energy: HashMap::new(),
            pulse: HashMap::new(),
            elapsed: 0.0,
        }
    }
}

impl Default for ShakeOff {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for ShakeOff {
    fn name(&self) -> &'static str {
        "SHAKE OFF"
    }

    fn phone_mode(&self) -> &'static str {
        "shake"
    }

    fn duration_secs(&self) -> f32 {
        ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.energy.clear();
        self.pulse.clear();
        self.elapsed = 0.0;
        for p in players {
            self.energy.insert(p.id.clone(), 0.0);
            self.pulse.insert(p.id.clone(), 0.0);
        }
        outbox.broadcast(ServerMsg::shake("SHAKE YOUR PHONE LIKE CRAZY!"));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(raw) = json.get("shake").and_then(|v| v.as_f64()) else {
            return;
        };
        let amount = (raw as f32).clamp(0.1, 5.0);
        *self.energy.entry(id.clone()).or_insert(0.0) += amount;
        self.pulse.insert(id.clone(), 0.22);
    }

    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        self.elapsed += dt;
        for p in self.pulse.values_mut() {
            *p = (*p - dt).max(0.0);
        }
        false
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Arms down! Check the TV."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let max_energy = self.energy.values().copied().fold(0.0_f32, f32::max);
        self.energy
            .iter()
            .map(|(id, &e)| {
                let mut pts = (e * 4.0).round().min(150.0) as i32;
                if max_energy > 0.5 && (e - max_energy).abs() < 0.05 {
                    pts += 50;
                }
                (id.clone(), pts)
            })
            .collect()
    }

    fn stats_deltas(&self) -> Vec<PlayerStatDelta> {
        self.energy
            .iter()
            .map(|(id, &e)| PlayerStatDelta {
                id: id.clone(),
                shake_energy: e,
                ..Default::default()
            })
            .collect()
    }

    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let max_seen = self
            .energy
            .values()
            .copied()
            .fold(TARGET_ENERGY, f32::max);

        let entries = players
            .iter()
            .map(|p| {
                let e = self.energy.get(&p.id).copied().unwrap_or(0.0);
                let active = self.pulse.get(&p.id).copied().unwrap_or(0.0) > 0.0;
                TvEntry {
                    name: p.name.clone(),
                    color_rgb: p.color_rgb,
                    status: if active {
                        format!("{:.0} PWR  SHAKING!", e * 10.0)
                    } else {
                        format!("{:.0} PWR", e * 10.0)
                    },
                    progress: (e / max_seen).clamp(0.0, 1.0),
                    active,
                    eliminated: false,
                }
            })
            .collect();

        TvView {
            headline: "SHAKE OFF!".to_string(),
            subtext: "Shake your phone (or tap rapidly) to fill your meter!".to_string(),
            banner_rgb: (0.62, 0.30, 0.08),
            spotlight: Some(TvSpotlight {
                text: "SHAKE! SHAKE! SHAKE!".to_string(),
                text_rgb: (0.98, 0.85, 0.20),
                bg_rgb: (0.28, 0.14, 0.08),
            }),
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
    fn shake_off_accumulates_energy_and_awards_winner() {
        let mut game = ShakeOff::new();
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
        game.on_input(&"p1".into(), &json!({"shake": 3.0}), &mut outbox);
        game.on_input(&"p1".into(), &json!({"shake": 2.0}), &mut outbox);
        game.on_input(&"p2".into(), &json!({"shake": 1.0}), &mut outbox);

        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert_eq!(scores["p1"], 70); // 20 + 50 winner bonus
        assert_eq!(scores["p2"], 4);
    }
}
