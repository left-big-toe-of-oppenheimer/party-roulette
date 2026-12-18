//! Microgame: "Floor Is Lava" (2D 5x5 Collapsing Tile Grid).
//! Tiles crack (YELLOW warning) then collapse into RED LAVA!
//! Steer onto safe tiles — or hit LEAP! to jump across a lava gap!

use rand::RngExt;

use crate::games::{ArenaEntity, ArenaRect, ArenaVisualCue, Microgame, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const ROUND_SECS: f32 = 18.0;
const GRID: usize = 5;
const CELL: f32 = 1.0 / (GRID as f32);
const PLAYER_RADIUS: f32 = 0.034;
const MOVE_SPEED: f32 = 0.36;
const LEAP_SECS: f32 = 0.34;
const LEAP_COOLDOWN: f32 = 1.6;
const WARN_SECS: f32 = 1.3;
const LAVA_SECS: f32 = 3.8;
const FINISH_LINGER_SECS: f32 = 1.3;

#[derive(Debug, Clone, Copy, PartialEq)]
enum TileState {
    Safe,
    Warning(f32),
    Lava(f32),
}

#[derive(Debug, Clone)]
struct Jumper {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    leap_active: f32,
    leap_cd: f32,
    alive: bool,
    survived_secs: f32,
}

pub struct LavaTiles {
    tiles: [TileState; GRID * GRID],
    jumpers: Vec<Jumper>,
    elapsed: f32,
    wave_timer: f32,
    finish_linger: Option<f32>,
    initial_players: usize,
}

impl LavaTiles {
    pub fn new() -> Self {
        Self {
            tiles: [TileState::Safe; GRID * GRID],
            jumpers: Vec::new(),
            elapsed: 0.0,
            wave_timer: 1.0,
            finish_linger: None,
            initial_players: 0,
        }
    }

    fn trigger_cracks(&mut self) {
        let mut rng = rand::rng();
        let safe_indices: Vec<usize> = self
            .tiles
            .iter()
            .enumerate()
            .filter(|(_, s)| matches!(s, TileState::Safe))
            .map(|(i, _)| i)
            .collect();
        // Always keep at least 6 safe tiles so the board stays playable
        let can_crack = safe_indices.len().saturating_sub(6).min(3);
        let mut pool = safe_indices;
        for _ in 0..can_crack {
            if pool.is_empty() {
                break;
            }
            let pick = rng.random_range(0..pool.len());
            let idx = pool.swap_remove(pick);
            self.tiles[idx] = TileState::Warning(WARN_SECS);
        }
    }

    fn tile_at(&self, x: f32, y: f32) -> TileState {
        let col = ((x * GRID as f32) as usize).min(GRID - 1);
        let row = ((y * GRID as f32) as usize).min(GRID - 1);
        self.tiles[row * GRID + col]
    }

    fn alive_count(&self) -> usize {
        self.jumpers.iter().filter(|j| j.alive).count()
    }
}

impl Default for LavaTiles {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for LavaTiles {
    fn arena_visual_cue(&self) -> ArenaVisualCue {
        let warning_index = self
            .tiles
            .iter()
            .position(|tile| matches!(tile, TileState::Warning(_)));
        let warning_count = self
            .tiles
            .iter()
            .filter(|tile| matches!(tile, TileState::Warning(_)))
            .count();
        let source = warning_index
            .map(|i| ((i % GRID) as f32 + 0.5, (i / GRID) as f32 + 0.5))
            .map(|(x, y)| (x / GRID as f32, y / GRID as f32))
            .unwrap_or((0.5, 0.5));
        ArenaVisualCue::Heat {
            source,
            warning_strength: warning_count as f32 / (GRID * GRID) as f32,
        }
    }

    fn name(&self) -> &'static str {
        "FLOOR IS LAVA"
    }

    fn phone_mode(&self) -> &'static str {
        "pad"
    }

    fn duration_secs(&self) -> f32 {
        ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.tiles = [TileState::Safe; GRID * GRID];
        self.jumpers.clear();
        self.elapsed = 0.0;
        self.wave_timer = 0.8;
        self.finish_linger = None;
        self.initial_players = players.len();

        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let angle = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = if n == 1 { 0.0 } else { 0.22 };
            self.jumpers.push(Jumper {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + angle.cos() * r,
                y: 0.5 + angle.sin() * r,
                ix: 0.0,
                iy: 0.0,
                leap_active: 0.0,
                leap_cd: 0.0,
                alive: true,
                survived_secs: 0.0,
            });
        }

        outbox.broadcast(ServerMsg::pad(
            "Stay off red LAVA tiles — tap LEAP! to jump gaps!",
            "LEAP!",
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(j) = self.jumpers.iter_mut().find(|j| j.id == *id && j.alive) else {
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
            j.ix = ix;
            j.iy = iy;
        }
        if json.get("dash").and_then(|v| v.as_bool()) == Some(true) && j.leap_cd <= 0.0 {
            j.leap_active = LEAP_SECS;
            j.leap_cd = LEAP_COOLDOWN;
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(j) = self.jumpers.iter_mut().find(|j| j.id == *id) {
            j.ix = 0.0;
            j.iy = 0.0;
        }
    }

    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(linger) = &mut self.finish_linger {
            *linger -= dt;
            return *linger <= 0.0;
        }

        self.elapsed += dt;
        self.wave_timer -= dt;
        if self.wave_timer <= 0.0 {
            self.trigger_cracks();
            let progress = (self.elapsed / ROUND_SECS).clamp(0.0, 1.0);
            self.wave_timer = 1.45 - progress * 0.65;
        }

        // Update tiles
        for tile in &mut self.tiles {
            *tile = match *tile {
                TileState::Safe => TileState::Safe,
                TileState::Warning(t) => {
                    if t - dt <= 0.0 {
                        TileState::Lava(LAVA_SECS)
                    } else {
                        TileState::Warning(t - dt)
                    }
                }
                TileState::Lava(t) => {
                    if t - dt <= 0.0 {
                        TileState::Safe
                    } else {
                        TileState::Lava(t - dt)
                    }
                }
            };
        }

        // Move jumpers & check lava burns
        for j in &mut self.jumpers {
            if !j.alive {
                continue;
            }
            j.survived_secs += dt;
            j.leap_active = (j.leap_active - dt).max(0.0);
            j.leap_cd = (j.leap_cd - dt).max(0.0);
            let speed = if j.leap_active > 0.0 {
                MOVE_SPEED * 1.45
            } else {
                MOVE_SPEED
            };
            j.x = (j.x + j.ix * speed * dt).clamp(0.04, 0.96);
            j.y = (j.y + j.iy * speed * dt).clamp(0.04, 0.96);
        }

        for i in 0..self.jumpers.len() {
            if !self.jumpers[i].alive || self.jumpers[i].leap_active > 0.0 {
                continue;
            }
            if matches!(self.tile_at(self.jumpers[i].x, self.jumpers[i].y), TileState::Lava(_)) {
                self.jumpers[i].alive = false;
                outbox.send_to(
                    self.jumpers[i].id.clone(),
                    ServerMsg::wait("BURNED IN LAVA!\nWatch the survivors on TV!"),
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
        outbox.broadcast(ServerMsg::wait("Lava cooled! Check the scoreboard."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.jumpers
            .iter()
            .map(|j| {
                let mut pts = (j.survived_secs * 5.0).round() as i32;
                if j.alive {
                    pts += 100;
                }
                (j.id.clone(), pts)
            })
            .collect()
    }

    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut rects = Vec::with_capacity(GRID * GRID);
        for row in 0..GRID {
            for col in 0..GRID {
                let (rgb, border) = match self.tiles[row * GRID + col] {
                    TileState::Safe => ((0.16, 0.19, 0.28), Some((0.26, 0.30, 0.42))),
                    TileState::Warning(_) => ((0.92, 0.72, 0.12), Some((1.0, 0.92, 0.45))),
                    TileState::Lava(_) => ((0.88, 0.18, 0.12), Some((1.0, 0.55, 0.15))),
                };
                rects.push(ArenaRect {
                    x: (col as f32 + 0.5) * CELL,
                    y: (row as f32 + 0.5) * CELL,
                    w: CELL - 0.012,
                    h: CELL - 0.012,
                    rgb,
                    border_rgb: border,
                    label: None,
                });
            }
        }

        let mut entities = Vec::new();
        for j in &self.jumpers {
            if !j.alive {
                continue;
            }
            let leaping = j.leap_active > 0.0;
            entities.push(ArenaEntity {
                x: j.x,
                y: j.y,
                radius: if leaping {
                    PLAYER_RADIUS * 1.25
                } else {
                    PLAYER_RADIUS
                },
                rgb: j.rgb,
                label: Some(j.name.clone()),
                is_circle: true,
                border_rgb: Some(if leaping {
                    (0.45, 0.95, 1.0)
                } else {
                    (1.0, 1.0, 1.0)
                }),
            });
        }

        let alive = self.alive_count();
        TvView {
            headline: "FLOOR IS LAVA!".to_string(),
            subtext: format!("Avoid YELLOW cracking & RED lava tiles!  ({alive} alive)"),
            banner_rgb: (0.56, 0.18, 0.10),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.06, 0.04, 0.04),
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
    fn lava_tiles_burns_grounded_player_but_leap_saves() {
        let mut game = LavaTiles::new();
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
        // Turn center tile (2, 2) into Lava
        game.tiles[2 * GRID + 2] = TileState::Lava(3.0);
        game.jumpers[0].x = 0.5;
        game.jumpers[0].y = 0.5;
        game.jumpers[1].x = 0.5;
        game.jumpers[1].y = 0.5;

        // p1 leaps over lava; p2 stays grounded
        game.on_input(&"p1".into(), &json!({"dash": true}), &mut outbox);
        game.update(0.05, &mut outbox);

        assert!(game.jumpers[0].alive);
        assert!(!game.jumpers[1].alive);
    }
}
