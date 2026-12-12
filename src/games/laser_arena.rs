//! Microgame: "Laser Arena" (2D Top-Down Laser Tag).
//! Real-time 2D arena with 4 cover pillars. Steer & aim with the phone thumbstick
//! and tap FIRE! to blast glowing energy bolts. Every hit scores +40 pts!

use crate::games::{ArenaEntity, Microgame, PlayerStatDelta, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const ROUND_SECS: f32 = 18.0;
const PLAYER_RADIUS: f32 = 0.036;
const BOLT_RADIUS: f32 = 0.015;
const BOLT_SPEED: f32 = 0.82;
const MOVE_SPEED: f32 = 0.31;
const FIRE_COOLDOWN: f32 = 0.50;
const SHIELD_SECS: f32 = 1.25;
const PILLAR_HALF: f32 = 0.055;

const PILLARS: [(f32, f32); 4] = [(0.28, 0.28), (0.72, 0.28), (0.28, 0.72), (0.72, 0.72)];

#[derive(Debug, Clone)]
struct Tank {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    fx: f32,
    fy: f32,
    fire_cd: f32,
    shield: f32,
    hits: u32,
}

#[derive(Debug, Clone)]
struct Bolt {
    owner: PlayerId,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
}

pub struct LaserArena {
    tanks: Vec<Tank>,
    bolts: Vec<Bolt>,
}

impl LaserArena {
    pub fn new() -> Self {
        Self {
            tanks: Vec::new(),
            bolts: Vec::new(),
        }
    }

    fn hits_pillar(x: f32, y: f32, r: f32) -> bool {
        PILLARS.iter().any(|&(px, py)| {
            (x - px).abs() < PILLAR_HALF + r && (y - py).abs() < PILLAR_HALF + r
        })
    }

    fn push_out_of_pillars(x: &mut f32, y: &mut f32, r: f32) {
        let limit = PILLAR_HALF + r;
        for &(px, py) in &PILLARS {
            let dx = *x - px;
            let dy = *y - py;
            if dx.abs() < limit && dy.abs() < limit {
                if dx.abs() > dy.abs() {
                    *x = px + dx.signum() * limit;
                } else {
                    *y = py + dy.signum() * limit;
                }
            }
        }
    }
}

impl Default for LaserArena {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for LaserArena {
    fn name(&self) -> &'static str {
        "LASER ARENA"
    }

    fn phone_mode(&self) -> &'static str {
        "pad"
    }

    fn duration_secs(&self) -> f32 {
        ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.tanks.clear();
        self.bolts.clear();

        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let angle = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = if n == 1 { 0.0 } else { 0.36 };
            let mut x = (0.5 + angle.cos() * r).clamp(0.08, 0.92);
            let mut y = (0.5 + angle.sin() * r).clamp(0.08, 0.92);
            Self::push_out_of_pillars(&mut x, &mut y, PLAYER_RADIUS);
            self.tanks.push(Tank {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x,
                y,
                ix: 0.0,
                iy: 0.0,
                fx: -angle.cos(),
                fy: -angle.sin(),
                fire_cd: 0.0,
                shield: 0.5,
                hits: 0,
            });
        }

        outbox.broadcast(ServerMsg::pad(
            "Aim with the stick & tap FIRE! Use pillars for cover!",
            "FIRE!",
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(t) = self.tanks.iter_mut().find(|t| t.id == *id) else {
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
            t.ix = ix;
            t.iy = iy;
            if len > 0.15 {
                t.fx = ix / len;
                t.fy = iy / len;
            }
        }
        if json.get("dash").and_then(|v| v.as_bool()) == Some(true) && t.fire_cd <= 0.0 {
            t.fire_cd = FIRE_COOLDOWN;
            let bx = t.x + t.fx * (PLAYER_RADIUS + BOLT_RADIUS + 0.008);
            let by = t.y + t.fy * (PLAYER_RADIUS + BOLT_RADIUS + 0.008);
            self.bolts.push(Bolt {
                owner: t.id.clone(),
                rgb: t.rgb,
                x: bx,
                y: by,
                vx: t.fx * BOLT_SPEED,
                vy: t.fy * BOLT_SPEED,
                life: 1.5,
            });
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(t) = self.tanks.iter_mut().find(|t| t.id == *id) {
            t.ix = 0.0;
            t.iy = 0.0;
        }
    }

    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        for t in &mut self.tanks {
            t.fire_cd = (t.fire_cd - dt).max(0.0);
            t.shield = (t.shield - dt).max(0.0);
            t.x = (t.x + t.ix * MOVE_SPEED * dt).clamp(0.05, 0.95);
            t.y = (t.y + t.iy * MOVE_SPEED * dt).clamp(0.05, 0.95);
            Self::push_out_of_pillars(&mut t.x, &mut t.y, PLAYER_RADIUS);
        }

        let hit_dist_sq = (PLAYER_RADIUS + BOLT_RADIUS).powi(2);
        let mut scorers: Vec<PlayerId> = Vec::new();

        for b in &mut self.bolts {
            b.life -= dt;
            b.x += b.vx * dt;
            b.y += b.vy * dt;

            if b.x < 0.02 || b.x > 0.98 || b.y < 0.02 || b.y > 0.98 || Self::hits_pillar(b.x, b.y, BOLT_RADIUS) {
                b.life = 0.0;
                continue;
            }

            for t in &mut self.tanks {
                if t.id == b.owner || t.shield > 0.0 {
                    continue;
                }
                let d2 = (t.x - b.x).powi(2) + (t.y - b.y).powi(2);
                if d2 <= hit_dist_sq {
                    t.shield = SHIELD_SECS;
                    b.life = 0.0;
                    scorers.push(b.owner.clone());
                    break;
                }
            }
        }

        self.bolts.retain(|b| b.life > 0.0);
        for owner in scorers {
            if let Some(t) = self.tanks.iter_mut().find(|t| t.id == owner) {
                t.hits += 1;
            }
        }

        false
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Cease fire! Check the scoreboard."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.tanks
            .iter()
            .map(|t| (t.id.clone(), (t.hits as i32) * 40))
            .collect()
    }

    fn stats_deltas(&self) -> Vec<PlayerStatDelta> {
        self.tanks
            .iter()
            .map(|t| PlayerStatDelta {
                id: t.id.clone(),
                laser_hits: t.hits,
                ..Default::default()
            })
            .collect()
    }

    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();

        // 4 solid cover pillars
        for &(px, py) in &PILLARS {
            entities.push(ArenaEntity {
                x: px,
                y: py,
                radius: PILLAR_HALF,
                rgb: (0.20, 0.24, 0.36),
                label: None,
                is_circle: false,
                border_rgb: Some((0.40, 0.48, 0.70)),
            });
        }

        // Laser bolts
        for b in &self.bolts {
            entities.push(ArenaEntity {
                x: b.x,
                y: b.y,
                radius: BOLT_RADIUS,
                rgb: b.rgb,
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }

        // Tanks + barrel aim dots
        for t in &self.tanks {
            let shielded = t.shield > 0.0;
            entities.push(ArenaEntity {
                x: t.x,
                y: t.y,
                radius: PLAYER_RADIUS,
                rgb: if shielded { (0.65, 0.68, 0.78) } else { t.rgb },
                label: Some(format!("{} ({})", t.name, t.hits)),
                is_circle: true,
                border_rgb: Some(if shielded {
                    (0.45, 0.95, 1.0)
                } else {
                    (1.0, 1.0, 1.0)
                }),
            });
            entities.push(ArenaEntity {
                x: t.x + t.fx * (PLAYER_RADIUS * 0.85),
                y: t.y + t.fy * (PLAYER_RADIUS * 0.85),
                radius: 0.012,
                rgb: (1.0, 1.0, 1.0),
                label: None,
                is_circle: true,
                border_rgb: None,
            });
        }

        TvView {
            headline: "LASER ARENA".to_string(),
            subtext: "Aim with the stick & FIRE! Each hit scores +40 pts!".to_string(),
            banner_rgb: (0.12, 0.34, 0.48),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.05, 0.07, 0.12),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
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
    fn laser_arena_bolt_hits_target_and_scores() {
        let mut game = LaserArena::new();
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
        game.tanks[0].x = 0.2;
        game.tanks[0].y = 0.5;
        game.tanks[0].fx = 1.0;
        game.tanks[0].fy = 0.0;
        game.tanks[1].x = 0.4;
        game.tanks[1].y = 0.5;
        game.tanks[1].shield = 0.0;

        game.on_input(&"p1".into(), &json!({"dash": true}), &mut outbox);
        for _ in 0..10 {
            game.update(0.05, &mut outbox);
        }

        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert_eq!(scores["p1"], 40);
        assert!(game.tanks[1].shield > 0.0);
    }
}
