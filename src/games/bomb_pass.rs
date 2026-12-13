//! Microgame: "Bomb Pass" (Hot Potato Tag).
//! Real-time 2D arena on the TV using the phone's virtual joystick + DASH button.
//! One player holds a ticking bomb (with a speed boost!). Tag a friend to pass it
//! before the fuse hits zero — BOOM! Last standing wins!

use rand::RngExt;

use crate::games::{ArenaEntity, Microgame, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const ROUND_SECS: f32 = 20.0;
const FUSE_SECS: f32 = 5.5;
const PASS_COOLDOWN: f32 = 0.45;
const PLAYER_RADIUS: f32 = 0.040;
const MOVE_SPEED: f32 = 0.32;
const BOMB_SPEED_MULT: f32 = 1.18;
const DASH_IMPULSE: f32 = 0.60;
const DASH_COOLDOWN: f32 = 1.1;
const FINISH_LINGER_SECS: f32 = 1.3;

#[derive(Debug, Clone)]
struct Runner {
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
    passes: u32,
}

#[derive(Debug, Clone)]
struct Blast {
    x: f32,
    y: f32,
    timer: f32,
}

pub struct BombPass {
    runners: Vec<Runner>,
    bomb_holder: Option<usize>,
    fuse: f32,
    pass_cd: f32,
    next_bomb_delay: f32,
    blast: Option<Blast>,
    elapsed: f32,
    finish_linger: Option<f32>,
    initial_players: usize,
}

impl BombPass {
    pub fn new() -> Self {
        Self {
            runners: Vec::new(),
            bomb_holder: None,
            fuse: FUSE_SECS,
            pass_cd: 0.0,
            next_bomb_delay: 0.0,
            blast: None,
            elapsed: 0.0,
            finish_linger: None,
            initial_players: 0,
        }
    }

    fn assign_random_bomb(&mut self) {
        let alive_indices: Vec<usize> = self
            .runners
            .iter()
            .enumerate()
            .filter(|(_, r)| r.alive)
            .map(|(i, _)| i)
            .collect();
        if alive_indices.is_empty() {
            self.bomb_holder = None;
            return;
        }
        let pick = alive_indices[rand::rng().random_range(0..alive_indices.len())];
        self.bomb_holder = Some(pick);
        self.fuse = FUSE_SECS;
        self.pass_cd = PASS_COOLDOWN;
    }

    fn alive_count(&self) -> usize {
        self.runners.iter().filter(|r| r.alive).count()
    }
}

impl Default for BombPass {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for BombPass {
    fn name(&self) -> &'static str {
        "BOMB PASS"
    }

    fn phone_mode(&self) -> &'static str {
        "pad"
    }

    fn duration_secs(&self) -> f32 {
        ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.runners.clear();
        self.bomb_holder = None;
        self.fuse = FUSE_SECS;
        self.pass_cd = 0.0;
        self.next_bomb_delay = 0.0;
        self.blast = None;
        self.elapsed = 0.0;
        self.finish_linger = None;
        self.initial_players = players.len();

        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let angle = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = if n == 1 { 0.0 } else { 0.28 };
            self.runners.push(Runner {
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
                dash_cd: 0.0,
                dash_active: 0.0,
                alive: true,
                survived_secs: 0.0,
                passes: 0,
            });
        }

        self.assign_random_bomb();
        outbox.broadcast(ServerMsg::pad(
            "Run away — or tag a friend to pass the BOMB!",
            "DASH!",
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(r) = self.runners.iter_mut().find(|r| r.id == *id && r.alive) else {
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
            r.ix = ix;
            r.iy = iy;
            if len > 0.15 {
                r.fx = ix / len;
                r.fy = iy / len;
            }
        }
        if json.get("dash").and_then(|v| v.as_bool()) == Some(true) && r.dash_cd <= 0.0 {
            r.vx += r.fx * DASH_IMPULSE;
            r.vy += r.fy * DASH_IMPULSE;
            r.dash_cd = DASH_COOLDOWN;
            r.dash_active = 0.22;
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(r) = self.runners.iter_mut().find(|r| r.id == *id) {
            r.ix = 0.0;
            r.iy = 0.0;
        }
    }

    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(linger) = &mut self.finish_linger {
            *linger -= dt;
            return *linger <= 0.0;
        }

        self.elapsed += dt;
        self.pass_cd = (self.pass_cd - dt).max(0.0);

        if let Some(blast) = &mut self.blast {
            blast.timer -= dt;
            if blast.timer <= 0.0 {
                self.blast = None;
            }
        }

        // Move runners
        let damping = (-6.5 * dt).exp();
        let holder = self.bomb_holder;
        for (i, r) in self.runners.iter_mut().enumerate() {
            if !r.alive {
                continue;
            }
            r.survived_secs += dt;
            r.dash_cd = (r.dash_cd - dt).max(0.0);
            r.dash_active = (r.dash_active - dt).max(0.0);
            r.vx *= damping;
            r.vy *= damping;

            let speed = if holder == Some(i) {
                MOVE_SPEED * BOMB_SPEED_MULT
            } else {
                MOVE_SPEED
            };
            r.x = (r.x + (r.ix * speed + r.vx) * dt).clamp(0.06, 0.94);
            r.y = (r.y + (r.iy * speed + r.vy) * dt).clamp(0.06, 0.94);
        }

        // Handle bomb ticking or respawning
        if let Some(h) = self.bomb_holder {
            // Check tag transfer to another alive player
            if self.pass_cd <= 0.0 && self.runners[h].alive {
                let hx = self.runners[h].x;
                let hy = self.runners[h].y;
                let tag_dist_sq = (PLAYER_RADIUS * 2.15).powi(2);
                for j in 0..self.runners.len() {
                    if j == h || !self.runners[j].alive {
                        continue;
                    }
                    let d2 = (self.runners[j].x - hx).powi(2) + (self.runners[j].y - hy).powi(2);
                    if d2 <= tag_dist_sq {
                        self.runners[h].passes += 1;
                        self.bomb_holder = Some(j);
                        self.pass_cd = PASS_COOLDOWN;
                        break;
                    }
                }
            }

            self.fuse -= dt;
            if self.fuse <= 0.0
                && let Some(h) = self.bomb_holder.take()
            {
                let bx = self.runners[h].x;
                let by = self.runners[h].y;
                self.runners[h].alive = false;
                self.blast = Some(Blast {
                    x: bx,
                    y: by,
                    timer: 0.65,
                });
                outbox.send_to(
                    self.runners[h].id.clone(),
                    ServerMsg::wait("BOOM!\nYou exploded! Watch the TV."),
                );
                self.next_bomb_delay = 0.7;
            }
        } else if self.next_bomb_delay > 0.0 {
            self.next_bomb_delay -= dt;
            if self.next_bomb_delay <= 0.0 && self.alive_count() >= 2 {
                self.assign_random_bomb();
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
        outbox.broadcast(ServerMsg::wait("Round over! Check the TV."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.runners
            .iter()
            .map(|r| {
                let mut pts = (r.survived_secs * 4.0).round() as i32 + ((r.passes as i32) * 15).min(80);
                if r.alive {
                    pts += 100;
                }
                (r.id.clone(), pts.min(240))
            })
            .collect()
    }

    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();

        // Explosion visual flash
        if let Some(blast) = &self.blast {
            let expand = 1.0 - (blast.timer / 0.65).clamp(0.0, 1.0);
            entities.push(ArenaEntity {
                x: blast.x,
                y: blast.y,
                radius: 0.05 + expand * 0.14,
                rgb: (0.98, 0.42, 0.12),
                label: Some("BOOM!".to_string()),
                is_circle: true,
                border_rgb: Some((1.0, 0.90, 0.25)),
            });
        }

        // Pulsing bomb aura behind carrier
        if let Some(h) = self.bomb_holder
            && self.runners[h].alive
        {
            let pulse_speed = if self.fuse < 1.8 { 22.0 } else { 9.0 };
            let pulse = (self.elapsed * pulse_speed).sin() * 0.012;
            entities.push(ArenaEntity {
                x: self.runners[h].x,
                y: self.runners[h].y,
                radius: PLAYER_RADIUS + 0.026 + pulse,
                rgb: (0.85, 0.14, 0.14),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 0.84, 0.14)),
            });
        }

        // Alive runners
        for (i, r) in self.runners.iter().enumerate() {
            if !r.alive {
                continue;
            }
            let has_bomb = self.bomb_holder == Some(i);
            let label = if has_bomb {
                format!("{} [BOMB {:.1}s]", r.name, self.fuse.max(0.0))
            } else {
                r.name.clone()
            };
            entities.push(ArenaEntity {
                x: r.x,
                y: r.y,
                radius: PLAYER_RADIUS,
                rgb: r.rgb,
                label: Some(label),
                is_circle: true,
                border_rgb: Some(if has_bomb {
                    (1.0, 0.85, 0.15)
                } else if r.dash_active > 0.0 {
                    (0.45, 0.95, 1.0)
                } else {
                    (1.0, 1.0, 1.0)
                }),
            });
        }

        let banner_rgb = if self.blast.is_some() {
            (0.75, 0.18, 0.10)
        } else if self.fuse < 1.8 && self.bomb_holder.is_some() {
            (0.62, 0.16, 0.14)
        } else {
            (0.48, 0.18, 0.12)
        };

        let alive = self.alive_count();
        TvView {
            headline: "BOMB PASS!".to_string(),
            subtext: format!("Tag someone to pass the ticking bomb!  ({alive} alive)"),
            banner_rgb,
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.07, 0.05, 0.08),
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
    fn bomb_pass_transfers_on_contact_and_detonates() {
        let mut game = BombPass::new();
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
        game.bomb_holder = Some(0);
        game.pass_cd = 0.0;
        game.runners[0].x = 0.5;
        game.runners[0].y = 0.5;
        game.runners[1].x = 0.52;
        game.runners[1].y = 0.5;

        // Contact passes bomb from p1 (0) to p2 (1)
        game.update(0.05, &mut outbox);
        assert_eq!(game.bomb_holder, Some(1));
        assert_eq!(game.runners[0].passes, 1);

        // Move apart and let fuse expire on p2
        game.runners[1].x = 0.8;
        game.fuse = 0.05;
        game.update(0.1, &mut outbox);
        assert!(!game.runners[1].alive);
        assert!(game.runners[0].alive);

        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert!(scores["p1"] > scores["p2"]);
    }
}
