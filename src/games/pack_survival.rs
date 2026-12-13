//! Survival & Dodge Pack: 6 tense 2D arena survival microgames.
//! 7.  SawbladeFactory — Giant sawblades patrol back-and-forth along factory rails
//! 8.  PoisonFog       — Toxic fog closes in from all 4 walls toward a shifting safe box
//! 9.  Crossfire       — Rhythmic bullet volleys fired from all 4 edges
//! 10. QuicksandPit    — Slowing sand pools + rolling desert boulders
//! 11. ElectricFence   — 4 quadrants; rush into the unpowered safe quadrant before the zap
//! 12. SpikeDrop       — Warning circles lock onto players' feet and erupt into spikes

use rand::RngExt;

use crate::games::{ArenaEntity, ArenaRect, Microgame, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

fn parse_stick(json: &serde_json::Value) -> Option<(f32, f32)> {
    let dx = json.get("dx").and_then(|v| v.as_f64())? as f32;
    let dy = json.get("dy").and_then(|v| v.as_f64())? as f32;
    if !dx.is_finite() || !dy.is_finite() {
        return None;
    }
    let mut ix = dx.clamp(-1.0, 1.0);
    let mut iy = dy.clamp(-1.0, 1.0);
    let len = (ix * ix + iy * iy).sqrt();
    if len > 1.0 {
        ix /= len;
        iy /= len;
    }
    Some((ix, iy))
}

fn is_dash(json: &serde_json::Value) -> bool {
    json.get("dash").and_then(|v| v.as_bool()) == Some(true)
}

#[derive(Debug, Clone)]
struct Survivor {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    dash: f32,
    dash_cd: f32,
    alive: bool,
    survived: f32,
}

fn spawn_survivors(players: &[PlayerSnapshot], radius: f32) -> Vec<Survivor> {
    let n = players.len().max(1);
    players
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = if n == 1 { 0.0 } else { radius };
            Survivor {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * r,
                y: 0.5 + a.sin() * r,
                ix: 0.0,
                iy: 0.0,
                dash: 0.0,
                dash_cd: 0.0,
                alive: true,
                survived: 0.0,
            }
        })
        .collect()
}

fn input_survivor(list: &mut [Survivor], id: &PlayerId, json: &serde_json::Value) {
    let Some(s) = list.iter_mut().find(|s| s.id == *id && s.alive) else {
        return;
    };
    if let Some((ix, iy)) = parse_stick(json) {
        s.ix = ix;
        s.iy = iy;
    }
    if is_dash(json) && s.dash_cd <= 0.0 {
        s.dash = 0.25;
        s.dash_cd = 1.2;
    }
}

fn leave_survivor(list: &mut [Survivor], id: &PlayerId) {
    if let Some(s) = list.iter_mut().find(|s| s.id == *id) {
        s.ix = 0.0;
        s.iy = 0.0;
    }
}

fn survival_scores(list: &[Survivor]) -> Vec<(PlayerId, i32)> {
    list.iter()
        .map(|s| {
            let mut pts = (s.survived * 5.0).round() as i32;
            if s.alive {
                pts += 100;
            }
            (s.id.clone(), pts)
        })
        .collect()
}

// ===========================================================================
// 7. SAWBLADE FACTORY
// ===========================================================================

#[derive(Debug, Clone)]
struct Saw {
    horiz: bool,
    lane: f32,
    pos: f32,
    vel: f32,
}

pub struct SawbladeFactory {
    players: Vec<Survivor>,
    saws: Vec<Saw>,
    linger: Option<f32>,
    initial: usize,
}

impl SawbladeFactory {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            saws: Vec::new(),
            linger: None,
            initial: 0,
        }
    }
}

impl Default for SawbladeFactory {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for SawbladeFactory {
    fn name(&self) -> &'static str {
        "SAWBLADE FACTORY"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = spawn_survivors(players, 0.14);
        self.linger = None;
        self.initial = players.len();
        self.saws = vec![
            Saw { horiz: true, lane: 0.22, pos: 0.1, vel: 0.42 },
            Saw { horiz: true, lane: 0.78, pos: 0.9, vel: -0.46 },
            Saw { horiz: false, lane: 0.28, pos: 0.9, vel: -0.38 },
            Saw { horiz: false, lane: 0.72, pos: 0.1, vel: 0.44 },
        ];
        outbox.broadcast(ServerMsg::pad(
            "Dodge the patrolling factory sawblades!",
            "DASH!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        input_survivor(&mut self.players, id, json);
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        leave_survivor(&mut self.players, id);
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        for s in &mut self.saws {
            s.pos += s.vel * dt;
            if s.pos < 0.07 || s.pos > 0.93 {
                s.vel = -s.vel;
                s.pos = s.pos.clamp(0.07, 0.93);
            }
        }
        for p in &mut self.players {
            if !p.alive {
                continue;
            }
            p.survived += dt;
            p.dash = (p.dash - dt).max(0.0);
            p.dash_cd = (p.dash_cd - dt).max(0.0);
            let spd = if p.dash > 0.0 { 0.56 } else { 0.34 };
            p.x = (p.x + p.ix * spd * dt).clamp(0.05, 0.95);
            p.y = (p.y + p.iy * spd * dt).clamp(0.05, 0.95);
            let hit = self.saws.iter().any(|s| {
                let (sx, sy) = if s.horiz { (s.pos, s.lane) } else { (s.lane, s.pos) };
                (p.x - sx).powi(2) + (p.y - sy).powi(2) <= 0.078_f32.powi(2)
            });
            if hit {
                p.alive = false;
                outbox.send_to(p.id.clone(), ServerMsg::wait("SLICED!\nWatch the TV!"));
            }
        }
        if self.initial > 0 && self.players.iter().filter(|p| p.alive).count() == 0 {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Factory shut down! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        survival_scores(&self.players)
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects: Vec<ArenaRect> = self
            .saws
            .iter()
            .map(|s| {
                if s.horiz {
                    ArenaRect {
                        x: 0.5,
                        y: s.lane,
                        w: 0.92,
                        h: 0.012,
                        rgb: (0.28, 0.28, 0.34),
                        border_rgb: None,
                        label: None,
                    }
                } else {
                    ArenaRect {
                        x: s.lane,
                        y: 0.5,
                        w: 0.012,
                        h: 0.92,
                        rgb: (0.28, 0.28, 0.34),
                        border_rgb: None,
                        label: None,
                    }
                }
            })
            .collect();
        let mut entities: Vec<ArenaEntity> = self
            .saws
            .iter()
            .map(|s| {
                let (x, y) = if s.horiz { (s.pos, s.lane) } else { (s.lane, s.pos) };
                ArenaEntity {
                    x,
                    y,
                    radius: 0.052,
                    rgb: (0.82, 0.84, 0.90),
                    label: None,
                    is_circle: true,
                    border_rgb: Some((0.95, 0.20, 0.22)),
                }
            })
            .collect();
        for p in self.players.iter().filter(|p| p.alive) {
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.032,
                rgb: p.rgb,
                label: Some(p.name.clone()),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "SAWBLADE FACTORY!".to_string(),
            subtext: "Avoid the giant steel sawblades on the rails!".to_string(),
            banner_rgb: (0.42, 0.20, 0.16),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.07, 0.07, 0.10),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 8. POISON FOG (Closing Safe Box)
// ===========================================================================

pub struct PoisonFog {
    players: Vec<Survivor>,
    safe_x: f32,
    safe_y: f32,
    safe_half: f32,
    drift_vx: f32,
    drift_vy: f32,
    elapsed: f32,
    linger: Option<f32>,
    initial: usize,
}

impl PoisonFog {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            safe_x: 0.5,
            safe_y: 0.5,
            safe_half: 0.44,
            drift_vx: 0.14,
            drift_vy: 0.11,
            elapsed: 0.0,
            linger: None,
            initial: 0,
        }
    }
}

impl Default for PoisonFog {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for PoisonFog {
    fn name(&self) -> &'static str {
        "POISON FOG"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = spawn_survivors(players, 0.18);
        self.safe_x = 0.5;
        self.safe_y = 0.5;
        self.safe_half = 0.44;
        self.drift_vx = 0.15;
        self.drift_vy = 0.12;
        self.elapsed = 0.0;
        self.linger = None;
        self.initial = players.len();
        outbox.broadcast(ServerMsg::pad(
            "Stay inside the shrinking moving SAFE BOX!",
            "DASH!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        input_survivor(&mut self.players, id, json);
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        leave_survivor(&mut self.players, id);
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        self.elapsed += dt;
        self.safe_half = 0.44 - (self.elapsed / 18.0).clamp(0.0, 1.0) * 0.30;
        self.safe_x += self.drift_vx * dt;
        self.safe_y += self.drift_vy * dt;
        if self.safe_x < self.safe_half + 0.02 || self.safe_x > 0.98 - self.safe_half {
            self.drift_vx = -self.drift_vx;
            self.safe_x = self.safe_x.clamp(self.safe_half + 0.02, 0.98 - self.safe_half);
        }
        if self.safe_y < self.safe_half + 0.02 || self.safe_y > 0.98 - self.safe_half {
            self.drift_vy = -self.drift_vy;
            self.safe_y = self.safe_y.clamp(self.safe_half + 0.02, 0.98 - self.safe_half);
        }
        for p in &mut self.players {
            if !p.alive {
                continue;
            }
            p.survived += dt;
            p.dash = (p.dash - dt).max(0.0);
            p.dash_cd = (p.dash_cd - dt).max(0.0);
            let spd = if p.dash > 0.0 { 0.56 } else { 0.35 };
            p.x = (p.x + p.ix * spd * dt).clamp(0.04, 0.96);
            p.y = (p.y + p.iy * spd * dt).clamp(0.04, 0.96);
            if (p.x - self.safe_x).abs() > self.safe_half
                || (p.y - self.safe_y).abs() > self.safe_half
            {
                p.alive = false;
                outbox.send_to(p.id.clone(), ServerMsg::wait("CAUGHT IN THE FOG!\nWatch TV!"));
            }
        }
        if self.initial > 0 && self.players.iter().filter(|p| p.alive).count() == 0 {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Fog cleared! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        survival_scores(&self.players)
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = vec![ArenaRect {
            x: self.safe_x,
            y: self.safe_y,
            w: self.safe_half * 2.0,
            h: self.safe_half * 2.0,
            rgb: (0.08, 0.12, 0.14),
            border_rgb: Some((0.40, 1.0, 0.55)),
            label: None,
        }];
        let entities = self
            .players
            .iter()
            .filter(|p| p.alive)
            .map(|p| ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.032,
                rgb: p.rgb,
                label: Some(p.name.clone()),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            })
            .collect();
        TvView {
            headline: "POISON FOG!".to_string(),
            subtext: "Stay inside the shrinking moving SAFE BOX!".to_string(),
            banner_rgb: (0.14, 0.42, 0.18),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.14, 0.48, 0.18),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 9. CROSSFIRE (Turret Bullet Volleys)
// ===========================================================================

#[derive(Debug, Clone)]
struct Bullet {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
}

pub struct Crossfire {
    players: Vec<Survivor>,
    bullets: Vec<Bullet>,
    volley_timer: f32,
    elapsed: f32,
    linger: Option<f32>,
    initial: usize,
}

impl Crossfire {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            bullets: Vec::new(),
            volley_timer: 0.9,
            elapsed: 0.0,
            linger: None,
            initial: 0,
        }
    }
    fn fire_volley(&mut self) {
        let mut rng = rand::rng();
        let spd = 0.36 + (self.elapsed / 18.0) * 0.16;
        let horiz = rng.random_bool(0.5);
        let skip = rng.random_range(0..5);
        for lane in 0..5 {
            if lane == skip {
                continue;
            }
            let coord = 0.12 + (lane as f32) * 0.19;
            if horiz {
                self.bullets.push(Bullet { x: 0.02, y: coord, vx: spd, vy: 0.0 });
            } else {
                self.bullets.push(Bullet { x: coord, y: 0.02, vx: 0.0, vy: spd });
            }
        }
    }
}

impl Default for Crossfire {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for Crossfire {
    fn name(&self) -> &'static str {
        "CROSSFIRE"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = spawn_survivors(players, 0.18);
        self.bullets.clear();
        self.volley_timer = 0.7;
        self.elapsed = 0.0;
        self.linger = None;
        self.initial = players.len();
        outbox.broadcast(ServerMsg::pad(
            "Weave between the turret bullet volleys!",
            "DASH!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        input_survivor(&mut self.players, id, json);
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        leave_survivor(&mut self.players, id);
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        self.elapsed += dt;
        self.volley_timer -= dt;
        if self.volley_timer <= 0.0 {
            self.fire_volley();
            self.volley_timer = (1.35 - (self.elapsed / 18.0) * 0.45).max(0.75);
        }
        for b in &mut self.bullets {
            b.x += b.vx * dt;
            b.y += b.vy * dt;
        }
        self.bullets
            .retain(|b| (-0.05..=1.05).contains(&b.x) && (-0.05..=1.05).contains(&b.y));
        for p in &mut self.players {
            if !p.alive {
                continue;
            }
            p.survived += dt;
            p.dash = (p.dash - dt).max(0.0);
            p.dash_cd = (p.dash_cd - dt).max(0.0);
            let spd = if p.dash > 0.0 { 0.56 } else { 0.34 };
            p.x = (p.x + p.ix * spd * dt).clamp(0.05, 0.95);
            p.y = (p.y + p.iy * spd * dt).clamp(0.05, 0.95);
            if self
                .bullets
                .iter()
                .any(|b| (p.x - b.x).powi(2) + (p.y - b.y).powi(2) <= 0.046_f32.powi(2))
            {
                p.alive = false;
                outbox.send_to(p.id.clone(), ServerMsg::wait("HIT IN CROSSFIRE!\nWatch TV!"));
            }
        }
        if self.initial > 0 && self.players.iter().filter(|p| p.alive).count() == 0 {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Turrets cooling! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        survival_scores(&self.players)
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities: Vec<ArenaEntity> = self
            .bullets
            .iter()
            .map(|b| ArenaEntity {
                x: b.x,
                y: b.y,
                radius: 0.020,
                rgb: (0.98, 0.45, 0.14),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 0.90, 0.35)),
            })
            .collect();
        for p in self.players.iter().filter(|p| p.alive) {
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.030,
                rgb: p.rgb,
                label: Some(p.name.clone()),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "CROSSFIRE!".to_string(),
            subtext: "Weave through the turret bullet volleys!".to_string(),
            banner_rgb: (0.46, 0.22, 0.12),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.06, 0.05, 0.10),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 10. QUICKSAND PIT (Slow Pools + Rolling Boulders)
// ===========================================================================

pub struct QuicksandPit {
    players: Vec<Survivor>,
    boulders: Vec<Bullet>,
    spawn_t: f32,
    linger: Option<f32>,
    initial: usize,
}

const SAND_POOLS: [(f32, f32); 3] = [(0.30, 0.35), (0.70, 0.35), (0.50, 0.72)];

impl QuicksandPit {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            boulders: Vec::new(),
            spawn_t: 0.9,
            linger: None,
            initial: 0,
        }
    }
}

impl Default for QuicksandPit {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for QuicksandPit {
    fn name(&self) -> &'static str {
        "QUICKSAND PIT"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = spawn_survivors(players, 0.16);
        self.boulders.clear();
        self.spawn_t = 0.8;
        self.linger = None;
        self.initial = players.len();
        outbox.broadcast(ServerMsg::pad(
            "Avoid tan QUICKSAND slow zones & dodge rolling boulders!",
            "DASH!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        input_survivor(&mut self.players, id, json);
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        leave_survivor(&mut self.players, id);
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        self.spawn_t -= dt;
        if self.spawn_t <= 0.0 {
            self.spawn_t = 0.85;
            let mut rng = rand::rng();
            let y = rng.random_range(0.10..=0.90);
            let left = rng.random_bool(0.5);
            self.boulders.push(Bullet {
                x: if left { 0.02 } else { 0.98 },
                y,
                vx: if left { 0.36 } else { -0.36 },
                vy: 0.0,
            });
        }
        for b in &mut self.boulders {
            b.x += b.vx * dt;
        }
        self.boulders.retain(|b| (-0.08..=1.08).contains(&b.x));
        for p in &mut self.players {
            if !p.alive {
                continue;
            }
            p.survived += dt;
            p.dash = (p.dash - dt).max(0.0);
            p.dash_cd = (p.dash_cd - dt).max(0.0);
            let in_sand = SAND_POOLS
                .iter()
                .any(|&(sx, sy)| (p.x - sx).powi(2) + (p.y - sy).powi(2) <= 0.13_f32.powi(2));
            let base = if in_sand { 0.13 } else { 0.35 };
            let spd = if p.dash > 0.0 { 0.52 } else { base };
            p.x = (p.x + p.ix * spd * dt).clamp(0.05, 0.95);
            p.y = (p.y + p.iy * spd * dt).clamp(0.05, 0.95);
            if self
                .boulders
                .iter()
                .any(|b| (p.x - b.x).powi(2) + (p.y - b.y).powi(2) <= 0.068_f32.powi(2))
            {
                p.alive = false;
                outbox.send_to(p.id.clone(), ServerMsg::wait("CRUSHED BY BOULDER!\nWatch TV!"));
            }
        }
        if self.initial > 0 && self.players.iter().filter(|p| p.alive).count() == 0 {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Desert cleared! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        survival_scores(&self.players)
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities: Vec<ArenaEntity> = SAND_POOLS
            .iter()
            .map(|&(sx, sy)| ArenaEntity {
                x: sx,
                y: sy,
                radius: 0.13,
                rgb: (0.62, 0.48, 0.24),
                label: None,
                is_circle: true,
                border_rgb: Some((0.82, 0.68, 0.36)),
            })
            .collect();
        for b in &self.boulders {
            entities.push(ArenaEntity {
                x: b.x,
                y: b.y,
                radius: 0.044,
                rgb: (0.48, 0.32, 0.22),
                label: None,
                is_circle: true,
                border_rgb: Some((0.95, 0.35, 0.20)),
            });
        }
        for p in self.players.iter().filter(|p| p.alive) {
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.032,
                rgb: p.rgb,
                label: Some(p.name.clone()),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "QUICKSAND PIT!".to_string(),
            subtext: "Stay out of slow sand pools & dodge rolling boulders!".to_string(),
            banner_rgb: (0.50, 0.36, 0.14),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.18, 0.14, 0.08),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 11. ELECTRIC FENCE (4 Quadrants — Rush to the Safe Quadrant)
// ===========================================================================

pub struct ElectricFence {
    players: Vec<Survivor>,
    safe_quad: usize, // 0=TL, 1=TR, 2=BL, 3=BR
    timer: f32,
    zapping: f32,
    linger: Option<f32>,
    initial: usize,
}

impl ElectricFence {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            safe_quad: 0,
            timer: 2.6,
            zapping: 0.0,
            linger: None,
            initial: 0,
        }
    }
    fn quad_of(x: f32, y: f32) -> usize {
        usize::from(x >= 0.5) + if y >= 0.5 { 2 } else { 0 }
    }
}

impl Default for ElectricFence {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for ElectricFence {
    fn name(&self) -> &'static str {
        "ELECTRIC FENCE"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = spawn_survivors(players, 0.16);
        self.safe_quad = rand::rng().random_range(0..4);
        self.timer = 2.6;
        self.zapping = 0.0;
        self.linger = None;
        self.initial = players.len();
        outbox.broadcast(ServerMsg::pad(
            "Rush into the GREEN safe quadrant before the voltage hits!",
            "DASH!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        input_survivor(&mut self.players, id, json);
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        leave_survivor(&mut self.players, id);
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        for p in &mut self.players {
            if !p.alive {
                continue;
            }
            p.survived += dt;
            p.dash = (p.dash - dt).max(0.0);
            p.dash_cd = (p.dash_cd - dt).max(0.0);
            let spd = if p.dash > 0.0 { 0.62 } else { 0.36 };
            p.x = (p.x + p.ix * spd * dt).clamp(0.05, 0.95);
            p.y = (p.y + p.iy * spd * dt).clamp(0.05, 0.95);
        }
        if self.zapping > 0.0 {
            self.zapping -= dt;
            for p in &mut self.players {
                if p.alive && Self::quad_of(p.x, p.y) != self.safe_quad {
                    p.alive = false;
                    outbox.send_to(p.id.clone(), ServerMsg::wait("ELECTROCUTED!\nWatch TV!"));
                }
            }
            if self.zapping <= 0.0 {
                let next = (self.safe_quad + rand::rng().random_range(1..=3)) % 4;
                self.safe_quad = next;
                self.timer = 2.2;
            }
        } else {
            self.timer -= dt;
            if self.timer <= 0.0 {
                self.zapping = 0.65;
            }
        }
        if self.initial > 0 && self.players.iter().filter(|p| p.alive).count() == 0 {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Power off! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        survival_scores(&self.players)
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let centers = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];
        let rects: Vec<ArenaRect> = centers
            .iter()
            .enumerate()
            .map(|(q, &(cx, cy))| {
                let is_safe = q == self.safe_quad;
                let rgb = if is_safe {
                    (0.12, 0.44, 0.22)
                } else if self.zapping > 0.0 {
                    (0.95, 0.85, 0.14)
                } else {
                    (0.24, 0.12, 0.16)
                };
                ArenaRect {
                    x: cx,
                    y: cy,
                    w: 0.48,
                    h: 0.48,
                    rgb,
                    border_rgb: Some((0.4, 0.45, 0.6)),
                    label: if is_safe {
                        Some("SAFE".to_string())
                    } else if self.zapping > 0.0 {
                        Some("ZAP!".to_string())
                    } else {
                        None
                    },
                }
            })
            .collect();
        let entities = self
            .players
            .iter()
            .filter(|p| p.alive)
            .map(|p| ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.034,
                rgb: p.rgb,
                label: Some(p.name.clone()),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            })
            .collect();
        TvView {
            headline: "ELECTRIC FENCE!".to_string(),
            subtext: if self.zapping > 0.0 {
                "HIGH VOLTAGE ACTIVE!".to_string()
            } else {
                format!("Get into the GREEN SAFE quadrant in {:.1}s!", self.timer.max(0.0))
            },
            banner_rgb: if self.zapping > 0.0 {
                (0.70, 0.56, 0.08)
            } else {
                (0.16, 0.34, 0.46)
            },
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.04, 0.04, 0.08),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 12. SPIKE DROP (Keep Moving — Spikes Target Your Feet!)
// ===========================================================================

#[derive(Debug, Clone)]
struct SpikeZone {
    x: f32,
    y: f32,
    warn: f32,
    active: f32,
}

pub struct SpikeDrop {
    players: Vec<Survivor>,
    spikes: Vec<SpikeZone>,
    drop_timer: f32,
    linger: Option<f32>,
    initial: usize,
}

impl SpikeDrop {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            spikes: Vec::new(),
            drop_timer: 0.8,
            linger: None,
            initial: 0,
        }
    }
}

impl Default for SpikeDrop {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for SpikeDrop {
    fn name(&self) -> &'static str {
        "SPIKE DROP"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = spawn_survivors(players, 0.22);
        self.spikes.clear();
        self.drop_timer = 0.8;
        self.linger = None;
        self.initial = players.len();
        outbox.broadcast(ServerMsg::pad(
            "Spikes lock onto your feet — NEVER stop moving!",
            "DASH!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        input_survivor(&mut self.players, id, json);
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        leave_survivor(&mut self.players, id);
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        self.drop_timer -= dt;
        if self.drop_timer <= 0.0 {
            self.drop_timer = 0.75;
            for p in &self.players {
                if p.alive {
                    self.spikes.push(SpikeZone {
                        x: p.x,
                        y: p.y,
                        warn: 0.85,
                        active: 0.45,
                    });
                }
            }
        }
        for sp in &mut self.spikes {
            if sp.warn > 0.0 {
                sp.warn -= dt;
            } else {
                sp.active -= dt;
            }
        }
        self.spikes.retain(|sp| sp.active > 0.0);

        for p in &mut self.players {
            if !p.alive {
                continue;
            }
            p.survived += dt;
            p.dash = (p.dash - dt).max(0.0);
            p.dash_cd = (p.dash_cd - dt).max(0.0);
            let spd = if p.dash > 0.0 { 0.58 } else { 0.35 };
            p.x = (p.x + p.ix * spd * dt).clamp(0.05, 0.95);
            p.y = (p.y + p.iy * spd * dt).clamp(0.05, 0.95);
            let hit = self.spikes.iter().any(|sp| {
                sp.warn <= 0.0 && (p.x - sp.x).powi(2) + (p.y - sp.y).powi(2) <= 0.078_f32.powi(2)
            });
            if hit {
                p.alive = false;
                outbox.send_to(p.id.clone(), ServerMsg::wait("SPIKED!\nWatch the TV!"));
            }
        }
        if self.initial > 0 && self.players.iter().filter(|p| p.alive).count() == 0 {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Spikes retracted! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        survival_scores(&self.players)
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities: Vec<ArenaEntity> = self
            .spikes
            .iter()
            .map(|sp| {
                if sp.warn > 0.0 {
                    ArenaEntity {
                        x: sp.x,
                        y: sp.y,
                        radius: 0.065,
                        rgb: (0.42, 0.30, 0.08),
                        label: Some("!".to_string()),
                        is_circle: true,
                        border_rgb: Some((0.98, 0.80, 0.16)),
                    }
                } else {
                    ArenaEntity {
                        x: sp.x,
                        y: sp.y,
                        radius: 0.070,
                        rgb: (0.94, 0.16, 0.22),
                        label: Some("BOOM!".to_string()),
                        is_circle: true,
                        border_rgb: Some((1.0, 0.80, 0.20)),
                    }
                }
            })
            .collect();
        for p in self.players.iter().filter(|p| p.alive) {
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.032,
                rgb: p.rgb,
                label: Some(p.name.clone()),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "SPIKE DROP!".to_string(),
            subtext: "Spikes lock onto your feet — keep moving!".to_string(),
            banner_rgb: (0.50, 0.14, 0.20),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.06, 0.05, 0.09),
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
    fn electric_fence_zaps_outside_safe_quad() {
        let mut g = ElectricFence::new();
        let mut out = Outbox::default();
        let ps = vec![PlayerSnapshot {
            id: "p1".into(),
            name: "A".into(),
            color_rgb: (1.0, 0.0, 0.0),
            color_hex: "#f00",
            connected: true,
        }];
        g.on_enter(&ps, &mut out);
        g.safe_quad = 0; // TL
        g.players[0].x = 0.8;
        g.players[0].y = 0.8; // BR
        g.zapping = 0.5;
        g.update(0.1, &mut out);
        assert!(!g.players[0].alive);
    }
}
