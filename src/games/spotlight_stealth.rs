//! Microgame: "Vault Heist" (2D Searchlight Stealth).
//! Two giant golden searchlights patrol the dark museum vault!
//! Dart out of the dark blue SHADOW PADS to grab cyan GEMs (+40 pts) without
//! getting caught in the light!

use rand::RngExt;

use crate::games::{ArenaEntity, ArenaRect, Microgame, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const ROUND_SECS: f32 = 18.0;
const PLAYER_RADIUS: f32 = 0.032;
const GEM_RADIUS: f32 = 0.024;
const LIGHT_RADIUS: f32 = 0.145;
const MOVE_SPEED: f32 = 0.34;
const ROLL_IMPULSE: f32 = 0.56;
const ROLL_COOLDOWN: f32 = 1.1;
const PAD_SIZE: f32 = 0.16;
const FINISH_LINGER_SECS: f32 = 1.3;

const SHADOW_PADS: [(f32, f32); 4] = [(0.16, 0.16), (0.84, 0.16), (0.16, 0.84), (0.84, 0.84)];

#[derive(Debug, Clone)]
struct Burglar {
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
    roll_cd: f32,
    roll_active: f32,
    alive: bool,
    gems: u32,
    survived_secs: f32,
}

#[derive(Debug, Clone)]
struct Searchlight {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
}

#[derive(Debug, Clone)]
struct Diamond {
    x: f32,
    y: f32,
}

pub struct SpotlightStealth {
    burglars: Vec<Burglar>,
    lights: Vec<Searchlight>,
    diamonds: Vec<Diamond>,
    finish_linger: Option<f32>,
    initial_players: usize,
}

impl SpotlightStealth {
    pub fn new() -> Self {
        Self {
            burglars: Vec::new(),
            lights: Vec::new(),
            diamonds: Vec::new(),
            finish_linger: None,
            initial_players: 0,
        }
    }

    fn in_shadow(x: f32, y: f32) -> bool {
        let half = PAD_SIZE * 0.5;
        SHADOW_PADS
            .iter()
            .any(|&(px, py)| (x - px).abs() <= half && (y - py).abs() <= half)
    }

    fn random_diamond() -> Diamond {
        let mut rng = rand::rng();
        Diamond {
            x: rng.random_range(0.24..=0.76),
            y: rng.random_range(0.24..=0.76),
        }
    }

    fn alive_count(&self) -> usize {
        self.burglars.iter().filter(|b| b.alive).count()
    }
}

impl Default for SpotlightStealth {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for SpotlightStealth {
    fn name(&self) -> &'static str {
        "VAULT HEIST"
    }

    fn phone_mode(&self) -> &'static str {
        "pad"
    }

    fn duration_secs(&self) -> f32 {
        ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.burglars.clear();
        self.diamonds.clear();
        self.finish_linger = None;
        self.initial_players = players.len();

        for (i, p) in players.iter().enumerate() {
            let (sx, sy) = SHADOW_PADS[i % SHADOW_PADS.len()];
            self.burglars.push(Burglar {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: sx,
                y: sy,
                vx: 0.0,
                vy: 0.0,
                ix: 0.0,
                iy: 0.0,
                fx: 0.5 - sx,
                fy: 0.5 - sy,
                roll_cd: 0.0,
                roll_active: 0.0,
                alive: true,
                gems: 0,
                survived_secs: 0.0,
            });
        }

        self.lights = vec![
            Searchlight {
                x: 0.40,
                y: 0.45,
                vx: 0.25,
                vy: 0.19,
            },
            Searchlight {
                x: 0.62,
                y: 0.55,
                vx: -0.21,
                vy: -0.26,
            },
        ];

        for _ in 0..3 {
            self.diamonds.push(Self::random_diamond());
        }

        outbox.broadcast(ServerMsg::pad(
            "Steal cyan GEMs & hide in corner SHADOW pads from searchlights!",
            "ROLL!",
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(b) = self.burglars.iter_mut().find(|b| b.id == *id && b.alive) else {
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
        if json.get("dash").and_then(|v| v.as_bool()) == Some(true) && b.roll_cd <= 0.0 {
            b.vx += b.fx * ROLL_IMPULSE;
            b.vy += b.fy * ROLL_IMPULSE;
            b.roll_cd = ROLL_COOLDOWN;
            b.roll_active = 0.22;
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(b) = self.burglars.iter_mut().find(|b| b.id == *id) {
            b.ix = 0.0;
            b.iy = 0.0;
        }
    }

    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(linger) = &mut self.finish_linger {
            *linger -= dt;
            return *linger <= 0.0;
        }

        // Patrol searchlights
        for l in &mut self.lights {
            l.x += l.vx * dt;
            l.y += l.vy * dt;
            if l.x < LIGHT_RADIUS || l.x > 1.0 - LIGHT_RADIUS {
                l.vx = -l.vx;
                l.x = l.x.clamp(LIGHT_RADIUS, 1.0 - LIGHT_RADIUS);
            }
            if l.y < LIGHT_RADIUS || l.y > 1.0 - LIGHT_RADIUS {
                l.vy = -l.vy;
                l.y = l.y.clamp(LIGHT_RADIUS, 1.0 - LIGHT_RADIUS);
            }
        }

        // Move burglars
        let damping = (-6.5 * dt).exp();
        for b in &mut self.burglars {
            if !b.alive {
                continue;
            }
            b.survived_secs += dt;
            b.roll_cd = (b.roll_cd - dt).max(0.0);
            b.roll_active = (b.roll_active - dt).max(0.0);
            b.vx *= damping;
            b.vy *= damping;
            b.x = (b.x + (b.ix * MOVE_SPEED + b.vx) * dt).clamp(0.05, 0.95);
            b.y = (b.y + (b.iy * MOVE_SPEED + b.vy) * dt).clamp(0.05, 0.95);
        }

        // Collect diamonds
        let gem_hit = (PLAYER_RADIUS + GEM_RADIUS).powi(2);
        for d in &mut self.diamonds {
            for b in &mut self.burglars {
                if !b.alive {
                    continue;
                }
                if (b.x - d.x).powi(2) + (b.y - d.y).powi(2) <= gem_hit {
                    b.gems += 1;
                    *d = Self::random_diamond();
                    break;
                }
            }
        }

        // Searchlight detection (shadow pads protect you!)
        let catch_sq = (LIGHT_RADIUS - PLAYER_RADIUS * 0.3).powi(2);
        for b in &mut self.burglars {
            if !b.alive || Self::in_shadow(b.x, b.y) {
                continue;
            }
            let spotted = self
                .lights
                .iter()
                .any(|l| (b.x - l.x).powi(2) + (b.y - l.y).powi(2) <= catch_sq);
            if spotted {
                b.alive = false;
                outbox.send_to(
                    b.id.clone(),
                    ServerMsg::wait("BUSTED BY SEARCHLIGHT!\nWatch the heist on TV!"),
                );
            }
        }

        if self.initial_players > 0 && self.alive_count() == 0 {
            self.finish_linger = Some(FINISH_LINGER_SECS);
        }

        false
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Heist complete! Check the loot."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.burglars
            .iter()
            .map(|b| {
                let mut pts = (b.survived_secs * 3.0).round() as i32 + (b.gems as i32) * 35;
                if b.alive {
                    pts += 60;
                }
                (b.id.clone(), pts.min(240))
            })
            .collect()
    }

    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        // 4 corner shadow safe pads
        let rects: Vec<ArenaRect> = SHADOW_PADS
            .iter()
            .map(|&(px, py)| ArenaRect {
                x: px,
                y: py,
                w: PAD_SIZE,
                h: PAD_SIZE,
                rgb: (0.10, 0.14, 0.28),
                border_rgb: Some((0.28, 0.42, 0.78)),
                label: Some("SAFE".to_string()),
            })
            .collect();

        let mut entities = Vec::new();

        // Sweeping golden searchlights
        for l in &self.lights {
            entities.push(ArenaEntity {
                x: l.x,
                y: l.y,
                radius: LIGHT_RADIUS,
                rgb: (0.48, 0.42, 0.10),
                label: None,
                is_circle: true,
                border_rgb: Some((0.98, 0.88, 0.30)),
            });
        }

        // Cyan diamond gems
        for d in &self.diamonds {
            entities.push(ArenaEntity {
                x: d.x,
                y: d.y,
                radius: GEM_RADIUS,
                rgb: (0.20, 0.88, 0.96),
                label: Some("GEM".to_string()),
                is_circle: false,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }

        // Alive burglars
        for b in &self.burglars {
            if !b.alive {
                continue;
            }
            entities.push(ArenaEntity {
                x: b.x,
                y: b.y,
                radius: PLAYER_RADIUS,
                rgb: b.rgb,
                label: Some(format!("{} ({})", b.name, b.gems)),
                is_circle: true,
                border_rgb: Some(if Self::in_shadow(b.x, b.y) {
                    (0.35, 0.65, 1.0)
                } else {
                    (1.0, 1.0, 1.0)
                }),
            });
        }

        let alive = self.alive_count();
        TvView {
            headline: "VAULT HEIST!".to_string(),
            subtext: format!(
                "Steal cyan GEMs (+40) & hide on blue SAFE pads from searchlights!  ({alive} free)"
            ),
            banner_rgb: (0.14, 0.16, 0.34),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.04, 0.05, 0.09),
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

    #[test]
    fn vault_heist_shadow_pad_protects_while_exposed_is_busted() {
        let mut game = SpotlightStealth::new();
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
        // p1 stays in corner shadow pad (0.16, 0.16); p2 stands in the open under light 0
        game.burglars[1].x = 0.40;
        game.burglars[1].y = 0.45;
        game.lights[0].x = 0.40;
        game.lights[0].y = 0.45;

        game.update(0.05, &mut outbox);
        assert!(game.burglars[0].alive);
        assert!(!game.burglars[1].alive);
    }
}
