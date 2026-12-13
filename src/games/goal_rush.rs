//! Microgame: "Goal Rush" (2D Geometric Arcade Soccer).
//! A glowing Goal Box slides across the top edge while players steer & KICK! a
//! bouncy soccer ball into the goal! Last player to touch the ball scores +80 pts!

use rand::RngExt;

use crate::games::{ArenaEntity, ArenaRect, Microgame, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const ROUND_SECS: f32 = 20.0;
const PLAYER_RADIUS: f32 = 0.038;
const BALL_RADIUS: f32 = 0.028;
const GOAL_W: f32 = 0.28;
const GOAL_H: f32 = 0.048;
const MOVE_ACCEL: f32 = 1.50;
const KICK_IMPULSE: f32 = 0.72;
const KICK_COOLDOWN: f32 = 0.9;

#[derive(Debug, Clone)]
struct Striker {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    ix: f32,
    iy: f32,
    fx: f32,
    fy: f32,
    kick_cd: f32,
    kick_active: f32,
    goals: u32,
}

pub struct GoalRush {
    strikers: Vec<Striker>,
    ball_x: f32,
    ball_y: f32,
    ball_vx: f32,
    ball_vy: f32,
    last_touch: Option<(PlayerId, (f32, f32, f32))>,
    goal_x: f32,
    goal_vx: f32,
    goal_flash: f32,
    last_scorer: Option<String>,
}

impl GoalRush {
    pub fn new() -> Self {
        Self {
            strikers: Vec::new(),
            ball_x: 0.5,
            ball_y: 0.5,
            ball_vx: 0.0,
            ball_vy: 0.0,
            last_touch: None,
            goal_x: 0.5,
            goal_vx: 0.24,
            goal_flash: 0.0,
            last_scorer: None,
        }
    }

    fn reset_ball(&mut self) {
        let mut rng = rand::rng();
        self.ball_x = rng.random_range(0.35..=0.65);
        self.ball_y = 0.55;
        self.ball_vx = rng.random_range(-0.18..=0.18);
        self.ball_vy = 0.12;
        self.last_touch = None;
    }
}

impl Default for GoalRush {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for GoalRush {
    fn name(&self) -> &'static str {
        "GOAL RUSH"
    }

    fn phone_mode(&self) -> &'static str {
        "pad"
    }

    fn duration_secs(&self) -> f32 {
        ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.strikers.clear();
        self.goal_x = 0.5;
        self.goal_vx = 0.24;
        self.goal_flash = 0.0;
        self.last_scorer = None;
        self.reset_ball();

        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let x = (i as f32 + 0.5) / (n as f32);
            self.strikers.push(Striker {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: x.clamp(0.12, 0.88),
                y: 0.78,
                vx: 0.0,
                vy: 0.0,
                ix: 0.0,
                iy: 0.0,
                fx: 0.0,
                fy: -1.0,
                kick_cd: 0.0,
                kick_active: 0.0,
                goals: 0,
            });
        }

        outbox.broadcast(ServerMsg::pad(
            "Blast the ball into the moving golden GOAL at the top!",
            "KICK!",
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(s) = self.strikers.iter_mut().find(|s| s.id == *id) else {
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
            s.ix = ix;
            s.iy = iy;
            if len > 0.15 {
                s.fx = ix / len;
                s.fy = iy / len;
            }
        }
        if json.get("dash").and_then(|v| v.as_bool()) == Some(true) && s.kick_cd <= 0.0 {
            s.vx += s.fx * KICK_IMPULSE;
            s.vy += s.fy * KICK_IMPULSE;
            s.kick_cd = KICK_COOLDOWN;
            s.kick_active = 0.24;
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(s) = self.strikers.iter_mut().find(|s| s.id == *id) {
            s.ix = 0.0;
            s.iy = 0.0;
        }
    }

    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        self.goal_flash = (self.goal_flash - dt).max(0.0);

        // Slide golden goal across top edge
        self.goal_x += self.goal_vx * dt;
        let min_gx = GOAL_W * 0.5 + 0.03;
        let max_gx = 1.0 - min_gx;
        if self.goal_x < min_gx {
            self.goal_x = min_gx;
            self.goal_vx = self.goal_vx.abs();
        } else if self.goal_x > max_gx {
            self.goal_x = max_gx;
            self.goal_vx = -self.goal_vx.abs();
        }

        // Move strikers
        let damping = (-4.5 * dt).exp();
        for s in &mut self.strikers {
            s.kick_cd = (s.kick_cd - dt).max(0.0);
            s.kick_active = (s.kick_active - dt).max(0.0);
            s.vx = (s.vx + s.ix * MOVE_ACCEL * dt) * damping;
            s.vy = (s.vy + s.iy * MOVE_ACCEL * dt) * damping;
            s.x = (s.x + s.vx * dt).clamp(0.05, 0.95);
            s.y = (s.y + s.vy * dt).clamp(0.10, 0.95);
        }

        // Move ball with gentle air drag
        let ball_drag = (-1.1 * dt).exp();
        self.ball_vx *= ball_drag;
        self.ball_vy *= ball_drag;
        self.ball_x += self.ball_vx * dt;
        self.ball_y += self.ball_vy * dt;

        // Striker-ball collisions
        let hit_dist = PLAYER_RADIUS + BALL_RADIUS;
        for s in &self.strikers {
            let dx = self.ball_x - s.x;
            let dy = self.ball_y - s.y;
            let d2 = dx * dx + dy * dy;
            if d2 < hit_dist * hit_dist && d2 > 1e-6 {
                let dist = d2.sqrt();
                let nx = dx / dist;
                let ny = dy / dist;
                self.ball_x = s.x + nx * (hit_dist + 0.002);
                self.ball_y = s.y + ny * (hit_dist + 0.002);
                let power = if s.kick_active > 0.0 { 0.95 } else { 0.52 };
                self.ball_vx = nx * power + s.vx * 0.4;
                self.ball_vy = ny * power + s.vy * 0.4;
                self.last_touch = Some((s.id.clone(), s.rgb));
            }
        }

        // Check goal scored!
        if self.ball_y <= GOAL_H + BALL_RADIUS
            && (self.ball_x - self.goal_x).abs() <= GOAL_W * 0.5
        {
            if let Some((scorer_id, _)) = self.last_touch.clone()
                && let Some(s) = self.strikers.iter_mut().find(|s| s.id == scorer_id)
            {
                s.goals += 1;
                self.last_scorer = Some(s.name.clone());
            }
            self.goal_flash = 0.8;
            self.goal_vx = (self.goal_vx.abs() + 0.04).min(0.42) * self.goal_vx.signum();
            self.reset_ball();
            return false;
        }

        // Wall bounces
        if self.ball_x < BALL_RADIUS + 0.01 {
            self.ball_x = BALL_RADIUS + 0.01;
            self.ball_vx = self.ball_vx.abs() * 0.85;
        } else if self.ball_x > 0.99 - BALL_RADIUS {
            self.ball_x = 0.99 - BALL_RADIUS;
            self.ball_vx = -self.ball_vx.abs() * 0.85;
        }
        if self.ball_y < BALL_RADIUS + 0.01 {
            self.ball_y = BALL_RADIUS + 0.01;
            self.ball_vy = self.ball_vy.abs() * 0.85;
        } else if self.ball_y > 0.99 - BALL_RADIUS {
            self.ball_y = 0.99 - BALL_RADIUS;
            self.ball_vy = -self.ball_vy.abs() * 0.85;
        }

        false
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Full time! Check the scoreboard."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.strikers
            .iter()
            .map(|s| {
                let mut pts = (s.goals as i32) * 80;
                if self.last_touch.as_ref().is_some_and(|(id, _)| *id == s.id) {
                    pts += 20;
                }
                (s.id.clone(), pts.min(240))
            })
            .collect()
    }

    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = vec![
            // Midfield stripe
            ArenaRect {
                x: 0.5,
                y: 0.5,
                w: 0.96,
                h: 0.010,
                rgb: (0.18, 0.42, 0.24),
                border_rgb: None,
                label: None,
            },
            // Moving golden Goal Box
            ArenaRect {
                x: self.goal_x,
                y: GOAL_H * 0.5 + 0.008,
                w: GOAL_W,
                h: GOAL_H,
                rgb: if self.goal_flash > 0.0 {
                    (0.98, 0.92, 0.35)
                } else {
                    (0.85, 0.65, 0.08)
                },
                border_rgb: Some((1.0, 1.0, 1.0)),
                label: Some("GOAL".to_string()),
            },
        ];

        let mut entities = Vec::new();
        let ball_rgb = self
            .last_touch
            .as_ref()
            .map(|(_, rgb)| *rgb)
            .unwrap_or((0.96, 0.96, 0.98));

        entities.push(ArenaEntity {
            x: self.ball_x,
            y: self.ball_y,
            radius: BALL_RADIUS,
            rgb: ball_rgb,
            label: None,
            is_circle: true,
            border_rgb: Some((1.0, 1.0, 1.0)),
        });

        for s in &self.strikers {
            entities.push(ArenaEntity {
                x: s.x,
                y: s.y,
                radius: PLAYER_RADIUS,
                rgb: s.rgb,
                label: Some(format!("{} ({})", s.name, s.goals)),
                is_circle: true,
                border_rgb: Some(if s.kick_active > 0.0 {
                    (0.98, 0.85, 0.20)
                } else {
                    (1.0, 1.0, 1.0)
                }),
            });
        }

        let subtext = if let Some(who) = &self.last_scorer
            && self.goal_flash > 0.0
        {
            format!("GOOOAL BY {who}! (+80 pts)")
        } else {
            "Blast the ball into the moving golden GOAL! (+80 pts each)".to_string()
        };

        TvView {
            headline: "GOAL RUSH!".to_string(),
            subtext,
            banner_rgb: if self.goal_flash > 0.0 {
                (0.75, 0.58, 0.08)
            } else {
                (0.10, 0.42, 0.22)
            },
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.07, 0.22, 0.12),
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
    use std::collections::HashMap;

    #[test]
    fn goal_rush_awards_points_to_last_touch_scorer() {
        let mut game = GoalRush::new();
        let mut outbox = Outbox::default();
        let players = vec![PlayerSnapshot {
            id: "p1".into(),
            name: "Alice".into(),
            color_rgb: (1.0, 0.0, 0.0),
            color_hex: "#ff0000",
            connected: true,
        }];

        game.on_enter(&players, &mut outbox);
        game.goal_x = 0.5;
        game.ball_x = 0.5;
        game.ball_y = 0.05;
        game.ball_vx = 0.0;
        game.ball_vy = -0.3;
        game.last_touch = Some(("p1".into(), (1.0, 0.0, 0.0)));

        game.update(0.05, &mut outbox);
        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert_eq!(scores["p1"], 80);
    }
}
