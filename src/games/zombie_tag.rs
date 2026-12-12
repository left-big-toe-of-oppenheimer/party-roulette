//! Microgame: "Zombie Tag" (2D Arena Infection).
//! Real-time 2D arena using the phone thumbstick + SPRINT! button.
//! One player starts infected (neon green, faster!). Tagging survivors turns
//! them into zombies too! Survivors earn points every second they stay human.

use rand::RngExt;

use crate::games::{ArenaEntity, Microgame, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const ROUND_SECS: f32 = 18.0;
const PLAYER_RADIUS: f32 = 0.036;
const MOVE_SPEED: f32 = 0.30;
const ZOMBIE_SPEED_MULT: f32 = 1.16;
const SPRINT_IMPULSE: f32 = 0.56;
const SPRINT_COOLDOWN: f32 = 1.2;
const PILLAR_HALF: f32 = 0.05;
const FINISH_LINGER_SECS: f32 = 1.3;

const PILLARS: [(f32, f32); 4] = [(0.30, 0.30), (0.70, 0.30), (0.30, 0.70), (0.70, 0.70)];

#[derive(Debug, Clone)]
struct Actor {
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
    sprint_cd: f32,
    sprint_active: f32,
    zombie: bool,
    human_secs: f32,
    infections: u32,
}

pub struct ZombieTag {
    actors: Vec<Actor>,
    finish_linger: Option<f32>,
    initial_players: usize,
}

impl ZombieTag {
    pub fn new() -> Self {
        Self {
            actors: Vec::new(),
            finish_linger: None,
            initial_players: 0,
        }
    }

    fn human_count(&self) -> usize {
        self.actors.iter().filter(|a| !a.zombie).count()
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

impl Default for ZombieTag {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for ZombieTag {
    fn name(&self) -> &'static str {
        "ZOMBIE TAG"
    }

    fn phone_mode(&self) -> &'static str {
        "pad"
    }

    fn duration_secs(&self) -> f32 {
        ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.actors.clear();
        self.finish_linger = None;
        self.initial_players = players.len();

        let n = players.len().max(1);
        let patient_zero = if players.is_empty() {
            0
        } else {
            rand::rng().random_range(0..players.len())
        };

        for (i, p) in players.iter().enumerate() {
            let angle = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = if n == 1 { 0.0 } else { 0.36 };
            let mut x = (0.5 + angle.cos() * r).clamp(0.08, 0.92);
            let mut y = (0.5 + angle.sin() * r).clamp(0.08, 0.92);
            Self::push_out_of_pillars(&mut x, &mut y, PLAYER_RADIUS);
            let is_z = i == patient_zero;
            self.actors.push(Actor {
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
                sprint_cd: 0.0,
                sprint_active: 0.0,
                zombie: is_z,
                human_secs: 0.0,
                infections: 0,
            });

            if is_z {
                outbox.send_to(
                    p.id.clone(),
                    ServerMsg::pad("YOU ARE THE ZOMBIE! Tag everyone!", "SPRINT!"),
                );
            } else {
                outbox.send_to(
                    p.id.clone(),
                    ServerMsg::pad("RUN! Avoid the green zombies!", "SPRINT!"),
                );
            }
        }
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(a) = self.actors.iter_mut().find(|a| a.id == *id) else {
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
            a.ix = ix;
            a.iy = iy;
            if len > 0.15 {
                a.fx = ix / len;
                a.fy = iy / len;
            }
        }
        if json.get("dash").and_then(|v| v.as_bool()) == Some(true) && a.sprint_cd <= 0.0 {
            a.vx += a.fx * SPRINT_IMPULSE;
            a.vy += a.fy * SPRINT_IMPULSE;
            a.sprint_cd = SPRINT_COOLDOWN;
            a.sprint_active = 0.22;
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(a) = self.actors.iter_mut().find(|a| a.id == *id) {
            a.ix = 0.0;
            a.iy = 0.0;
        }
    }

    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(linger) = &mut self.finish_linger {
            *linger -= dt;
            return *linger <= 0.0;
        }

        let damping = (-6.5 * dt).exp();
        for a in &mut self.actors {
            a.sprint_cd = (a.sprint_cd - dt).max(0.0);
            a.sprint_active = (a.sprint_active - dt).max(0.0);
            if !a.zombie {
                a.human_secs += dt;
            }
            a.vx *= damping;
            a.vy *= damping;
            let speed = if a.zombie {
                MOVE_SPEED * ZOMBIE_SPEED_MULT
            } else {
                MOVE_SPEED
            };
            a.x = (a.x + (a.ix * speed + a.vx) * dt).clamp(0.05, 0.95);
            a.y = (a.y + (a.iy * speed + a.vy) * dt).clamp(0.05, 0.95);
            Self::push_out_of_pillars(&mut a.x, &mut a.y, PLAYER_RADIUS);
        }

        // Check zombie-human tag infections
        let tag_sq = (PLAYER_RADIUS * 2.1).powi(2);
        let mut newly_infected: Vec<(usize, usize)> = Vec::new(); // (victim, tagger)
        let len = self.actors.len();
        for i in 0..len {
            if !self.actors[i].zombie {
                continue;
            }
            for j in 0..len {
                if self.actors[j].zombie {
                    continue;
                }
                let d2 = (self.actors[i].x - self.actors[j].x).powi(2)
                    + (self.actors[i].y - self.actors[j].y).powi(2);
                if d2 <= tag_sq {
                    newly_infected.push((j, i));
                }
            }
        }

        for (victim, tagger) in newly_infected {
            if !self.actors[victim].zombie {
                self.actors[victim].zombie = true;
                self.actors[tagger].infections += 1;
                outbox.send_to(
                    self.actors[victim].id.clone(),
                    ServerMsg::pad("INFECTED! Hunt the remaining humans!", "SPRINT!"),
                );
            }
        }

        if self.initial_players >= 2 && self.human_count() == 0 {
            self.finish_linger = Some(FINISH_LINGER_SECS);
        }

        false
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Outbreak contained! Check the TV."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.actors
            .iter()
            .map(|a| {
                let mut pts = (a.human_secs * 6.0).round() as i32 + (a.infections as i32) * 45;
                if !a.zombie {
                    pts += 80;
                }
                (a.id.clone(), pts)
            })
            .collect()
    }

    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();

        for &(px, py) in &PILLARS {
            entities.push(ArenaEntity {
                x: px,
                y: py,
                radius: PILLAR_HALF,
                rgb: (0.18, 0.22, 0.24),
                label: None,
                is_circle: false,
                border_rgb: Some((0.36, 0.44, 0.48)),
            });
        }

        for a in &self.actors {
            let (rgb, border, label) = if a.zombie {
                (
                    (0.22, 0.85, 0.30),
                    Some((0.75, 1.0, 0.35)),
                    format!("{} [ZOMBIE]", a.name),
                )
            } else {
                (
                    a.rgb,
                    Some(if a.sprint_active > 0.0 {
                        (0.98, 0.85, 0.20)
                    } else {
                        (1.0, 1.0, 1.0)
                    }),
                    a.name.clone(),
                )
            };
            entities.push(ArenaEntity {
                x: a.x,
                y: a.y,
                radius: PLAYER_RADIUS,
                rgb,
                label: Some(label),
                is_circle: true,
                border_rgb: border,
            });
        }

        let humans = self.human_count();
        TvView {
            headline: "ZOMBIE TAG!".to_string(),
            subtext: format!("Run from the green zombies!  ({humans} humans left)"),
            banner_rgb: (0.12, 0.40, 0.18),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.05, 0.08, 0.06),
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
    fn zombie_tag_infects_on_contact_and_scores_tagger() {
        let mut game = ZombieTag::new();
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
        game.actors[0].zombie = true;
        game.actors[1].zombie = false;
        game.actors[0].x = 0.5;
        game.actors[0].y = 0.5;
        game.actors[1].x = 0.52;
        game.actors[1].y = 0.5;

        game.update(0.05, &mut outbox);
        assert!(game.actors[1].zombie);
        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert_eq!(scores["p1"], 45);
    }
}
