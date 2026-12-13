//! Physics Pack 2 — 10 additional physics-inspired microgames (total catalog: 73 games!):
//! 1. PendulumGauntlet (SurvivalDodge)   — Nonlinear harmonic pendulums + conveyor belts
//! 2. TrampolineRoyale (ActionArena)     — Side-view gravity + spring pads + mid-air stomps
//! 3. TetherTug        (ActionArena)     — Hooke's law spring-damper grapple tethers
//! 4. PinballPanic     (SportsTerritory) — High-restitution pinball bumpers + flipper bats
//! 5. ArtilleryIsland  (ActionArena)     — Parabolic ballistic shells + shifting wind
//! 6. DominoAvalanche  (SportsTerritory) — Directional chain-reaction domino cascades
//! 7. WindTunnel       (SurvivalDodge)   — Aerodynamic gusts, windbreak cover & anchor
//! 8. LaserMirror      (ActionArena)     — Optical law-of-reflection ricochet lasers
//! 9. BilliardBreak    (SportsTerritory) — 2D elastic pool momentum transfer + 4 pockets
//! 10. NewtonCradle    (SurvivalDodge)   — 1D elastic momentum-transfer rail spheres

use rand::RngExt;

use crate::games::{ArenaEntity, ArenaRect, Microgame, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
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
// 1. PENDULUM GAUNTLET (Nonlinear Harmonic Pendulums + Conveyor Belts)
// ===========================================================================

#[derive(Debug, Clone)]
struct Pendulum {
    pivot_x: f32,
    pivot_y: f32,
    len: f32,
    theta: f32,
    omega: f32,
}

#[derive(Debug, Clone)]
struct Runner {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    dive: f32,
    dive_cd: f32,
    alive: bool,
    survived: f32,
}

pub struct PendulumGauntlet {
    players: Vec<Runner>,
    pendulums: Vec<Pendulum>,
    elapsed: f32,
    linger: Option<f32>,
    initial: usize,
}

impl PendulumGauntlet {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            pendulums: Vec::new(),
            elapsed: 0.0,
            linger: None,
            initial: 0,
        }
    }
}

impl Default for PendulumGauntlet {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for PendulumGauntlet {
    fn name(&self) -> &'static str {
        "PENDULUM GAUNTLET"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players.clear();
        self.elapsed = 0.0;
        self.linger = None;
        self.initial = players.len();
        self.pendulums = vec![
            Pendulum { pivot_x: 0.28, pivot_y: 0.08, len: 0.42, theta: 1.05, omega: 0.0 },
            Pendulum { pivot_x: 0.50, pivot_y: 0.08, len: 0.52, theta: -1.15, omega: 0.0 },
            Pendulum { pivot_x: 0.72, pivot_y: 0.08, len: 0.44, theta: 0.95, omega: 0.4 },
        ];
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.players.push(Runner {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.28,
                y: 0.74 + a.sin() * 0.10,
                ix: 0.0,
                iy: 0.0,
                dive: 0.0,
                dive_cd: 0.0,
                alive: true,
                survived: 0.0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Dodge swinging pendulums & conveyor belts! DIVE! ducks under blades!",
            "DIVE!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(p) = self.players.iter_mut().find(|p| p.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            p.ix = ix;
            p.iy = iy;
        }
        if is_action(json) && p.dive_cd <= 0.0 && p.alive {
            p.dive = 0.36;
            p.dive_cd = 1.35;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(p) = self.players.iter_mut().find(|p| p.id == *id) {
            p.ix = 0.0;
            p.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        self.elapsed += dt;
        let g = 3.2 + (self.elapsed / 18.0) * 2.2;
        for pend in &mut self.pendulums {
            let alpha = -(g / pend.len) * pend.theta.sin();
            pend.omega += alpha * dt;
            pend.theta += pend.omega * dt;
        }
        for p in &mut self.players {
            if !p.alive {
                continue;
            }
            p.survived += dt;
            p.dive = (p.dive - dt).max(0.0);
            p.dive_cd = (p.dive_cd - dt).max(0.0);
            // Opposing conveyor belts in upper/lower halves
            let belt_vx = if p.y < 0.50 { 0.14 } else { -0.14 };
            let spd = if p.dive > 0.0 { 0.48 } else { 0.34 };
            p.x = (p.x + (p.ix * spd + belt_vx) * dt).clamp(0.05, 0.95);
            p.y = (p.y + p.iy * spd * dt).clamp(0.14, 0.93);

            if p.dive <= 0.0 {
                for pend in &self.pendulums {
                    // Lethal near bottom of arc (|theta| < 0.65)
                    if pend.theta.abs() > 0.68 {
                        continue;
                    }
                    let bx = pend.pivot_x + pend.theta.sin() * pend.len;
                    let by = pend.pivot_y + pend.theta.cos() * pend.len;
                    if (p.x - bx).powi(2) + (p.y - by).powi(2) <= 0.072_f32.powi(2) {
                        p.alive = false;
                        outbox.send_to(p.id.clone(), ServerMsg::wait("CLIPPED BY PENDULUM!\nWatch TV!"));
                        break;
                    }
                }
            }
        }
        if self.initial > 0 && self.players.iter().filter(|p| p.alive).count() == 0 {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Gauntlet cleared! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players
            .iter()
            .map(|p| {
                let mut pts = (p.survived * 5.0).round() as i32;
                if p.alive {
                    pts += 100;
                }
                (p.id.clone(), pts)
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = vec![
            ArenaRect {
                x: 0.5,
                y: 0.34,
                w: 0.92,
                h: 0.14,
                rgb: (0.14, 0.18, 0.28),
                border_rgb: Some((0.30, 0.45, 0.65)),
                label: Some("BELT >>>".into()),
            },
            ArenaRect {
                x: 0.5,
                y: 0.68,
                w: 0.92,
                h: 0.14,
                rgb: (0.14, 0.18, 0.28),
                border_rgb: Some((0.30, 0.45, 0.65)),
                label: Some("<<< BELT".into()),
            },
        ];
        let mut entities = Vec::new();
        for pend in &self.pendulums {
            let bx = pend.pivot_x + pend.theta.sin() * pend.len;
            let by = pend.pivot_y + pend.theta.cos() * pend.len;
            let lethal = pend.theta.abs() <= 0.68;
            for k in 1..=3 {
                let t = k as f32 / 4.0;
                entities.push(ArenaEntity {
                    x: pend.pivot_x + (bx - pend.pivot_x) * t,
                    y: pend.pivot_y + (by - pend.pivot_y) * t,
                    radius: 0.008,
                    rgb: (0.65, 0.70, 0.78),
                    label: None,
                    is_circle: true,
                    border_rgb: None,
                });
            }
            entities.push(ArenaEntity {
                x: bx,
                y: by,
                radius: 0.044,
                rgb: if lethal { (0.95, 0.22, 0.18) } else { (0.42, 0.36, 0.46) },
                label: None,
                is_circle: true,
                border_rgb: Some(if lethal { (1.0, 0.85, 0.20) } else { (0.65, 0.65, 0.72) }),
            });
        }
        for p in self.players.iter().filter(|p| p.alive) {
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: if p.dive > 0.0 { 0.022 } else { 0.032 },
                rgb: p.rgb,
                label: Some(p.name.clone()),
                is_circle: true,
                border_rgb: Some(if p.dive > 0.0 { (0.35, 0.95, 1.0) } else { (1.0, 1.0, 1.0) }),
            });
        }
        TvView {
            headline: "PENDULUM GAUNTLET!".to_string(),
            subtext: "Red pendulum bobs are LETHAL at bottom of swing — DIVE! to duck under!".to_string(),
            banner_rgb: (0.36, 0.18, 0.34),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.07, 0.07, 0.11),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 2. TRAMPOLINE ROYALE (Side-View Gravity + Spring Pads + Mid-Air Stomps)
// ===========================================================================

#[derive(Debug, Clone)]
struct Bouncer {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    ix: f32,
    slam_cd: f32,
    shield: f32,
    stomps: u32,
}

pub struct TrampolineRoyale {
    players: Vec<Bouncer>,
    pad_compress: [f32; 4],
}

impl TrampolineRoyale {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            pad_compress: [0.0; 4],
        }
    }
}

impl Default for TrampolineRoyale {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for TrampolineRoyale {
    fn name(&self) -> &'static str {
        "TRAMPOLINE ROYALE"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players.clear();
        self.pad_compress = [0.0; 4];
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let x = 0.16 + (i as f32 / n as f32) * 0.68;
            self.players.push(Bouncer {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x,
                y: 0.45,
                vx: 0.0,
                vy: -0.2,
                ix: 0.0,
                slam_cd: 0.0,
                shield: 0.5,
                stomps: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Bounce on spring pads & land ON TOP of rivals! Tap SLAM! to dive!",
            "SLAM!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(p) = self.players.iter_mut().find(|p| p.id == *id) else {
            return;
        };
        if let Some((ix, _)) = parse_stick(json) {
            p.ix = ix;
        }
        if is_action(json) && p.slam_cd <= 0.0 {
            p.vy = 1.25;
            p.slam_cd = 0.75;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(p) = self.players.iter_mut().find(|p| p.id == *id) {
            p.ix = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        for c in &mut self.pad_compress {
            *c = (*c - dt * 4.0).max(0.0);
        }
        let drag_x = (-3.5 * dt).exp();
        for p in &mut self.players {
            p.slam_cd = (p.slam_cd - dt).max(0.0);
            p.shield = (p.shield - dt).max(0.0);
            p.vx = p.vx * drag_x + p.ix * 1.45 * dt;
            p.vy += 1.65 * dt; // gravity downward (+y)
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            if p.x < 0.06 || p.x > 0.94 {
                p.vx = -p.vx * 0.7;
                p.x = p.x.clamp(0.06, 0.94);
            }
            if p.y < 0.12 {
                p.y = 0.12;
                p.vy = p.vy.abs() * 0.65;
            }
            if p.y >= 0.84 {
                p.y = 0.84;
                let pad_idx = ((p.x * 4.0).floor() as usize).min(3);
                self.pad_compress[pad_idx] = 1.0;
                // Spring bounce proportional to impact speed!
                p.vy = -(0.88 + p.vy.abs() * 0.28).min(1.25);
            }
        }
        let n = self.players.len();
        for i in 0..n {
            for j in (i + 1)..n {
                let dx = self.players[j].x - self.players[i].x;
                let dy = self.players[j].y - self.players[i].y;
                if dx * dx + dy * dy <= 0.068_f32.powi(2) {
                    // Whoever is higher (smaller y) and moving down stomps the other!
                    if self.players[i].y + 0.015 < self.players[j].y
                        && self.players[j].shield <= 0.0
                    {
                        self.players[i].stomps += 1;
                        self.players[i].vy = -0.95;
                        self.players[j].vy = 0.95;
                        self.players[j].shield = 1.0;
                    } else if self.players[j].y + 0.015 < self.players[i].y
                        && self.players[i].shield <= 0.0
                    {
                        self.players[j].stomps += 1;
                        self.players[j].vy = -0.95;
                        self.players[i].vy = 0.95;
                        self.players[i].shield = 1.0;
                    } else {
                        // Side elastic bounce
                        let nx = if dx >= 0.0 { 1.0 } else { -1.0 };
                        self.players[i].vx -= nx * 0.35;
                        self.players[j].vx += nx * 0.35;
                    }
                }
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Bounce complete! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players
            .iter()
            .map(|p| (p.id.clone(), ((p.stomps as i32) * 45 + 40).min(240)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut rects = Vec::new();
        for (i, &comp) in self.pad_compress.iter().enumerate() {
            rects.push(ArenaRect {
                x: 0.125 + (i as f32) * 0.25,
                y: 0.90 + comp * 0.03,
                w: 0.22,
                h: 0.05,
                rgb: (0.20, 0.82, 0.56),
                border_rgb: Some((1.0, 1.0, 1.0)),
                label: Some("SPRING".into()),
            });
        }
        let entities = self
            .players
            .iter()
            .map(|p| ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.034,
                rgb: if p.shield > 0.0 { (0.65, 0.68, 0.78) } else { p.rgb },
                label: Some(format!("{} ({})", p.name, p.stomps)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            })
            .collect();
        TvView {
            headline: "TRAMPOLINE ROYALE!".to_string(),
            subtext: "Bounce high & SLAM! onto rivals from above (+45 per stomp)!".to_string(),
            banner_rgb: (0.14, 0.44, 0.36),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.06, 0.10, 0.14),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 3. TETHER TUG (Hooke's Law Spring-Damper Grapple Arena)
// ===========================================================================

#[derive(Debug, Clone)]
struct Grappler {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    ix: f32,
    iy: f32,
    tether_target: Option<usize>,
    tether_t: f32,
    cd: f32,
    alive: bool,
    survived: f32,
    kos: u32,
    last_hit_by: Option<PlayerId>,
}

pub struct TetherTug {
    players: Vec<Grappler>,
    ring_r: f32,
    linger: Option<f32>,
    initial: usize,
}

impl TetherTug {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            ring_r: 0.44,
            linger: None,
            initial: 0,
        }
    }
}

impl Default for TetherTug {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for TetherTug {
    fn name(&self) -> &'static str {
        "TETHER TUG"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players.clear();
        self.ring_r = 0.44;
        self.linger = None;
        self.initial = players.len();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = if n == 1 { 0.0 } else { 0.24 };
            self.players.push(Grappler {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * r,
                y: 0.5 + a.sin() * r,
                vx: 0.0,
                vy: 0.0,
                ix: 0.0,
                iy: 0.0,
                tether_target: None,
                tether_t: 0.0,
                cd: 0.0,
                alive: true,
                survived: 0.0,
                kos: 0,
                last_hit_by: None,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Tap GRAPPLE! to latch a spring tether onto rivals & yank them off the ring!",
            "GRAPPLE!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(idx) = self.players.iter().position(|p| p.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            self.players[idx].ix = ix;
            self.players[idx].iy = iy;
        }
        if is_action(json) && self.players[idx].cd <= 0.0 && self.players[idx].alive {
            let mx = self.players[idx].x;
            let my = self.players[idx].y;
            let target = self
                .players
                .iter()
                .enumerate()
                .filter(|&(j, o)| j != idx && o.alive)
                .min_by(|(_, a), (_, b)| {
                    let da = (a.x - mx).powi(2) + (a.y - my).powi(2);
                    let db = (b.x - mx).powi(2) + (b.y - my).powi(2);
                    da.total_cmp(&db)
                })
                .map(|(j, _)| j);
            if let Some(t) = target {
                self.players[idx].tether_target = Some(t);
                self.players[idx].tether_t = 0.75;
                self.players[idx].cd = 1.1;
            }
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(p) = self.players.iter_mut().find(|p| p.id == *id) {
            p.ix = 0.0;
            p.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        self.ring_r = (self.ring_r - 0.008 * dt).max(0.24);
        let drag = (-3.6 * dt).exp();
        let n = self.players.len();
        // Hooke's Law spring-damper forces between tethered pairs
        for i in 0..n {
            if !self.players[i].alive {
                continue;
            }
            if let Some(t) = self.players[i].tether_target {
                if t < n && self.players[t].alive && self.players[i].tether_t > 0.0 {
                    let dx = self.players[i].x - self.players[t].x;
                    let dy = self.players[i].y - self.players[t].y;
                    let dist = (dx * dx + dy * dy).sqrt().max(0.02);
                    let rest = 0.08;
                    let stretch = dist - rest;
                    let k = 6.5;
                    let fx = (dx / dist) * stretch * k;
                    let fy = (dy / dist) * stretch * k;
                    // Target gets yanked harder toward the grappler!
                    self.players[t].vx += fx * dt;
                    self.players[t].vy += fy * dt;
                    self.players[i].vx -= fx * 0.35 * dt;
                    self.players[i].vy -= fy * 0.35 * dt;
                    self.players[t].last_hit_by = Some(self.players[i].id.clone());
                } else {
                    self.players[i].tether_target = None;
                }
            }
        }
        let mut kos = Vec::new();
        for p in &mut self.players {
            if !p.alive {
                continue;
            }
            p.survived += dt;
            p.cd = (p.cd - dt).max(0.0);
            p.tether_t = (p.tether_t - dt).max(0.0);
            if p.tether_t <= 0.0 {
                p.tether_target = None;
            }
            p.vx = p.vx * drag + p.ix * 1.45 * dt;
            p.vy = p.vy * drag + p.iy * 1.45 * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            if ((p.x - 0.5).powi(2) + (p.y - 0.5).powi(2)).sqrt() > self.ring_r {
                p.alive = false;
                if let Some(k) = p.last_hit_by.clone() {
                    kos.push(k);
                }
                outbox.send_to(p.id.clone(), ServerMsg::wait("YANKED OUT!\nWatch TV!"));
            }
        }
        for k in kos {
            if let Some(p) = self.players.iter_mut().find(|p| p.id == k) {
                p.kos += 1;
            }
        }
        let alive_n = self.players.iter().filter(|p| p.alive).count();
        if (self.initial > 1 && alive_n <= 1) || (self.initial == 1 && alive_n == 0) {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Tethers released! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players
            .iter()
            .map(|p| {
                let pts = (p.survived * 4.0).round() as i32
                    + (p.kos as i32) * 45
                    + if p.alive { 100 } else { 0 };
                (p.id.clone(), pts.min(250))
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        for p in self.players.iter().filter(|p| p.alive) {
            if let Some(t) = p.tether_target
                && let Some(other) = self.players.get(t)
                && other.alive
            {
                for k in 1..=4 {
                    let f = k as f32 / 5.0;
                    entities.push(ArenaEntity {
                        x: p.x + (other.x - p.x) * f,
                        y: p.y + (other.y - p.y) * f,
                        radius: 0.009,
                        rgb: (0.98, 0.85, 0.22),
                        label: None,
                        is_circle: true,
                        border_rgb: None,
                    });
                }
            }
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.034,
                rgb: p.rgb,
                label: Some(format!("{} ({})", p.name, p.kos)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "TETHER TUG!".to_string(),
            subtext: "GRAPPLE! rivals with spring tethers and sling them off the ring!".to_string(),
            banner_rgb: (0.44, 0.28, 0.12),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.08, 0.07, 0.12),
                ring_radius: Some(self.ring_r),
                ring_rgb: (0.95, 0.65, 0.18),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 4. PINBALL PANIC (High-Restitution Elastic Bumpers + Flipper Bats)
// ===========================================================================

#[derive(Debug, Clone)]
struct PinBall {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    owner: Option<PlayerId>,
}

#[derive(Debug, Clone)]
struct PinPlayer {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    flip: f32,
    flip_cd: f32,
    pts: i32,
}

const BUMPERS: [(f32, f32); 5] = [
    (0.30, 0.28),
    (0.70, 0.28),
    (0.50, 0.45),
    (0.32, 0.62),
    (0.68, 0.62),
];

pub struct PinballPanic {
    players: Vec<PinPlayer>,
    balls: Vec<PinBall>,
}

impl PinballPanic {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            balls: Vec::new(),
        }
    }
}

impl Default for PinballPanic {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for PinballPanic {
    fn name(&self) -> &'static str {
        "PINBALL PANIC"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players.clear();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let x = 0.20 + (i as f32 / n as f32) * 0.60;
            self.players.push(PinPlayer {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x,
                y: 0.80,
                ix: 0.0,
                iy: 0.0,
                flip: 0.0,
                flip_cd: 0.0,
                pts: 0,
            });
        }
        let mut rng = rand::rng();
        self.balls = (0..3)
            .map(|_| PinBall {
                x: rng.random_range(0.25..=0.75),
                y: 0.18,
                vx: rng.random_range(-0.35..=0.35),
                vy: 0.25,
                owner: None,
            })
            .collect();
        outbox.broadcast(ServerMsg::pad(
            "Bat golden pinballs into neon bumpers (+15) & top jackpot (+55)!",
            "FLIP!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(p) = self.players.iter_mut().find(|p| p.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            p.ix = ix;
            p.iy = iy;
        }
        if is_action(json) && p.flip_cd <= 0.0 {
            p.flip = 0.24;
            p.flip_cd = 0.55;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(p) = self.players.iter_mut().find(|p| p.id == *id) {
            p.ix = 0.0;
            p.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        for p in &mut self.players {
            p.flip = (p.flip - dt).max(0.0);
            p.flip_cd = (p.flip_cd - dt).max(0.0);
            p.x = (p.x + p.ix * 0.42 * dt).clamp(0.08, 0.92);
            p.y = (p.y + p.iy * 0.36 * dt).clamp(0.55, 0.92);
        }
        let mut awards: Vec<(PlayerId, i32)> = Vec::new();
        for b in &mut self.balls {
            b.vy += 0.52 * dt; // table slope gravity
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            if b.x < 0.05 || b.x > 0.95 {
                b.vx = -b.vx * 0.92;
                b.x = b.x.clamp(0.05, 0.95);
            }
            if b.y < 0.05 {
                if (0.38..=0.62).contains(&b.x)
                    && let Some(owner) = b.owner.clone()
                {
                    awards.push((owner, 55));
                }
                b.vy = b.vy.abs() * 0.9;
                b.y = 0.05;
            }
            if b.y > 0.95 {
                b.vy = -0.68;
                b.y = 0.95;
            }
            // High-restitution bumpers (e = 1.45!)
            for &(bx, by) in &BUMPERS {
                let dx = b.x - bx;
                let dy = b.y - by;
                let dist = (dx * dx + dy * dy).sqrt().max(0.001);
                if dist < 0.068 {
                    let nx = dx / dist;
                    let ny = dy / dist;
                    b.x = bx + nx * 0.07;
                    b.y = by + ny * 0.07;
                    b.vx = nx * 0.72;
                    b.vy = ny * 0.72;
                    if let Some(owner) = b.owner.clone() {
                        awards.push((owner, 15));
                    }
                }
            }
            // Player flipper collisions
            for p in &self.players {
                let reach = if p.flip > 0.0 { 0.088 } else { 0.055 };
                let dx = b.x - p.x;
                let dy = b.y - p.y;
                let dist = (dx * dx + dy * dy).sqrt().max(0.001);
                if dist < reach {
                    let nx = dx / dist;
                    let ny = dy / dist;
                    let power = if p.flip > 0.0 { 0.98 } else { 0.62 };
                    b.vx = nx * power + p.ix * 0.35;
                    b.vy = (ny * power - 0.35).min(-0.45);
                    b.owner = Some(p.id.clone());
                }
            }
            let spd = (b.vx * b.vx + b.vy * b.vy).sqrt();
            if spd > 1.05 {
                b.vx *= 1.05 / spd;
                b.vy *= 1.05 / spd;
            }
        }
        for (id, pts) in awards {
            if let Some(p) = self.players.iter_mut().find(|p| p.id == id) {
                p.pts = (p.pts + pts).min(250);
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Tilt! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players.iter().map(|p| (p.id.clone(), p.pts)).collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = vec![ArenaRect {
            x: 0.5,
            y: 0.05,
            w: 0.24,
            h: 0.05,
            rgb: (0.95, 0.78, 0.14),
            border_rgb: Some((1.0, 1.0, 1.0)),
            label: Some("JACKPOT +55".into()),
        }];
        let mut entities = Vec::new();
        for &(bx, by) in &BUMPERS {
            entities.push(ArenaEntity {
                x: bx,
                y: by,
                radius: 0.044,
                rgb: (0.85, 0.22, 0.62),
                label: None,
                is_circle: true,
                border_rgb: Some((0.35, 0.95, 1.0)),
            });
        }
        for b in &self.balls {
            entities.push(ArenaEntity {
                x: b.x,
                y: b.y,
                radius: 0.022,
                rgb: (0.98, 0.90, 0.22),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        for p in &self.players {
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: if p.flip > 0.0 { 0.048 } else { 0.034 },
                rgb: p.rgb,
                label: Some(format!("{} ({})", p.name, p.pts)),
                is_circle: true,
                border_rgb: Some(if p.flip > 0.0 { (1.0, 0.95, 0.30) } else { (1.0, 1.0, 1.0) }),
            });
        }
        TvView {
            headline: "PINBALL PANIC!".to_string(),
            subtext: "FLIP! pinballs into neon bumpers (+15) & top JACKPOT (+55)!".to_string(),
            banner_rgb: (0.45, 0.12, 0.42),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.07, 0.05, 0.14),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 5. ARTILLERY ISLAND (Parabolic Ballistic Shells + Shifting Wind)
// ===========================================================================

#[derive(Debug, Clone)]
struct Cannon {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    aim_x: f32,
    aim_y: f32,
    cd: f32,
    shield: f32,
    hits: u32,
}

#[derive(Debug, Clone)]
struct Shell {
    owner: PlayerId,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
}

pub struct ArtilleryIsland {
    cannons: Vec<Cannon>,
    shells: Vec<Shell>,
    wind_x: f32,
    wind_t: f32,
}

impl ArtilleryIsland {
    pub fn new() -> Self {
        Self {
            cannons: Vec::new(),
            shells: Vec::new(),
            wind_x: 0.25,
            wind_t: 4.0,
        }
    }
}

impl Default for ArtilleryIsland {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for ArtilleryIsland {
    fn name(&self) -> &'static str {
        "ARTILLERY ISLAND"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.cannons.clear();
        self.shells.clear();
        self.wind_x = 0.35;
        self.wind_t = 4.0;
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let x = 0.14 + (i as f32 / n as f32) * 0.72;
            self.cannons.push(Cannon {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x,
                y: 0.80,
                ix: 0.0,
                iy: 0.0,
                aim_x: if x < 0.5 { 0.6 } else { -0.6 },
                aim_y: -0.8,
                cd: 0.0,
                shield: 0.4,
                hits: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Aim ballistic mortars against the WIND! Tap FIRE! to lob shells (+45)!",
            "FIRE!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(c) = self.cannons.iter_mut().find(|c| c.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            c.ix = ix;
            c.iy = iy;
            if (ix * ix + iy * iy) > 0.04 {
                c.aim_x = ix;
                c.aim_y = iy.min(-0.25); // always arc upward!
            }
        }
        if is_action(json) && c.cd <= 0.0 {
            c.cd = 0.75;
            let len = (c.aim_x * c.aim_x + c.aim_y * c.aim_y).sqrt().max(0.1);
            self.shells.push(Shell {
                owner: c.id.clone(),
                x: c.x,
                y: c.y - 0.04,
                vx: (c.aim_x / len) * 0.75,
                vy: (c.aim_y / len) * 0.92,
                life: 3.0,
            });
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(c) = self.cannons.iter_mut().find(|c| c.id == *id) {
            c.ix = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        self.wind_t -= dt;
        if self.wind_t <= 0.0 {
            self.wind_t = 4.0;
            self.wind_x = rand::rng().random_range(-0.65..=0.65);
        }
        for c in &mut self.cannons {
            c.cd = (c.cd - dt).max(0.0);
            c.shield = (c.shield - dt).max(0.0);
            c.x = (c.x + c.ix * 0.28 * dt).clamp(0.06, 0.94);
        }
        let mut hits: Vec<PlayerId> = Vec::new();
        for sh in &mut self.shells {
            sh.life -= dt;
            sh.vx += self.wind_x * dt;
            sh.vy += 1.05 * dt; // gravity
            sh.x += sh.vx * dt;
            sh.y += sh.vy * dt;
            for c in &mut self.cannons {
                if c.id == sh.owner || c.shield > 0.0 {
                    continue;
                }
                if (c.x - sh.x).powi(2) + (c.y - sh.y).powi(2) <= 0.065_f32.powi(2) {
                    c.shield = 0.95;
                    hits.push(sh.owner.clone());
                    sh.life = 0.0;
                    break;
                }
            }
        }
        self.shells
            .retain(|s| s.life > 0.0 && (-0.05..=1.05).contains(&s.x) && s.y <= 0.90);
        for h in hits {
            if let Some(c) = self.cannons.iter_mut().find(|c| c.id == h) {
                c.hits += 1;
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Ceasefire! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.cannons
            .iter()
            .map(|c| (c.id.clone(), ((c.hits as i32) * 45).min(250)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = vec![ArenaRect {
            x: 0.5,
            y: 0.90,
            w: 1.0,
            h: 0.14,
            rgb: (0.22, 0.44, 0.24),
            border_rgb: Some((0.40, 0.72, 0.36)),
            label: None,
        }];
        let mut entities = Vec::new();
        for sh in &self.shells {
            entities.push(ArenaEntity {
                x: sh.x,
                y: sh.y,
                radius: 0.018,
                rgb: (1.0, 0.65, 0.15),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        for c in &self.cannons {
            entities.push(ArenaEntity {
                x: c.x,
                y: c.y,
                radius: 0.034,
                rgb: if c.shield > 0.0 { (0.65, 0.68, 0.78) } else { c.rgb },
                label: Some(format!("{} ({})", c.name, c.hits)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        let dir = if self.wind_x >= 0.0 { ">>>" } else { "<<<" };
        TvView {
            headline: "ARTILLERY ISLAND!".to_string(),
            subtext: format!(
                "WIND {dir} ({:+.2})  |  Lob ballistic shells onto rivals (+45)!",
                self.wind_x
            ),
            banner_rgb: (0.20, 0.38, 0.24),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.08, 0.14, 0.22),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 6. DOMINO AVALANCHE (Chain-Reaction Knockdown Cascades)
// ===========================================================================

#[derive(Debug, Clone)]
struct Domino {
    x: f32,
    y: f32,
    standing: bool,
    fall_t: f32,
    dx: f32,
    dy: f32,
    owner: Option<PlayerId>,
}

#[derive(Debug, Clone)]
struct Rammer {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    ram: f32,
    ram_cd: f32,
    pts: i32,
}

pub struct DominoAvalanche {
    players: Vec<Rammer>,
    dominoes: Vec<Domino>,
}

impl DominoAvalanche {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            dominoes: Vec::new(),
        }
    }
    fn spawn_grid(&mut self) {
        self.dominoes.clear();
        for r in 0..4 {
            for c in 0..6 {
                self.dominoes.push(Domino {
                    x: 0.16 + (c as f32) * 0.136,
                    y: 0.20 + (r as f32) * 0.20,
                    standing: true,
                    fall_t: 0.0,
                    dx: 0.0,
                    dy: 0.0,
                    owner: None,
                });
            }
        }
    }
}

impl Default for DominoAvalanche {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for DominoAvalanche {
    fn name(&self) -> &'static str {
        "DOMINO AVALANCHE"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players.clear();
        self.spawn_grid();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.players.push(Rammer {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.36,
                y: 0.5 + a.sin() * 0.36,
                ix: 0.0,
                iy: 0.0,
                ram: 0.0,
                ram_cd: 0.0,
                pts: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "RAM! into domino rows to trigger huge chain reactions (+10 each)!",
            "RAM!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(p) = self.players.iter_mut().find(|p| p.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            p.ix = ix;
            p.iy = iy;
        }
        if is_action(json) && p.ram_cd <= 0.0 {
            p.ram = 0.28;
            p.ram_cd = 0.9;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(p) = self.players.iter_mut().find(|p| p.id == *id) {
            p.ix = 0.0;
            p.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        for p in &mut self.players {
            p.ram = (p.ram - dt).max(0.0);
            p.ram_cd = (p.ram_cd - dt).max(0.0);
            let spd = if p.ram > 0.0 { 0.55 } else { 0.34 };
            p.x = (p.x + p.ix * spd * dt).clamp(0.05, 0.95);
            p.y = (p.y + p.iy * spd * dt).clamp(0.05, 0.95);
            for d in &mut self.dominoes {
                if !d.standing {
                    continue;
                }
                if (p.x - d.x).powi(2) + (p.y - d.y).powi(2) <= 0.056_f32.powi(2) {
                    let len = (p.ix * p.ix + p.iy * p.iy).sqrt();
                    let (dx, dy) = if len > 0.1 { (p.ix / len, p.iy / len) } else { (1.0, 0.0) };
                    d.standing = false;
                    d.fall_t = 0.22;
                    d.dx = dx;
                    d.dy = dy;
                    d.owner = Some(p.id.clone());
                    p.pts = (p.pts + 10).min(250);
                }
            }
        }
        // Chain-reaction cascade propagation!
        let mut triggers: Vec<(usize, f32, f32, PlayerId)> = Vec::new();
        for i in 0..self.dominoes.len() {
            if !self.dominoes[i].standing && self.dominoes[i].fall_t > 0.0 {
                self.dominoes[i].fall_t -= dt;
                if self.dominoes[i].fall_t <= 0.0
                    && let Some(owner) = self.dominoes[i].owner.clone()
                {
                    let tip_x = self.dominoes[i].x + self.dominoes[i].dx * 0.14;
                    let tip_y = self.dominoes[i].y + self.dominoes[i].dy * 0.14;
                    for (j, other) in self.dominoes.iter().enumerate() {
                        if other.standing
                            && (other.x - tip_x).powi(2) + (other.y - tip_y).powi(2)
                                <= 0.085_f32.powi(2)
                        {
                            triggers.push((j, self.dominoes[i].dx, self.dominoes[i].dy, owner.clone()));
                        }
                    }
                }
            }
        }
        for (j, dx, dy, owner) in triggers {
            if self.dominoes[j].standing {
                self.dominoes[j].standing = false;
                self.dominoes[j].fall_t = 0.18;
                self.dominoes[j].dx = dx;
                self.dominoes[j].dy = dy;
                self.dominoes[j].owner = Some(owner.clone());
                if let Some(p) = self.players.iter_mut().find(|p| p.id == owner) {
                    p.pts = (p.pts + 10).min(250);
                }
            }
        }
        if self.dominoes.iter().all(|d| !d.standing && d.fall_t <= 0.0) {
            self.spawn_grid();
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Dominoes cleared! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players.iter().map(|p| (p.id.clone(), p.pts)).collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = self
            .dominoes
            .iter()
            .filter(|d| d.standing || d.fall_t > 0.0)
            .map(|d| ArenaRect {
                x: d.x,
                y: d.y,
                w: 0.032,
                h: 0.056,
                rgb: if d.standing { (0.92, 0.90, 0.84) } else { (0.98, 0.65, 0.18) },
                border_rgb: Some((0.20, 0.22, 0.30)),
                label: None,
            })
            .collect();
        let entities = self
            .players
            .iter()
            .map(|p| ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.032,
                rgb: p.rgb,
                label: Some(format!("{} ({})", p.name, p.pts)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            })
            .collect();
        TvView {
            headline: "DOMINO AVALANCHE!".to_string(),
            subtext: "RAM! into aligned dominoes to trigger chain reactions (+10 each)!".to_string(),
            banner_rgb: (0.48, 0.34, 0.14),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.09, 0.08, 0.12),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 7. WIND TUNNEL (Aerodynamic Gusts + Windbreak Cover + Anchor)
// ===========================================================================

#[derive(Debug, Clone)]
struct Shard {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
}

#[derive(Debug, Clone)]
struct Flyer {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    anchor: f32,
    anchor_cd: f32,
    alive: bool,
    survived: f32,
}

const WINDBREAKS: [(f32, f32); 3] = [(0.30, 0.32), (0.70, 0.32), (0.50, 0.68)];

pub struct WindTunnel {
    players: Vec<Flyer>,
    shards: Vec<Shard>,
    gust_x: f32,
    gust_y: f32,
    gust_t: f32,
    spawn_t: f32,
    linger: Option<f32>,
    initial: usize,
}

impl WindTunnel {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            shards: Vec::new(),
            gust_x: 0.24,
            gust_y: 0.0,
            gust_t: 4.5,
            spawn_t: 0.6,
            linger: None,
            initial: 0,
        }
    }
}

impl Default for WindTunnel {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for WindTunnel {
    fn name(&self) -> &'static str {
        "WIND TUNNEL"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players.clear();
        self.shards.clear();
        self.gust_x = 0.24;
        self.gust_y = 0.0;
        self.gust_t = 4.5;
        self.spawn_t = 0.6;
        self.linger = None;
        self.initial = players.len();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.players.push(Flyer {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.20,
                y: 0.5 + a.sin() * 0.20,
                ix: 0.0,
                iy: 0.0,
                anchor: 0.0,
                anchor_cd: 0.0,
                alive: true,
                survived: 0.0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Fight hurricane gusts & dodge debris! Tap ANCHOR! to hold ground!",
            "ANCHOR!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(p) = self.players.iter_mut().find(|p| p.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            p.ix = ix;
            p.iy = iy;
        }
        if is_action(json) && p.anchor_cd <= 0.0 && p.alive {
            p.anchor = 0.85;
            p.anchor_cd = 1.6;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(p) = self.players.iter_mut().find(|p| p.id == *id) {
            p.ix = 0.0;
            p.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        self.gust_t -= dt;
        if self.gust_t <= 0.0 {
            self.gust_t = 4.2;
            let a = rand::rng().random_range(0.0..std::f32::consts::TAU);
            self.gust_x = a.cos() * 0.26;
            self.gust_y = a.sin() * 0.26;
        }
        self.spawn_t -= dt;
        if self.spawn_t <= 0.0 {
            self.spawn_t = 0.52;
            let mut rng = rand::rng();
            let sx = if self.gust_x >= 0.0 { 0.02 } else { 0.98 };
            let sy = rng.random_range(0.08..=0.92);
            self.shards.push(Shard {
                x: sx,
                y: sy,
                vx: self.gust_x * 1.9,
                vy: self.gust_y * 1.9,
            });
        }
        for sh in &mut self.shards {
            sh.x += sh.vx * dt;
            sh.y += sh.vy * dt;
        }
        self.shards
            .retain(|s| (-0.06..=1.06).contains(&s.x) && (-0.06..=1.06).contains(&s.y));

        for p in &mut self.players {
            if !p.alive {
                continue;
            }
            p.survived += dt;
            p.anchor = (p.anchor - dt).max(0.0);
            p.anchor_cd = (p.anchor_cd - dt).max(0.0);
            let shielded = WINDBREAKS
                .iter()
                .any(|&(wx, wy)| (p.x - wx).abs() < 0.09 && (p.y - wy).abs() < 0.09);
            let wind_mult = if p.anchor > 0.0 || shielded { 0.1 } else { 1.0 };
            p.x += (p.ix * 0.34 + self.gust_x * wind_mult) * dt;
            p.y += (p.iy * 0.34 + self.gust_y * wind_mult) * dt;
            let blown_out = !(0.03..=0.97).contains(&p.x) || !(0.03..=0.97).contains(&p.y);
            let hit_shard = p.anchor <= 0.0
                && self
                    .shards
                    .iter()
                    .any(|s| (p.x - s.x).powi(2) + (p.y - s.y).powi(2) <= 0.052_f32.powi(2));
            if blown_out || hit_shard {
                p.alive = false;
                outbox.send_to(p.id.clone(), ServerMsg::wait("BLOWN AWAY!\nWatch TV!"));
            }
        }
        if self.initial > 0 && self.players.iter().filter(|p| p.alive).count() == 0 {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Storm passed! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players
            .iter()
            .map(|p| {
                let mut pts = (p.survived * 5.0).round() as i32;
                if p.alive {
                    pts += 100;
                }
                (p.id.clone(), pts)
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = WINDBREAKS
            .iter()
            .map(|&(wx, wy)| ArenaRect {
                x: wx,
                y: wy,
                w: 0.12,
                h: 0.12,
                rgb: (0.24, 0.36, 0.44),
                border_rgb: Some((0.45, 0.80, 0.95)),
                label: Some("COVER".into()),
            })
            .collect();
        let mut entities = Vec::new();
        for sh in &self.shards {
            entities.push(ArenaEntity {
                x: sh.x,
                y: sh.y,
                radius: 0.022,
                rgb: (0.95, 0.32, 0.24),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 0.85, 0.30)),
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
                border_rgb: Some(if p.anchor > 0.0 { (1.0, 0.88, 0.22) } else { (1.0, 1.0, 1.0) }),
            });
        }
        TvView {
            headline: "WIND TUNNEL!".to_string(),
            subtext: "Hide by COVER blocks or tap ANCHOR! to resist hurricane gusts!".to_string(),
            banner_rgb: (0.14, 0.34, 0.46),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.06, 0.10, 0.16),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 8. LASER MIRROR (Optical Law-of-Reflection Ricochet Lasers)
// ===========================================================================

#[derive(Debug, Clone)]
struct OpticsPlayer {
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
    pts: i32,
}

#[derive(Debug, Clone)]
struct BeamPulse {
    owner: PlayerId,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    bounces: u8,
    life: f32,
}

pub struct LaserMirror {
    players: Vec<OpticsPlayer>,
    pulses: Vec<BeamPulse>,
}

impl LaserMirror {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            pulses: Vec::new(),
        }
    }
}

impl Default for LaserMirror {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for LaserMirror {
    fn name(&self) -> &'static str {
        "LASER MIRROR"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players.clear();
        self.pulses.clear();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.players.push(OpticsPlayer {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.32,
                y: 0.5 + a.sin() * 0.32,
                ix: 0.0,
                iy: 0.0,
                fx: -a.cos(),
                fy: -a.sin(),
                cd: 0.0,
                shield: 0.4,
                pts: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Fire reflecting laser pulses! Bank shots off walls score +70 (direct +45)!",
            "FIRE!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(p) = self.players.iter_mut().find(|p| p.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            p.ix = ix;
            p.iy = iy;
            let len = (ix * ix + iy * iy).sqrt();
            if len > 0.15 {
                p.fx = ix / len;
                p.fy = iy / len;
            }
        }
        if is_action(json) && p.cd <= 0.0 {
            p.cd = 0.65;
            self.pulses.push(BeamPulse {
                owner: p.id.clone(),
                x: p.x + p.fx * 0.045,
                y: p.y + p.fy * 0.045,
                vx: p.fx * 0.78,
                vy: p.fy * 0.78,
                bounces: 0,
                life: 2.6,
            });
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(p) = self.players.iter_mut().find(|p| p.id == *id) {
            p.ix = 0.0;
            p.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        for p in &mut self.players {
            p.cd = (p.cd - dt).max(0.0);
            p.shield = (p.shield - dt).max(0.0);
            p.x = (p.x + p.ix * 0.34 * dt).clamp(0.06, 0.94);
            p.y = (p.y + p.iy * 0.34 * dt).clamp(0.06, 0.94);
        }
        let mut awards: Vec<(PlayerId, i32)> = Vec::new();
        for pulse in &mut self.pulses {
            pulse.life -= dt;
            pulse.x += pulse.vx * dt;
            pulse.y += pulse.vy * dt;
            if pulse.x < 0.04 || pulse.x > 0.96 {
                pulse.vx = -pulse.vx;
                pulse.x = pulse.x.clamp(0.04, 0.96);
                pulse.bounces += 1;
            }
            if pulse.y < 0.04 || pulse.y > 0.96 {
                pulse.vy = -pulse.vy;
                pulse.y = pulse.y.clamp(0.04, 0.96);
                pulse.bounces += 1;
            }
            // Center mirror block reflection
            if (pulse.x - 0.5).abs() < 0.09 && (pulse.y - 0.5).abs() < 0.09 {
                if (pulse.x - 0.5).abs() > (pulse.y - 0.5).abs() {
                    pulse.vx = -pulse.vx;
                } else {
                    pulse.vy = -pulse.vy;
                }
                pulse.bounces += 1;
            }
            if pulse.bounces > 3 {
                pulse.life = 0.0;
                continue;
            }
            for p in &mut self.players {
                if (p.id == pulse.owner && pulse.bounces == 0) || p.shield > 0.0 {
                    continue;
                }
                if (p.x - pulse.x).powi(2) + (p.y - pulse.y).powi(2) <= 0.048_f32.powi(2) {
                    p.shield = 1.0;
                    if p.id != pulse.owner {
                        let pts = if pulse.bounces > 0 { 70 } else { 45 };
                        awards.push((pulse.owner.clone(), pts));
                    }
                    pulse.life = 0.0;
                    break;
                }
            }
        }
        self.pulses.retain(|b| b.life > 0.0);
        for (id, pts) in awards {
            if let Some(p) = self.players.iter_mut().find(|p| p.id == id) {
                p.pts = (p.pts + pts).min(250);
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Lasers cooled! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players.iter().map(|p| (p.id.clone(), p.pts)).collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = vec![ArenaRect {
            x: 0.5,
            y: 0.5,
            w: 0.16,
            h: 0.16,
            rgb: (0.28, 0.72, 0.88),
            border_rgb: Some((1.0, 1.0, 1.0)),
            label: Some("MIRROR".into()),
        }];
        let mut entities = Vec::new();
        for pulse in &self.pulses {
            entities.push(ArenaEntity {
                x: pulse.x,
                y: pulse.y,
                radius: 0.016,
                rgb: if pulse.bounces > 0 { (1.0, 0.88, 0.18) } else { (0.25, 0.98, 0.85) },
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        for p in &self.players {
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.034,
                rgb: if p.shield > 0.0 { (0.65, 0.68, 0.78) } else { p.rgb },
                label: Some(format!("{} ({})", p.name, p.pts)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "LASER MIRROR!".to_string(),
            subtext: "Bank laser shots off mirrors & walls for +70 bonus hits!".to_string(),
            banner_rgb: (0.10, 0.34, 0.48),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.04, 0.07, 0.12),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 9. BILLIARD BREAK (2D Elastic Pool Momentum Transfer + 4 Corner Pockets)
// ===========================================================================

#[derive(Debug, Clone)]
struct PoolBall {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    is_eight: bool,
    owner: Option<PlayerId>,
}

#[derive(Debug, Clone)]
struct CuePlayer {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    ix: f32,
    iy: f32,
    cd: f32,
    pts: i32,
}

const POCKETS: [(f32, f32); 4] = [(0.06, 0.06), (0.94, 0.06), (0.06, 0.94), (0.94, 0.94)];

pub struct BilliardBreak {
    players: Vec<CuePlayer>,
    balls: Vec<PoolBall>,
}

impl BilliardBreak {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            balls: Vec::new(),
        }
    }
    fn spawn_ball(is_eight: bool) -> PoolBall {
        let mut rng = rand::rng();
        PoolBall {
            x: rng.random_range(0.24..=0.76),
            y: rng.random_range(0.24..=0.76),
            vx: 0.0,
            vy: 0.0,
            is_eight,
            owner: None,
        }
    }
}

impl Default for BilliardBreak {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for BilliardBreak {
    fn name(&self) -> &'static str {
        "BILLIARD BREAK"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players.clear();
        self.balls = (0..6).map(|i| Self::spawn_ball(i == 0)).collect();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.players.push(CuePlayer {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.26,
                y: 0.5 + a.sin() * 0.26,
                vx: 0.0,
                vy: 0.0,
                ix: 0.0,
                iy: 0.0,
                cd: 0.0,
                pts: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Ram balls into the 4 corner pockets (+35, 8-ball +60)! Tap BREAK! to shoot!",
            "BREAK!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(p) = self.players.iter_mut().find(|p| p.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            p.ix = ix;
            p.iy = iy;
        }
        if is_action(json) && p.cd <= 0.0 {
            p.cd = 0.75;
            p.vx += p.ix * 0.75;
            p.vy += p.iy * 0.75;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(p) = self.players.iter_mut().find(|p| p.id == *id) {
            p.ix = 0.0;
            p.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        let drag_p = (-4.5 * dt).exp();
        let drag_b = (-1.4 * dt).exp();
        for p in &mut self.players {
            p.cd = (p.cd - dt).max(0.0);
            p.vx = p.vx * drag_p + p.ix * 1.55 * dt;
            p.vy = p.vy * drag_p + p.iy * 1.55 * dt;
            p.x = (p.x + p.vx * dt).clamp(0.08, 0.92);
            p.y = (p.y + p.vy * dt).clamp(0.08, 0.92);
            // Elastic collision with pool balls
            for b in &mut self.balls {
                let dx = b.x - p.x;
                let dy = b.y - p.y;
                let dist = (dx * dx + dy * dy).sqrt().max(0.001);
                if dist < 0.058 {
                    let nx = dx / dist;
                    let ny = dy / dist;
                    let rel = (p.vx - b.vx) * nx + (p.vy - b.vy) * ny;
                    let impulse = rel.max(0.38) * 1.55;
                    b.vx += nx * impulse;
                    b.vy += ny * impulse;
                    if b.owner.as_deref() != Some(p.id.as_str()) {
                        p.pts = (p.pts + 8).min(240);
                    }
                    b.owner = Some(p.id.clone());
                }
            }
        }
        // Ball-ball elastic collisions
        let nb = self.balls.len();
        for i in 0..nb {
            for j in (i + 1)..nb {
                let dx = self.balls[j].x - self.balls[i].x;
                let dy = self.balls[j].y - self.balls[i].y;
                let dist = (dx * dx + dy * dy).sqrt().max(0.001);
                if dist < 0.048 {
                    let nx = dx / dist;
                    let ny = dy / dist;
                    let dvx = self.balls[i].vx - self.balls[j].vx;
                    let dvy = self.balls[i].vy - self.balls[j].vy;
                    let vn = dvx * nx + dvy * ny;
                    if vn > 0.0 {
                        self.balls[i].vx -= vn * nx;
                        self.balls[i].vy -= vn * ny;
                        self.balls[j].vx += vn * nx;
                        self.balls[j].vy += vn * ny;
                        if self.balls[i].owner.is_some() {
                            self.balls[j].owner = self.balls[i].owner.clone();
                        }
                    }
                }
            }
        }
        let mut awards: Vec<(PlayerId, i32)> = Vec::new();
        for b in &mut self.balls {
            b.vx *= drag_b;
            b.vy *= drag_b;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            if b.x < 0.05 || b.x > 0.95 {
                b.vx = -b.vx * 0.88;
                b.x = b.x.clamp(0.05, 0.95);
            }
            if b.y < 0.05 || b.y > 0.95 {
                b.vy = -b.vy * 0.88;
                b.y = b.y.clamp(0.05, 0.95);
            }
            if POCKETS
                .iter()
                .any(|&(px, py)| (b.x - px).powi(2) + (b.y - py).powi(2) <= 0.095_f32.powi(2))
            {
                if let Some(owner) = b.owner.clone() {
                    awards.push((owner, if b.is_eight { 60 } else { 35 }));
                }
                *b = Self::spawn_ball(b.is_eight);
            }
        }
        for (id, pts) in awards {
            if let Some(p) = self.players.iter_mut().find(|p| p.id == id) {
                p.pts = (p.pts + pts).min(250);
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Rack cleared! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players.iter().map(|p| (p.id.clone(), p.pts)).collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        for &(px, py) in &POCKETS {
            entities.push(ArenaEntity {
                x: px,
                y: py,
                radius: 0.055,
                rgb: (0.04, 0.04, 0.06),
                label: None,
                is_circle: true,
                border_rgb: Some((0.88, 0.70, 0.25)),
            });
        }
        for b in &self.balls {
            entities.push(ArenaEntity {
                x: b.x,
                y: b.y,
                radius: 0.024,
                rgb: if b.is_eight { (0.12, 0.12, 0.16) } else { (0.95, 0.80, 0.18) },
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        for p in &self.players {
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.032,
                rgb: p.rgb,
                label: Some(format!("{} ({})", p.name, p.pts)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "BILLIARD BREAK!".to_string(),
            subtext: "Sink gold balls (+35) & the black 8-ball (+60) into corner pockets!".to_string(),
            banner_rgb: (0.10, 0.42, 0.24),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.06, 0.26, 0.14),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 10. NEWTON CRADLE (1D Elastic Momentum-Transfer Rail Spheres)
// ===========================================================================

#[derive(Debug, Clone)]
struct RailSphere {
    rail_y: f32,
    x: f32,
    vx: f32,
}

#[derive(Debug, Clone)]
struct Dodger {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    dash: f32,
    dash_cd: f32,
    grace: f32,
    alive: bool,
    survived: f32,
    cells: u32,
}

pub struct NewtonCradle {
    players: Vec<Dodger>,
    spheres: Vec<RailSphere>,
    cells: Vec<(f32, f32)>,
    linger: Option<f32>,
    initial: usize,
}

impl NewtonCradle {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            spheres: Vec::new(),
            cells: Vec::new(),
            linger: None,
            initial: 0,
        }
    }
    fn spawn_cell() -> (f32, f32) {
        let mut rng = rand::rng();
        (rng.random_range(0.12..=0.88), rng.random_range(0.12..=0.88))
    }
}

impl Default for NewtonCradle {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for NewtonCradle {
    fn name(&self) -> &'static str {
        "NEWTON'S CRADLE"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players.clear();
        self.linger = None;
        self.initial = players.len();
        self.cells = (0..4).map(|_| Self::spawn_cell()).collect();
        self.spheres = vec![
            RailSphere { rail_y: 0.26, x: 0.16, vx: 0.52 },
            RailSphere { rail_y: 0.26, x: 0.50, vx: 0.0 },
            RailSphere { rail_y: 0.26, x: 0.84, vx: -0.45 },
            RailSphere { rail_y: 0.50, x: 0.20, vx: 0.58 },
            RailSphere { rail_y: 0.50, x: 0.54, vx: 0.0 },
            RailSphere { rail_y: 0.74, x: 0.18, vx: 0.48 },
            RailSphere { rail_y: 0.74, x: 0.50, vx: 0.0 },
            RailSphere { rail_y: 0.74, x: 0.82, vx: -0.52 },
        ];
        let n = players.len().max(1);
        let safe_ys = [0.12_f32, 0.38, 0.62, 0.88];
        for (i, p) in players.iter().enumerate() {
            let x = 0.20 + (i as f32 / n as f32) * 0.60;
            self.players.push(Dodger {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x,
                y: safe_ys[i % safe_ys.len()],
                ix: 0.0,
                iy: 0.0,
                dash: 0.0,
                dash_cd: 0.0,
                grace: 1.0,
                alive: true,
                survived: 0.0,
                cells: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Dodge elastic steel cradle spheres & collect cyan energy cells (+25)!",
            "DASH!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(p) = self.players.iter_mut().find(|p| p.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            p.ix = ix;
            p.iy = iy;
        }
        if is_action(json) && p.dash_cd <= 0.0 && p.alive {
            p.dash = 0.26;
            p.dash_cd = 1.1;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(p) = self.players.iter_mut().find(|p| p.id == *id) {
            p.ix = 0.0;
            p.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        for s in &mut self.spheres {
            s.x += s.vx * dt;
            if s.x < 0.06 || s.x > 0.94 {
                s.vx = -s.vx;
                s.x = s.x.clamp(0.06, 0.94);
            }
        }
        // Exact 1D equal-mass elastic momentum transfer on each rail!
        let ns = self.spheres.len();
        for i in 0..ns {
            for j in (i + 1)..ns {
                if (self.spheres[i].rail_y - self.spheres[j].rail_y).abs() > 0.01 {
                    continue;
                }
                let dx = self.spheres[j].x - self.spheres[i].x;
                if dx.abs() < 0.082 && (self.spheres[i].vx - self.spheres[j].vx) * dx > 0.0 {
                    let tmp = self.spheres[i].vx;
                    self.spheres[i].vx = self.spheres[j].vx;
                    self.spheres[j].vx = tmp;
                }
            }
        }
        for p in &mut self.players {
            if !p.alive {
                continue;
            }
            p.survived += dt;
            p.dash = (p.dash - dt).max(0.0);
            p.dash_cd = (p.dash_cd - dt).max(0.0);
            p.grace = (p.grace - dt).max(0.0);
            let spd = if p.dash > 0.0 { 0.56 } else { 0.34 };
            p.x = (p.x + p.ix * spd * dt).clamp(0.05, 0.95);
            p.y = (p.y + p.iy * spd * dt).clamp(0.05, 0.95);
            if p.grace <= 0.0
                && self.spheres.iter().any(|s| {
                    s.vx.abs() > 0.05
                        && (p.x - s.x).powi(2) + (p.y - s.rail_y).powi(2) <= 0.064_f32.powi(2)
                })
            {
                p.alive = false;
                outbox.send_to(p.id.clone(), ServerMsg::wait("SMASHED BY SPHERE!\nWatch TV!"));
                continue;
            }
            for c in &mut self.cells {
                if (p.x - c.0).powi(2) + (p.y - c.1).powi(2) <= 0.056_f32.powi(2) {
                    p.cells += 1;
                    *c = Self::spawn_cell();
                }
            }
        }
        if self.initial > 0 && self.players.iter().filter(|p| p.alive).count() == 0 {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Momentum conserved! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players
            .iter()
            .map(|p| {
                let pts = (p.survived * 4.0).round() as i32
                    + (p.cells as i32) * 25
                    + if p.alive { 80 } else { 0 };
                (p.id.clone(), pts.min(250))
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = [0.26, 0.50, 0.74]
            .iter()
            .map(|&ry| ArenaRect {
                x: 0.5,
                y: ry,
                w: 0.92,
                h: 0.012,
                rgb: (0.30, 0.34, 0.44),
                border_rgb: None,
                label: None,
            })
            .collect();
        let mut entities = Vec::new();
        for &(cx, cy) in &self.cells {
            entities.push(ArenaEntity {
                x: cx,
                y: cy,
                radius: 0.022,
                rgb: (0.20, 0.92, 0.96),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        for s in &self.spheres {
            let moving = s.vx.abs() > 0.05;
            entities.push(ArenaEntity {
                x: s.x,
                y: s.rail_y,
                radius: 0.040,
                rgb: if moving { (0.94, 0.28, 0.22) } else { (0.55, 0.60, 0.68) },
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        for p in self.players.iter().filter(|p| p.alive) {
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.030,
                rgb: p.rgb,
                label: Some(format!("{} ({})", p.name, p.cells)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "NEWTON'S CRADLE!".to_string(),
            subtext: "Moving red spheres transfer momentum on impact — grab cyan cells (+25)!".to_string(),
            banner_rgb: (0.24, 0.24, 0.44),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.07, 0.07, 0.12),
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
    fn newton_cradle_transfers_1d_elastic_momentum() {
        let mut g = NewtonCradle::new();
        let mut out = Outbox::default();
        g.on_enter(&[], &mut out);
        g.spheres = vec![
            RailSphere { rail_y: 0.5, x: 0.45, vx: 0.6 },
            RailSphere { rail_y: 0.5, x: 0.52, vx: 0.0 },
        ];
        g.update(0.05, &mut out);
        assert!(g.spheres[0].vx.abs() < 0.01, "first sphere should stop");
        assert!((g.spheres[1].vx - 0.6).abs() < 0.01, "second sphere should receive full momentum");
    }

    #[test]
    fn domino_avalanche_triggers_chain_reaction() {
        let mut g = DominoAvalanche::new();
        let mut out = Outbox::default();
        let ps = vec![PlayerSnapshot {
            id: "p1".into(),
            name: "A".into(),
            color_rgb: (1.0, 0.0, 0.0),
            color_hex: "#f00",
            connected: true,
        }];
        g.on_enter(&ps, &mut out);
        g.players[0].x = g.dominoes[0].x;
        g.players[0].y = g.dominoes[0].y;
        g.players[0].ix = 1.0;
        for _ in 0..25 {
            g.update(0.05, &mut out);
        }
        assert!(g.players[0].pts >= 20, "chain reaction should score multiple dominoes");
    }
}
