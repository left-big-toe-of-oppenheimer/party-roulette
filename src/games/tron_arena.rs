//! Microgame: "Snake Arena" (Neon Lightcycles).
//! Real-time 2D arena using the phone thumbstick + BOOST! button.
//! Every player leaves a glowing energy trail — cut off friends without crashing
//! into walls or trails! Last survivor wins!

use std::collections::VecDeque;

use crate::games::{ArenaEntity, Microgame, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const ROUND_SECS: f32 = 20.0;
const HEAD_RADIUS: f32 = 0.024;
const TRAIL_RADIUS: f32 = 0.015;
const TRAIL_SPACING: f32 = 0.024;
const MAX_TRAIL_LEN: usize = 120;
const SELF_IMMUNE_NODES: usize = 8;
const BASE_SPEED: f32 = 0.22;
const BOOST_MULT: f32 = 1.65;
const BOOST_DURATION: f32 = 0.45;
const BOOST_COOLDOWN: f32 = 1.6;
const FINISH_LINGER_SECS: f32 = 1.3;

#[derive(Debug, Clone)]
struct Cycle {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    fx: f32,
    fy: f32,
    boost_active: f32,
    boost_cd: f32,
    alive: bool,
    survived_secs: f32,
    dist_since_node: f32,
    trail: VecDeque<(f32, f32)>,
}

pub struct TronArena {
    cycles: Vec<Cycle>,
    finish_linger: Option<f32>,
    initial_players: usize,
}

impl TronArena {
    pub fn new() -> Self {
        Self {
            cycles: Vec::new(),
            finish_linger: None,
            initial_players: 0,
        }
    }

    fn alive_count(&self) -> usize {
        self.cycles.iter().filter(|c| c.alive).count()
    }
}

impl Default for TronArena {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for TronArena {
    fn name(&self) -> &'static str {
        "SNAKE ARENA"
    }

    fn phone_mode(&self) -> &'static str {
        "pad"
    }

    fn duration_secs(&self) -> f32 {
        ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.cycles.clear();
        self.finish_linger = None;
        self.initial_players = players.len();

        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let angle = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = if n == 1 { 0.0 } else { 0.30 };
            let x = 0.5 + angle.cos() * r;
            let y = 0.5 + angle.sin() * r;
            // Point roughly tangential so players don't immediately crash head-on
            let fx = -angle.sin();
            let fy = angle.cos();
            let mut trail = VecDeque::with_capacity(MAX_TRAIL_LEN);
            trail.push_back((x, y));

            self.cycles.push(Cycle {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x,
                y,
                fx: if n == 1 { 1.0 } else { fx },
                fy: if n == 1 { 0.0 } else { fy },
                boost_active: 0.0,
                boost_cd: 0.0,
                alive: true,
                survived_secs: 0.0,
                dist_since_node: 0.0,
                trail,
            });
        }

        outbox.broadcast(ServerMsg::pad(
            "Steer your neon trail — don't hit walls or trails!",
            "BOOST!",
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(c) = self.cycles.iter_mut().find(|c| c.id == *id && c.alive) else {
            return;
        };
        if let (Some(dx), Some(dy)) = (
            json.get("dx").and_then(|v| v.as_f64()),
            json.get("dy").and_then(|v| v.as_f64()),
        ) {
            let ix = dx as f32;
            let iy = dy as f32;
            let len = (ix * ix + iy * iy).sqrt();
            if len > 0.25 {
                let nx = ix / len;
                let ny = iy / len;
                // Prevent instant 180-degree reversal into own neck
                if nx * c.fx + ny * c.fy > -0.65 {
                    c.fx = nx;
                    c.fy = ny;
                }
            }
        }
        if json.get("dash").and_then(|v| v.as_bool()) == Some(true) && c.boost_cd <= 0.0 {
            c.boost_active = BOOST_DURATION;
            c.boost_cd = BOOST_COOLDOWN;
        }
    }

    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(linger) = &mut self.finish_linger {
            *linger -= dt;
            return *linger <= 0.0;
        }

        // Advance alive cycles and drop trail nodes
        for c in &mut self.cycles {
            if !c.alive {
                continue;
            }
            c.survived_secs += dt;
            c.boost_cd = (c.boost_cd - dt).max(0.0);
            c.boost_active = (c.boost_active - dt).max(0.0);

            let speed = if c.boost_active > 0.0 {
                BASE_SPEED * BOOST_MULT
            } else {
                BASE_SPEED
            };
            let step = speed * dt;
            c.x += c.fx * step;
            c.y += c.fy * step;
            c.dist_since_node += step;

            if c.dist_since_node >= TRAIL_SPACING {
                c.dist_since_node = 0.0;
                if c.trail.len() >= MAX_TRAIL_LEN {
                    c.trail.pop_front();
                }
                c.trail.push_back((c.x, c.y));
            }
        }

        // Check wall & trail collisions
        let hit_r_sq = (HEAD_RADIUS + TRAIL_RADIUS * 0.7).powi(2);
        let mut crashed: Vec<usize> = Vec::new();

        for i in 0..self.cycles.len() {
            if !self.cycles[i].alive {
                continue;
            }
            let cx = self.cycles[i].x;
            let cy = self.cycles[i].y;

            if !(0.03..=0.97).contains(&cx) || !(0.03..=0.97).contains(&cy) {
                crashed.push(i);
                continue;
            }

            'outer: for (j, other) in self.cycles.iter().enumerate() {
                let trail = &other.trail;
                let check_len = if i == j {
                    trail.len().saturating_sub(SELF_IMMUNE_NODES)
                } else {
                    trail.len()
                };
                for &(tx, ty) in trail.iter().take(check_len) {
                    if (cx - tx).powi(2) + (cy - ty).powi(2) <= hit_r_sq {
                        crashed.push(i);
                        break 'outer;
                    }
                }
            }
        }

        for i in crashed {
            if self.cycles[i].alive {
                self.cycles[i].alive = false;
                outbox.send_to(
                    self.cycles[i].id.clone(),
                    ServerMsg::wait("CRASHED!\nWatch the survivors on TV!"),
                );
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
        outbox.broadcast(ServerMsg::wait("Grid powered down! Check the TV."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.cycles
            .iter()
            .map(|c| {
                let mut pts = (c.survived_secs * 5.0).round() as i32;
                if c.alive {
                    pts += 100;
                }
                (c.id.clone(), pts)
            })
            .collect()
    }

    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();

        // Trails first
        for c in &self.cycles {
            let trail_rgb = if c.alive {
                (c.rgb.0 * 0.75, c.rgb.1 * 0.75, c.rgb.2 * 0.75)
            } else {
                (0.28, 0.28, 0.34)
            };
            for &(tx, ty) in &c.trail {
                entities.push(ArenaEntity {
                    x: tx,
                    y: ty,
                    radius: TRAIL_RADIUS,
                    rgb: trail_rgb,
                    label: None,
                    is_circle: true,
                    border_rgb: None,
                });
            }
        }

        // Alive heads on top
        for c in &self.cycles {
            if !c.alive {
                continue;
            }
            entities.push(ArenaEntity {
                x: c.x,
                y: c.y,
                radius: HEAD_RADIUS,
                rgb: c.rgb,
                label: Some(c.name.clone()),
                is_circle: true,
                border_rgb: Some(if c.boost_active > 0.0 {
                    (0.98, 0.85, 0.20)
                } else {
                    (1.0, 1.0, 1.0)
                }),
            });
        }

        let alive = self.alive_count();
        TvView {
            headline: "SNAKE ARENA".to_string(),
            subtext: format!("Don't hit walls or neon trails!  ({alive} alive)"),
            banner_rgb: (0.08, 0.32, 0.38),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.04, 0.05, 0.09),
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
    fn tron_arena_wall_crash_eliminates_player() {
        let mut game = TronArena::new();
        let mut outbox = Outbox::default();
        let players = vec![PlayerSnapshot {
            id: "p1".into(),
            name: "Alice".into(),
            color_rgb: (1.0, 0.0, 0.0),
            color_hex: "#ff0000",
            connected: true,
        }];

        game.on_enter(&players, &mut outbox);
        game.cycles[0].x = 0.92;
        game.cycles[0].fx = 1.0;
        game.cycles[0].fy = 0.0;

        for _ in 0..10 {
            game.update(0.05, &mut outbox);
        }
        assert!(!game.cycles[0].alive);

        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert!(scores["p1"] < 100);
    }
}
