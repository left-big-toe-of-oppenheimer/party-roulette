//! Microgame: "King of the Hill" (2D Territory Brawl).
//! Real-time 2D arena using the phone thumbstick + SHOVE! button.
//! Stand inside the moving golden Crown Zone to rack up points (2x if solo!)
//! and shove rivals out of the circle!

use rand::RngExt;

use crate::games::{ArenaEntity, Microgame, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const ROUND_SECS: f32 = 18.0;
const ZONE_RADIUS: f32 = 0.155;
const ZONE_MOVE_SECS: f32 = 5.5;
const PLAYER_RADIUS: f32 = 0.040;
const MOVE_ACCEL: f32 = 1.45;
const SHOVE_IMPULSE: f32 = 0.72;
const SHOVE_COOLDOWN: f32 = 1.0;

#[derive(Debug, Clone)]
struct Contender {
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
    shove_cd: f32,
    shove_active: f32,
    crown_pts: f32,
}

pub struct KingHill {
    contenders: Vec<Contender>,
    zone_x: f32,
    zone_y: f32,
    zone_timer: f32,
}

impl KingHill {
    pub fn new() -> Self {
        Self {
            contenders: Vec::new(),
            zone_x: 0.5,
            zone_y: 0.5,
            zone_timer: ZONE_MOVE_SECS,
        }
    }

    fn relocate_zone(&mut self) {
        let mut rng = rand::rng();
        self.zone_x = rng.random_range(0.22..=0.78);
        self.zone_y = rng.random_range(0.22..=0.78);
        self.zone_timer = ZONE_MOVE_SECS;
    }
}

impl Default for KingHill {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for KingHill {
    fn name(&self) -> &'static str {
        "KING OF THE HILL"
    }

    fn phone_mode(&self) -> &'static str {
        "pad"
    }

    fn duration_secs(&self) -> f32 {
        ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.contenders.clear();
        self.zone_x = 0.5;
        self.zone_y = 0.5;
        self.zone_timer = ZONE_MOVE_SECS;

        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let angle = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = if n == 1 { 0.0 } else { 0.34 };
            self.contenders.push(Contender {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + angle.cos() * r,
                y: 0.5 + angle.sin() * r,
                vx: 0.0,
                vy: 0.0,
                ix: 0.0,
                iy: 0.0,
                fx: -angle.cos(),
                fy: -angle.sin(),
                shove_cd: 0.0,
                shove_active: 0.0,
                crown_pts: 0.0,
            });
        }

        outbox.broadcast(ServerMsg::pad(
            "Hold the golden Crown Zone & SHOVE rivals out!",
            "SHOVE!",
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(c) = self.contenders.iter_mut().find(|c| c.id == *id) else {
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
            c.ix = ix;
            c.iy = iy;
            if len > 0.15 {
                c.fx = ix / len;
                c.fy = iy / len;
            }
        }
        if json.get("dash").and_then(|v| v.as_bool()) == Some(true) && c.shove_cd <= 0.0 {
            c.vx += c.fx * SHOVE_IMPULSE;
            c.vy += c.fy * SHOVE_IMPULSE;
            c.shove_cd = SHOVE_COOLDOWN;
            c.shove_active = 0.24;
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(c) = self.contenders.iter_mut().find(|c| c.id == *id) {
            c.ix = 0.0;
            c.iy = 0.0;
        }
    }

    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        self.zone_timer -= dt;
        if self.zone_timer <= 0.0 {
            self.relocate_zone();
        }

        let damping = (-4.5 * dt).exp();
        for c in &mut self.contenders {
            c.shove_cd = (c.shove_cd - dt).max(0.0);
            c.shove_active = (c.shove_active - dt).max(0.0);
            c.vx = (c.vx + c.ix * MOVE_ACCEL * dt) * damping;
            c.vy = (c.vy + c.iy * MOVE_ACCEL * dt) * damping;
            c.x = (c.x + c.vx * dt).clamp(0.05, 0.95);
            c.y = (c.y + c.vy * dt).clamp(0.05, 0.95);
        }

        // Elastic shoving collisions
        let min_dist = PLAYER_RADIUS * 2.0;
        let len = self.contenders.len();
        for i in 0..len {
            for j in (i + 1)..len {
                let dx = self.contenders[j].x - self.contenders[i].x;
                let dy = self.contenders[j].y - self.contenders[i].y;
                let dist_sq = dx * dx + dy * dy;
                if dist_sq < min_dist * min_dist && dist_sq > 1e-6 {
                    let dist = dist_sq.sqrt();
                    let nx = dx / dist;
                    let ny = dy / dist;
                    let overlap = (min_dist - dist) * 0.5;
                    self.contenders[i].x -= nx * overlap;
                    self.contenders[i].y -= ny * overlap;
                    self.contenders[j].x += nx * overlap;
                    self.contenders[j].y += ny * overlap;

                    let i_boost = if self.contenders[i].shove_active > 0.0 { 1.9 } else { 1.0 };
                    let j_boost = if self.contenders[j].shove_active > 0.0 { 1.9 } else { 1.0 };
                    let push = 0.34;
                    self.contenders[i].vx -= nx * push * j_boost;
                    self.contenders[i].vy -= ny * push * j_boost;
                    self.contenders[j].vx += nx * push * i_boost;
                    self.contenders[j].vy += ny * push * i_boost;
                }
            }
        }

        // Award crown points to players inside the golden zone (2x if solo!)
        let zone_r_sq = ZONE_RADIUS * ZONE_RADIUS;
        let in_zone: Vec<usize> = self
            .contenders
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                (c.x - self.zone_x).powi(2) + (c.y - self.zone_y).powi(2) <= zone_r_sq
            })
            .map(|(i, _)| i)
            .collect();

        let rate = if in_zone.len() == 1 { 11.0 } else { 6.0 };
        for i in in_zone {
            self.contenders[i].crown_pts += rate * dt;
        }

        false
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Time's up! Check who wore the crown."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.contenders
            .iter()
            .map(|c| (c.id.clone(), c.crown_pts.round() as i32))
            .collect()
    }

    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();

        // Golden Crown Zone
        entities.push(ArenaEntity {
            x: self.zone_x,
            y: self.zone_y,
            radius: ZONE_RADIUS,
            rgb: (0.42, 0.34, 0.08),
            label: Some("HILL".to_string()),
            is_circle: true,
            border_rgb: Some((0.98, 0.84, 0.14)),
        });

        // Contenders
        for c in &self.contenders {
            let pts = c.crown_pts.round() as i32;
            entities.push(ArenaEntity {
                x: c.x,
                y: c.y,
                radius: PLAYER_RADIUS,
                rgb: c.rgb,
                label: Some(format!("{} ({pts})", c.name)),
                is_circle: true,
                border_rgb: Some(if c.shove_active > 0.0 {
                    (0.98, 0.85, 0.20)
                } else {
                    (1.0, 1.0, 1.0)
                }),
            });
        }

        TvView {
            headline: "KING OF THE HILL".to_string(),
            subtext: format!(
                "Stand in the gold circle (2x pts solo!) — moves in {:.1}s",
                self.zone_timer.max(0.0)
            ),
            banner_rgb: (0.46, 0.34, 0.08),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.07, 0.08, 0.13),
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
    use std::collections::HashMap;

    #[test]
    fn king_hill_scores_solo_faster_than_contested() {
        let mut game = KingHill::new();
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
        game.contenders[0].x = 0.5;
        game.contenders[0].y = 0.5;
        game.contenders[1].x = 0.9;
        game.contenders[1].y = 0.9;

        game.update(1.0, &mut outbox);
        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert_eq!(scores["p1"], 11);
        assert_eq!(scores["p2"], 0);
    }
}
