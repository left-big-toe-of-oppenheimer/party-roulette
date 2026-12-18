//! Microgame: "Paint Turf" (Splatoon-style 6x6 2D Turf War).
//! Move across the 6x6 tile grid to paint tiles in your color!
//! Tap SPLASH! on your phone to blast a 3x3 burst of paint around you.
//! Most painted tiles at the buzzer wins!

use crate::games::{ArenaEntity, ArenaRect, ArenaVisualCue, Microgame, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const ROUND_SECS: f32 = 18.0;
const GRID: usize = 6;
const CELL: f32 = 1.0 / (GRID as f32);
const PLAYER_RADIUS: f32 = 0.032;
const MOVE_SPEED: f32 = 0.40;
const SPLASH_COOLDOWN: f32 = 1.6;

#[derive(Debug, Clone)]
struct Painter {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    splash_cd: f32,
    splash_flash: f32,
}

pub struct PaintTurf {
    /// Owner index into `painters` for each of the 36 tiles.
    tiles: [Option<usize>; GRID * GRID],
    painters: Vec<Painter>,
}

impl PaintTurf {
    pub fn new() -> Self {
        Self {
            tiles: [None; GRID * GRID],
            painters: Vec::new(),
        }
    }

    fn cell_of(x: f32, y: f32) -> (usize, usize) {
        let col = ((x * GRID as f32) as usize).min(GRID - 1);
        let row = ((y * GRID as f32) as usize).min(GRID - 1);
        (col, row)
    }

    fn paint_splash(&mut self, idx: usize) {
        let (col, row) = Self::cell_of(self.painters[idx].x, self.painters[idx].y);
        for dr in -1_i32..=1 {
            for dc in -1_i32..=1 {
                let nr = row as i32 + dr;
                let nc = col as i32 + dc;
                if nr >= 0 && nr < GRID as i32 && nc >= 0 && nc < GRID as i32 {
                    self.tiles[(nr as usize) * GRID + (nc as usize)] = Some(idx);
                }
            }
        }
    }

    fn tile_count(&self, idx: usize) -> usize {
        self.tiles.iter().filter(|&&o| o == Some(idx)).count()
    }
}

impl Default for PaintTurf {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for PaintTurf {
    fn arena_visual_cue(&self) -> ArenaVisualCue {
        let painted = self.tiles.iter().filter(|owner| owner.is_some()).count();
        ArenaVisualCue::Ink {
            coverage: painted as f32 / self.tiles.len() as f32,
        }
    }

    fn name(&self) -> &'static str {
        "PAINT TURF"
    }

    fn phone_mode(&self) -> &'static str {
        "pad"
    }

    fn duration_secs(&self) -> f32 {
        ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.tiles = [None; GRID * GRID];
        self.painters.clear();

        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let angle = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = if n == 1 { 0.0 } else { 0.30 };
            let x = (0.5 + angle.cos() * r).clamp(0.08, 0.92);
            let y = (0.5 + angle.sin() * r).clamp(0.08, 0.92);
            self.painters.push(Painter {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x,
                y,
                ix: 0.0,
                iy: 0.0,
                splash_cd: 0.0,
                splash_flash: 0.0,
            });
            let (col, row) = Self::cell_of(x, y);
            self.tiles[row * GRID + col] = Some(i);
        }

        outbox.broadcast(ServerMsg::pad(
            "Paint the floor in your color! Tap SPLASH! for a 3x3 burst!",
            "SPLASH!",
        ));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(idx) = self.painters.iter().position(|p| p.id == *id) else {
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
            self.painters[idx].ix = ix;
            self.painters[idx].iy = iy;
        }
        if json.get("dash").and_then(|v| v.as_bool()) == Some(true)
            && self.painters[idx].splash_cd <= 0.0
        {
            self.painters[idx].splash_cd = SPLASH_COOLDOWN;
            self.painters[idx].splash_flash = 0.25;
            self.paint_splash(idx);
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(p) = self.painters.iter_mut().find(|p| p.id == *id) {
            p.ix = 0.0;
            p.iy = 0.0;
        }
    }

    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        for idx in 0..self.painters.len() {
            let p = &mut self.painters[idx];
            p.splash_cd = (p.splash_cd - dt).max(0.0);
            p.splash_flash = (p.splash_flash - dt).max(0.0);
            p.x = (p.x + p.ix * MOVE_SPEED * dt).clamp(0.04, 0.96);
            p.y = (p.y + p.iy * MOVE_SPEED * dt).clamp(0.04, 0.96);
            let (col, row) = Self::cell_of(p.x, p.y);
            self.tiles[row * GRID + col] = Some(idx);
        }
        false
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Paint dried! Counting turf on TV..."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let max_tiles = (0..self.painters.len())
            .map(|i| self.tile_count(i))
            .max()
            .unwrap_or(0);

        self.painters
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let count = self.tile_count(i);
                let mut pts = (count as i32) * 6;
                if max_tiles > 0 && count == max_tiles {
                    pts += 40;
                }
                (p.id.clone(), pts)
            })
            .collect()
    }

    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut rects = Vec::with_capacity(GRID * GRID);
        for row in 0..GRID {
            for col in 0..GRID {
                let (rgb, border) = match self.tiles[row * GRID + col] {
                    Some(idx) => {
                        let c = self.painters[idx].rgb;
                        ((c.0 * 0.80, c.1 * 0.80, c.2 * 0.80), Some(c))
                    }
                    None => ((0.14, 0.15, 0.22), Some((0.22, 0.24, 0.34))),
                };
                rects.push(ArenaRect {
                    x: (col as f32 + 0.5) * CELL,
                    y: (row as f32 + 0.5) * CELL,
                    w: CELL - 0.010,
                    h: CELL - 0.010,
                    rgb,
                    border_rgb: border,
                    label: None,
                });
            }
        }

        let entities = self
            .painters
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let count = self.tile_count(i);
                ArenaEntity {
                    x: p.x,
                    y: p.y,
                    radius: if p.splash_flash > 0.0 {
                        PLAYER_RADIUS * 1.35
                    } else {
                        PLAYER_RADIUS
                    },
                    rgb: p.rgb,
                    label: Some(format!("{} ({count})", p.name)),
                    is_circle: true,
                    border_rgb: Some((1.0, 1.0, 1.0)),
                }
            })
            .collect();

        TvView {
            headline: "PAINT TURF!".to_string(),
            subtext: "Cover the 6x6 board in your color — tap SPLASH! for a 3x3 burst!".to_string(),
            banner_rgb: (0.24, 0.18, 0.48),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.06, 0.06, 0.10),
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
    use std::collections::HashMap;

    #[test]
    fn paint_turf_splash_paints_3x3_and_scores() {
        let mut game = PaintTurf::new();
        let mut outbox = Outbox::default();
        let players = vec![PlayerSnapshot {
            id: "p1".into(),
            name: "Alice".into(),
            color_rgb: (1.0, 0.0, 0.0),
            color_hex: "#ff0000",
            connected: true,
        }];

        game.on_enter(&players, &mut outbox);
        game.painters[0].x = 0.5;
        game.painters[0].y = 0.5;
        game.on_input(&"p1".into(), &json!({"dash": true}), &mut outbox);

        assert_eq!(game.tile_count(0), 9);
        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        assert_eq!(scores["p1"], 94); // 9*6 + 40 leader bonus
    }
}
