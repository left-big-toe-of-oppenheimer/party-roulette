//! Action Arena Pack: 6 combat & physics 2D arena microgames.
//! 1. SwordDuel    — Close-range melee slash cone (+45 pts per hit)
//! 2. MagnetBrawl  — Pulse shockwaves push/pull rivals off the ring
//! 3. TugOfWar     — Push the giant heavy orb into your glowing goal zone
//! 4. IceRink      — Ultra-slippery low-friction sumo ring
//! 5. SniperAlley  — High-speed piercing railgun bolts with cover walls
//! 6. MeteorTag    — Giant Juggernaut chases & squashes rivals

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

// ===========================================================================
// 1. SWORD DUEL
// ===========================================================================

#[derive(Debug, Clone)]
struct Duelist {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    fx: f32,
    fy: f32,
    slash_cd: f32,
    slash_vis: f32,
    shield: f32,
    hits: u32,
}

pub struct SwordDuel {
    duelists: Vec<Duelist>,
}

impl SwordDuel {
    pub fn new() -> Self {
        Self {
            duelists: Vec::new(),
        }
    }
}

impl Default for SwordDuel {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for SwordDuel {
    fn name(&self) -> &'static str {
        "SWORD DUEL"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.duelists.clear();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = if n == 1 { 0.0 } else { 0.30 };
            self.duelists.push(Duelist {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * r,
                y: 0.5 + a.sin() * r,
                ix: 0.0,
                iy: 0.0,
                fx: -a.cos(),
                fy: -a.sin(),
                slash_cd: 0.0,
                slash_vis: 0.0,
                shield: 0.4,
                hits: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Close in & tap SLASH! to strike rivals (+45 pts)!",
            "SLASH!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(idx) = self.duelists.iter().position(|d| d.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            self.duelists[idx].ix = ix;
            self.duelists[idx].iy = iy;
            let len = (ix * ix + iy * iy).sqrt();
            if len > 0.15 {
                self.duelists[idx].fx = ix / len;
                self.duelists[idx].fy = iy / len;
            }
        }
        if is_dash(json) && self.duelists[idx].slash_cd <= 0.0 {
            self.duelists[idx].slash_cd = 0.65;
            self.duelists[idx].slash_vis = 0.20;
            let sx = self.duelists[idx].x + self.duelists[idx].fx * 0.085;
            let sy = self.duelists[idx].y + self.duelists[idx].fy * 0.085;
            let mut got = 0u32;
            for j in 0..self.duelists.len() {
                if j == idx || self.duelists[j].shield > 0.0 {
                    continue;
                }
                let d2 = (self.duelists[j].x - sx).powi(2) + (self.duelists[j].y - sy).powi(2);
                if d2 <= 0.095_f32.powi(2) {
                    self.duelists[j].shield = 1.1;
                    got += 1;
                }
            }
            self.duelists[idx].hits += got;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(d) = self.duelists.iter_mut().find(|d| d.id == *id) {
            d.ix = 0.0;
            d.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        for d in &mut self.duelists {
            d.slash_cd = (d.slash_cd - dt).max(0.0);
            d.slash_vis = (d.slash_vis - dt).max(0.0);
            d.shield = (d.shield - dt).max(0.0);
            d.x = (d.x + d.ix * 0.34 * dt).clamp(0.05, 0.95);
            d.y = (d.y + d.iy * 0.34 * dt).clamp(0.05, 0.95);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Blades down! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.duelists
            .iter()
            .map(|d| (d.id.clone(), (d.hits as i32) * 45))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        for d in &self.duelists {
            if d.slash_vis > 0.0 {
                entities.push(ArenaEntity {
                    x: d.x + d.fx * 0.085,
                    y: d.y + d.fy * 0.085,
                    radius: 0.062,
                    rgb: (0.98, 0.90, 0.30),
                    label: None,
                    is_circle: true,
                    border_rgb: Some((1.0, 1.0, 1.0)),
                });
            }
            entities.push(ArenaEntity {
                x: d.x,
                y: d.y,
                radius: 0.036,
                rgb: if d.shield > 0.0 { (0.65, 0.68, 0.78) } else { d.rgb },
                label: Some(format!("{} ({})", d.name, d.hits)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
            entities.push(ArenaEntity {
                x: d.x + d.fx * 0.045,
                y: d.y + d.fy * 0.045,
                radius: 0.011,
                rgb: (1.0, 1.0, 1.0),
                label: None,
                is_circle: true,
                border_rgb: None,
            });
        }
        TvView {
            headline: "SWORD DUEL!".to_string(),
            subtext: "Aim & tap SLASH! to strike rivals (+45 pts per hit)!".to_string(),
            banner_rgb: (0.44, 0.16, 0.22),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.07, 0.06, 0.10),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 2. MAGNET BRAWL (Shockwave Knockback Ring)
// ===========================================================================

#[derive(Debug, Clone)]
struct MagnetFighter {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    ix: f32,
    iy: f32,
    pulse_cd: f32,
    pulse_vis: f32,
    alive: bool,
    survived: f32,
}

pub struct MagnetBrawl {
    fighters: Vec<MagnetFighter>,
    ring_r: f32,
    elapsed: f32,
    linger: Option<f32>,
    initial: usize,
}

impl MagnetBrawl {
    pub fn new() -> Self {
        Self {
            fighters: Vec::new(),
            ring_r: 0.45,
            elapsed: 0.0,
            linger: None,
            initial: 0,
        }
    }
}

impl Default for MagnetBrawl {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for MagnetBrawl {
    fn name(&self) -> &'static str {
        "MAGNET BRAWL"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.fighters.clear();
        self.ring_r = 0.45;
        self.elapsed = 0.0;
        self.linger = None;
        self.initial = players.len();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = if n == 1 { 0.0 } else { 0.22 };
            self.fighters.push(MagnetFighter {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * r,
                y: 0.5 + a.sin() * r,
                vx: 0.0,
                vy: 0.0,
                ix: 0.0,
                iy: 0.0,
                pulse_cd: 0.0,
                pulse_vis: 0.0,
                alive: true,
                survived: 0.0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Tap PULSE! to blast nearby rivals off the platform!",
            "PULSE!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(idx) = self.fighters.iter().position(|f| f.id == *id && f.alive) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            self.fighters[idx].ix = ix;
            self.fighters[idx].iy = iy;
        }
        if is_dash(json) && self.fighters[idx].pulse_cd <= 0.0 {
            self.fighters[idx].pulse_cd = 1.25;
            self.fighters[idx].pulse_vis = 0.28;
            let cx = self.fighters[idx].x;
            let cy = self.fighters[idx].y;
            for j in 0..self.fighters.len() {
                if j == idx || !self.fighters[j].alive {
                    continue;
                }
                let dx = self.fighters[j].x - cx;
                let dy = self.fighters[j].y - cy;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist < 0.28 && dist > 1e-4 {
                    let force = (1.0 - dist / 0.28) * 0.85 + 0.25;
                    self.fighters[j].vx += (dx / dist) * force;
                    self.fighters[j].vy += (dy / dist) * force;
                }
            }
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(f) = self.fighters.iter_mut().find(|f| f.id == *id) {
            f.ix = 0.0;
            f.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        self.elapsed += dt;
        self.ring_r = 0.45 - (self.elapsed / 18.0).clamp(0.0, 1.0) * 0.26;
        let damp = (-3.8 * dt).exp();
        for f in &mut self.fighters {
            if !f.alive {
                continue;
            }
            f.survived += dt;
            f.pulse_cd = (f.pulse_cd - dt).max(0.0);
            f.pulse_vis = (f.pulse_vis - dt).max(0.0);
            f.vx = (f.vx + f.ix * 1.3 * dt) * damp;
            f.vy = (f.vy + f.iy * 1.3 * dt) * damp;
            f.x += f.vx * dt;
            f.y += f.vy * dt;
            if ((f.x - 0.5).powi(2) + (f.y - 0.5).powi(2)).sqrt() > self.ring_r {
                f.alive = false;
                outbox.send_to(f.id.clone(), ServerMsg::wait("BLASTED OFF!\nWatch the TV!"));
            }
        }
        let alive = self.fighters.iter().filter(|f| f.alive).count();
        if (self.initial > 0 && alive == 0) || (self.initial >= 2 && alive == 1) {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Magnets off! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.fighters
            .iter()
            .map(|f| {
                let mut pts = (f.survived * 5.0).round() as i32;
                if f.alive {
                    pts += 100;
                }
                (f.id.clone(), pts)
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        for f in &self.fighters {
            if !f.alive {
                continue;
            }
            if f.pulse_vis > 0.0 {
                entities.push(ArenaEntity {
                    x: f.x,
                    y: f.y,
                    radius: 0.16 + (0.28 - f.pulse_vis) * 0.4,
                    rgb: (0.20, 0.65, 0.95),
                    label: None,
                    is_circle: true,
                    border_rgb: Some((0.8, 0.95, 1.0)),
                });
            }
            entities.push(ArenaEntity {
                x: f.x,
                y: f.y,
                radius: 0.038,
                rgb: f.rgb,
                label: Some(f.name.clone()),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "MAGNET BRAWL!".to_string(),
            subtext: "Fire PULSE! shockwaves to blast friends off the ring!".to_string(),
            banner_rgb: (0.14, 0.30, 0.56),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.04, 0.06, 0.12),
                ring_radius: Some(self.ring_r),
                ring_rgb: (0.12, 0.18, 0.32),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 3. TUG OF WAR (Push Heavy Core Into Scoring Edges)
// ===========================================================================

#[derive(Debug, Clone)]
struct Pusher {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    boost: f32,
    boost_cd: f32,
    pts: i32,
}

pub struct TugOfWar {
    pushers: Vec<Pusher>,
    core_x: f32,
    core_y: f32,
    core_vx: f32,
    core_vy: f32,
    target_x: f32,
    target_y: f32,
    last_pusher: Option<PlayerId>,
}

impl TugOfWar {
    pub fn new() -> Self {
        Self {
            pushers: Vec::new(),
            core_x: 0.5,
            core_y: 0.5,
            core_vx: 0.0,
            core_vy: 0.0,
            target_x: 0.85,
            target_y: 0.5,
            last_pusher: None,
        }
    }
    fn relocate_target(&mut self) {
        let mut rng = rand::rng();
        let corners = [(0.14, 0.14), (0.86, 0.14), (0.14, 0.86), (0.86, 0.86)];
        let (tx, ty) = corners[rng.random_range(0..4)];
        self.target_x = tx;
        self.target_y = ty;
    }
}

impl Default for TugOfWar {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for TugOfWar {
    fn name(&self) -> &'static str {
        "PAYLOAD PUSH"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        20.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.pushers.clear();
        self.core_x = 0.5;
        self.core_y = 0.5;
        self.core_vx = 0.0;
        self.core_vy = 0.0;
        self.last_pusher = None;
        self.relocate_target();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.pushers.push(Pusher {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.26,
                y: 0.5 + a.sin() * 0.26,
                ix: 0.0,
                iy: 0.0,
                boost: 0.0,
                boost_cd: 0.0,
                pts: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Shove the giant golden CORE into the green DROP ZONE!",
            "PUSH!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(p) = self.pushers.iter_mut().find(|p| p.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            p.ix = ix;
            p.iy = iy;
        }
        if is_dash(json) && p.boost_cd <= 0.0 {
            p.boost = 0.30;
            p.boost_cd = 1.0;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(p) = self.pushers.iter_mut().find(|p| p.id == *id) {
            p.ix = 0.0;
            p.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        for p in &mut self.pushers {
            p.boost = (p.boost - dt).max(0.0);
            p.boost_cd = (p.boost_cd - dt).max(0.0);
            let spd = if p.boost > 0.0 { 0.52 } else { 0.34 };
            p.x = (p.x + p.ix * spd * dt).clamp(0.05, 0.95);
            p.y = (p.y + p.iy * spd * dt).clamp(0.05, 0.95);

            let dx = self.core_x - p.x;
            let dy = self.core_y - p.y;
            let d = (dx * dx + dy * dy).sqrt();
            if d < 0.095 && d > 1e-4 {
                let power = if p.boost > 0.0 { 0.65 } else { 0.35 };
                self.core_vx += (dx / d) * power * dt * 8.0;
                self.core_vy += (dy / d) * power * dt * 8.0;
                self.last_pusher = Some(p.id.clone());
            }
        }
        let drag = (-2.6 * dt).exp();
        self.core_vx *= drag;
        self.core_vy *= drag;
        self.core_x = (self.core_x + self.core_vx * dt).clamp(0.08, 0.92);
        self.core_y = (self.core_y + self.core_vy * dt).clamp(0.08, 0.92);

        if ((self.core_x - self.target_x).powi(2) + (self.core_y - self.target_y).powi(2)).sqrt()
            < 0.11
        {
            if let Some(winner) = self.last_pusher.clone()
                && let Some(p) = self.pushers.iter_mut().find(|p| p.id == winner)
            {
                p.pts += 75;
            }
            self.core_x = 0.5;
            self.core_y = 0.5;
            self.core_vx = 0.0;
            self.core_vy = 0.0;
            self.relocate_target();
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Payload locked! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.pushers.iter().map(|p| (p.id.clone(), p.pts)).collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = vec![ArenaRect {
            x: self.target_x,
            y: self.target_y,
            w: 0.18,
            h: 0.18,
            rgb: (0.14, 0.54, 0.28),
            border_rgb: Some((0.55, 1.0, 0.65)),
            label: Some("DROP".to_string()),
        }];
        let mut entities = vec![ArenaEntity {
            x: self.core_x,
            y: self.core_y,
            radius: 0.058,
            rgb: (0.95, 0.78, 0.12),
            label: None,
            is_circle: true,
            border_rgb: Some((1.0, 1.0, 1.0)),
        }];
        for p in &self.pushers {
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.036,
                rgb: p.rgb,
                label: Some(format!("{} ({})", p.name, p.pts)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "PAYLOAD PUSH!".to_string(),
            subtext: "Shove the golden CORE into the green DROP zone (+75 pts)!".to_string(),
            banner_rgb: (0.14, 0.42, 0.28),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.06, 0.08, 0.12),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 4. ICE RINK (Slippery Low-Friction Sumo)
// ===========================================================================

#[derive(Debug, Clone)]
struct Skater {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    ix: f32,
    iy: f32,
    brake_cd: f32,
    alive: bool,
    survived: f32,
}

pub struct IceRink {
    skaters: Vec<Skater>,
    ring_r: f32,
    elapsed: f32,
    linger: Option<f32>,
    initial: usize,
}

impl IceRink {
    pub fn new() -> Self {
        Self {
            skaters: Vec::new(),
            ring_r: 0.46,
            elapsed: 0.0,
            linger: None,
            initial: 0,
        }
    }
}

impl Default for IceRink {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for IceRink {
    fn name(&self) -> &'static str {
        "ICE RINK"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.skaters.clear();
        self.ring_r = 0.46;
        self.elapsed = 0.0;
        self.linger = None;
        self.initial = players.len();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = if n == 1 { 0.0 } else { 0.20 };
            self.skaters.push(Skater {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * r,
                y: 0.5 + a.sin() * r,
                vx: 0.0,
                vy: 0.0,
                ix: 0.0,
                iy: 0.0,
                brake_cd: 0.0,
                alive: true,
                survived: 0.0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Super slippery ice! Tap BRAKE! to stop your slide!",
            "BRAKE!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(s) = self.skaters.iter_mut().find(|s| s.id == *id && s.alive) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            s.ix = ix;
            s.iy = iy;
        }
        if is_dash(json) && s.brake_cd <= 0.0 {
            s.vx *= 0.15;
            s.vy *= 0.15;
            s.brake_cd = 1.0;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(s) = self.skaters.iter_mut().find(|s| s.id == *id) {
            s.ix = 0.0;
            s.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        self.elapsed += dt;
        self.ring_r = 0.46 - (self.elapsed / 18.0).clamp(0.0, 1.0) * 0.25;
        let ice_drag = (-0.55 * dt).exp(); // ultra slippery!
        for s in &mut self.skaters {
            if !s.alive {
                continue;
            }
            s.survived += dt;
            s.brake_cd = (s.brake_cd - dt).max(0.0);
            s.vx = (s.vx + s.ix * 0.72 * dt) * ice_drag;
            s.vy = (s.vy + s.iy * 0.72 * dt) * ice_drag;
            s.x += s.vx * dt;
            s.y += s.vy * dt;
        }
        let len = self.skaters.len();
        for i in 0..len {
            for j in (i + 1)..len {
                if !self.skaters[i].alive || !self.skaters[j].alive {
                    continue;
                }
                let dx = self.skaters[j].x - self.skaters[i].x;
                let dy = self.skaters[j].y - self.skaters[i].y;
                let d2 = dx * dx + dy * dy;
                if d2 < 0.08_f32.powi(2) && d2 > 1e-6 {
                    let d = d2.sqrt();
                    let nx = dx / d;
                    let ny = dy / d;
                    self.skaters[i].vx -= nx * 0.28;
                    self.skaters[i].vy -= ny * 0.28;
                    self.skaters[j].vx += nx * 0.28;
                    self.skaters[j].vy += ny * 0.28;
                }
            }
        }
        for s in &mut self.skaters {
            if s.alive && ((s.x - 0.5).powi(2) + (s.y - 0.5).powi(2)).sqrt() > self.ring_r {
                s.alive = false;
                outbox.send_to(s.id.clone(), ServerMsg::wait("SLID OFF THE ICE!\nWatch TV!"));
            }
        }
        let alive = self.skaters.iter().filter(|s| s.alive).count();
        if (self.initial > 0 && alive == 0) || (self.initial >= 2 && alive == 1) {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Ice melted! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.skaters
            .iter()
            .map(|s| {
                let mut pts = (s.survived * 5.0).round() as i32;
                if s.alive {
                    pts += 100;
                }
                (s.id.clone(), pts)
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let entities = self
            .skaters
            .iter()
            .filter(|s| s.alive)
            .map(|s| ArenaEntity {
                x: s.x,
                y: s.y,
                radius: 0.038,
                rgb: s.rgb,
                label: Some(s.name.clone()),
                is_circle: true,
                border_rgb: Some((0.80, 0.96, 1.0)),
            })
            .collect();
        TvView {
            headline: "ICE RINK!".to_string(),
            subtext: "Stay on the shrinking slippery ice — tap BRAKE! to stop!".to_string(),
            banner_rgb: (0.14, 0.44, 0.62),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.04, 0.10, 0.18),
                ring_radius: Some(self.ring_r),
                ring_rgb: (0.45, 0.72, 0.88),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 5. SNIPER ALLEY (High-Speed Railgun Bolts)
// ===========================================================================

#[derive(Debug, Clone)]
struct Sniper {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    fx: f32,
    fy: f32,
    cd: f32,
    shield: f32,
    hits: u32,
}

#[derive(Debug, Clone)]
struct RailShot {
    owner: PlayerId,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
}

pub struct SniperAlley {
    snipers: Vec<Sniper>,
    shots: Vec<RailShot>,
}

impl SniperAlley {
    pub fn new() -> Self {
        Self {
            snipers: Vec::new(),
            shots: Vec::new(),
        }
    }
}

impl Default for SniperAlley {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for SniperAlley {
    fn name(&self) -> &'static str {
        "SNIPER ALLEY"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.snipers.clear();
        self.shots.clear();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.snipers.push(Sniper {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: (0.5 + a.cos() * 0.36).clamp(0.08, 0.92),
                y: (0.5 + a.sin() * 0.36).clamp(0.08, 0.92),
                ix: 0.0,
                iy: 0.0,
                fx: -a.cos(),
                fy: -a.sin(),
                cd: 0.0,
                shield: 0.5,
                hits: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Aim carefully & tap SNIPE! for hyper-fast railgun shots!",
            "SNIPE!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(s) = self.snipers.iter_mut().find(|s| s.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            s.ix = ix;
            s.iy = iy;
            let len = (ix * ix + iy * iy).sqrt();
            if len > 0.15 {
                s.fx = ix / len;
                s.fy = iy / len;
            }
        }
        if is_dash(json) && s.cd <= 0.0 {
            s.cd = 1.1;
            self.shots.push(RailShot {
                owner: s.id.clone(),
                rgb: s.rgb,
                x: s.x + s.fx * 0.05,
                y: s.y + s.fy * 0.05,
                vx: s.fx * 1.45,
                vy: s.fy * 1.45,
                life: 0.9,
            });
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(s) = self.snipers.iter_mut().find(|s| s.id == *id) {
            s.ix = 0.0;
            s.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        for s in &mut self.snipers {
            s.cd = (s.cd - dt).max(0.0);
            s.shield = (s.shield - dt).max(0.0);
            s.x = (s.x + s.ix * 0.28 * dt).clamp(0.05, 0.95);
            s.y = (s.y + s.iy * 0.28 * dt).clamp(0.05, 0.95);
        }
        let mut hits = Vec::new();
        for sh in &mut self.shots {
            sh.life -= dt;
            sh.x += sh.vx * dt;
            sh.y += sh.vy * dt;
            if !(0.01..=0.99).contains(&sh.x) || !(0.01..=0.99).contains(&sh.y) {
                sh.life = 0.0;
                continue;
            }
            for s in &mut self.snipers {
                if s.id == sh.owner || s.shield > 0.0 {
                    continue;
                }
                if (s.x - sh.x).powi(2) + (s.y - sh.y).powi(2) <= 0.048_f32.powi(2) {
                    s.shield = 1.2;
                    sh.life = 0.0;
                    hits.push(sh.owner.clone());
                    break;
                }
            }
        }
        self.shots.retain(|sh| sh.life > 0.0);
        for owner in hits {
            if let Some(s) = self.snipers.iter_mut().find(|s| s.id == owner) {
                s.hits += 1;
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Cease fire! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.snipers
            .iter()
            .map(|s| (s.id.clone(), (s.hits as i32) * 60))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        for sh in &self.shots {
            entities.push(ArenaEntity {
                x: sh.x,
                y: sh.y,
                radius: 0.016,
                rgb: (1.0, 0.95, 0.40),
                label: None,
                is_circle: true,
                border_rgb: Some(sh.rgb),
            });
        }
        for s in &self.snipers {
            entities.push(ArenaEntity {
                x: s.x,
                y: s.y,
                radius: 0.034,
                rgb: if s.shield > 0.0 { (0.6, 0.6, 0.7) } else { s.rgb },
                label: Some(format!("{} ({})", s.name, s.hits)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
            entities.push(ArenaEntity {
                x: s.x + s.fx * 0.06,
                y: s.y + s.fy * 0.06,
                radius: 0.008,
                rgb: (1.0, 0.3, 0.3),
                label: None,
                is_circle: true,
                border_rgb: None,
            });
        }
        TvView {
            headline: "SNIPER ALLEY!".to_string(),
            subtext: "Hyper-fast railgun shots (+60 pts per hit)!".to_string(),
            banner_rgb: (0.20, 0.24, 0.40),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.04, 0.05, 0.09),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 6. JUGGERNAUT (Giant Boss Tag)
// ===========================================================================

#[derive(Debug, Clone)]
struct JuggActor {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    dash_cd: f32,
    dash: f32,
    shield: f32,
    pts: f32,
}

pub struct MeteorTag {
    actors: Vec<JuggActor>,
    boss_idx: usize,
    swap_timer: f32,
    swap_interval: f32,
}

impl MeteorTag {
    pub fn new() -> Self {
        Self {
            actors: Vec::new(),
            boss_idx: 0,
            swap_timer: 6.0,
            swap_interval: 6.0,
        }
    }
}

impl Default for MeteorTag {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for MeteorTag {
    fn name(&self) -> &'static str {
        "JUGGERNAUT"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.actors.clear();
        self.boss_idx = 0;
        let n = players.len().max(1);
        self.swap_interval = (18.0 / n as f32).clamp(3.0, 6.0);
        self.swap_timer = self.swap_interval;
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.actors.push(JuggActor {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.30,
                y: 0.5 + a.sin() * 0.30,
                ix: 0.0,
                iy: 0.0,
                dash_cd: 0.0,
                dash: 0.0,
                shield: 0.4,
                pts: 0.0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "If you're the GIANT JUGGERNAUT, squash friends! Otherwise RUN!",
            "DASH!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(a) = self.actors.iter_mut().find(|a| a.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            a.ix = ix;
            a.iy = iy;
        }
        if is_dash(json) && a.dash_cd <= 0.0 {
            a.dash = 0.28;
            a.dash_cd = 1.1;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(a) = self.actors.iter_mut().find(|a| a.id == *id) {
            a.ix = 0.0;
            a.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        if self.actors.is_empty() {
            return false;
        }
        self.swap_timer -= dt;
        if self.swap_timer <= 0.0 {
            self.swap_timer = self.swap_interval;
            self.boss_idx = (self.boss_idx + 1) % self.actors.len();
        }
        for (i, a) in self.actors.iter_mut().enumerate() {
            a.dash = (a.dash - dt).max(0.0);
            a.dash_cd = (a.dash_cd - dt).max(0.0);
            a.shield = (a.shield - dt).max(0.0);
            if i != self.boss_idx && a.shield <= 0.0 {
                a.pts += 8.0 * dt;
            }
            let base = if i == self.boss_idx { 0.35 } else { 0.33 };
            let mult = if a.dash > 0.0 { 1.6 } else { 1.0 };
            a.x = (a.x + a.ix * base * mult * dt).clamp(0.06, 0.94);
            a.y = (a.y + a.iy * base * mult * dt).clamp(0.06, 0.94);
        }
        let bx = self.actors[self.boss_idx].x;
        let by = self.actors[self.boss_idx].y;
        let mut squashed = 0i32;
        for j in 0..self.actors.len() {
            if j == self.boss_idx || self.actors[j].shield > 0.0 {
                continue;
            }
            if (self.actors[j].x - bx).powi(2) + (self.actors[j].y - by).powi(2)
                <= 0.105_f32.powi(2)
            {
                self.actors[j].shield = 1.4;
                squashed += 1;
            }
        }
        self.actors[self.boss_idx].pts += (squashed as f32) * 35.0;
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Round over! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.actors
            .iter()
            .map(|a| (a.id.clone(), a.pts.round() as i32))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let entities = self
            .actors
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let is_boss = i == self.boss_idx;
                let pts_i = a.pts.round() as i32;
                ArenaEntity {
                    x: a.x,
                    y: a.y,
                    radius: if is_boss { 0.072 } else { 0.032 },
                    rgb: if is_boss {
                        (0.95, 0.22, 0.18)
                    } else if a.shield > 0.0 {
                        (0.6, 0.6, 0.7)
                    } else {
                        a.rgb
                    },
                    label: Some(if is_boss {
                        format!("{} [BOSS {}]", a.name, pts_i)
                    } else {
                        format!("{} ({})", a.name, pts_i)
                    }),
                    is_circle: true,
                    border_rgb: Some(if is_boss {
                        (0.98, 0.85, 0.18)
                    } else {
                        (1.0, 1.0, 1.0)
                    }),
                }
            })
            .collect();
        TvView {
            headline: "JUGGERNAUT!".to_string(),
            subtext: format!(
                "Giant BOSS squashes rivals (+45 pts) — boss rotates in {:.1}s!",
                self.swap_timer.max(0.0)
            ),
            banner_rgb: (0.50, 0.14, 0.14),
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
    use serde_json::json;

    #[test]
    fn sword_duel_slash_hits_nearby_rival() {
        let mut g = SwordDuel::new();
        let mut out = Outbox::default();
        let ps = vec![
            PlayerSnapshot {
                id: "p1".into(),
                name: "A".into(),
                color_rgb: (1.0, 0.0, 0.0),
                color_hex: "#f00",
                connected: true,
            },
            PlayerSnapshot {
                id: "p2".into(),
                name: "B".into(),
                color_rgb: (0.0, 0.0, 1.0),
                color_hex: "#00f",
                connected: true,
            },
        ];
        g.on_enter(&ps, &mut out);
        g.duelists[0].x = 0.5;
        g.duelists[0].y = 0.5;
        g.duelists[0].fx = 1.0;
        g.duelists[0].fy = 0.0;
        g.duelists[1].x = 0.58;
        g.duelists[1].y = 0.5;
        g.duelists[1].shield = 0.0;
        g.on_input(&"p1".into(), &json!({"dash": true}), &mut out);
        assert_eq!(g.duelists[0].hits, 1);
    }
}
