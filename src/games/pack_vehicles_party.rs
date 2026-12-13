//! Vehicles, Sports & Party Expansion Pack — 8 new minigames:
//! SPORTS & VEHICLES:
//! 1. DriftCircuit      — Top-down oval drift racing with tire slip & checkpoint laps
//! 2. VolleyballGravity — Side-view beach volleyball with floaty ball & SPIKE! slams
//! 3. CurlingStones     — Slide granite stones toward bullseye; tap SWEEP! to cut ice friction
//! 4. DemolitionDerby   — Armored cars with front-bumper ramming BOOST! & KOs
//!
//! RHYTHM, MEMORY & PARTY:
//! 5. PassTheBeat       — Accelerating beat pulse; tap on the flash as BPM climbs!
//! 6. CopycatDance      — Watch 4-step directional dance moves (UP/DOWN/LEFT/RIGHT) & repeat
//! 7. AuctionHouse      — Mystery treasure chests with range hints; bid LOW/MED/HIGH/PASS
//! 8. HotTakeCourt      — Spicy party hot takes; vote AGREE or DISAGREE with the majority!

use std::collections::{HashMap, HashSet};

use rand::RngExt;
use rand::seq::SliceRandom;

use crate::games::{ArenaEntity, ArenaRect, BotHint, Microgame, TvArena, TvEntry, TvSpotlight, TvView};
use crate::net::{Choice, PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

fn parse_stick(json: &serde_json::Value) -> Option<(f32, f32)> {
    let x = json.get("dx").and_then(|v| v.as_f64())? as f32;
    let y = json.get("dy").and_then(|v| v.as_f64())? as f32;
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let len = (x * x + y * y).sqrt();
    if len > 1.0 {
        Some((x / len, y / len))
    } else {
        Some((x, y))
    }
}

fn is_action(json: &serde_json::Value) -> bool {
    json.get("dash").and_then(|v| v.as_bool()) == Some(true)
}

// ===========================================================================
// 1. DRIFT CIRCUIT (Top-Down Tire-Slip Racing + Checkpoint Gates)
// ===========================================================================

#[derive(Debug, Clone)]
struct Car {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    ix: f32,
    iy: f32,
    gate: usize,
    boost_cd: f32,
    pts: i32,
}

const GATES: [(f32, f32); 4] = [(0.50, 0.16), (0.84, 0.50), (0.50, 0.84), (0.16, 0.50)];

pub struct DriftCircuit {
    cars: Vec<Car>,
}

impl DriftCircuit {
    pub fn new() -> Self {
        Self { cars: Vec::new() }
    }
}

impl Default for DriftCircuit {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for DriftCircuit {
    fn name(&self) -> &'static str {
        "DRIFT CIRCUIT"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.cars.clear();
        for (i, p) in players.iter().enumerate() {
            self.cars.push(Car {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.24 + (i as f32 % 3.0) * 0.06,
                y: 0.20 + (i as f32 / 3.0).floor() * 0.06,
                vx: 0.0,
                vy: 0.0,
                ix: 0.0,
                iy: 0.0,
                gate: 0,
                boost_cd: 0.0,
                pts: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Drift clockwise through TOP -> RIGHT -> BOTTOM -> LEFT gates (+30)!",
            "DRIFT!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(c) = self.cars.iter_mut().find(|c| c.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            c.ix = ix;
            c.iy = iy;
        }
        if is_action(json) && c.boost_cd <= 0.0 {
            c.boost_cd = 1.1;
            c.vx += c.ix * 0.55;
            c.vy += c.iy * 0.55;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(c) = self.cars.iter_mut().find(|c| c.id == *id) {
            c.ix = 0.0;
            c.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        let slip = (-2.1 * dt).exp(); // low drag -> juicy tire drift!
        for c in &mut self.cars {
            c.boost_cd = (c.boost_cd - dt).max(0.0);
            c.vx = c.vx * slip + c.ix * 0.95 * dt;
            c.vy = c.vy * slip + c.iy * 0.95 * dt;
            c.x = (c.x + c.vx * dt).clamp(0.06, 0.94);
            c.y = (c.y + c.vy * dt).clamp(0.06, 0.94);
            let (gx, gy) = GATES[c.gate];
            if (c.x - gx).powi(2) + (c.y - gy).powi(2) <= 0.11_f32.powi(2) {
                c.gate = (c.gate + 1) % GATES.len();
                c.pts = (c.pts + 30).min(240);
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Checkered flag! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.cars.iter().map(|c| (c.id.clone(), c.pts)).collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut rects = vec![ArenaRect {
            x: 0.50,
            y: 0.50,
            w: 0.36,
            h: 0.36,
            rgb: (0.14, 0.38, 0.20),
            border_rgb: Some((0.95, 0.95, 0.95)),
            label: Some("INFIELD".into()),
        }];
        for (i, &(gx, gy)) in GATES.iter().enumerate() {
            rects.push(ArenaRect {
                x: gx,
                y: gy,
                w: 0.14,
                h: 0.10,
                rgb: (0.92, 0.76, 0.16),
                border_rgb: Some((1.0, 1.0, 1.0)),
                label: Some(format!("G{}", i + 1)),
            });
        }
        let entities = self
            .cars
            .iter()
            .map(|c| ArenaEntity {
                x: c.x,
                y: c.y,
                radius: 0.030,
                rgb: c.rgb,
                label: Some(format!("{} ({})", c.name, c.pts)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            })
            .collect();
        TvView {
            headline: "DRIFT CIRCUIT!".to_string(),
            subtext: "Drift clockwise G1 -> G2 -> G3 -> G4 (+30 per gate)!".to_string(),
            banner_rgb: (0.20, 0.24, 0.32),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.16, 0.17, 0.20),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 2. VOLLEYBALL GRAVITY (Side-View Floaty Beach Volleyball + SPIKE!)
// ===========================================================================

#[derive(Debug, Clone)]
struct VolleyPlayer {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    vy: f32,
    ix: f32,
    side: i8, // -1 left, +1 right
    pts: i32,
}

pub struct VolleyballGravity {
    players: Vec<VolleyPlayer>,
    bx: f32,
    by: f32,
    bvx: f32,
    bvy: f32,
    last_hit: Option<PlayerId>,
}

impl VolleyballGravity {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            bx: 0.5,
            by: 0.22,
            bvx: 0.22,
            bvy: 0.0,
            last_hit: None,
        }
    }
    fn reset_ball(&mut self) {
        self.bx = 0.5;
        self.by = 0.22;
        self.bvx = if rand::rng().random_bool(0.5) { 0.24 } else { -0.24 };
        self.bvy = -0.15;
    }
}

impl Default for VolleyballGravity {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for VolleyballGravity {
    fn name(&self) -> &'static str {
        "VOLLEYBALL GRAVITY"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players.clear();
        self.last_hit = None;
        self.reset_ball();
        for (i, p) in players.iter().enumerate() {
            let side = if i % 2 == 0 { -1 } else { 1 };
            self.players.push(VolleyPlayer {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: if side < 0 { 0.25 } else { 0.75 },
                y: 0.84,
                vy: 0.0,
                ix: 0.0,
                side,
                pts: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Keep the ball up & SPIKE! it onto the rival side of the net (+55)!",
            "JUMP / SPIKE!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(p) = self.players.iter_mut().find(|p| p.id == *id) else {
            return;
        };
        if let Some((ix, _)) = parse_stick(json) {
            p.ix = ix;
        }
        if is_action(json) && p.y >= 0.82 {
            p.vy = -0.92;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(p) = self.players.iter_mut().find(|p| p.id == *id) {
            p.ix = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        for p in &mut self.players {
            p.vy += 1.95 * dt;
            p.y += p.vy * dt;
            if p.y > 0.84 {
                p.y = 0.84;
                p.vy = 0.0;
            }
            let (lo, hi) = if p.side < 0 { (0.06, 0.45) } else { (0.55, 0.94) };
            p.x = (p.x + p.ix * 0.44 * dt).clamp(lo, hi);

            let dx = self.bx - p.x;
            let dy = self.by - p.y;
            let dist = (dx * dx + dy * dy).sqrt().max(0.001);
            if dist < 0.072 {
                self.bvx = (dx / dist) * 0.58 + (if p.side < 0 { 0.25 } else { -0.25 });
                self.bvy = -0.78;
                self.last_hit = Some(p.id.clone());
            }
        }
        self.bvy += 0.82 * dt; // floaty beach ball gravity
        self.bx += self.bvx * dt;
        self.by += self.bvy * dt;
        if self.bx < 0.05 || self.bx > 0.95 {
            self.bvx = -self.bvx * 0.9;
            self.bx = self.bx.clamp(0.05, 0.95);
        }
        if self.by < 0.06 {
            self.by = 0.06;
            self.bvy = self.bvy.abs() * 0.8;
        }
        // Center net collision
        if (self.bx - 0.5).abs() < 0.035 && self.by > 0.54 {
            self.bvx = -self.bvx * 0.9;
            self.bx = if self.bx < 0.5 { 0.46 } else { 0.54 };
        }
        // Sand touch -> award points to scoring side!
        if self.by >= 0.88 {
            let landed_right = self.bx >= 0.5;
            for p in &mut self.players {
                if (landed_right && p.side < 0) || (!landed_right && p.side > 0) {
                    p.pts = (p.pts + 55).min(240);
                }
            }
            self.reset_ball();
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Match point! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players.iter().map(|p| (p.id.clone(), p.pts)).collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = vec![
            ArenaRect {
                x: 0.5,
                y: 0.93,
                w: 1.0,
                h: 0.12,
                rgb: (0.86, 0.74, 0.44),
                border_rgb: None,
                label: None,
            },
            ArenaRect {
                x: 0.5,
                y: 0.72,
                w: 0.028,
                h: 0.34,
                rgb: (0.95, 0.95, 0.98),
                border_rgb: None,
                label: None,
            },
        ];
        let mut entities = vec![ArenaEntity {
            x: self.bx,
            y: self.by,
            radius: 0.036,
            rgb: (0.98, 0.92, 0.25),
            label: None,
            is_circle: true,
            border_rgb: Some((1.0, 1.0, 1.0)),
        }];
        for p in &self.players {
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.034,
                rgb: p.rgb,
                label: Some(format!("{} ({})", p.name, p.pts)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "VOLLEYBALL GRAVITY!".to_string(),
            subtext: "Jump & spike the floaty beach ball onto the other side (+55)!".to_string(),
            banner_rgb: (0.14, 0.48, 0.68),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.10, 0.32, 0.56),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 3. CURLING STONES (Ice Friction + Tap SWEEP! + Closest to Button)
// ===========================================================================

#[derive(Debug, Clone)]
struct Stone {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    ix: f32,
    iy: f32,
    sweep: f32,
}

pub struct CurlingStones {
    stones: Vec<Stone>,
}

impl CurlingStones {
    pub fn new() -> Self {
        Self { stones: Vec::new() }
    }
}

impl Default for CurlingStones {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for CurlingStones {
    fn name(&self) -> &'static str {
        "CURLING STONES"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        16.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.stones.clear();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.stones.push(Stone {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.38,
                y: 0.5 + a.sin() * 0.38,
                vx: 0.0,
                vy: 0.0,
                ix: 0.0,
                iy: 0.0,
                sweep: 0.0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Slide onto the CENTER BULLSEYE! Tap SWEEP! to cut ice friction & bump rivals!",
            "SWEEP!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(s) = self.stones.iter_mut().find(|s| s.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            s.ix = ix;
            s.iy = iy;
        }
        if is_action(json) {
            s.sweep = 0.45;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(s) = self.stones.iter_mut().find(|s| s.id == *id) {
            s.ix = 0.0;
            s.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        for s in &mut self.stones {
            s.sweep = (s.sweep - dt).max(0.0);
            let drag = if s.sweep > 0.0 { (-0.35 * dt).exp() } else { (-1.65 * dt).exp() };
            s.vx = s.vx * drag + s.ix * 0.42 * dt;
            s.vy = s.vy * drag + s.iy * 0.42 * dt;
            s.x = (s.x + s.vx * dt).clamp(0.06, 0.94);
            s.y = (s.y + s.vy * dt).clamp(0.06, 0.94);
        }
        let n = self.stones.len();
        for i in 0..n {
            for j in (i + 1)..n {
                let dx = self.stones[j].x - self.stones[i].x;
                let dy = self.stones[j].y - self.stones[i].y;
                let dist = (dx * dx + dy * dy).sqrt().max(0.001);
                if dist < 0.072 {
                    let nx = dx / dist;
                    let ny = dy / dist;
                    let dvx = self.stones[i].vx - self.stones[j].vx;
                    let dvy = self.stones[i].vy - self.stones[j].vy;
                    let vn = (dvx * nx + dvy * ny).max(0.18);
                    self.stones[i].vx -= vn * nx;
                    self.stones[i].vy -= vn * ny;
                    self.stones[j].vx += vn * nx;
                    self.stones[j].vy += vn * ny;
                }
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("End measured! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let best_d = self
            .stones
            .iter()
            .map(|s| ((s.x - 0.5).powi(2) + (s.y - 0.5).powi(2)).sqrt())
            .fold(f32::MAX, f32::min);
        self.stones
            .iter()
            .map(|s| {
                let d = ((s.x - 0.5).powi(2) + (s.y - 0.5).powi(2)).sqrt();
                let mut pts = (180.0 - d * 360.0).round().clamp(15.0, 180.0) as i32;
                if (d - best_d).abs() < 0.015 {
                    pts += 45;
                }
                (s.id.clone(), pts)
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = vec![
            ArenaEntity {
                x: 0.5,
                y: 0.5,
                radius: 0.22,
                rgb: (0.18, 0.44, 0.80),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            },
            ArenaEntity {
                x: 0.5,
                y: 0.5,
                radius: 0.11,
                rgb: (0.86, 0.22, 0.24),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            },
        ];
        for s in &self.stones {
            entities.push(ArenaEntity {
                x: s.x,
                y: s.y,
                radius: 0.036,
                rgb: s.rgb,
                label: Some(s.name.clone()),
                is_circle: true,
                border_rgb: Some(if s.sweep > 0.0 { (0.30, 0.95, 1.0) } else { (1.0, 1.0, 1.0) }),
            });
        }
        TvView {
            headline: "CURLING STONES!".to_string(),
            subtext: "Finish closest to the center BULLSEYE! Tap SWEEP! to glide farther!".to_string(),
            banner_rgb: (0.18, 0.40, 0.62),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.76, 0.86, 0.94),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 4. DEMOLITION DERBY (Front-Bumper Ramming Cars + HP)
// ===========================================================================

#[derive(Debug, Clone)]
struct DerbyCar {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    ix: f32,
    iy: f32,
    boost_cd: f32,
    shield: f32,
    rams: u32,
}

pub struct DemolitionDerby {
    cars: Vec<DerbyCar>,
}

impl DemolitionDerby {
    pub fn new() -> Self {
        Self { cars: Vec::new() }
    }
}

impl Default for DemolitionDerby {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for DemolitionDerby {
    fn name(&self) -> &'static str {
        "DEMOLITION DERBY"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.cars.clear();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.cars.push(DerbyCar {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.30,
                y: 0.5 + a.sin() * 0.30,
                vx: 0.0,
                vy: 0.0,
                ix: 0.0,
                iy: 0.0,
                boost_cd: 0.0,
                shield: 0.5,
                rams: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Build speed & RAM! rivals head-on with BOOST! (+45 per wreck)!",
            "BOOST!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(c) = self.cars.iter_mut().find(|c| c.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            c.ix = ix;
            c.iy = iy;
        }
        if is_action(json) && c.boost_cd <= 0.0 {
            c.boost_cd = 0.85;
            c.vx += c.ix * 0.82;
            c.vy += c.iy * 0.82;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(c) = self.cars.iter_mut().find(|c| c.id == *id) {
            c.ix = 0.0;
            c.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        let drag = (-3.2 * dt).exp();
        for c in &mut self.cars {
            c.boost_cd = (c.boost_cd - dt).max(0.0);
            c.shield = (c.shield - dt).max(0.0);
            c.vx = c.vx * drag + c.ix * 1.35 * dt;
            c.vy = c.vy * drag + c.iy * 1.35 * dt;
            c.x += c.vx * dt;
            c.y += c.vy * dt;
            if c.x < 0.06 || c.x > 0.94 {
                c.vx = -c.vx * 0.7;
                c.x = c.x.clamp(0.06, 0.94);
            }
            if c.y < 0.06 || c.y > 0.94 {
                c.vy = -c.vy * 0.7;
                c.y = c.y.clamp(0.06, 0.94);
            }
        }
        let n = self.cars.len();
        for i in 0..n {
            for j in (i + 1)..n {
                let dx = self.cars[j].x - self.cars[i].x;
                let dy = self.cars[j].y - self.cars[i].y;
                let dist = (dx * dx + dy * dy).sqrt().max(0.001);
                if dist < 0.072 {
                    let sp_i = (self.cars[i].vx.powi(2) + self.cars[i].vy.powi(2)).sqrt();
                    let sp_j = (self.cars[j].vx.powi(2) + self.cars[j].vy.powi(2)).sqrt();
                    let nx = dx / dist;
                    let ny = dy / dist;
                    if sp_i > sp_j + 0.12 && self.cars[j].shield <= 0.0 {
                        self.cars[i].rams += 1;
                        self.cars[j].shield = 1.0;
                        self.cars[j].vx += nx * 0.95;
                        self.cars[j].vy += ny * 0.95;
                    } else if sp_j > sp_i + 0.12 && self.cars[i].shield <= 0.0 {
                        self.cars[j].rams += 1;
                        self.cars[i].shield = 1.0;
                        self.cars[i].vx -= nx * 0.95;
                        self.cars[i].vy -= ny * 0.95;
                    }
                }
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Derby finished! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.cars
            .iter()
            .map(|c| (c.id.clone(), ((c.rams as i32) * 45 + 30).min(240)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let entities = self
            .cars
            .iter()
            .map(|c| ArenaEntity {
                x: c.x,
                y: c.y,
                radius: 0.036,
                rgb: if c.shield > 0.0 { (0.65, 0.68, 0.78) } else { c.rgb },
                label: Some(format!("{} ({})", c.name, c.rams)),
                is_circle: false,
                border_rgb: Some((1.0, 0.85, 0.20)),
            })
            .collect();
        TvView {
            headline: "DEMOLITION DERBY!".to_string(),
            subtext: "Faster car wins the ram! Use BOOST! to wreck rivals (+45)!".to_string(),
            banner_rgb: (0.54, 0.24, 0.14),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.14, 0.11, 0.09),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 5. PASS THE BEAT (Accelerating BPM Rhythm Tap)
// ===========================================================================

pub struct PassTheBeat {
    elapsed: f32,
    next_beat: f32,
    period: f32,
    beat_num: usize,
    tapped: HashMap<PlayerId, usize>,
    pts: HashMap<PlayerId, i32>,
}

impl PassTheBeat {
    pub fn new() -> Self {
        Self {
            elapsed: 0.0,
            next_beat: 1.4,
            period: 1.4,
            beat_num: 1,
            tapped: HashMap::new(),
            pts: HashMap::new(),
        }
    }
}

impl Default for PassTheBeat {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for PassTheBeat {
    fn name(&self) -> &'static str {
        "PASS THE BEAT"
    }
    fn phone_mode(&self) -> &'static str {
        "hold"
    }
    fn duration_secs(&self) -> f32 {
        15.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.elapsed = 0.0;
        self.period = 1.45;
        self.next_beat = 1.45;
        self.beat_num = 1;
        self.tapped.clear();
        self.pts.clear();
        for p in players {
            self.pts.insert(p.id.clone(), 0);
        }
        outbox.broadcast(ServerMsg::hold(
            "Tap BEAT! right on each accelerating pulse!",
            "BEAT!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if json.get("down").and_then(|v| v.as_bool()) != Some(true) {
            return;
        }
        if self.tapped.get(id) == Some(&self.beat_num) {
            return;
        }
        self.tapped.insert(id.clone(), self.beat_num);
        let err = (self.elapsed - self.next_beat).abs();
        let gain = if err <= 0.18 { 25 } else if err <= 0.34 { 12 } else { 0 };
        let e = self.pts.entry(id.clone()).or_insert(0);
        *e = (*e + gain).min(240);
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        self.elapsed += dt;
        if self.elapsed >= self.next_beat + 0.30 {
            self.period = (self.period * 0.90).max(0.55);
            self.next_beat += self.period;
            self.beat_num += 1;
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("BPM maxed! Check the TV."));
    }
    fn bot_hint(&self) -> BotHint {
        BotHint::Hold {
            should_hold: (self.elapsed - self.next_beat).abs() <= 0.14,
            target_secs: None,
        }
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.pts.iter().map(|(k, &v)| (k.clone(), v)).collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let on_beat = (self.elapsed - self.next_beat).abs() <= 0.18;
        let bpm = (60.0 / self.period).round() as i32;
        let entries = players
            .iter()
            .map(|p| {
                let pts = self.pts.get(&p.id).copied().unwrap_or(0);
                TvEntry {
                    name: p.name.clone(),
                    color_rgb: p.color_rgb,
                    status: format!("{pts} pts"),
                    progress: (pts as f32 / 220.0).clamp(0.0, 1.0),
                    active: on_beat,
                    eliminated: false,
                }
            })
            .collect();
        TvView {
            headline: format!("PASS THE BEAT!  ({bpm} BPM)"),
            subtext: "Tap right on the GOLD flash as the tempo speeds up!".to_string(),
            banner_rgb: if on_beat { (0.88, 0.72, 0.12) } else { (0.24, 0.14, 0.44) },
            spotlight: Some(TvSpotlight {
                text: if on_beat { "TAP NOW!!".into() } else { format!("BPM: {bpm}") },
                text_rgb: if on_beat { (0.08, 0.08, 0.12) } else { (1.0, 1.0, 1.0) },
                bg_rgb: if on_beat { (0.98, 0.84, 0.14) } else { (0.14, 0.10, 0.24) },
            }),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

// ===========================================================================
// 6. COPYCAT DANCE (Directional 4-Move Sequence Recall)
// ===========================================================================

const MOVES: [&str; 4] = ["UP ^", "DOWN v", "LEFT <", "RIGHT >"];

pub struct CopycatDance {
    seq: Vec<usize>,
    showing: f32,
    prog: HashMap<PlayerId, (usize, i32, bool)>,
}

impl CopycatDance {
    pub fn new() -> Self {
        Self {
            seq: Vec::new(),
            showing: 3.5,
            prog: HashMap::new(),
        }
    }
    fn move_choices() -> Vec<Choice> {
        vec![
            Choice { id: "0".into(), label: "UP ^".into(), color: Some("#2ecc71".into()) },
            Choice { id: "1".into(), label: "DOWN v".into(), color: Some("#e74c3c".into()) },
            Choice { id: "2".into(), label: "LEFT <".into(), color: Some("#3498db".into()) },
            Choice { id: "3".into(), label: "RIGHT >".into(), color: Some("#f1c40f".into()) },
        ]
    }
}

impl Default for CopycatDance {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for CopycatDance {
    fn name(&self) -> &'static str {
        "COPYCAT DANCE"
    }
    fn phone_mode(&self) -> &'static str {
        "buttons"
    }
    fn duration_secs(&self) -> f32 {
        16.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        let mut rng = rand::rng();
        self.seq = (0..5).map(|_| rng.random_range(0..4)).collect();
        self.showing = 3.6;
        self.prog.clear();
        for p in players {
            self.prog.insert(p.id.clone(), (0, 0, false));
        }
        outbox.broadcast(ServerMsg::wait("Watch the 5 dance moves on TV!"));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if self.showing > 0.0 {
            return;
        }
        let Some(c) = json.get("choice").and_then(|v| v.as_u64()) else {
            return;
        };
        let e = self.prog.entry(id.clone()).or_insert((0, 0, false));
        if e.2 || e.0 >= self.seq.len() {
            return;
        }
        if self.seq[e.0] == c as usize {
            e.0 += 1;
            e.1 += 35;
            if e.0 >= self.seq.len() {
                e.1 += 45;
            }
        } else {
            e.2 = true;
        }
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if self.showing > 0.0 {
            self.showing -= dt;
            if self.showing <= 0.0 {
                outbox.broadcast(ServerMsg::buttons(
                    "Repeat the 5 dance moves in order!",
                    Self::move_choices(),
                ));
            }
            return false;
        }
        !self.prog.is_empty()
            && self
                .prog
                .values()
                .all(|&(step, _, fail)| fail || step >= self.seq.len())
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Great moves! Check the TV."));
    }
    fn bot_hint(&self) -> BotHint {
        BotHint::Sequence {
            active: self.showing <= 0.0,
            steps: self.seq.clone(),
        }
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.prog.iter().map(|(k, v)| (k.clone(), v.1)).collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let spot = if self.showing > 0.0 {
            let txt = self
                .seq
                .iter()
                .map(|&m| MOVES[m])
                .collect::<Vec<_>>()
                .join("   ");
            TvSpotlight {
                text: txt,
                text_rgb: (0.98, 0.88, 0.22),
                bg_rgb: (0.16, 0.12, 0.30),
            }
        } else {
            TvSpotlight {
                text: "DANCE NOW!!".to_string(),
                text_rgb: (0.20, 0.94, 0.52),
                bg_rgb: (0.10, 0.22, 0.16),
            }
        };
        let entries = players
            .iter()
            .map(|p| {
                let (step, pts, fail) = self.prog.get(&p.id).copied().unwrap_or((0, 0, false));
                TvEntry {
                    name: p.name.clone(),
                    color_rgb: p.color_rgb,
                    status: if fail { format!("TRIPPED! ({pts})") } else { format!("{step}/5 ({pts} pts)") },
                    progress: (step as f32 / 5.0).clamp(0.0, 1.0),
                    active: step >= 5,
                    eliminated: fail,
                }
            })
            .collect();
        TvView {
            headline: "COPYCAT DANCE!".to_string(),
            subtext: "Memorize the 5 directional moves & repeat them on your phone!".to_string(),
            banner_rgb: (0.42, 0.16, 0.48),
            spotlight: Some(spot),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

// ===========================================================================
// 7. AUCTION HOUSE (Mystery Chest Value Bidding)
// ===========================================================================

pub struct AuctionHouse {
    turn: usize,
    chest_val: i32,
    hint_lo: i32,
    hint_hi: i32,
    elapsed: f32,
    reveal: f32,
    bids: HashMap<PlayerId, usize>,
    total: HashMap<PlayerId, i32>,
    expected: HashSet<PlayerId>,
}

impl AuctionHouse {
    pub fn new() -> Self {
        Self {
            turn: 0,
            chest_val: 90,
            hint_lo: 50,
            hint_hi: 130,
            elapsed: 0.0,
            reveal: 0.0,
            bids: HashMap::new(),
            total: HashMap::new(),
            expected: HashSet::new(),
        }
    }
    fn roll_chest(&mut self) {
        let mut rng = rand::rng();
        let val = rng.random_range(30..=140);
        self.chest_val = val;
        self.hint_lo = (val - rng.random_range(15..=35)).max(10);
        self.hint_hi = (val + rng.random_range(15..=35)).min(160);
    }
    fn bid_choices() -> Vec<Choice> {
        vec![
            Choice { id: "0".into(), label: "BID 20".into(), color: Some("#3498db".into()) },
            Choice { id: "1".into(), label: "BID 50".into(), color: Some("#2ecc71".into()) },
            Choice { id: "2".into(), label: "BID 85".into(), color: Some("#f39c12".into()) },
            Choice { id: "3".into(), label: "PASS (+20)".into(), color: Some("#95a5a6".into()) },
        ]
    }
}

impl Default for AuctionHouse {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for AuctionHouse {
    fn name(&self) -> &'static str {
        "AUCTION HOUSE"
    }
    fn phone_mode(&self) -> &'static str {
        "buttons"
    }
    fn duration_secs(&self) -> f32 {
        22.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.turn = 0;
        self.elapsed = 0.0;
        self.reveal = 0.0;
        self.bids.clear();
        self.total.clear();
        self.roll_chest();
        self.expected = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();
        for p in players {
            self.total.insert(p.id.clone(), 0);
        }
        outbox.broadcast(ServerMsg::buttons(
            "Bid on the mystery chest — profit = value minus your bid!",
            Self::bid_choices(),
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if self.reveal > 0.0 || self.bids.contains_key(id) {
            return;
        }
        if let Some(c) = json.get("choice").and_then(|v| v.as_u64())
            && c < 4
        {
            self.bids.insert(id.clone(), c as usize);
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected.remove(id);
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        if self.reveal > 0.0 {
            self.reveal -= dt;
            if self.reveal <= 0.0 {
                self.turn += 1;
                if self.turn >= 4 {
                    return true;
                }
                self.elapsed = 0.0;
                self.bids.clear();
                self.roll_chest();
            }
            return false;
        }
        self.elapsed += dt;
        let all = !self.expected.is_empty()
            && self.expected.iter().all(|id| self.bids.contains_key(id));
        if all || self.elapsed >= 4.2 {
            let costs = [20, 50, 85, 0];
            let max_bid_idx = self
                .bids
                .values()
                .copied()
                .filter(|&c| c < 3)
                .max();
            for (id, &c) in &self.bids {
                let gain = if c == 3 {
                    20
                } else if Some(c) == max_bid_idx {
                    (self.chest_val - costs[c]).max(0)
                } else {
                    10
                };
                let e = self.total.entry(id.clone()).or_insert(0);
                *e = (*e + gain).min(240);
            }
            self.reveal = 1.4;
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Sold! Check the TV."));
    }
    fn bot_hint(&self) -> BotHint {
        if self.reveal > 0.0 {
            return BotHint::None;
        }
        let mid = (self.hint_lo + self.hint_hi) / 2;
        let pick = if mid >= 105 { 2 } else if mid >= 70 { 1 } else if mid >= 45 { 0 } else { 3 };
        BotHint::Choice {
            correct: pick,
            num_options: 4,
            round_token: self.turn,
        }
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.total.iter().map(|(k, &v)| (k.clone(), v)).collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let spot = if self.reveal > 0.0 {
            TvSpotlight {
                text: format!("CHEST WORTH: {} PTS!", self.chest_val),
                text_rgb: (0.98, 0.84, 0.16),
                bg_rgb: (0.14, 0.24, 0.18),
            }
        } else {
            TvSpotlight {
                text: format!("MYSTERY CHEST: {} .. {} PTS", self.hint_lo, self.hint_hi),
                text_rgb: (1.0, 1.0, 1.0),
                bg_rgb: (0.24, 0.18, 0.36),
            }
        };
        let entries = players
            .iter()
            .map(|p| {
                let pts = self.total.get(&p.id).copied().unwrap_or(0);
                TvEntry {
                    name: p.name.clone(),
                    color_rgb: p.color_rgb,
                    status: format!("{pts} pts"),
                    progress: (pts as f32 / 220.0).clamp(0.0, 1.0),
                    active: self.bids.contains_key(&p.id),
                    eliminated: false,
                }
            })
            .collect();
        TvView {
            headline: format!("AUCTION HOUSE!  (Lot {}/4)", (self.turn + 1).min(4)),
            subtext: "Highest bidder wins (Chest Value - Bid) — or PASS for safe +20!".to_string(),
            banner_rgb: (0.46, 0.34, 0.12),
            spotlight: Some(spot),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

// ===========================================================================
// 8. HOT TAKE COURT (Spicy Party Opinions — Majority Verdict Wins!)
// ===========================================================================

const HOT_TAKES: &[&str] = &[
    "Pineapple BELONGS on pizza",
    "Cereal is technically a soup",
    "A hotdog is a sandwich",
    "Cats are better roommates than dogs",
    "Morning people cannot be trusted",
    "Movie sequels are usually better",
    "Cold pizza beats hot pizza",
    "Socks with sandals is peak comfort",
];

pub struct HotTakeCourt {
    deck: Vec<usize>,
    idx: usize,
    elapsed: f32,
    reveal: f32,
    picks: HashMap<PlayerId, usize>,
    win_side: Option<usize>,
    total: HashMap<PlayerId, i32>,
    expected: HashSet<PlayerId>,
}

impl HotTakeCourt {
    pub fn new() -> Self {
        Self {
            deck: vec![0, 1, 2, 3],
            idx: 0,
            elapsed: 0.0,
            reveal: 0.0,
            picks: HashMap::new(),
            win_side: None,
            total: HashMap::new(),
            expected: HashSet::new(),
        }
    }
    fn push(&self, outbox: &mut Outbox) {
        let take = HOT_TAKES[self.deck[self.idx.min(self.deck.len() - 1)]];
        outbox.broadcast(ServerMsg::vote(
            format!("HOT TAKE: {take}"),
            vec![
                Choice { id: "0".into(), label: "AGREE!".into(), color: Some("#2ecc71".into()) },
                Choice { id: "1".into(), label: "DISAGREE!".into(), color: Some("#e74c3c".into()) },
            ],
        ));
    }
}

impl Default for HotTakeCourt {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for HotTakeCourt {
    fn name(&self) -> &'static str {
        "HOT TAKE COURT"
    }
    fn phone_mode(&self) -> &'static str {
        "vote"
    }
    fn duration_secs(&self) -> f32 {
        26.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        let mut deck: Vec<usize> = (0..HOT_TAKES.len()).collect();
        deck.shuffle(&mut rand::rng());
        deck.truncate(4);
        self.deck = deck;
        self.idx = 0;
        self.elapsed = 0.0;
        self.reveal = 0.0;
        self.picks.clear();
        self.win_side = None;
        self.total.clear();
        self.expected = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();
        for p in players {
            self.total.insert(p.id.clone(), 0);
        }
        self.push(outbox);
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if self.reveal > 0.0 || self.picks.contains_key(id) {
            return;
        }
        let val = json
            .get("choice")
            .and_then(|v| v.as_str().and_then(|s| s.parse::<usize>().ok()).or_else(|| v.as_u64().map(|n| n as usize)));
        if let Some(c) = val
            && c < 2
        {
            self.picks.insert(id.clone(), c);
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected.remove(id);
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if self.reveal > 0.0 {
            self.reveal -= dt;
            if self.reveal <= 0.0 {
                self.idx += 1;
                if self.idx >= self.deck.len() {
                    return true;
                }
                self.elapsed = 0.0;
                self.picks.clear();
                self.win_side = None;
                self.push(outbox);
            }
            return false;
        }
        self.elapsed += dt;
        let all = !self.expected.is_empty()
            && self.expected.iter().all(|id| self.picks.contains_key(id));
        if all || self.elapsed >= 5.0 {
            let c0 = self.picks.values().filter(|&&v| v == 0).count();
            let c1 = self.picks.values().filter(|&&v| v == 1).count();
            let win = if c0 > c1 {
                Some(0)
            } else if c1 > c0 {
                Some(1)
            } else {
                None
            };
            self.win_side = win;
            for (id, &v) in &self.picks {
                let gain = match win {
                    Some(w) if w == v => 60,
                    None => 30,
                    _ => 0,
                };
                *self.total.entry(id.clone()).or_insert(0) += gain;
            }
            self.reveal = 1.5;
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Court adjourned! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.total.iter().map(|(k, &v)| (k.clone(), v)).collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let take = HOT_TAKES[self.deck[self.idx.min(self.deck.len() - 1)]];
        let spot = if self.reveal > 0.0 {
            let verdict = match self.win_side {
                Some(0) => "VERDICT: AGREE WINS (+60)!",
                Some(1) => "VERDICT: DISAGREE WINS (+60)!",
                _ => "HUNG JURY! (+30 ALL)",
            };
            TvSpotlight {
                text: verdict.to_string(),
                text_rgb: (0.20, 0.92, 0.50),
                bg_rgb: (0.12, 0.16, 0.24),
            }
        } else {
            TvSpotlight {
                text: take.to_string(),
                text_rgb: (0.98, 0.86, 0.22),
                bg_rgb: (0.26, 0.14, 0.20),
            }
        };
        let entries = players
            .iter()
            .map(|p| {
                let pts = self.total.get(&p.id).copied().unwrap_or(0);
                TvEntry {
                    name: p.name.clone(),
                    color_rgb: p.color_rgb,
                    status: format!("{pts} pts"),
                    progress: (pts as f32 / 240.0).clamp(0.0, 1.0),
                    active: self.picks.contains_key(&p.id),
                    eliminated: false,
                }
            })
            .collect();
        TvView {
            headline: format!("HOT TAKE COURT!  (Case {}/4)", (self.idx + 1).min(4)),
            subtext: "Vote AGREE or DISAGREE — side with the courtroom majority (+60)!".to_string(),
            banner_rgb: (0.48, 0.18, 0.24),
            spotlight: Some(spot),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}
