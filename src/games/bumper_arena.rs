//! Microgame: "Bumper Arena" (Sumo / Bumper Cars).
//! Real-time 2D arena on the TV controlled by the phone's virtual joystick + DASH button.
//! Ram friends off the shrinking neon ring to score KOs; last one standing wins!

use crate::games::{ArenaEntity, ArenaVisualCue, Microgame, PlayerStatDelta, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const ROUND_SECS: f32 = 18.0;
const START_RING_RADIUS: f32 = 0.46;
const END_RING_RADIUS: f32 = 0.14;
const PLAYER_RADIUS: f32 = 0.044;
const MOVE_ACCEL: f32 = 1.45;
const DASH_IMPULSE: f32 = 0.72;
const DASH_COOLDOWN: f32 = 1.1;
const DASH_ACTIVE_SECS: f32 = 0.24;
const FINISH_LINGER_SECS: f32 = 1.3;

#[derive(Debug, Clone)]
struct Bumper {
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
    dash_cd: f32,
    dash_active: f32,
    alive: bool,
    survived_secs: f32,
    last_hit_by: Option<(PlayerId, f32)>,
    kos: u32,
}

pub struct BumperArena {
    bumpers: Vec<Bumper>,
    elapsed: f32,
    ring_radius: f32,
    finish_linger: Option<f32>,
    initial_players: usize,
}

impl BumperArena {
    pub fn new() -> Self {
        Self {
            bumpers: Vec::new(),
            elapsed: 0.0,
            ring_radius: START_RING_RADIUS,
            finish_linger: None,
            initial_players: 0,
        }
    }

    fn alive_count(&self) -> usize {
        self.bumpers.iter().filter(|b| b.alive).count()
    }
}

impl Default for BumperArena {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for BumperArena {
    fn arena_visual_cue(&self) -> ArenaVisualCue {
        ArenaVisualCue::ShrinkingRing {
            radius: self.ring_radius,
        }
    }

    fn name(&self) -> &'static str {
        "BUMPER ARENA"
    }

    fn phone_mode(&self) -> &'static str {
        "pad"
    }

    fn duration_secs(&self) -> f32 {
        ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.bumpers.clear();
        self.elapsed = 0.0;
        self.ring_radius = START_RING_RADIUS;
        self.finish_linger = None;
        self.initial_players = players.len();

        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let angle = (i as f32 / n as f32) * std::f32::consts::TAU;
            let spawn_r = if n == 1 { 0.0 } else { 0.24 };
            let x = 0.5 + angle.cos() * spawn_r;
            let y = 0.5 + angle.sin() * spawn_r;
            self.bumpers.push(Bumper {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x,
                y,
                vx: 0.0,
                vy: 0.0,
                ix: 0.0,
                iy: 0.0,
                fx: -angle.cos(),
                fy: -angle.sin(),
                dash_cd: 0.0,
                dash_active: 0.0,
                alive: true,
                survived_secs: 0.0,
                last_hit_by: None,
                kos: 0,
            });
        }

        outbox.broadcast(ServerMsg::pad(
            "Steer & DASH to knock friends off the ring!",
            "DASH!",
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(b) = self.bumpers.iter_mut().find(|b| b.id == *id && b.alive) else {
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
            b.ix = ix;
            b.iy = iy;
            if len > 0.15 {
                b.fx = ix / len;
                b.fy = iy / len;
            }
        }
        if json.get("dash").and_then(|v| v.as_bool()) == Some(true) && b.dash_cd <= 0.0 {
            b.vx += b.fx * DASH_IMPULSE;
            b.vy += b.fy * DASH_IMPULSE;
            b.dash_cd = DASH_COOLDOWN;
            b.dash_active = DASH_ACTIVE_SECS;
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(b) = self.bumpers.iter_mut().find(|b| b.id == *id) {
            b.ix = 0.0;
            b.iy = 0.0;
        }
    }

    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(linger) = &mut self.finish_linger {
            *linger -= dt;
            return *linger <= 0.0;
        }

        self.elapsed += dt;
        let t = (self.elapsed / ROUND_SECS).clamp(0.0, 1.0);
        self.ring_radius = START_RING_RADIUS + (END_RING_RADIUS - START_RING_RADIUS) * t;

        let damping = (-4.2 * dt).exp();
        for b in &mut self.bumpers {
            if !b.alive {
                continue;
            }
            b.survived_secs += dt;
            b.dash_cd = (b.dash_cd - dt).max(0.0);
            b.dash_active = (b.dash_active - dt).max(0.0);
            if let Some((_, age)) = &mut b.last_hit_by {
                *age += dt;
            }

            b.vx = (b.vx + b.ix * MOVE_ACCEL * dt) * damping;
            b.vy = (b.vy + b.iy * MOVE_ACCEL * dt) * damping;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
        }

        // Elastic bumper collisions
        let min_dist = PLAYER_RADIUS * 2.0;
        let len = self.bumpers.len();
        for i in 0..len {
            for j in (i + 1)..len {
                if !self.bumpers[i].alive || !self.bumpers[j].alive {
                    continue;
                }
                let dx = self.bumpers[j].x - self.bumpers[i].x;
                let dy = self.bumpers[j].y - self.bumpers[i].y;
                let dist_sq = dx * dx + dy * dy;
                if dist_sq < min_dist * min_dist && dist_sq > 1e-6 {
                    let dist = dist_sq.sqrt();
                    let nx = dx / dist;
                    let ny = dy / dist;
                    let overlap = (min_dist - dist) * 0.5;

                    self.bumpers[i].x -= nx * overlap;
                    self.bumpers[i].y -= ny * overlap;
                    self.bumpers[j].x += nx * overlap;
                    self.bumpers[j].y += ny * overlap;

                    let i_boost = if self.bumpers[i].dash_active > 0.0 { 1.85 } else { 1.0 };
                    let j_boost = if self.bumpers[j].dash_active > 0.0 { 1.85 } else { 1.0 };

                    let rvx = self.bumpers[j].vx - self.bumpers[i].vx;
                    let rvy = self.bumpers[j].vy - self.bumpers[i].vy;
                    let rel_normal = rvx * nx + rvy * ny;
                    let push = (-rel_normal).max(0.28);

                    self.bumpers[i].vx -= nx * push * 0.85 * j_boost;
                    self.bumpers[i].vy -= ny * push * 0.85 * j_boost;
                    self.bumpers[j].vx += nx * push * 0.85 * i_boost;
                    self.bumpers[j].vy += ny * push * 0.85 * i_boost;

                    let id_i = self.bumpers[i].id.clone();
                    let id_j = self.bumpers[j].id.clone();
                    self.bumpers[i].last_hit_by = Some((id_j, 0.0));
                    self.bumpers[j].last_hit_by = Some((id_i, 0.0));
                }
            }
        }

        // Check ring-outs
        let mut ko_credits: Vec<PlayerId> = Vec::new();
        for b in &mut self.bumpers {
            if !b.alive {
                continue;
            }
            let dist = ((b.x - 0.5).powi(2) + (b.y - 0.5).powi(2)).sqrt();
            if dist > self.ring_radius {
                b.alive = false;
                if let Some((attacker, age)) = &b.last_hit_by
                    && *age <= 2.8
                {
                    ko_credits.push(attacker.clone());
                }
                outbox.send_to(
                    b.id.clone(),
                    ServerMsg::wait("RING OUT!\nWatch the rest on the TV!"),
                );
            }
        }

        for attacker in ko_credits {
            if let Some(b) = self.bumpers.iter_mut().find(|b| b.id == attacker) {
                b.kos += 1;
            }
        }

        let alive = self.alive_count();
        if (self.initial_players > 0 && alive == 0)
            || (self.initial_players >= 2 && alive == 1)
        {
            self.finish_linger = Some(FINISH_LINGER_SECS);
        }

        false
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Match over! Check the TV."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.bumpers
            .iter()
            .map(|b| {
                let mut pts = (b.survived_secs * 4.0).round() as i32 + (b.kos as i32) * 45;
                if b.alive {
                    pts += 100;
                }
                (b.id.clone(), pts.min(240))
            })
            .collect()
    }

    fn stats_deltas(&self) -> Vec<PlayerStatDelta> {
        self.bumpers
            .iter()
            .map(|b| PlayerStatDelta {
                id: b.id.clone(),
                kos: b.kos,
                ..Default::default()
            })
            .collect()
    }

    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();

        for b in &self.bumpers {
            if !b.alive {
                continue;
            }
            let border = if b.dash_active > 0.0 {
                Some((0.98, 0.85, 0.20))
            } else {
                Some((1.0, 1.0, 1.0))
            };
            entities.push(ArenaEntity {
                x: b.x,
                y: b.y,
                radius: PLAYER_RADIUS,
                rgb: b.rgb,
                label: Some(b.name.clone()),
                is_circle: true,
                border_rgb: border,
            });
            // Small white facing dot on the front of the bumper
            entities.push(ArenaEntity {
                x: b.x + b.fx * (PLAYER_RADIUS * 0.58),
                y: b.y + b.fy * (PLAYER_RADIUS * 0.58),
                radius: 0.011,
                rgb: (1.0, 1.0, 1.0),
                label: None,
                is_circle: true,
                border_rgb: None,
            });
        }

        let alive = self.alive_count();
        TvView {
            headline: "BUMPER ARENA".to_string(),
            subtext: format!(
                "Stay inside the shrinking ring!  ({alive} remaining — DASH to ram!)"
            ),
            banner_rgb: (0.14, 0.26, 0.48),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.05, 0.06, 0.11),
                ring_radius: Some(self.ring_radius),
                ring_rgb: (0.16, 0.20, 0.34),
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
    fn bumper_arena_dash_and_ring_out_scores() {
        let mut game = BumperArena::new();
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
        // Move p1 straight right off the edge
        game.on_input(&"p1".into(), &json!({"dx": 1.0, "dy": 0.0}), &mut outbox);
        game.on_input(&"p1".into(), &json!({"dash": true}), &mut outbox);
        for _ in 0..40 {
            game.update(0.05, &mut outbox);
        }

        assert!(!game.bumpers[0].alive);
        assert!(game.bumpers[1].alive);

        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert!(scores["p2"] > scores["p1"]);
    }
}
