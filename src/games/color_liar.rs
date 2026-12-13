//! Microgame: "Color Liar" (Stroop test).
//! TV shows a color word rendered in a DIFFERENT ink color. Players tap the
//! button matching the INK COLOR (not the word). Fastest correct answers score more!

use std::collections::{HashMap, HashSet};

use rand::RngExt;

use crate::games::{Microgame, PlayerStatDelta, TvEntry, TvSpotlight, TvView};
use crate::net::{Choice, PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const TOTAL_PROMPTS: usize = 5;
const PROMPT_SECS: f32 = 3.6;
const PAUSE_BETWEEN_SECS: f32 = 0.65;
const MAX_ROUND_SECS: f32 = 23.0;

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

#[derive(Debug, Clone, Copy)]
enum AnswerResult {
    Correct { pts: i32, ms: u32 },
    Wrong,
}

pub struct ColorLiar {
    prompt_index: usize,
    word_idx: usize,
    ink_idx: usize,
    prompt_elapsed: f32,
    pause_timer: f32,
    expected_players: HashSet<PlayerId>,
    round_answers: HashMap<PlayerId, AnswerResult>,
    total_pts: HashMap<PlayerId, i32>,
    correct_count: HashMap<PlayerId, u32>,
    fastest_ms: HashMap<PlayerId, u32>,
}

impl ColorLiar {
    pub fn new() -> Self {
        let mut g = Self {
            prompt_index: 0,
            word_idx: 0,
            ink_idx: 1,
            prompt_elapsed: 0.0,
            pause_timer: 0.0,
            expected_players: HashSet::new(),
            round_answers: HashMap::new(),
            total_pts: HashMap::new(),
            correct_count: HashMap::new(),
            fastest_ms: HashMap::new(),
        };
        g.roll_prompt();
        g
    }

    fn roll_prompt(&mut self) {
        let mut rng = rand::rng();
        let word = rng.random_range(0..4);
        let mut ink = rng.random_range(0..3);
        if ink >= word {
            ink += 1; // Guarantee ink != word
        }
        self.word_idx = word;
        self.ink_idx = ink;
        self.prompt_elapsed = 0.0;
        self.round_answers.clear();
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

impl Default for ColorLiar {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for ColorLiar {
    fn name(&self) -> &'static str {
        "COLOR LIAR"
    }

    fn phone_mode(&self) -> &'static str {
        "buttons"
    }

    fn duration_secs(&self) -> f32 {
        MAX_ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.prompt_index = 0;
        self.pause_timer = 0.0;
        self.total_pts.clear();
        self.correct_count.clear();
        self.fastest_ms.clear();
        self.expected_players = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();

        for p in players {
            self.total_pts.insert(p.id.clone(), 0);
            self.correct_count.insert(p.id.clone(), 0);
        }

        self.roll_prompt();
        outbox.broadcast(ServerMsg::buttons(
            "Tap the INK COLOR on the TV!",
            Self::button_choices(),
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if self.pause_timer > 0.0 || self.round_answers.contains_key(id) {
            return;
        }
        let Some(choice) = json.get("choice").and_then(|v| v.as_u64()) else {
            return;
        };
        let choice = choice as usize;
        if choice >= COLORS.len() {
            return;
        }

        self.total_pts.entry(id.clone()).or_insert(0);
        if choice == self.ink_idx {
            let ms = (self.prompt_elapsed * 1000.0).round() as u32;
            let pts = (45.0 - self.prompt_elapsed * 9.0)
                .round()
                .clamp(15.0, 45.0) as i32;
            *self.total_pts.entry(id.clone()).or_insert(0) += pts;
            *self.correct_count.entry(id.clone()).or_insert(0) += 1;
            self.fastest_ms
                .entry(id.clone())
                .and_modify(|best| *best = (*best).min(ms))
                .or_insert(ms);
            self.round_answers
                .insert(id.clone(), AnswerResult::Correct { pts, ms });
        } else {
            self.round_answers.insert(id.clone(), AnswerResult::Wrong);
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected_players.remove(id);
    }

    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        if self.pause_timer > 0.0 {
            self.pause_timer -= dt;
            if self.pause_timer <= 0.0 {
                self.prompt_index += 1;
                if self.prompt_index >= TOTAL_PROMPTS {
                    return true;
                }
                self.roll_prompt();
            }
            return false;
        }

        self.prompt_elapsed += dt;
        let all_answered = !self.expected_players.is_empty()
            && self
                .expected_players
                .iter()
                .all(|id| self.round_answers.contains_key(id));

        if all_answered || self.prompt_elapsed >= PROMPT_SECS {
            self.pause_timer = PAUSE_BETWEEN_SECS;
        }
        false
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Round over! Check the TV."));
    }

    fn bot_hint(&self) -> crate::games::BotHint {
        if self.pause_timer > 0.0 {
            return crate::games::BotHint::None;
        }
        crate::games::BotHint::Choice {
            correct: self.ink_idx,
            num_options: COLORS.len(),
            round_token: self.prompt_index,
        }
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.total_pts
            .iter()
            .map(|(id, &pts)| (id.clone(), pts))
            .collect()
    }

    fn stats_deltas(&self) -> Vec<PlayerStatDelta> {
        self.fastest_ms
            .iter()
            .map(|(id, &ms)| PlayerStatDelta {
                id: id.clone(),
                fastest_reaction_ms: Some(ms),
                ..Default::default()
            })
            .collect()
    }

    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let word = COLORS[self.word_idx].name;
        let ink = &COLORS[self.ink_idx];

        let spotlight = if self.pause_timer > 0.0 {
            TvSpotlight {
                text: format!("ANSWER: {}", ink.name),
                text_rgb: ink.rgb,
                bg_rgb: (0.10, 0.10, 0.16),
            }
        } else {
            TvSpotlight {
                text: word.to_string(),
                text_rgb: ink.rgb,
                bg_rgb: (0.10, 0.10, 0.16),
            }
        };

        let max_possible = (TOTAL_PROMPTS as f32) * 100.0;
        let entries = players
            .iter()
            .map(|p| {
                let pts = self.total_pts.get(&p.id).copied().unwrap_or(0);
                let status = match self.round_answers.get(&p.id) {
                    Some(AnswerResult::Correct { pts: gain, ms }) => {
                        format!("{pts} pts   (+{gain} in {ms}ms!)")
                    }
                    Some(AnswerResult::Wrong) => format!("{pts} pts   (WRONG!)"),
                    None => format!("{pts} pts"),
                };
                let active = matches!(
                    self.round_answers.get(&p.id),
                    Some(AnswerResult::Correct { .. })
                );
                let wrong = matches!(self.round_answers.get(&p.id), Some(AnswerResult::Wrong));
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
                "COLOR LIAR  ({}/{})",
                (self.prompt_index + 1).min(TOTAL_PROMPTS),
                TOTAL_PROMPTS
            ),
            subtext: "Tap the INK COLOR — don't read the word!".to_string(),
            banner_rgb: (0.16, 0.24, 0.44),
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
    fn color_liar_always_mismatches_and_scores_faster_higher() {
        let mut game = ColorLiar::new();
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
        assert_ne!(game.word_idx, game.ink_idx);
        let correct = game.ink_idx;

        game.update(0.3, &mut outbox);
        game.on_input(&"p1".into(), &json!({"choice": correct}), &mut outbox);

        game.update(1.2, &mut outbox);
        game.on_input(&"p2".into(), &json!({"choice": correct}), &mut outbox);

        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert!(scores["p1"] > scores["p2"]);
        assert!(scores["p2"] >= 30);
    }
}
