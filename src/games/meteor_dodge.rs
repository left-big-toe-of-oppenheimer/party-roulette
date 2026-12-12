//! Microgame: "Meteor Dodge".
//! Real-time 2D arcade survival on the TV using the phone's virtual joystick + DASH.
//! Dodge red meteors streaking across space while grabbing golden stars for bonus points!

use rand::RngExt;

use crate::games::{ArenaEntity, Microgame, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const ROUND_SECS: f32 = 18.0;
const PLAYER_RADIUS: f32 = 0.036;
const STAR_RADIUS: f32 = 0.024;
const METEOR_RADIUS: f32 = 0.034;
const MOVE_SPEED: f32 = 0.34;
const DASH_IMPULSE: f32 = 0.58;
const DASH_COOLDOWN: f32 = 1.0;
const STAR_COUNT: usize = 3;
const FINISH_LINGER_SECS: f32 = 1.2;

#[derive(Debug, Clone)]
struct Pilot {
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
    stars: u32,
    survived_secs: f32,
}

#[derive(Debug, Clone)]
struct Meteor {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    warn_secs: f32,
}

#[derive(Debug, Clone)]
struct Star {
    x: f32,
    y: f32,
}

pub struct MeteorDodge {
    pilots: Vec<Pilot>,
    meteors: Vec<Meteor>,
    stars: Vec<Star>,
    elapsed: f32,
    spawn_timer: f32,
    finish_linger: Option<f32>,
    initial_players: usize,
}

impl MeteorDodge {
    pub fn new() -> Self {
        Self {
            pilots: Vec::new(),
            meteors: Vec::new(),
            stars: Vec::new(),
            elapsed: 0.0,
            spawn_timer: 0.7,
            finish_linger: None,
            initial_players: 0,
        }
    }

    fn random_star() -> Star {
        let mut rng = rand::rng();
        Star {
            x: rng.random_range(0.14..=0.86),
            y: rng.random_range(0.14..=0.86),
        }
    }

    fn spawn_meteor(&mut self) {
        let mut rng = rand::rng();
        let speed = rng.random_range(0.28..=0.46) + (self.elapsed / ROUND_SECS) * 0.14;
        // Pick one of 4 edges: 0=left, 1=right, 2=top, 3=bottom
        let (x, y, tx, ty): (f32, f32, f32, f32) = match rng.random_range(0..4) {
            0 => (0.03, rng.random_range(0.1..=0.9), 0.97, rng.random_range(0.1..=0.9)),
            1 => (0.97, rng.random_range(0.1..=0.9), 0.03, rng.random_range(0.1..=0.9)),
            2 => (rng.random_range(0.1..=0.9), 0.03, rng.random_range(0.1..=0.9), 0.97),
            _ => (rng.random_range(0.1..=0.9), 0.97, rng.random_range(0.1..=0.9), 0.03),
        };
        let dx = tx - x;
        let dy = ty - y;
        let len = (dx * dx + dy * dy).sqrt().max(0.001);
        self.meteors.push(Meteor {
            x,
            y,
            vx: (dx / len) * speed,
            vy: (dy / len) * speed,
            warn_secs: 0.45,
        });
    }

    fn alive_count(&self) -> usize {
        self.pilots.iter().filter(|p| p.alive).count()
    }
}

impl Default for MeteorDodge {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for MeteorDodge {
    fn name(&self) -> &'static str {
        "METEOR DODGE"
    }

    fn phone_mode(&self) -> &'static str {
        "pad"
    }

    fn duration_secs(&self) -> f32 {
        ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.pilots.clear();
        self.meteors.clear();
        self.stars.clear();
        self.elapsed = 0.0;
        self.spawn_timer = 0.7;
        self.finish_linger = None;
        self.initial_players = players.len();

        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let angle = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = if n == 1 { 0.0 } else { 0.18 };
            self.pilots.push(Pilot {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + angle.cos() * r,
                y: 0.5 + angle.sin() * r,
                vx: 0.0,
                vy: 0.0,
                ix: 0.0,
                iy: 0.0,
                fx: 1.0,
                fy: 0.0,
                dash_cd: 0.0,
                dash_active: 0.0,
                alive: true,
                stars: 0,
                survived_secs: 0.0,
            });
        }

        for _ in 0..STAR_COUNT {
            self.stars.push(Self::random_star());
        }

        outbox.broadcast(ServerMsg::pad(
            "Dodge red meteors & collect golden stars!",
            "DASH!",
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(p) = self.pilots.iter_mut().find(|p| p.id == *id && p.alive) else {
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
            p.ix = ix;
            p.iy = iy;
            if len > 0.15 {
                p.fx = ix / len;
                p.fy = iy / len;
            }
        }
        if json.get("dash").and_then(|v| v.as_bool()) == Some(true) && p.dash_cd <= 0.0 {
            p.vx += p.fx * DASH_IMPULSE;
            p.vy += p.fy * DASH_IMPULSE;
            p.dash_cd = DASH_COOLDOWN;
            p.dash_active = 0.20;
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(p) = self.pilots.iter_mut().find(|p| p.id == *id) {
            p.ix = 0.0;
            p.iy = 0.0;
        }
    }

    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(linger) = &mut self.finish_linger {
            *linger -= dt;
            return *linger <= 0.0;
        }

        self.elapsed += dt;

        // Spawn meteors at an escalating pace
        self.spawn_timer -= dt;
        if self.spawn_timer <= 0.0 {
            self.spawn_meteor();
            let progress = (self.elapsed / ROUND_SECS).clamp(0.0, 1.0);
            self.spawn_timer = 0.72 - progress * 0.38;
        }

        // Move pilots
        let damping = (-7.0 * dt).exp();
        for p in &mut self.pilots {
            if !p.alive {
                continue;
            }
            p.survived_secs += dt;
            p.dash_cd = (p.dash_cd - dt).max(0.0);
            p.dash_active = (p.dash_active - dt).max(0.0);
            p.vx *= damping;
            p.vy *= damping;
            p.x = (p.x + (p.ix * MOVE_SPEED + p.vx) * dt).clamp(0.05, 0.95);
            p.y = (p.y + (p.iy * MOVE_SPEED + p.vy) * dt).clamp(0.05, 0.95);
        }

        // Collect stars
        let star_hit = (PLAYER_RADIUS + STAR_RADIUS).powi(2);
        for star in &mut self.stars {
            for p in &mut self.pilots {
                if !p.alive {
                    continue;
                }
                let d2 = (p.x - star.x).powi(2) + (p.y - star.y).powi(2);
                if d2 <= star_hit {
                    p.stars += 1;
                    *star = Self::random_star();
                    break;
                }
            }
        }

        // Move meteors & check hits
        let meteor_hit = (PLAYER_RADIUS + METEOR_RADIUS * 0.85).powi(2);
        for m in &mut self.meteors {
            if m.warn_secs > 0.0 {
                m.warn_secs -= dt;
                continue;
            }
            m.x += m.vx * dt;
            m.y += m.vy * dt;

            for p in &mut self.pilots {
                if !p.alive {
                    continue;
                }
                let d2 = (p.x - m.x).powi(2) + (p.y - m.y).powi(2);
                if d2 <= meteor_hit {
                    p.alive = false;
                    outbox.send_to(
                        p.id.clone(),
                        ServerMsg::wait("HIT BY A METEOR!\nWatch the survivors on TV!"),
                    );
                }
            }
        }

        // Remove off-screen meteors
        self.meteors
            .retain(|m| m.x >= -0.1 && m.x <= 1.1 && m.y >= -0.1 && m.y <= 1.1);

        if self.initial_players > 0 && self.alive_count() == 0 {
            self.finish_linger = Some(FINISH_LINGER_SECS);
        }

        false
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Meteor shower cleared! Check the TV."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.pilots
            .iter()
            .map(|p| {
                let mut pts = (p.survived_secs * 3.0).round() as i32 + (p.stars as i32) * 25;
                if p.alive {
                    pts += 80;
                }
                (p.id.clone(), pts)
            })
            .collect()
    }

    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();

        // Golden stars
        for s in &self.stars {
            entities.push(ArenaEntity {
                x: s.x,
                y: s.y,
                radius: STAR_RADIUS,
                rgb: (0.98, 0.84, 0.14),
                label: Some("*".to_string()),
                is_circle: false,
                border_rgb: Some((1.0, 0.96, 0.65)),
            });
        }

        // Meteors (yellow warning dot while warming up, fiery red when flying)
        for m in &self.meteors {
            if m.warn_secs > 0.0 {
                entities.push(ArenaEntity {
                    x: m.x,
                    y: m.y,
                    radius: 0.022,
                    rgb: (0.98, 0.72, 0.12),
                    label: Some("!".to_string()),
                    is_circle: true,
                    border_rgb: Some((1.0, 0.25, 0.20)),
                });
            } else {
                entities.push(ArenaEntity {
                    x: m.x,
                    y: m.y,
                    radius: METEOR_RADIUS,
                    rgb: (0.92, 0.22, 0.16),
                    label: None,
                    is_circle: true,
                    border_rgb: Some((1.0, 0.60, 0.15)),
                });
            }
        }

        // Alive pilots
        for p in &self.pilots {
            if !p.alive {
                continue;
            }
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: PLAYER_RADIUS,
                rgb: p.rgb,
                label: Some(format!("{} (*{})", p.name, p.stars)),
                is_circle: true,
                border_rgb: Some(if p.dash_active > 0.0 {
                    (0.98, 0.85, 0.20)
                } else {
                    (1.0, 1.0, 1.0)
                }),
            });
        }

        let alive = self.alive_count();
        TvView {
            headline: "METEOR DODGE".to_string(),
            subtext: format!("Dodge red meteors & grab gold stars (+25 pts)!  ({alive} alive)"),
            banner_rgb: (0.24, 0.12, 0.36),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.04, 0.04, 0.10),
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
    fn meteor_dodge_collects_stars_and_eliminates_on_hit() {
        let mut game = MeteorDodge::new();
        let mut outbox = Outbox::default();
        let players = vec![PlayerSnapshot {
            id: "p1".into(),
            name: "Alice".into(),
            color_rgb: (1.0, 0.0, 0.0),
            color_hex: "#ff0000",
            connected: true,
        }];

        game.on_enter(&players, &mut outbox);
        // Place a star right on top of p1
        game.stars[0] = Star {
            x: game.pilots[0].x,
            y: game.pilots[0].y,
        };
        game.on_input(&"p1".into(), &json!({"dx": 0.0, "dy": 0.0}), &mut outbox);
        game.update(0.05, &mut outbox);
        assert_eq!(game.pilots[0].stars, 1);

        // Place an active meteor right on p1
        game.meteors.push(Meteor {
            x: game.pilots[0].x,
            y: game.pilots[0].y,
            vx: 0.0,
            vy: 0.0,
            warn_secs: 0.0,
        });
        game.update(0.05, &mut outbox);
        assert!(!game.pilots[0].alive);

        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert!(scores["p1"] >= 25);
    }
}
