//! Microgame: "Laser Sweep" (2D Geometric Sweeping Walls).
//! Full-span horizontal and vertical laser bars with safe gaps sweep across the arena.
//! Steer through the gaps — or tap PHASE! to turn ghostly cyan and pass right through a beam!

use rand::RngExt;

use crate::games::{ArenaEntity, ArenaRect, Microgame, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const ROUND_SECS: f32 = 18.0;
const PLAYER_RADIUS: f32 = 0.032;
const MOVE_SPEED: f32 = 0.36;
const BEAM_THICKNESS: f32 = 0.026;
const GAP_WIDTH: f32 = 0.22;
const PHASE_DURATION: f32 = 0.38;
const PHASE_COOLDOWN: f32 = 2.0;
const FINISH_LINGER_SECS: f32 = 1.2;

#[derive(Debug, Clone)]
struct Dodger {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    phase_active: f32,
    phase_cd: f32,
    alive: bool,
    survived_secs: f32,
}

#[derive(Debug, Clone)]
struct SweepWall {
    /// True = horizontal wall sweeping vertically; False = vertical wall sweeping horizontally.
    horizontal: bool,
    /// Position along the sweep axis (0.0..=1.0).
    pos: f32,
    vel: f32,
    /// Center of the safe doorway gap (0.18..=0.82).
    gap_center: f32,
}

pub struct LaserSweep {
    dodgers: Vec<Dodger>,
    walls: Vec<SweepWall>,
    elapsed: f32,
    spawn_timer: f32,
    finish_linger: Option<f32>,
    initial_players: usize,
}

impl LaserSweep {
    pub fn new() -> Self {
        Self {
            dodgers: Vec::new(),
            walls: Vec::new(),
            elapsed: 0.0,
            spawn_timer: 0.8,
            finish_linger: None,
            initial_players: 0,
        }
    }

    fn spawn_wall(&mut self) {
        let mut rng = rand::rng();
        let horizontal = rng.random_bool(0.5);
        let forward = rng.random_bool(0.5);
        let speed = 0.24 + (self.elapsed / ROUND_SECS) * 0.16;
        let (pos, vel) = if forward {
            (0.02, speed)
        } else {
            (0.98, -speed)
        };
        let gap_center = rng.random_range(0.18..=0.82);
        self.walls.push(SweepWall {
            horizontal,
            pos,
            vel,
            gap_center,
        });
    }

    fn alive_count(&self) -> usize {
        self.dodgers.iter().filter(|d| d.alive).count()
    }
}

impl Default for LaserSweep {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for LaserSweep {
    fn name(&self) -> &'static str {
        "LASER SWEEP"
    }

    fn phone_mode(&self) -> &'static str {
        "pad"
    }

    fn duration_secs(&self) -> f32 {
        ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.dodgers.clear();
        self.walls.clear();
        self.elapsed = 0.0;
        self.spawn_timer = 0.7;
        self.finish_linger = None;
        self.initial_players = players.len();

        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let angle = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = if n == 1 { 0.0 } else { 0.16 };
            self.dodgers.push(Dodger {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + angle.cos() * r,
                y: 0.5 + angle.sin() * r,
                ix: 0.0,
                iy: 0.0,
                phase_active: 0.0,
                phase_cd: 0.0,
                alive: true,
                survived_secs: 0.0,
            });
        }

        outbox.broadcast(ServerMsg::pad(
            "Slip through the gaps — or tap PHASE! to ghost through lasers!",
            "PHASE!",
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(d) = self.dodgers.iter_mut().find(|d| d.id == *id && d.alive) else {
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
            d.ix = ix;
            d.iy = iy;
        }
        if json.get("dash").and_then(|v| v.as_bool()) == Some(true) && d.phase_cd <= 0.0 {
            d.phase_active = PHASE_DURATION;
            d.phase_cd = PHASE_COOLDOWN;
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(d) = self.dodgers.iter_mut().find(|d| d.id == *id) {
            d.ix = 0.0;
            d.iy = 0.0;
        }
    }

    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(linger) = &mut self.finish_linger {
            *linger -= dt;
            return *linger <= 0.0;
        }

        self.elapsed += dt;
        self.spawn_timer -= dt;
        if self.spawn_timer <= 0.0 {
            self.spawn_wall();
            let progress = (self.elapsed / ROUND_SECS).clamp(0.0, 1.0);
            self.spawn_timer = 1.9 - progress * 0.75;
        }

        for d in &mut self.dodgers {
            if !d.alive {
                continue;
            }
            d.survived_secs += dt;
            d.phase_active = (d.phase_active - dt).max(0.0);
            d.phase_cd = (d.phase_cd - dt).max(0.0);
            d.x = (d.x + d.ix * MOVE_SPEED * dt).clamp(0.05, 0.95);
            d.y = (d.y + d.iy * MOVE_SPEED * dt).clamp(0.05, 0.95);
        }

        let half_beam = BEAM_THICKNESS * 0.5 + PLAYER_RADIUS * 0.75;
        let half_gap = GAP_WIDTH * 0.5 - PLAYER_RADIUS * 0.4;

        for w in &mut self.walls {
            w.pos += w.vel * dt;
            for d in &mut self.dodgers {
                if !d.alive || d.phase_active > 0.0 {
                    continue;
                }
                let (axis_coord, perp_coord) = if w.horizontal {
                    (d.y, d.x)
                } else {
                    (d.x, d.y)
                };
                if (axis_coord - w.pos).abs() < half_beam
                    && (perp_coord - w.gap_center).abs() > half_gap
                {
                    d.alive = false;
                    outbox.send_to(
                        d.id.clone(),
                        ServerMsg::wait("ZAPPED BY LASER!\nWatch the survivors on TV!"),
                    );
                }
            }
        }

        self.walls.retain(|w| w.pos >= -0.05 && w.pos <= 1.05);

        if self.initial_players > 0 && self.alive_count() == 0 {
            self.finish_linger = Some(FINISH_LINGER_SECS);
        }
        false
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Lasers offline! Check the TV."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.dodgers
            .iter()
            .map(|d| {
                let mut pts = (d.survived_secs * 5.0).round() as i32;
                if d.alive {
                    pts += 100;
                }
                (d.id.clone(), pts)
            })
            .collect()
    }

    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut rects = Vec::new();
        for w in &self.walls {
            let g_start = (w.gap_center - GAP_WIDTH * 0.5).max(0.0);
            let g_end = (w.gap_center + GAP_WIDTH * 0.5).min(1.0);
            let beam_rgb = (0.95, 0.16, 0.28);
            let border = Some((1.0, 0.72, 0.78));

            if w.horizontal {
                if g_start > 0.01 {
                    rects.push(ArenaRect {
                        x: g_start * 0.5,
                        y: w.pos,
                        w: g_start,
                        h: BEAM_THICKNESS,
                        rgb: beam_rgb,
                        border_rgb: border,
                        label: None,
                    });
                }
                if g_end < 0.99 {
                    let seg = 1.0 - g_end;
                    rects.push(ArenaRect {
                        x: g_end + seg * 0.5,
                        y: w.pos,
                        w: seg,
                        h: BEAM_THICKNESS,
                        rgb: beam_rgb,
                        border_rgb: border,
                        label: None,
                    });
                }
            } else {
                if g_start > 0.01 {
                    rects.push(ArenaRect {
                        x: w.pos,
                        y: g_start * 0.5,
                        w: BEAM_THICKNESS,
                        h: g_start,
                        rgb: beam_rgb,
                        border_rgb: border,
                        label: None,
                    });
                }
                if g_end < 0.99 {
                    let seg = 1.0 - g_end;
                    rects.push(ArenaRect {
                        x: w.pos,
                        y: g_end + seg * 0.5,
                        w: BEAM_THICKNESS,
                        h: seg,
                        rgb: beam_rgb,
                        border_rgb: border,
                        label: None,
                    });
                }
            }
        }

        let mut entities = Vec::new();
        for d in &self.dodgers {
            if !d.alive {
                continue;
            }
            let phasing = d.phase_active > 0.0;
            entities.push(ArenaEntity {
                x: d.x,
                y: d.y,
                radius: PLAYER_RADIUS,
                rgb: if phasing { (0.30, 0.92, 1.0) } else { d.rgb },
                label: Some(d.name.clone()),
                is_circle: true,
                border_rgb: Some(if phasing {
                    (1.0, 1.0, 1.0)
                } else {
                    (0.90, 0.90, 0.96)
                }),
            });
        }

        let alive = self.alive_count();
        TvView {
            headline: "LASER SWEEP".to_string(),
            subtext: format!("Dodge the sweeping walls or PHASE! through them  ({alive} alive)"),
            banner_rgb: (0.48, 0.10, 0.22),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.05, 0.05, 0.10),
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

    #[test]
    fn laser_sweep_phase_saves_player_otherwise_zaps() {
        let mut game = LaserSweep::new();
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
        game.dodgers[0].x = 0.2;
        game.dodgers[0].y = 0.5;
        game.dodgers[1].x = 0.2;
        game.dodgers[1].y = 0.5;

        // p1 phases, p2 does not
        game.on_input(&"p1".into(), &json!({"dash": true}), &mut outbox);
        game.walls.push(SweepWall {
            horizontal: true,
            pos: 0.49,
            vel: 0.2,
            gap_center: 0.85,
        });
        game.update(0.05, &mut outbox);

        assert!(game.dodgers[0].alive);
        assert!(!game.dodgers[1].alive);
    }
}
