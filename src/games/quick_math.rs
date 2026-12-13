//! Microgame: "Quick Math" (Rapid-Fire Mental Arithmetic).
//! TV shows 5 fast math puzzles; phones show 4 big colored answer buttons.
//! Fastest correct taps score more points!

use std::collections::{HashMap, HashSet};

use rand::RngExt;
use rand::seq::SliceRandom;

use crate::games::{Microgame, PlayerStatDelta, TvEntry, TvSpotlight, TvView};
use crate::net::{Choice, PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const TOTAL_QUESTIONS: usize = 5;
const QUESTION_SECS: f32 = 4.2;
const PAUSE_SECS: f32 = 0.7;
const MAX_ROUND_SECS: f32 = 26.0;

const BTN_COLORS: [&str; 4] = ["#e74c3c", "#3498db", "#2ecc71", "#e67e22"];

#[derive(Debug, Clone)]
struct Question {
    prompt: String,
    choices: [i32; 4],
    correct_idx: usize,
}

#[derive(Debug, Clone, Copy)]
enum AnswerResult {
    Correct { pts: i32, ms: u32 },
    Wrong,
}

pub struct QuickMath {
    q_index: usize,
    question: Question,
    q_elapsed: f32,
    pause_timer: f32,
    expected_players: HashSet<PlayerId>,
    answers: HashMap<PlayerId, AnswerResult>,
    total_pts: HashMap<PlayerId, i32>,
    fastest_ms: HashMap<PlayerId, u32>,
}

impl QuickMath {
    pub fn new() -> Self {
        Self {
            q_index: 0,
            question: Self::generate_question(),
            q_elapsed: 0.0,
            pause_timer: 0.0,
            expected_players: HashSet::new(),
            answers: HashMap::new(),
            total_pts: HashMap::new(),
            fastest_ms: HashMap::new(),
        }
    }

    fn generate_question() -> Question {
        let mut rng = rand::rng();
        let (prompt, answer) = match rng.random_range(0..3) {
            0 => {
                let a = rng.random_range(11..=49);
                let b = rng.random_range(11..=49);
                (format!("{a} + {b} = ?"), a + b)
            }
            1 => {
                let a = rng.random_range(30..=85);
                let b = rng.random_range(9..=29);
                (format!("{a} - {b} = ?"), a - b)
            }
            _ => {
                let a = rng.random_range(3..=12);
                let b = rng.random_range(3..=9);
                (format!("{a} x {b} = ?"), a * b)
            }
        };

        // Generate 3 plausible distinct distractors
        let mut offsets = [-10, -3, -2, -1, 1, 2, 3, 10];
        offsets.shuffle(&mut rng);
        let mut vals = vec![answer];
        for off in offsets {
            if vals.len() == 4 {
                break;
            }
            let cand = answer + off;
            if cand > 0 && !vals.contains(&cand) {
                vals.push(cand);
            }
        }
        while vals.len() < 4 {
            vals.push(answer + (vals.len() as i32) * 4);
        }
        vals.shuffle(&mut rng);
        let correct_idx = vals.iter().position(|&v| v == answer).unwrap_or(0);

        Question {
            prompt,
            choices: [vals[0], vals[1], vals[2], vals[3]],
            correct_idx,
        }
    }

    fn push_buttons(&self, outbox: &mut Outbox) {
        let opts: Vec<Choice> = self
            .question
            .choices
            .iter()
            .enumerate()
            .map(|(i, v)| Choice {
                id: i.to_string(),
                label: v.to_string(),
                color: Some(BTN_COLORS[i].to_string()),
            })
            .collect();
        outbox.broadcast(ServerMsg::buttons(self.question.prompt.clone(), opts));
    }
}

impl Default for QuickMath {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for QuickMath {
    fn name(&self) -> &'static str {
        "QUICK MATH"
    }

    fn phone_mode(&self) -> &'static str {
        "buttons"
    }

    fn duration_secs(&self) -> f32 {
        MAX_ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.q_index = 0;
        self.q_elapsed = 0.0;
        self.pause_timer = 0.0;
        self.answers.clear();
        self.total_pts.clear();
        self.fastest_ms.clear();
        self.expected_players = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();

        for p in players {
            self.total_pts.insert(p.id.clone(), 0);
        }

        self.question = Self::generate_question();
        self.push_buttons(outbox);
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if self.pause_timer > 0.0 || self.answers.contains_key(id) {
            return;
        }
        let Some(choice) = json.get("choice").and_then(|v| v.as_u64()) else {
            return;
        };
        let choice = choice as usize;
        if choice >= 4 {
            return;
        }

        self.total_pts.entry(id.clone()).or_insert(0);
        if choice == self.question.correct_idx {
            let ms = (self.q_elapsed * 1000.0).round() as u32;
            let pts = (45.0 - self.q_elapsed * 8.0)
                .round()
                .clamp(15.0, 45.0) as i32;
            *self.total_pts.entry(id.clone()).or_insert(0) += pts;
            self.fastest_ms
                .entry(id.clone())
                .and_modify(|best| *best = (*best).min(ms))
                .or_insert(ms);
            self.answers
                .insert(id.clone(), AnswerResult::Correct { pts, ms });
        } else {
            self.answers.insert(id.clone(), AnswerResult::Wrong);
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected_players.remove(id);
    }

    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if self.pause_timer > 0.0 {
            self.pause_timer -= dt;
            if self.pause_timer <= 0.0 {
                self.q_index += 1;
                if self.q_index >= TOTAL_QUESTIONS {
                    return true;
                }
                self.question = Self::generate_question();
                self.q_elapsed = 0.0;
                self.answers.clear();
                self.push_buttons(outbox);
            }
            return false;
        }

        self.q_elapsed += dt;
        let all_done = !self.expected_players.is_empty()
            && self
                .expected_players
                .iter()
                .all(|id| self.answers.contains_key(id));
        if all_done || self.q_elapsed >= QUESTION_SECS {
            self.pause_timer = PAUSE_SECS;
        }
        false
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Pencils down! Check the TV."));
    }

    fn bot_hint(&self) -> crate::games::BotHint {
        if self.pause_timer > 0.0 {
            return crate::games::BotHint::None;
        }
        crate::games::BotHint::Choice {
            correct: self.question.correct_idx,
            num_options: 4,
            round_token: self.q_index,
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
        let spotlight = if self.pause_timer > 0.0 {
            TvSpotlight {
                text: format!(
                    "ANSWER: {}",
                    self.question.choices[self.question.correct_idx]
                ),
                text_rgb: (0.18, 0.85, 0.45),
                bg_rgb: (0.10, 0.14, 0.22),
            }
        } else {
            TvSpotlight {
                text: self.question.prompt.clone(),
                text_rgb: (1.0, 1.0, 1.0),
                bg_rgb: (0.12, 0.16, 0.28),
            }
        };

        let max_possible = (TOTAL_QUESTIONS as f32) * 100.0;
        let entries = players
            .iter()
            .map(|p| {
                let pts = self.total_pts.get(&p.id).copied().unwrap_or(0);
                let status = match self.answers.get(&p.id) {
                    Some(AnswerResult::Correct { pts: gain, ms }) => {
                        format!("{pts} pts   (+{gain} in {ms}ms!)")
                    }
                    Some(AnswerResult::Wrong) => format!("{pts} pts   (WRONG!)"),
                    None => format!("{pts} pts"),
                };
                let active = matches!(self.answers.get(&p.id), Some(AnswerResult::Correct { .. }));
                let wrong = matches!(self.answers.get(&p.id), Some(AnswerResult::Wrong));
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
                "QUICK MATH  ({}/{})",
                (self.q_index + 1).min(TOTAL_QUESTIONS),
                TOTAL_QUESTIONS
            ),
            subtext: "Tap the right answer as fast as you can!".to_string(),
            banner_rgb: (0.12, 0.34, 0.42),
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
    fn quick_math_scores_faster_correct_higher() {
        let mut game = QuickMath::new();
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
        let correct = game.question.correct_idx;

        game.update(0.4, &mut outbox);
        game.on_input(&"p1".into(), &json!({"choice": correct}), &mut outbox);

        game.update(1.5, &mut outbox);
        game.on_input(&"p2".into(), &json!({"choice": correct}), &mut outbox);

        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert!(scores["p1"] > scores["p2"]);
        assert!(scores["p2"] >= 30);
    }
}
