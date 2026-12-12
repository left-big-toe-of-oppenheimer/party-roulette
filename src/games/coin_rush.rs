//! Microgame: "Coin Rush" (2D Treasure Grab & Steal).
//! Real-time 2D arena using the phone thumbstick + STEAL! dash button.
//! Grab gold coins (+15) and rare ruby gems (+50), or dash into rivals to steal
//! coins right out of their pocket!

use rand::RngExt;

use crate::games::{ArenaEntity, Microgame, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const ROUND_SECS: f32 = 18.0;
const PLAYER_RADIUS: f32 = 0.038;
const COIN_RADIUS: f32 = 0.022;
const GEM_RADIUS: f32 = 0.028;
const MOVE_ACCEL: f32 = 1.55;
const DASH_IMPULSE: f32 = 0.70;
const DASH_COOLDOWN: f32 = 0.95;
const DASH_ACTIVE_SECS: f32 = 0.24;
const STEAL_COOLDOWN: f32 = 0.85;
const COIN_COUNT: usize = 6;

#[derive(Debug, Clone)]
struct Thief {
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
    steal_cd: f32,
    pts: i32,
}

#[derive(Debug, Clone)]
struct Loot {
    x: f32,
    y: f32,
    is_gem: bool,
}

pub struct CoinRush {
    thieves: Vec<Thief>,
    loot: Vec<Loot>,
    gem_timer: f32,
}

impl CoinRush {
    pub fn new() -> Self {
        Self {
            thieves: Vec::new(),
            loot: Vec::new(),
            gem_timer: 4.0,
        }
    }

    fn random_loot(is_gem: bool) -> Loot {
        let mut rng = rand::rng();
        Loot {
            x: rng.random_range(0.10..=0.90),
            y: rng.random_range(0.10..=0.90),
            is_gem,
        }
    }
}

impl Default for CoinRush {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for CoinRush {
    fn name(&self) -> &'static str {
        "COIN RUSH"
    }

    fn phone_mode(&self) -> &'static str {
        "pad"
    }

    fn duration_secs(&self) -> f32 {
        ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.thieves.clear();
        self.loot.clear();
        self.gem_timer = 4.5;

        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let angle = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = if n == 1 { 0.0 } else { 0.30 };
            self.thieves.push(Thief {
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
                steal_cd: 0.0,
                pts: 0,
            });
        }

        for _ in 0..COIN_COUNT {
            self.loot.push(Self::random_loot(false));
        }

        outbox.broadcast(ServerMsg::pad(
            "Grab coins & gems, or dash into friends to STEAL!",
            "STEAL!",
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(t) = self.thieves.iter_mut().find(|t| t.id == *id) else {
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
        if json.get("dash").and_then(|v| v.as_bool()) == Some(true) && t.dash_cd <= 0.0 {
            t.vx += t.fx * DASH_IMPULSE;
            t.vy += t.fy * DASH_IMPULSE;
            t.dash_cd = DASH_COOLDOWN;
            t.dash_active = DASH_ACTIVE_SECS;
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(t) = self.thieves.iter_mut().find(|t| t.id == *id) {
            t.ix = 0.0;
            t.iy = 0.0;
        }
    }

    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        self.gem_timer -= dt;
        if self.gem_timer <= 0.0 {
            self.gem_timer = 5.0;
            if self.loot.iter().filter(|l| l.is_gem).count() < 2 {
                self.loot.push(Self::random_loot(true));
            }
        }

        let damping = (-4.8 * dt).exp();
        for t in &mut self.thieves {
            t.dash_cd = (t.dash_cd - dt).max(0.0);
            t.dash_active = (t.dash_active - dt).max(0.0);
            t.steal_cd = (t.steal_cd - dt).max(0.0);
            t.vx = (t.vx + t.ix * MOVE_ACCEL * dt) * damping;
            t.vy = (t.vy + t.iy * MOVE_ACCEL * dt) * damping;
            t.x = (t.x + t.vx * dt).clamp(0.05, 0.95);
            t.y = (t.y + t.vy * dt).clamp(0.05, 0.95);
        }

        // Collect coins and ruby gems
        let mut i = 0;
        while i < self.loot.len() {
            let r = if self.loot[i].is_gem {
                GEM_RADIUS
            } else {
                COIN_RADIUS
            };
            let hit_sq = (PLAYER_RADIUS + r).powi(2);
            let mut collected = false;
            for t in &mut self.thieves {
                let d2 = (t.x - self.loot[i].x).powi(2) + (t.y - self.loot[i].y).powi(2);
                if d2 <= hit_sq {
                    t.pts += if self.loot[i].is_gem { 50 } else { 15 };
                    collected = true;
                    break;
                }
            }
            if collected {
                if self.loot[i].is_gem {
                    self.loot.swap_remove(i);
                    continue;
                } else {
                    self.loot[i] = Self::random_loot(false);
                }
            }
            i += 1;
        }

        // Player-player bump & dash-steal!
        let min_dist = PLAYER_RADIUS * 2.0;
        let len = self.thieves.len();
        for a in 0..len {
            for b in (a + 1)..len {
                let dx = self.thieves[b].x - self.thieves[a].x;
                let dy = self.thieves[b].y - self.thieves[a].y;
                let d2 = dx * dx + dy * dy;
                if d2 < min_dist * min_dist && d2 > 1e-6 {
                    let dist = d2.sqrt();
                    let nx = dx / dist;
                    let ny = dy / dist;
                    let overlap = (min_dist - dist) * 0.5;
                    self.thieves[a].x -= nx * overlap;
                    self.thieves[a].y -= ny * overlap;
                    self.thieves[b].x += nx * overlap;
                    self.thieves[b].y += ny * overlap;

                    self.thieves[a].vx -= nx * 0.30;
                    self.thieves[a].vy -= ny * 0.30;
                    self.thieves[b].vx += nx * 0.30;
                    self.thieves[b].vy += ny * 0.30;

                    if self.thieves[a].dash_active > 0.0
                        && self.thieves[b].steal_cd <= 0.0
                        && self.thieves[b].pts >= 15
                    {
                        self.thieves[b].pts -= 15;
                        self.thieves[a].pts += 15;
                        self.thieves[b].steal_cd = STEAL_COOLDOWN;
                    } else if self.thieves[b].dash_active > 0.0
                        && self.thieves[a].steal_cd <= 0.0
                        && self.thieves[a].pts >= 15
                    {
                        self.thieves[a].pts -= 15;
                        self.thieves[b].pts += 15;
                        self.thieves[a].steal_cd = STEAL_COOLDOWN;
                    }
                }
            }
        }

        false
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Vault closed! Check the scoreboard."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.thieves
            .iter()
            .map(|t| (t.id.clone(), t.pts))
            .collect()
    }

    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();

        for l in &self.loot {
            if l.is_gem {
                entities.push(ArenaEntity {
                    x: l.x,
                    y: l.y,
                    radius: GEM_RADIUS,
                    rgb: (0.95, 0.20, 0.55),
                    label: Some("GEM".to_string()),
                    is_circle: false,
                    border_rgb: Some((1.0, 0.85, 0.95)),
                });
            } else {
                entities.push(ArenaEntity {
                    x: l.x,
                    y: l.y,
                    radius: COIN_RADIUS,
                    rgb: (0.98, 0.82, 0.14),
                    label: Some("$".to_string()),
                    is_circle: true,
                    border_rgb: Some((1.0, 0.96, 0.65)),
                });
            }
        }

        for t in &self.thieves {
            entities.push(ArenaEntity {
                x: t.x,
                y: t.y,
                radius: PLAYER_RADIUS,
                rgb: t.rgb,
                label: Some(format!("{} (${})", t.name, t.pts)),
                is_circle: true,
                border_rgb: Some(if t.dash_active > 0.0 {
                    (0.98, 0.85, 0.20)
                } else {
                    (1.0, 1.0, 1.0)
                }),
            });
        }

        TvView {
            headline: "COIN RUSH!".to_string(),
            subtext: "Grab $ coins (+15) & ruby GEMs (+50) — dash into rivals to STEAL!".to_string(),
            banner_rgb: (0.42, 0.30, 0.08),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.06, 0.07, 0.12),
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
    fn coin_rush_collects_and_steals() {
        let mut game = CoinRush::new();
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
        // Give Bob 30 pts, collide Alice dashing into Bob
        game.thieves[1].pts = 30;
        game.thieves[0].x = 0.5;
        game.thieves[0].y = 0.5;
        game.thieves[0].dash_active = 0.2;
        game.thieves[1].x = 0.52;
        game.thieves[1].y = 0.5;
        game.loot.clear();

        game.update(0.05, &mut outbox);
        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert_eq!(scores["p1"], 15);
        assert_eq!(scores["p2"], 15);
    }
}
