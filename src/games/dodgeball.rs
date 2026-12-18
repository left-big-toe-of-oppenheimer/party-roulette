//! Microgame: "Dodgeball" (2D Gym Arena Throw & Bounce).
//! Grab loose gold dodgeballs on the gym floor, aim with your thumbstick, and
//! tap THROW! to launch blazing red balls at your friends (+50 pts per hit)!

use rand::RngExt;

use crate::games::{ArenaEntity, ArenaRect, Microgame, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const ROUND_SECS: f32 = 20.0;
const PLAYER_RADIUS: f32 = 0.038;
const BALL_RADIUS: f32 = 0.022;
const MOVE_SPEED: f32 = 0.34;
const THROW_SPEED: f32 = 0.96;
const SHIELD_SECS: f32 = 1.15;
const BALL_COUNT: usize = 4;

#[derive(Debug, Clone)]
struct Player {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    fx: f32,
    fy: f32,
    shield: f32,
    hits: u32,
}

#[derive(Debug, Clone, PartialEq)]
enum BallState {
    Loose,
    HeldBy(usize),
    ThrownBy(usize),
}

#[derive(Debug, Clone)]
struct Ball {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    state: BallState,
}

pub struct Dodgeball {
    players: Vec<Player>,
    balls: Vec<Ball>,
}

impl Dodgeball {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            balls: Vec::new(),
        }
    }

    fn player_holding_ball(&self, p_idx: usize) -> Option<usize> {
        self.balls
            .iter()
            .position(|b| b.state == BallState::HeldBy(p_idx))
    }
}

impl Default for Dodgeball {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for Dodgeball {
    fn name(&self) -> &'static str {
        "DODGEBALL"
    }

    fn phone_mode(&self) -> &'static str {
        "pad"
    }

    fn duration_secs(&self) -> f32 {
        ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players.clear();
        self.balls.clear();

        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let angle = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = if n == 1 { 0.0 } else { 0.34 };
            self.players.push(Player {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: (0.5 + angle.cos() * r).clamp(0.08, 0.92),
                y: (0.5 + angle.sin() * r).clamp(0.08, 0.92),
                ix: 0.0,
                iy: 0.0,
                fx: -angle.cos(),
                fy: -angle.sin(),
                shield: 0.4,
                hits: 0,
            });
        }

        let mut rng = rand::rng();
        for i in 0..BALL_COUNT {
            let x = 0.25 + (i as f32) * 0.165;
            let y = rng.random_range(0.42..=0.58);
            self.balls.push(Ball {
                x,
                y,
                vx: 0.0,
                vy: 0.0,
                state: BallState::Loose,
            });
        }

        outbox.broadcast(ServerMsg::pad(
            "Grab a gold ball, aim with the stick & tap THROW!",
            "THROW!",
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(p_idx) = self.players.iter().position(|p| p.id == *id) else {
            return;
        };
        if let (Some(dx), Some(dy)) = (
            json.get("dx").and_then(|v| v.as_f64()),
            json.get("dy").and_then(|v| v.as_f64()),
        ) {
            let mut ix = (dx as f32).clamp(-1.0, 1.0);
            let mut iy = (dy as f32).clamp(-1.0, 1.0);
            let len = (ix * ix + iy * iy).sqrt();
            if len > 1.0 {
                ix /= len;
                iy /= len;
            }
            self.players[p_idx].ix = ix;
            self.players[p_idx].iy = iy;
            if len > 0.15 {
                self.players[p_idx].fx = ix / len;
                self.players[p_idx].fy = iy / len;
            }
        }

        if json.get("dash").and_then(|v| v.as_bool()) == Some(true)
            && let Some(b_idx) = self.player_holding_ball(p_idx)
        {
            let fx = self.players[p_idx].fx;
            let fy = self.players[p_idx].fy;
            self.balls[b_idx].vx = fx * THROW_SPEED;
            self.balls[b_idx].vy = fy * THROW_SPEED;
            self.balls[b_idx].state = BallState::ThrownBy(p_idx);
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(p_idx) = self.players.iter().position(|p| p.id == *id) {
            self.players[p_idx].ix = 0.0;
            self.players[p_idx].iy = 0.0;
            if let Some(b_idx) = self.player_holding_ball(p_idx) {
                self.balls[b_idx].state = BallState::Loose;
            }
        }
    }

    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        // Move players
        for p in &mut self.players {
            p.shield = (p.shield - dt).max(0.0);
            p.x = (p.x + p.ix * MOVE_SPEED * dt).clamp(0.05, 0.95);
            p.y = (p.y + p.iy * MOVE_SPEED * dt).clamp(0.05, 0.95);
        }

        let pickup_sq = (PLAYER_RADIUS + BALL_RADIUS + 0.01).powi(2);
        let hit_sq = (PLAYER_RADIUS + BALL_RADIUS).powi(2);
        let drag = (-1.6 * dt).exp();

        let mut hit_credits: Vec<usize> = Vec::new();

        for b_idx in 0..self.balls.len() {
            match self.balls[b_idx].state {
                BallState::HeldBy(p_idx) => {
                    let p = &self.players[p_idx];
                    self.balls[b_idx].x = p.x + p.fx * (PLAYER_RADIUS + BALL_RADIUS * 0.6);
                    self.balls[b_idx].y = p.y + p.fy * (PLAYER_RADIUS + BALL_RADIUS * 0.6);
                    self.balls[b_idx].vx = 0.0;
                    self.balls[b_idx].vy = 0.0;
                }
                BallState::Loose => {
                    self.balls[b_idx].vx *= drag;
                    self.balls[b_idx].vy *= drag;
                    self.balls[b_idx].x = (self.balls[b_idx].x + self.balls[b_idx].vx * dt).clamp(0.04, 0.96);
                    self.balls[b_idx].y = (self.balls[b_idx].y + self.balls[b_idx].vy * dt).clamp(0.04, 0.96);

                    // Let any empty-handed player pick it up
                    for p_idx in 0..self.players.len() {
                        if self.player_holding_ball(p_idx).is_some() {
                            continue;
                        }
                        let d2 = (self.players[p_idx].x - self.balls[b_idx].x).powi(2)
                            + (self.players[p_idx].y - self.balls[b_idx].y).powi(2);
                        if d2 <= pickup_sq {
                            self.balls[b_idx].state = BallState::HeldBy(p_idx);
                            break;
                        }
                    }
                }
                BallState::ThrownBy(thrower) => {
                    self.balls[b_idx].vx *= drag;
                    self.balls[b_idx].vy *= drag;
                    self.balls[b_idx].x += self.balls[b_idx].vx * dt;
                    self.balls[b_idx].y += self.balls[b_idx].vy * dt;

                    // Bounce off gym walls
                    if self.balls[b_idx].x < BALL_RADIUS + 0.01 {
                        self.balls[b_idx].x = BALL_RADIUS + 0.01;
                        self.balls[b_idx].vx = self.balls[b_idx].vx.abs() * 0.7;
                    } else if self.balls[b_idx].x > 0.99 - BALL_RADIUS {
                        self.balls[b_idx].x = 0.99 - BALL_RADIUS;
                        self.balls[b_idx].vx = -self.balls[b_idx].vx.abs() * 0.7;
                    }
                    if self.balls[b_idx].y < BALL_RADIUS + 0.01 {
                        self.balls[b_idx].y = BALL_RADIUS + 0.01;
                        self.balls[b_idx].vy = self.balls[b_idx].vy.abs() * 0.7;
                    } else if self.balls[b_idx].y > 0.99 - BALL_RADIUS {
                        self.balls[b_idx].y = 0.99 - BALL_RADIUS;
                        self.balls[b_idx].vy = -self.balls[b_idx].vy.abs() * 0.7;
                    }

                    // Hit check on rivals
                    let mut hit_someone = false;
                    for p_idx in 0..self.players.len() {
                        if p_idx == thrower || self.players[p_idx].shield > 0.0 {
                            continue;
                        }
                        let d2 = (self.players[p_idx].x - self.balls[b_idx].x).powi(2)
                            + (self.players[p_idx].y - self.balls[b_idx].y).powi(2);
                        if d2 <= hit_sq {
                            self.players[p_idx].shield = SHIELD_SECS;
                            hit_credits.push(thrower);
                            self.balls[b_idx].vx *= -0.35;
                            self.balls[b_idx].vy *= -0.35;
                            self.balls[b_idx].state = BallState::Loose;
                            hit_someone = true;
                            break;
                        }
                    }

                    // Slow thrown balls become loose again
                    if !hit_someone {
                        let spd_sq = self.balls[b_idx].vx.powi(2) + self.balls[b_idx].vy.powi(2);
                        if spd_sq < 0.08 {
                            self.balls[b_idx].state = BallState::Loose;
                        }
                    }
                }
            }
        }

        for thrower in hit_credits {
            self.players[thrower].hits += 1;
        }

        false
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Whistle blown! Check the scoreboard."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players
            .iter()
            .map(|p| (p.id.clone(), ((p.hits as i32) * 50).min(240)))
            .collect()
    }

    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        // Gym floor center line
        let rects = vec![ArenaRect {
            x: 0.5,
            y: 0.5,
            w: 0.96,
            h: 0.012,
            rgb: (0.42, 0.28, 0.16),
            border_rgb: None,
            label: None,
        }];

        let mut entities = Vec::new();

        for p in &self.players {
            let shielded = p.shield > 0.0;
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: PLAYER_RADIUS,
                rgb: if shielded { (0.65, 0.68, 0.78) } else { p.rgb },
                label: Some(format!("{} ({})", p.name, p.hits)),
                is_circle: true,
                border_rgb: Some(if shielded {
                    (0.45, 0.95, 1.0)
                } else {
                    (1.0, 1.0, 1.0)
                }),
            });
        }

        for b in &self.balls {
            let (rgb, border) = match b.state {
                BallState::ThrownBy(_) => ((0.96, 0.22, 0.16), Some((1.0, 0.90, 0.30))),
                BallState::HeldBy(_) => ((0.98, 0.72, 0.14), Some((1.0, 1.0, 1.0))),
                BallState::Loose => ((0.95, 0.85, 0.30), Some((1.0, 1.0, 1.0))),
            };
            entities.push(ArenaEntity {
                x: b.x,
                y: b.y,
                radius: BALL_RADIUS,
                rgb,
                label: None,
                is_circle: true,
                border_rgb: border,
            });
        }

        TvView {
            headline: "DODGEBALL!".to_string(),
            subtext: "Grab a gold ball & THROW! at rivals (+50 pts per hit)!".to_string(),
            banner_rgb: (0.52, 0.24, 0.12),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.18, 0.12, 0.08),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashMap;

    #[test]
    fn dodgeball_pickup_throw_and_hit_scores() {
        let mut game = Dodgeball::new();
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
        game.players[0].x = 0.25;
        game.players[0].y = 0.50;
        game.players[0].fx = 1.0;
        game.players[0].fy = 0.0;
        game.players[1].x = 0.45;
        game.players[1].y = 0.50;
        game.players[1].shield = 0.0;

        // Place ball 0 on p1 and pick it up
        game.balls[0].x = 0.25;
        game.balls[0].y = 0.50;
        game.update(0.02, &mut outbox);
        assert_eq!(game.balls[0].state, BallState::HeldBy(0));

        // Throw at p2
        game.on_input(&"p1".into(), &json!({"dash": true}), &mut outbox);
        for _ in 0..8 {
            game.update(0.05, &mut outbox);
        }

        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert_eq!(scores["p1"], 50);
    }
}
