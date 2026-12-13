//! Microgame: "Brick Brawl" (Multiplayer Breakout / Pong).
//! 2D geometric brick wall across the top, 3 ricocheting energy balls, and wide
//! player-controlled rectangular paddles below! Deflect a ball to claim its color
//! — every brick it smashes scores points for you!

use rand::RngExt;

use crate::games::{ArenaEntity, ArenaRect, Microgame, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const ROUND_SECS: f32 = 20.0;
const PADDLE_W: f32 = 0.16;
const PADDLE_H: f32 = 0.032;
const BALL_RADIUS: f32 = 0.020;
const BALL_SPEED: f32 = 0.56;
const PADDLE_SPEED: f32 = 0.55;
const BRICK_ROWS: usize = 3;
const BRICK_COLS: usize = 6;

#[derive(Debug, Clone)]
struct Paddle {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    boost: f32,
    boost_cd: f32,
    pts: i32,
}

#[derive(Debug, Clone)]
struct Brick {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    rgb: (f32, f32, f32),
    pts: i32,
    alive: bool,
}

#[derive(Debug, Clone)]
struct Ball {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    owner: Option<PlayerId>,
    rgb: (f32, f32, f32),
}

pub struct BrickBrawl {
    paddles: Vec<Paddle>,
    bricks: Vec<Brick>,
    balls: Vec<Ball>,
}

impl BrickBrawl {
    pub fn new() -> Self {
        Self {
            paddles: Vec::new(),
            bricks: Vec::new(),
            balls: Vec::new(),
        }
    }

    fn spawn_bricks(&mut self) {
        self.bricks.clear();
        let margin_x = 0.06;
        let gap = 0.014;
        let total_w = 1.0 - margin_x * 2.0;
        let bw = (total_w - gap * (BRICK_COLS as f32 - 1.0)) / (BRICK_COLS as f32);
        let bh = 0.055;
        let row_styles = [
            ((0.96, 0.78, 0.12), 50), // Gold top row
            ((0.92, 0.34, 0.28), 25), // Coral middle row
            ((0.24, 0.68, 0.90), 20), // Cyan bottom row
        ];

        for (r, &(rgb, pts)) in row_styles.iter().enumerate().take(BRICK_ROWS) {
            let y = 0.09 + (r as f32) * (bh + gap);
            for c in 0..BRICK_COLS {
                let x = margin_x + bw * 0.5 + (c as f32) * (bw + gap);
                self.bricks.push(Brick {
                    x,
                    y,
                    w: bw,
                    h: bh,
                    rgb,
                    pts,
                    alive: true,
                });
            }
        }
    }

    fn spawn_balls(&mut self) {
        self.balls.clear();
        let mut rng = rand::rng();
        for i in 0..3 {
            let angle: f32 = rng.random_range(0.45..=1.15) * if i % 2 == 0 { 1.0 } else { -1.0 };
            self.balls.push(Ball {
                x: 0.28 + (i as f32) * 0.22,
                y: 0.44,
                vx: angle.sin() * BALL_SPEED,
                vy: angle.cos().abs() * BALL_SPEED,
                owner: None,
                rgb: (0.95, 0.95, 0.98),
            });
        }
    }
}

impl Default for BrickBrawl {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for BrickBrawl {
    fn name(&self) -> &'static str {
        "BRICK BRAWL"
    }

    fn phone_mode(&self) -> &'static str {
        "pad"
    }

    fn duration_secs(&self) -> f32 {
        ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.paddles.clear();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let x = (i as f32 + 0.5) / (n as f32);
            let y = 0.72 + ((i % 2) as f32) * 0.12;
            self.paddles.push(Paddle {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: x.clamp(0.12, 0.88),
                y,
                ix: 0.0,
                iy: 0.0,
                boost: 0.0,
                boost_cd: 0.0,
                pts: 0,
            });
        }

        self.spawn_bricks();
        self.spawn_balls();

        outbox.broadcast(ServerMsg::pad(
            "Slide your paddle to deflect balls into the bricks!",
            "BOOST!",
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(p) = self.paddles.iter_mut().find(|p| p.id == *id) else {
            return;
        };
        if let (Some(dx), Some(dy)) = (
            json.get("dx").and_then(|v| v.as_f64()),
            json.get("dy").and_then(|v| v.as_f64()),
        ) {
            p.ix = (dx as f32).clamp(-1.0, 1.0);
            p.iy = (dy as f32).clamp(-1.0, 1.0);
        }
        if json.get("dash").and_then(|v| v.as_bool()) == Some(true) && p.boost_cd <= 0.0 {
            p.boost = 0.35;
            p.boost_cd = 1.1;
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(p) = self.paddles.iter_mut().find(|p| p.id == *id) {
            p.ix = 0.0;
            p.iy = 0.0;
        }
    }

    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        for p in &mut self.paddles {
            p.boost = (p.boost - dt).max(0.0);
            p.boost_cd = (p.boost_cd - dt).max(0.0);
            let mult = if p.boost > 0.0 { 1.7 } else { 1.0 };
            p.x = (p.x + p.ix * PADDLE_SPEED * mult * dt).clamp(PADDLE_W * 0.5 + 0.02, 0.98 - PADDLE_W * 0.5);
            p.y = (p.y + p.iy * (PADDLE_SPEED * 0.65) * mult * dt).clamp(0.56, 0.93);
        }

        let mut score_gains: Vec<(PlayerId, i32)> = Vec::new();

        for ball in &mut self.balls {
            ball.x += ball.vx * dt;
            ball.y += ball.vy * dt;

            // Wall bounces
            if ball.x < BALL_RADIUS + 0.01 {
                ball.x = BALL_RADIUS + 0.01;
                ball.vx = ball.vx.abs();
            } else if ball.x > 0.99 - BALL_RADIUS {
                ball.x = 0.99 - BALL_RADIUS;
                ball.vx = -ball.vx.abs();
            }
            if ball.y < BALL_RADIUS + 0.01 {
                ball.y = BALL_RADIUS + 0.01;
                ball.vy = ball.vy.abs();
            } else if ball.y > 0.99 - BALL_RADIUS {
                ball.y = 0.99 - BALL_RADIUS;
                ball.vy = -ball.vy.abs();
            }

            // Paddle bounces (claims ball ownership!)
            for p in &self.paddles {
                let half_w = PADDLE_W * 0.5 + BALL_RADIUS;
                let half_h = PADDLE_H * 0.5 + BALL_RADIUS;
                if (ball.x - p.x).abs() <= half_w && (ball.y - p.y).abs() <= half_h {
                    let hit_off = ((ball.x - p.x) / (PADDLE_W * 0.5)).clamp(-1.0, 1.0);
                    let angle = hit_off * 1.05;
                    ball.vx = angle.sin() * BALL_SPEED;
                    ball.vy = -angle.cos().abs().max(0.35) * BALL_SPEED;
                    ball.y = p.y - half_h - 0.002;
                    ball.owner = Some(p.id.clone());
                    ball.rgb = p.rgb;
                    break;
                }
            }

            // Brick collisions
            for brick in &mut self.bricks {
                if !brick.alive {
                    continue;
                }
                let half_w = brick.w * 0.5 + BALL_RADIUS;
                let half_h = brick.h * 0.5 + BALL_RADIUS;
                let dx = ball.x - brick.x;
                let dy = ball.y - brick.y;
                if dx.abs() <= half_w && dy.abs() <= half_h {
                    brick.alive = false;
                    if (dx / half_w).abs() > (dy / half_h).abs() {
                        ball.vx = -ball.vx;
                    } else {
                        ball.vy = -ball.vy;
                    }
                    if let Some(owner) = &ball.owner {
                        score_gains.push((owner.clone(), brick.pts));
                    }
                    break;
                }
            }
        }

        for (id, pts) in score_gains {
            if let Some(p) = self.paddles.iter_mut().find(|p| p.id == id) {
                p.pts += pts;
            }
        }

        if self.bricks.iter().all(|b| !b.alive) {
            self.spawn_bricks();
        }

        false
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Round over! Check the scoreboard."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.paddles
            .iter()
            .map(|p| (p.id.clone(), p.pts.min(240)))
            .collect()
    }

    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut rects = Vec::new();

        for b in &self.bricks {
            if !b.alive {
                continue;
            }
            rects.push(ArenaRect {
                x: b.x,
                y: b.y,
                w: b.w,
                h: b.h,
                rgb: b.rgb,
                border_rgb: Some((1.0, 1.0, 1.0)),
                label: None,
            });
        }

        for p in &self.paddles {
            rects.push(ArenaRect {
                x: p.x,
                y: p.y,
                w: PADDLE_W,
                h: PADDLE_H,
                rgb: p.rgb,
                border_rgb: Some(if p.boost > 0.0 {
                    (0.98, 0.85, 0.20)
                } else {
                    (1.0, 1.0, 1.0)
                }),
                label: Some(format!("{} ({})", p.name, p.pts)),
            });
        }

        let entities = self
            .balls
            .iter()
            .map(|ball| ArenaEntity {
                x: ball.x,
                y: ball.y,
                radius: BALL_RADIUS,
                rgb: ball.rgb,
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            })
            .collect();

        TvView {
            headline: "BRICK BRAWL!".to_string(),
            subtext: "Bounce balls off your paddle to smash bricks (Gold = +50)!".to_string(),
            banner_rgb: (0.14, 0.24, 0.46),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.05, 0.06, 0.11),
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
    fn brick_brawl_paddle_claims_ball_and_smashes_brick() {
        let mut game = BrickBrawl::new();
        let mut outbox = Outbox::default();
        let players = vec![PlayerSnapshot {
            id: "p1".into(),
            name: "Alice".into(),
            color_rgb: (1.0, 0.0, 0.0),
            color_hex: "#ff0000",
            connected: true,
        }];

        game.on_enter(&players, &mut outbox);
        // Place ball owned by p1 directly hitting first brick
        let bx = game.bricks[0].x;
        let by = game.bricks[0].y;
        game.balls[0].x = bx;
        game.balls[0].y = by;
        game.balls[0].owner = Some("p1".into());

        game.update(0.01, &mut outbox);
        assert!(!game.bricks[0].alive);

        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert_eq!(scores["p1"], 50); // gold top-row brick
    }
}
