//! Microgame: "Gravity Well" (2D Black Hole Survival).
//! A growing black hole at the center pulls everyone inward!
//! Fire your thrusters & hit THRUST! to stay out of the event horizon, grab
//! drifting energy orbs (+20), and bump rivals toward the singularity!

use rand::RngExt;

use crate::games::{ArenaEntity, Microgame, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const ROUND_SECS: f32 = 18.0;
const PLAYER_RADIUS: f32 = 0.036;
const ORB_RADIUS: f32 = 0.020;
const START_HOLE_RADIUS: f32 = 0.09;
const END_HOLE_RADIUS: f32 = 0.16;
const THRUST_ACCEL: f32 = 1.35;
const BURST_IMPULSE: f32 = 0.65;
const BURST_COOLDOWN: f32 = 1.05;
const FINISH_LINGER_SECS: f32 = 1.3;

#[derive(Debug, Clone)]
struct Ship {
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
    burst_cd: f32,
    burst_active: f32,
    alive: bool,
    orbs: u32,
    survived_secs: f32,
}

#[derive(Debug, Clone)]
struct Orb {
    x: f32,
    y: f32,
}

pub struct BlackHole {
    ships: Vec<Ship>,
    orbs: Vec<Orb>,
    elapsed: f32,
    hole_radius: f32,
    finish_linger: Option<f32>,
    initial_players: usize,
}

impl BlackHole {
    pub fn new() -> Self {
        Self {
            ships: Vec::new(),
            orbs: Vec::new(),
            elapsed: 0.0,
            hole_radius: START_HOLE_RADIUS,
            finish_linger: None,
            initial_players: 0,
        }
    }

    fn random_orb() -> Orb {
        let mut rng = rand::rng();
        let angle = rng.random_range(0.0..std::f32::consts::TAU);
        let r = rng.random_range(0.24..=0.43);
        Orb {
            x: 0.5 + angle.cos() * r,
            y: 0.5 + angle.sin() * r,
        }
    }

    fn alive_count(&self) -> usize {
        self.ships.iter().filter(|s| s.alive).count()
    }
}

impl Default for BlackHole {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for BlackHole {
    fn name(&self) -> &'static str {
        "GRAVITY WELL"
    }

    fn phone_mode(&self) -> &'static str {
        "pad"
    }

    fn duration_secs(&self) -> f32 {
        ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.ships.clear();
        self.orbs.clear();
        self.elapsed = 0.0;
        self.hole_radius = START_HOLE_RADIUS;
        self.finish_linger = None;
        self.initial_players = players.len();

        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let angle = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = 0.36;
            self.ships.push(Ship {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + angle.cos() * r,
                y: 0.5 + angle.sin() * r,
                vx: -angle.sin() * 0.14,
                vy: angle.cos() * 0.14,
                ix: 0.0,
                iy: 0.0,
                fx: angle.cos(),
                fy: angle.sin(),
                burst_cd: 0.0,
                burst_active: 0.0,
                alive: true,
                orbs: 0,
                survived_secs: 0.0,
            });
        }

        for _ in 0..3 {
            self.orbs.push(Self::random_orb());
        }

        outbox.broadcast(ServerMsg::pad(
            "Fight the black hole pull! Hit THRUST! to escape!",
            "THRUST!",
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(s) = self.ships.iter_mut().find(|s| s.id == *id && s.alive) else {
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
        if json.get("dash").and_then(|v| v.as_bool()) == Some(true) && s.burst_cd <= 0.0 {
            // If stick isn't pushed, thrust directly away from the black hole
            let (bx, by) = if (s.ix * s.ix + s.iy * s.iy) > 0.04 {
                (s.fx, s.fy)
            } else {
                let dx = s.x - 0.5;
                let dy = s.y - 0.5;
                let len = (dx * dx + dy * dy).sqrt().max(0.01);
                (dx / len, dy / len)
            };
            s.vx += bx * BURST_IMPULSE;
            s.vy += by * BURST_IMPULSE;
            s.burst_cd = BURST_COOLDOWN;
            s.burst_active = 0.24;
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(s) = self.ships.iter_mut().find(|s| s.id == *id) {
            s.ix = 0.0;
            s.iy = 0.0;
        }
    }

    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(linger) = &mut self.finish_linger {
            *linger -= dt;
            return *linger <= 0.0;
        }

        self.elapsed += dt;
        let t = (self.elapsed / ROUND_SECS).clamp(0.0, 1.0);
        self.hole_radius = START_HOLE_RADIUS + (END_HOLE_RADIUS - START_HOLE_RADIUS) * t;
        let grav_strength = 0.34 + t * 0.42;

        let damping = (-3.0 * dt).exp();
        for s in &mut self.ships {
            if !s.alive {
                continue;
            }
            s.survived_secs += dt;
            s.burst_cd = (s.burst_cd - dt).max(0.0);
            s.burst_active = (s.burst_active - dt).max(0.0);

            let dx = 0.5 - s.x;
            let dy = 0.5 - s.y;
            let dist = (dx * dx + dy * dy).sqrt().max(0.05);
            let gx = (dx / dist) * (grav_strength / dist.max(0.18));
            let gy = (dy / dist) * (grav_strength / dist.max(0.18));

            s.vx = (s.vx + (s.ix * THRUST_ACCEL + gx) * dt) * damping;
            s.vy = (s.vy + (s.iy * THRUST_ACCEL + gy) * dt) * damping;
            s.x = (s.x + s.vx * dt).clamp(0.04, 0.96);
            s.y = (s.y + s.vy * dt).clamp(0.04, 0.96);
        }

        // Elastic ship-ship bumps
        let min_dist = PLAYER_RADIUS * 2.0;
        let len = self.ships.len();
        for i in 0..len {
            for j in (i + 1)..len {
                if !self.ships[i].alive || !self.ships[j].alive {
                    continue;
                }
                let dx = self.ships[j].x - self.ships[i].x;
                let dy = self.ships[j].y - self.ships[i].y;
                let d2 = dx * dx + dy * dy;
                if d2 < min_dist * min_dist && d2 > 1e-6 {
                    let dist = d2.sqrt();
                    let nx = dx / dist;
                    let ny = dy / dist;
                    let overlap = (min_dist - dist) * 0.5;
                    self.ships[i].x -= nx * overlap;
                    self.ships[i].y -= ny * overlap;
                    self.ships[j].x += nx * overlap;
                    self.ships[j].y += ny * overlap;
                    self.ships[i].vx -= nx * 0.28;
                    self.ships[i].vy -= ny * 0.28;
                    self.ships[j].vx += nx * 0.28;
                    self.ships[j].vy += ny * 0.28;
                }
            }
        }

        // Collect energy orbs
        let orb_hit = (PLAYER_RADIUS + ORB_RADIUS).powi(2);
        for orb in &mut self.orbs {
            for s in &mut self.ships {
                if !s.alive {
                    continue;
                }
                if (s.x - orb.x).powi(2) + (s.y - orb.y).powi(2) <= orb_hit {
                    s.orbs += 1;
                    *orb = Self::random_orb();
                    break;
                }
            }
        }

        // Check event horizon
        for s in &mut self.ships {
            if !s.alive {
                continue;
            }
            let dist = ((s.x - 0.5).powi(2) + (s.y - 0.5).powi(2)).sqrt();
            if dist <= self.hole_radius {
                s.alive = false;
                outbox.send_to(
                    s.id.clone(),
                    ServerMsg::wait("SUCKED INTO THE BLACK HOLE!\nWatch the survivors on TV!"),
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
        outbox.broadcast(ServerMsg::wait("Singularity collapsed! Check the TV."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.ships
            .iter()
            .map(|s| {
                let mut pts = (s.survived_secs * 4.0).round() as i32 + (s.orbs as i32) * 20;
                if s.alive {
                    pts += 100;
                }
                (s.id.clone(), pts)
            })
            .collect()
    }

    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();

        // Outer gravity aura + inner black hole singularity
        let pulse = (self.elapsed * 8.0).sin() * 0.01;
        entities.push(ArenaEntity {
            x: 0.5,
            y: 0.5,
            radius: self.hole_radius + 0.045 + pulse,
            rgb: (0.28, 0.10, 0.45),
            label: None,
            is_circle: true,
            border_rgb: Some((0.75, 0.32, 0.95)),
        });
        entities.push(ArenaEntity {
            x: 0.5,
            y: 0.5,
            radius: self.hole_radius,
            rgb: (0.02, 0.01, 0.04),
            label: None,
            is_circle: true,
            border_rgb: Some((0.95, 0.55, 1.0)),
        });

        // Cyan energy orbs
        for orb in &self.orbs {
            entities.push(ArenaEntity {
                x: orb.x,
                y: orb.y,
                radius: ORB_RADIUS,
                rgb: (0.22, 0.90, 0.98),
                label: Some("*".to_string()),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }

        // Alive ships
        for s in &self.ships {
            if !s.alive {
                continue;
            }
            entities.push(ArenaEntity {
                x: s.x,
                y: s.y,
                radius: PLAYER_RADIUS,
                rgb: s.rgb,
                label: Some(format!("{} ({})", s.name, s.orbs)),
                is_circle: true,
                border_rgb: Some(if s.burst_active > 0.0 {
                    (0.98, 0.85, 0.20)
                } else {
                    (1.0, 1.0, 1.0)
                }),
            });
        }

        let alive = self.alive_count();
        TvView {
            headline: "GRAVITY WELL!".to_string(),
            subtext: format!(
                "Escape the growing black hole & grab cyan orbs (+20)!  ({alive} alive)"
            ),
            banner_rgb: (0.28, 0.10, 0.42),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.03, 0.02, 0.07),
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

    #[test]
    fn black_hole_pulls_and_swallows_idle_ship() {
        let mut game = BlackHole::new();
        let mut outbox = Outbox::default();
        let players = vec![PlayerSnapshot {
            id: "p1".into(),
            name: "Alice".into(),
            color_rgb: (1.0, 0.0, 0.0),
            color_hex: "#ff0000",
            connected: true,
        }];

        game.on_enter(&players, &mut outbox);
        game.ships[0].x = 0.56;
        game.ships[0].y = 0.50;
        game.ships[0].vx = 0.0;
        game.ships[0].vy = 0.0;

        game.update(0.05, &mut outbox);
        assert!(!game.ships[0].alive);
    }
}
