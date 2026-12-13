//! Microgame: "Memory Flash" (Simon Says).
//! Phase 1: TV flashes a 5-color sequence one by one.
//! Phase 2: Phones unlock 4 big colored buttons — repeat the exact sequence from memory!

use std::collections::{HashMap, HashSet};

use rand::RngExt;

use crate::games::{Microgame, TvEntry, TvSpotlight, TvView};
use crate::net::{Choice, PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const SEQ_LEN: usize = 5;
const FLASH_ON_SECS: f32 = 0.78;
const FLASH_GAP_SECS: f32 = 0.28;
const STEP_SECS: f32 = FLASH_ON_SECS + FLASH_GAP_SECS;
const INPUT_SECS: f32 = 12.0;
const MAX_ROUND_SECS: f32 = 20.0;

struct ColorDef {
    name: &'static str,
    hex: &'static str,
    rgb: (f32, f32, f32),
}

const COLORS: [ColorDef; 4] = [
    ColorDef {
        name: "RED",
        hex: "#e74c3c",
        rgb: (0.91, 0.30, 0.24),
    },
    ColorDef {
        name: "BLUE",
        hex: "#3498db",
        rgb: (0.20, 0.60, 0.86),
    },
    ColorDef {
        name: "GREEN",
        hex: "#2ecc71",
        rgb: (0.18, 0.80, 0.44),
    },
    ColorDef {
        name: "YELLOW",
        hex: "#f1c40f",
        rgb: (0.95, 0.77, 0.06),
    },
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Showing { elapsed: f32 },
    Input { elapsed: f32 },
    Done { linger: f32 },
}

#[derive(Debug, Clone, Copy, Default)]
struct Progress {
    step: usize,
    failed: bool,
    finished: bool,
    pts: i32,
}

pub struct MemoryFlash {
    sequence: Vec<usize>,
    phase: Phase,
    expected_players: HashSet<PlayerId>,
    progress: HashMap<PlayerId, Progress>,
}

impl MemoryFlash {
    pub fn new() -> Self {
        let mut rng = rand::rng();
        let sequence = (0..SEQ_LEN).map(|_| rng.random_range(0..4)).collect();
        Self {
            sequence,
            phase: Phase::Showing { elapsed: 0.0 },
            expected_players: HashSet::new(),
            progress: HashMap::new(),
        }
    }

    fn button_choices() -> Vec<Choice> {
        COLORS
            .iter()
            .enumerate()
            .map(|(i, c)| Choice {
                id: i.to_string(),
                label: c.name.to_string(),
                color: Some(c.hex.to_string()),
            })
            .collect()
    }
}

impl Default for MemoryFlash {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for MemoryFlash {
    fn name(&self) -> &'static str {
        "MEMORY FLASH"
    }

    fn phone_mode(&self) -> &'static str {
        "buttons"
    }

    fn duration_secs(&self) -> f32 {
        MAX_ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        let mut rng = rand::rng();
        self.sequence = (0..SEQ_LEN).map(|_| rng.random_range(0..4)).collect();
        self.phase = Phase::Showing { elapsed: 0.0 };
        self.progress.clear();
        self.expected_players = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();

        for p in players {
            self.progress.insert(p.id.clone(), Progress::default());
        }

        outbox.broadcast(ServerMsg::wait(
            "WATCH THE TV!\nMemorize the 5-color sequence...",
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, outbox: &mut Outbox) {
        let Phase::Input { elapsed } = self.phase else {
            return;
        };
        let Some(choice) = json.get("choice").and_then(|v| v.as_u64()) else {
            return;
        };
        let choice = choice as usize;
        if choice >= COLORS.len() {
            return;
        }

        let prog = self.progress.entry(id.clone()).or_default();
        if prog.failed || prog.finished {
            return;
        }

        if self.sequence.get(prog.step) == Some(&choice) {
            prog.step += 1;
            prog.pts += 20;
            if prog.step >= self.sequence.len() {
                prog.finished = true;
                let speed_bonus = (30.0 - elapsed * 2.5).round().clamp(0.0, 30.0) as i32;
                prog.pts += 50 + speed_bonus;
                outbox.send_to(
                    id.clone(),
                    ServerMsg::wait("PERFECT 5/5!\nLook at the TV!"),
                );
            }
        } else {
            prog.failed = true;
            outbox.send_to(
                id.clone(),
                ServerMsg::wait(format!("WRONG COLOR!\nYou got {}/{}", prog.step, SEQ_LEN)),
            );
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected_players.remove(id);
    }

    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        match &mut self.phase {
            Phase::Showing { elapsed } => {
                *elapsed += dt;
                if *elapsed >= STEP_SECS * (SEQ_LEN as f32) {
                    self.phase = Phase::Input { elapsed: 0.0 };
                    outbox.broadcast(ServerMsg::buttons(
                        "Tap the 5 colors in order!",
                        Self::button_choices(),
                    ));
                }
                false
            }
            Phase::Input { elapsed } => {
                *elapsed += dt;
                let all_done = !self.expected_players.is_empty()
                    && self.expected_players.iter().all(|id| {
                        self.progress
                            .get(id)
                            .is_some_and(|p| p.finished || p.failed)
                    });
                if all_done || *elapsed >= INPUT_SECS {
                    self.phase = Phase::Done { linger: 1.2 };
                }
                false
            }
            Phase::Done { linger } => {
                *linger -= dt;
                *linger <= 0.0
            }
        }
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Round over! Check the scoreboard."));
    }

    fn bot_hint(&self) -> crate::games::BotHint {
        crate::games::BotHint::Sequence {
            active: matches!(self.phase, Phase::Input { .. }),
            steps: self.sequence.clone(),
        }
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.progress
            .iter()
            .map(|(id, p)| (id.clone(), p.pts))
            .collect()
    }

    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        match self.phase {
            Phase::Showing { elapsed } => {
                let idx = (elapsed / STEP_SECS) as usize;
                let within = elapsed % STEP_SECS;
                let spotlight = if idx < self.sequence.len() && within < FLASH_ON_SECS {
                    let c = &COLORS[self.sequence[idx]];
                    TvSpotlight {
                        text: format!("#{}  {}", idx + 1, c.name),
                        text_rgb: (1.0, 1.0, 1.0),
                        bg_rgb: c.rgb,
                    }
                } else {
                    TvSpotlight {
                        text: "...".to_string(),
                        text_rgb: (0.65, 0.68, 0.78),
                        bg_rgb: (0.10, 0.10, 0.16),
                    }
                };

                TvView {
                    headline: "MEMORY FLASH — WATCH!".to_string(),
                    subtext: format!("Memorize all {SEQ_LEN} colors in order!"),
                    banner_rgb: (0.24, 0.16, 0.44),
                    spotlight: Some(spotlight),
                    entries: Vec::new(),
                    gallery: Vec::new(),
                    arena: None,
                }
            }
            Phase::Input { .. } | Phase::Done { .. } => {
                let entries = players
                    .iter()
                    .map(|p| {
                        let prog = self.progress.get(&p.id).copied().unwrap_or_default();
                        let status = if prog.finished {
                            format!("PERFECT {SEQ_LEN}/{SEQ_LEN}!  ({} pts)", prog.pts)
                        } else if prog.failed {
                            format!("MISSED at {}/{SEQ_LEN}  ({} pts)", prog.step, prog.pts)
                        } else {
                            format!("Step {}/{SEQ_LEN}...", prog.step)
                        };
                        TvEntry {
                            name: p.name.clone(),
                            color_rgb: p.color_rgb,
                            status,
                            progress: prog.step as f32 / SEQ_LEN as f32,
                            active: prog.finished,
                            eliminated: prog.failed,
                        }
                    })
                    .collect();

                TvView {
                    headline: "REPEAT THE SEQUENCE!".to_string(),
                    subtext: format!("Tap all {SEQ_LEN} colors in order on your phone!"),
                    banner_rgb: (0.14, 0.36, 0.32),
                    spotlight: Some(TvSpotlight {
                        text: "GO! TAP ON YOUR PHONE!".to_string(),
                        text_rgb: (0.98, 0.85, 0.20),
                        bg_rgb: (0.12, 0.22, 0.20),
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
    fn memory_flash_scores_perfect_sequence_and_locks_on_mistake() {
        let mut game = MemoryFlash::new();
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
        let seq = game.sequence.clone();
        // Fast-forward past Showing phase
        game.update(STEP_SECS * (SEQ_LEN as f32) + 0.1, &mut outbox);
        assert!(matches!(game.phase, Phase::Input { .. }));

        // p1 gets all 5 right
        for c in &seq {
            game.on_input(&"p1".into(), &json!({"choice": c}), &mut outbox);
        }
        // p2 misses immediately
        let wrong = (seq[0] + 1) % 4;
        game.on_input(&"p2".into(), &json!({"choice": wrong}), &mut outbox);

        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert!(scores["p1"] >= 150);
        assert_eq!(scores["p2"], 0);
    }
}
