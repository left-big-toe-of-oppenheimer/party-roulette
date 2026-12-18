//! Physics Pack — 6 brand-new physics-driven microgames (total catalog: 63 games!):
//! 1. WreckingChain    (ActionArena)     — Verlet rope chain + momentum wrecking ball
//! 2. SeesawCliff      (SurvivalDodge)   — Rigid-body torque balance beam + Coulomb slide
//! 3. OrbitalSlingshot (SportsTerritory) — N-body planetary gravity slingshot + star rings
//! 4. MagneticPolarity (ActionArena)     — North/South dipole forces + charged steel orbs
//! 5. VortexWhirlpool  (SurvivalDodge)   — Rankine ocean whirlpool curl field + treasure
//! 6. BubbleBumper     (ActionArena)     — Variable-mass bubble inflation + popping needles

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
// 1. WRECKING CHAIN (Verlet Rope + Momentum Wrecking Ball)
// ===========================================================================

const CHAIN_NODES: usize = 4;
const LINK_LEN: f32 = 0.038;

#[derive(Debug, Clone)]
struct ChainFighter {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    ix: f32,
    iy: f32,
    whip_cd: f32,
    shield: f32,
    alive: bool,
    survived: f32,
    hits: u32,
    nodes: [(f32, f32); CHAIN_NODES],
    prev: [(f32, f32); CHAIN_NODES],
}

pub struct WreckingChain {
    fighters: Vec<ChainFighter>,
}

impl WreckingChain {
    pub fn new() -> Self {
        Self {
            fighters: Vec::new(),
        }
    }
}

impl Default for WreckingChain {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for WreckingChain {
    fn name(&self) -> &'static str {
        "WRECKING CHAIN"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.fighters.clear();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = if n == 1 { 0.0 } else { 0.28 };
            let x = 0.5 + a.cos() * r;
            let y = 0.5 + a.sin() * r;
            let mut nodes = [(x, y); CHAIN_NODES];
            for (k, node) in nodes.iter_mut().enumerate() {
                let d = (k as f32 + 1.0) * LINK_LEN;
                *node = (x - a.cos() * d, y - a.sin() * d);
            }
            self.fighters.push(ChainFighter {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x,
                y,
                vx: 0.0,
                vy: 0.0,
                ix: 0.0,
                iy: 0.0,
                whip_cd: 0.0,
                shield: 0.5,
                alive: true,
                survived: 0.0,
                hits: 0,
                nodes,
                prev: nodes,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Whip your spiked wrecking ball into rivals! Tap WHIP! for a lateral snap!",
            "WHIP!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(f) = self.fighters.iter_mut().find(|f| f.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            f.ix = ix;
            f.iy = iy;
        }
        if is_action(json) && f.whip_cd <= 0.0 && f.alive {
            f.whip_cd = 0.85;
            // Lateral burst cracks the Verlet chain like a whip!
            let len = (f.ix * f.ix + f.iy * f.iy).sqrt();
            let (dx, dy) = if len > 0.1 {
                (f.ix / len, f.iy / len)
            } else {
                (1.0, 0.0)
            };
            f.vx += dx * 0.65;
            f.vy += dy * 0.65;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(f) = self.fighters.iter_mut().find(|f| f.id == *id) {
            f.ix = 0.0;
            f.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        let drag = (-5.5 * dt).exp();
        let verlet_damp = 0.985_f32;
        for f in &mut self.fighters {
            if !f.alive {
                continue;
            }
            f.survived += dt;
            f.whip_cd = (f.whip_cd - dt).max(0.0);
            f.shield = (f.shield - dt).max(0.0);
            f.vx *= drag;
            f.vy *= drag;
            f.x = (f.x + (f.ix * 0.34 + f.vx) * dt).clamp(0.06, 0.94);
            f.y = (f.y + (f.iy * 0.34 + f.vy) * dt).clamp(0.06, 0.94);

            // Verlet integration for chain links
            for k in 0..CHAIN_NODES {
                let (cx, cy) = f.nodes[k];
                let (px, py) = f.prev[k];
                let nx = cx + (cx - px) * verlet_damp;
                let ny = cy + (cy - py) * verlet_damp;
                f.prev[k] = (cx, cy);
                f.nodes[k] = (nx.clamp(0.03, 0.97), ny.clamp(0.03, 0.97));
            }
            // Constraint relaxation (4 iterations)
            for _ in 0..4 {
                let mut ax = f.x;
                let mut ay = f.y;
                for k in 0..CHAIN_NODES {
                    let dx = f.nodes[k].0 - ax;
                    let dy = f.nodes[k].1 - ay;
                    let d = (dx * dx + dy * dy).sqrt().max(1e-5);
                    let err = (d - LINK_LEN) / d;
                    if k == 0 {
                        f.nodes[k].0 -= dx * err;
                        f.nodes[k].1 -= dy * err;
                    } else {
                        f.nodes[k - 1].0 += dx * err * 0.35;
                        f.nodes[k - 1].1 += dy * err * 0.35;
                        f.nodes[k].0 -= dx * err * 0.65;
                        f.nodes[k].1 -= dy * err * 0.65;
                    }
                    ax = f.nodes[k].0;
                    ay = f.nodes[k].1;
                }
            }
        }

        // Wrecking ball hit detection
        let n = self.fighters.len();
        for i in 0..n {
            if !self.fighters[i].alive {
                continue;
            }
            let ball = self.fighters[i].nodes[CHAIN_NODES - 1];
            let prev = self.fighters[i].prev[CHAIN_NODES - 1];
            let bvx = (ball.0 - prev.0) / dt.max(0.005);
            let bvy = (ball.1 - prev.1) / dt.max(0.005);
            let bspeed = (bvx * bvx + bvy * bvy).sqrt();
            if bspeed < 0.14 {
                continue;
            }
            for j in 0..n {
                if i == j || !self.fighters[j].alive || self.fighters[j].shield > 0.0 {
                    continue;
                }
                let dx = self.fighters[j].x - ball.0;
                let dy = self.fighters[j].y - ball.1;
                if dx * dx + dy * dy <= (0.034 + 0.028_f32).powi(2) {
                    let len = (dx * dx + dy * dy).sqrt().max(0.01);
                    self.fighters[j].vx += (dx / len) * 0.85;
                    self.fighters[j].vy += (dy / len) * 0.85;
                    self.fighters[j].shield = 1.0;
                    self.fighters[i].hits += 1;
                }
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Chains down! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.fighters
            .iter()
            .map(|f| {
                let pts = (f.survived * 4.0).round() as i32
                    + (f.hits as i32) * 40
                    + if f.alive { 60 } else { 0 };
                (f.id.clone(), pts.min(250))
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        for f in &self.fighters {
            if !f.alive {
                continue;
            }
            for (k, &(nx, ny)) in f.nodes.iter().enumerate() {
                let is_ball = k == CHAIN_NODES - 1;
                entities.push(ArenaEntity {
                    x: nx,
                    y: ny,
                    radius: if is_ball { 0.028 } else { 0.009 },
                    rgb: if is_ball {
                        (0.95, 0.32, 0.18)
                    } else {
                        (0.70, 0.74, 0.82)
                    },
                    label: None,
                    is_circle: true,
                    border_rgb: if is_ball {
                        Some((1.0, 0.88, 0.25))
                    } else {
                        None
                    },
                });
            }
            entities.push(ArenaEntity {
                x: f.x,
                y: f.y,
                radius: 0.034,
                rgb: if f.shield > 0.0 {
                    (0.65, 0.68, 0.78)
                } else {
                    f.rgb
                },
                label: Some(format!("{} ({})", f.name, f.hits)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "WRECKING CHAIN!".to_string(),
            subtext: "Swing your Verlet wrecking ball into rivals (+40 per smash)!".to_string(),
            banner_rgb: (0.48, 0.20, 0.14),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.08, 0.07, 0.11),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 2. SEESAW CLIFF (Rigid-Body Torque Beam + Coulomb Slide + Mass Stomp)
// ===========================================================================

#[derive(Debug, Clone)]
struct Balancer {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    s: f32, // position along beam in [-0.42..=0.42]
    vs: f32,
    ix: f32,
    stomp: f32,
    stomp_cd: f32,
    alive: bool,
    survived: f32,
}

pub struct SeesawCliff {
    players: Vec<Balancer>,
    angle: f32,
    omega: f32,
    boulder_s: f32,
    boulder_t: f32,
    linger: Option<f32>,
    initial: usize,
}

impl SeesawCliff {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            angle: 0.0,
            omega: 0.0,
            boulder_s: 0.2,
            boulder_t: 3.0,
            linger: None,
            initial: 0,
        }
    }
}

impl Default for SeesawCliff {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for SeesawCliff {
    fn name(&self) -> &'static str {
        "SEESAW CLIFF"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players.clear();
        self.angle = 0.0;
        self.omega = 0.0;
        self.boulder_s = 0.22;
        self.boulder_t = 2.5;
        self.linger = None;
        self.initial = players.len();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let frac = if n == 1 {
                0.0
            } else {
                (i as f32 / (n - 1) as f32) * 0.44 - 0.22
            };
            self.players.push(Balancer {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                s: frac,
                vs: 0.0,
                ix: 0.0,
                stomp: 0.0,
                stomp_cd: 0.0,
                alive: true,
                survived: 0.0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Balance on the tilting beam! Tap STOMP! to triple your weight!",
            "STOMP!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(p) = self.players.iter_mut().find(|p| p.id == *id) else {
            return;
        };
        if let Some((ix, _)) = parse_stick(json) {
            p.ix = ix;
        }
        if is_action(json) && p.stomp_cd <= 0.0 && p.alive {
            p.stomp = 0.65;
            p.stomp_cd = 1.6;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(p) = self.players.iter_mut().find(|p| p.id == *id) {
            p.ix = 0.0;
        }
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        self.boulder_t -= dt;
        if self.boulder_t <= 0.0 {
            self.boulder_t = 3.2;
            let mut rng = rand::rng();
            self.boulder_s = rng.random_range(-0.34..=0.34);
        }

        // Compute net torque on the rigid beam from players + heavy boulder + restoring spring.
        let mut torque = self.boulder_s * 1.4 - self.angle * 0.85;
        for p in &self.players {
            if !p.alive {
                continue;
            }
            let mass = if p.stomp > 0.0 { 3.2 } else { 1.0 };
            torque += p.s * mass * 2.4;
        }
        self.omega += torque * dt;
        self.omega *= (-1.6 * dt).exp();
        self.angle = (self.angle + self.omega * dt).clamp(-0.62, 0.62);

        let slide_accel = self.angle.sin() * 1.45;
        let friction = (-3.8 * dt).exp();
        for p in &mut self.players {
            if !p.alive {
                continue;
            }
            p.survived += dt;
            p.stomp = (p.stomp - dt).max(0.0);
            p.stomp_cd = (p.stomp_cd - dt).max(0.0);
            let run = if p.stomp > 0.0 { 0.14 } else { 0.52 };
            p.vs = p.vs * friction + (p.ix * run + slide_accel) * dt;
            p.s += p.vs * dt;
            if p.s.abs() > 0.43 {
                p.alive = false;
                outbox.send_to(p.id.clone(), ServerMsg::wait("FELL INTO LAVA!\nWatch TV!"));
            }
        }
        if self.initial > 0 && self.players.iter().filter(|p| p.alive).count() == 0 {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Balance held! Check the TV."));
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
        let mut rects = vec![
            // Molten lava pit at bottom
            ArenaRect {
                x: 0.5,
                y: 0.92,
                w: 1.0,
                h: 0.16,
                rgb: (0.88, 0.24, 0.10),
                border_rgb: Some((1.0, 0.65, 0.15)),
                label: Some("LAVA".into()),
            },
            // Central fulcrum pillar
            ArenaRect {
                x: 0.5,
                y: 0.72,
                w: 0.05,
                h: 0.28,
                rgb: (0.45, 0.48, 0.56),
                border_rgb: None,
                label: None,
            },
        ];
        // Render tilted plank as 9 stepped segments so tilt angle is super clear!
        let c = self.angle.cos();
        let s = self.angle.sin();
        for k in -4..=4 {
            let dist = (k as f32) * 0.10;
            rects.push(ArenaRect {
                x: 0.5 + dist * c,
                y: 0.56 + dist * s,
                w: 0.105,
                h: 0.028,
                rgb: (0.64, 0.44, 0.22),
                border_rgb: Some((0.88, 0.68, 0.36)),
                label: None,
            });
        }
        let mut entities = vec![ArenaEntity {
            x: 0.5 + self.boulder_s * c,
            y: 0.56 + self.boulder_s * s - 0.04,
            radius: 0.036,
            rgb: (0.50, 0.36, 0.28),
            label: None,
            is_circle: true,
            border_rgb: Some((0.95, 0.42, 0.20)),
        }];
        for p in self.players.iter().filter(|p| p.alive) {
            entities.push(ArenaEntity {
                x: 0.5 + p.s * c,
                y: 0.56 + p.s * s - 0.044,
                radius: if p.stomp > 0.0 { 0.044 } else { 0.032 },
                rgb: p.rgb,
                label: Some(p.name.clone()),
                is_circle: true,
                border_rgb: Some(if p.stomp > 0.0 {
                    (1.0, 0.85, 0.15)
                } else {
                    (1.0, 1.0, 1.0)
                }),
            });
        }
        TvView {
            headline: "SEESAW CLIFF!".to_string(),
            subtext: format!(
                "Tilt: {:+.0} deg  |  Run left/right & STOMP! to tip rivals off!",
                self.angle.to_degrees()
            ),
            banner_rgb: (0.55, 0.24, 0.12),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.10, 0.06, 0.09),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 3. ORBITAL SLINGSHOT (3-Body Gravity Planets + Star Rings)
// ===========================================================================

#[derive(Debug, Clone)]
struct Planet {
    x: f32,
    y: f32,
    mass: f32,
    radius: f32,
    phase: f32,
    rgb: (f32, f32, f32),
}

#[derive(Debug, Clone)]
struct Pilot {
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
    pts: i32,
}

pub struct OrbitalSlingshot {
    pilots: Vec<Pilot>,
    planets: Vec<Planet>,
    stars: Vec<(f32, f32)>,
}

impl OrbitalSlingshot {
    pub fn new() -> Self {
        Self {
            pilots: Vec::new(),
            planets: Vec::new(),
            stars: Vec::new(),
        }
    }
    fn spawn_star() -> (f32, f32) {
        let mut rng = rand::rng();
        (rng.random_range(0.10..=0.90), rng.random_range(0.10..=0.90))
    }
}

impl Default for OrbitalSlingshot {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for OrbitalSlingshot {
    fn name(&self) -> &'static str {
        "ORBITAL SLINGSHOT"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.pilots.clear();
        self.planets = vec![
            Planet {
                x: 0.30,
                y: 0.35,
                mass: 0.032,
                radius: 0.055,
                phase: 0.0,
                rgb: (0.28, 0.52, 0.88),
            },
            Planet {
                x: 0.70,
                y: 0.35,
                mass: 0.032,
                radius: 0.055,
                phase: 2.1,
                rgb: (0.76, 0.38, 0.72),
            },
            Planet {
                x: 0.50,
                y: 0.70,
                mass: 0.040,
                radius: 0.062,
                phase: 4.2,
                rgb: (0.22, 0.70, 0.62),
            },
        ];
        self.stars = (0..5).map(|_| Self::spawn_star()).collect();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.pilots.push(Pilot {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.36,
                y: 0.5 + a.sin() * 0.36,
                vx: -a.sin() * 0.14,
                vy: a.cos() * 0.14,
                ix: 0.0,
                iy: 0.0,
                boost_cd: 0.0,
                pts: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Ride planetary gravity wells to grab gold stars (+25)!",
            "BOOST!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(p) = self.pilots.iter_mut().find(|p| p.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            p.ix = ix;
            p.iy = iy;
        }
        if is_action(json) && p.boost_cd <= 0.0 {
            p.boost_cd = 0.85;
            p.vx += p.ix * 0.42;
            p.vy += p.iy * 0.42;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(p) = self.pilots.iter_mut().find(|p| p.id == *id) {
            p.ix = 0.0;
            p.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        for pl in &mut self.planets {
            pl.phase += dt * 0.55;
            pl.x = (pl.x + pl.phase.cos() * 0.04 * dt).clamp(0.18, 0.82);
            pl.y = (pl.y + pl.phase.sin() * 0.04 * dt).clamp(0.18, 0.82);
        }
        let drag = (-1.1 * dt).exp();
        for p in &mut self.pilots {
            p.boost_cd = (p.boost_cd - dt).max(0.0);
            let mut ax = p.ix * 0.72;
            let mut ay = p.iy * 0.72;
            for pl in &self.planets {
                let dx = pl.x - p.x;
                let dy = pl.y - p.y;
                let r2 = dx * dx + dy * dy + 0.018;
                let r = r2.sqrt();
                let force = pl.mass / r2;
                ax += (dx / r) * force;
                ay += (dy / r) * force;
            }
            p.vx = (p.vx + ax * dt) * drag;
            p.vy = (p.vy + ay * dt) * drag;
            let spd = (p.vx * p.vx + p.vy * p.vy).sqrt();
            if spd > 0.68 {
                p.vx *= 0.68 / spd;
                p.vy *= 0.68 / spd;
            }
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            if p.x < 0.05 || p.x > 0.95 {
                p.vx = -p.vx * 0.8;
                p.x = p.x.clamp(0.05, 0.95);
            }
            if p.y < 0.05 || p.y > 0.95 {
                p.vy = -p.vy * 0.8;
                p.y = p.y.clamp(0.05, 0.95);
            }
            // Elastic bounce off planet cores
            for pl in &self.planets {
                let dx = p.x - pl.x;
                let dy = p.y - pl.y;
                let dist = (dx * dx + dy * dy).sqrt().max(0.001);
                let min_d = pl.radius + 0.03;
                if dist < min_d {
                    let nx = dx / dist;
                    let ny = dy / dist;
                    p.x = pl.x + nx * min_d;
                    p.y = pl.y + ny * min_d;
                    let dot = p.vx * nx + p.vy * ny;
                    if dot < 0.0 {
                        p.vx -= 1.85 * dot * nx;
                        p.vy -= 1.85 * dot * ny;
                    }
                }
            }
            for star in &mut self.stars {
                if (p.x - star.0).powi(2) + (p.y - star.1).powi(2) <= 0.072_f32.powi(2) {
                    p.pts = (p.pts + 25).min(250);
                    *star = Self::spawn_star();
                }
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Orbit complete! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.pilots.iter().map(|p| (p.id.clone(), p.pts)).collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        for pl in &self.planets {
            entities.push(ArenaEntity {
                x: pl.x,
                y: pl.y,
                radius: pl.radius,
                rgb: pl.rgb,
                label: None,
                is_circle: true,
                border_rgb: Some((0.85, 0.92, 1.0)),
            });
        }
        for &(sx, sy) in &self.stars {
            entities.push(ArenaEntity {
                x: sx,
                y: sy,
                radius: 0.022,
                rgb: (0.98, 0.85, 0.14),
                label: Some("*".to_string()),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        for p in &self.pilots {
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.030,
                rgb: p.rgb,
                label: Some(format!("{} ({})", p.name, p.pts)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "ORBITAL SLINGSHOT!".to_string(),
            subtext: "Use planetary gravity slingshots to collect gold stars (+25)!".to_string(),
            banner_rgb: (0.12, 0.18, 0.42),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.04, 0.05, 0.12),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 4. MAGNETIC POLARITY (North/South Dipole Forces + Charged Steel Orbs)
// ===========================================================================

#[derive(Debug, Clone)]
struct MagPlayer {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    pole: f32, // +1.0 NORTH, -1.0 SOUTH
    flip_cd: f32,
    shield: f32,
    hits: u32,
}

#[derive(Debug, Clone)]
struct MagOrb {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    pole: f32,
    owner: Option<PlayerId>,
}

pub struct MagneticPolarity {
    players: Vec<MagPlayer>,
    orbs: Vec<MagOrb>,
}

impl MagneticPolarity {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            orbs: Vec::new(),
        }
    }
}

impl Default for MagneticPolarity {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for MagneticPolarity {
    fn name(&self) -> &'static str {
        "MAGNETIC POLARITY"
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
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.players.push(MagPlayer {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.32,
                y: 0.5 + a.sin() * 0.32,
                ix: 0.0,
                iy: 0.0,
                pole: if i % 2 == 0 { 1.0 } else { -1.0 },
                flip_cd: 0.0,
                shield: 0.5,
                hits: 0,
            });
        }
        self.orbs = (0..6)
            .map(|i| {
                let a = (i as f32 / 6.0) * std::f32::consts::TAU;
                MagOrb {
                    x: 0.5 + a.cos() * 0.16,
                    y: 0.5 + a.sin() * 0.16,
                    vx: 0.0,
                    vy: 0.0,
                    pole: if i % 2 == 0 { 1.0 } else { -1.0 },
                    owner: None,
                }
            })
            .collect();
        outbox.broadcast(ServerMsg::pad(
            "Tap FLIP! to swap North/South polarity & launch charged orbs at rivals!",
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
            p.pole = -p.pole;
            p.flip_cd = 0.35;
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
            p.flip_cd = (p.flip_cd - dt).max(0.0);
            p.shield = (p.shield - dt).max(0.0);
            p.x = (p.x + p.ix * 0.34 * dt).clamp(0.06, 0.94);
            p.y = (p.y + p.iy * 0.34 * dt).clamp(0.06, 0.94);
        }
        let drag = (-1.8 * dt).exp();
        for orb in &mut self.orbs {
            let mut ax = 0.0_f32;
            let mut ay = 0.0_f32;
            for p in &self.players {
                let dx = orb.x - p.x;
                let dy = orb.y - p.y;
                let r2 = dx * dx + dy * dy + 0.012;
                let r = r2.sqrt();
                // Same pole repels (+), opposite attracts (-).
                let repel = p.pole * orb.pole;
                let f = repel * 0.15 / r2;
                ax += (dx / r) * f;
                ay += (dy / r) * f;
                // Only claim ownership when actively slinging (repelling) or catching a slow orb,
                // so an incoming enemy projectile doesn't transfer ownership to its target before impact!
                let cur_spd = (orb.vx * orb.vx + orb.vy * orb.vy).sqrt();
                if r < 0.24 && (repel > 0.0 || (cur_spd < 0.18 && orb.owner.is_none())) {
                    orb.owner = Some(p.id.clone());
                }
            }
            orb.vx = (orb.vx + ax * dt) * drag;
            orb.vy = (orb.vy + ay * dt) * drag;
            let spd = (orb.vx * orb.vx + orb.vy * orb.vy).sqrt();
            if spd > 0.85 {
                orb.vx *= 0.85 / spd;
                orb.vy *= 0.85 / spd;
            }
            orb.x += orb.vx * dt;
            orb.y += orb.vy * dt;
            if orb.x < 0.04 || orb.x > 0.96 {
                orb.vx = -orb.vx * 0.85;
                orb.x = orb.x.clamp(0.04, 0.96);
            }
            if orb.y < 0.04 || orb.y > 0.96 {
                orb.vy = -orb.vy * 0.85;
                orb.y = orb.y.clamp(0.04, 0.96);
            }
            if spd > 0.15 {
                for p in &mut self.players {
                    if p.shield > 0.0 || orb.owner.as_deref() == Some(p.id.as_str()) {
                        continue;
                    }
                    if (p.x - orb.x).powi(2) + (p.y - orb.y).powi(2) <= 0.064_f32.powi(2) {
                        p.shield = 1.1;
                        if let Some(owner) = &orb.owner {
                            let owner_id = owner.clone();
                            orb.vx = -orb.vx * 0.5;
                            orb.vy = -orb.vy * 0.5;
                            // Defer credit below
                            orb.owner = Some(format!("__HIT__:{owner_id}"));
                        }
                        break;
                    }
                }
            }
        }
        for orb in &mut self.orbs {
            if let Some(tag) = orb.owner.clone()
                && let Some(real) = tag.strip_prefix("__HIT__:")
            {
                if let Some(attacker) = self.players.iter_mut().find(|p| p.id == real) {
                    attacker.hits += 1;
                }
                orb.owner = None;
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Magnets off! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players
            .iter()
            .map(|p| {
                let controlled = self
                    .orbs
                    .iter()
                    .filter(|o| o.owner.as_deref() == Some(p.id.as_str()))
                    .count() as i32;
                let pts = (p.hits as i32) * 50 + (controlled * 15).min(30);
                (p.id.clone(), pts.min(240))
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        for orb in &self.orbs {
            entities.push(ArenaEntity {
                x: orb.x,
                y: orb.y,
                radius: 0.022,
                rgb: if orb.pole > 0.0 {
                    (0.95, 0.25, 0.25)
                } else {
                    (0.22, 0.58, 0.98)
                },
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        for p in &self.players {
            let pole_tag = if p.pole > 0.0 { "N" } else { "S" };
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.035,
                rgb: if p.shield > 0.0 {
                    (0.65, 0.68, 0.78)
                } else {
                    p.rgb
                },
                label: Some(format!("{} [{pole_tag}:{}]", p.name, p.hits)),
                is_circle: true,
                border_rgb: Some(if p.pole > 0.0 {
                    (0.98, 0.28, 0.28)
                } else {
                    (0.25, 0.68, 1.0)
                }),
            });
        }
        TvView {
            headline: "MAGNETIC POLARITY!".to_string(),
            subtext: "Same poles REPEL, opposites ATTRACT — FLIP! to sling orbs at rivals (+50)!"
                .to_string(),
            banner_rgb: (0.20, 0.18, 0.48),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.06, 0.06, 0.12),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 5. VORTEX WHIRLPOOL (Rankine Fluid Curl Field + Floating Treasure)
// ===========================================================================

#[derive(Debug, Clone)]
struct Swimmer {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    surge: f32,
    surge_cd: f32,
    alive: bool,
    survived: f32,
    chests: u32,
}

pub struct VortexWhirlpool {
    swimmers: Vec<Swimmer>,
    chests: Vec<(f32, f32)>,
    elapsed: f32,
    linger: Option<f32>,
    initial: usize,
}

impl VortexWhirlpool {
    pub fn new() -> Self {
        Self {
            swimmers: Vec::new(),
            chests: Vec::new(),
            elapsed: 0.0,
            linger: None,
            initial: 0,
        }
    }
    fn spawn_chest() -> (f32, f32) {
        let mut rng = rand::rng();
        let a = rng.random_range(0.0..std::f32::consts::TAU);
        let r = rng.random_range(0.22..=0.40);
        (0.5 + a.cos() * r, 0.5 + a.sin() * r)
    }
}

impl Default for VortexWhirlpool {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for VortexWhirlpool {
    fn name(&self) -> &'static str {
        "VORTEX WHIRLPOOL"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.swimmers.clear();
        self.elapsed = 0.0;
        self.linger = None;
        self.initial = players.len();
        self.chests = (0..4).map(|_| Self::spawn_chest()).collect();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.swimmers.push(Swimmer {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.36,
                y: 0.5 + a.sin() * 0.36,
                ix: 0.0,
                iy: 0.0,
                surge: 0.0,
                surge_cd: 0.0,
                alive: true,
                survived: 0.0,
                chests: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Ride the swirling current, grab gold chests (+25), avoid the center eye!",
            "SURGE!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(s) = self.swimmers.iter_mut().find(|s| s.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            s.ix = ix;
            s.iy = iy;
        }
        if is_action(json) && s.surge_cd <= 0.0 && s.alive {
            s.surge = 0.32;
            s.surge_cd = 1.25;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(s) = self.swimmers.iter_mut().find(|s| s.id == *id) {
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
        let ramp = 1.0 + (self.elapsed / 18.0).clamp(0.0, 1.0) * 0.75;
        let eye_r = 0.056 + (self.elapsed / 18.0).clamp(0.0, 1.0) * 0.038;

        // Swirl floating chests gently around the vortex
        for c in &mut self.chests {
            let dx = c.0 - 0.5;
            let dy = c.1 - 0.5;
            let d = (dx * dx + dy * dy).sqrt().max(0.05);
            let tx = -dy / d;
            let ty = dx / d;
            c.0 = (c.0 + tx * 0.10 * dt).clamp(0.08, 0.92);
            c.1 = (c.1 + ty * 0.10 * dt).clamp(0.08, 0.92);
        }

        for s in &mut self.swimmers {
            if !s.alive {
                continue;
            }
            s.survived += dt;
            s.surge = (s.surge - dt).max(0.0);
            s.surge_cd = (s.surge_cd - dt).max(0.0);

            let dx = 0.5 - s.x;
            let dy = 0.5 - s.y;
            let dist = (dx * dx + dy * dy).sqrt().max(0.02);
            let rx = dx / dist;
            let ry = dy / dist;
            // Rankine vortex: tangential swirl + inward radial suction
            let swirl = (0.13 * ramp) / (dist + 0.16);
            let suction = (0.052 * ramp) / (dist + 0.20);
            let tx = -ry;
            let ty = rx;
            let spd = if s.surge > 0.0 { 0.56 } else { 0.34 };
            s.x = (s.x + (s.ix * spd + tx * swirl + rx * suction) * dt).clamp(0.05, 0.95);
            s.y = (s.y + (s.iy * spd + ty * swirl + ry * suction) * dt).clamp(0.05, 0.95);

            if ((s.x - 0.5).powi(2) + (s.y - 0.5).powi(2)).sqrt() <= eye_r + 0.015 {
                s.alive = false;
                outbox.send_to(s.id.clone(), ServerMsg::wait("PULLED INTO THE ABYSS!\nWatch TV!"));
                continue;
            }
            for c in &mut self.chests {
                if (s.x - c.0).powi(2) + (s.y - c.1).powi(2) <= 0.058_f32.powi(2) {
                    s.chests += 1;
                    *c = Self::spawn_chest();
                }
            }
        }
        if self.initial > 0 && self.swimmers.iter().filter(|s| s.alive).count() == 0 {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Waters calm! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.swimmers
            .iter()
            .map(|s| {
                let pts = (s.survived * 4.0).round() as i32
                    + (s.chests as i32) * 25
                    + if s.alive { 80 } else { 0 };
                (s.id.clone(), pts.min(250))
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let eye_r = 0.056 + (self.elapsed / 18.0).clamp(0.0, 1.0) * 0.038;
        let mut entities = vec![
            ArenaEntity {
                x: 0.5,
                y: 0.5,
                radius: eye_r * 1.8,
                rgb: (0.06, 0.24, 0.42),
                label: None,
                is_circle: true,
                border_rgb: Some((0.20, 0.64, 0.88)),
            },
            ArenaEntity {
                x: 0.5,
                y: 0.5,
                radius: eye_r,
                rgb: (0.02, 0.06, 0.14),
                label: None,
                is_circle: true,
                border_rgb: Some((0.35, 0.80, 1.0)),
            },
        ];
        for &(cx, cy) in &self.chests {
            entities.push(ArenaEntity {
                x: cx,
                y: cy,
                radius: 0.024,
                rgb: (0.96, 0.80, 0.16),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        for s in self.swimmers.iter().filter(|s| s.alive) {
            entities.push(ArenaEntity {
                x: s.x,
                y: s.y,
                radius: 0.032,
                rgb: s.rgb,
                label: Some(format!("{} ({})", s.name, s.chests)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "VORTEX WHIRLPOOL!".to_string(),
            subtext: "Fight the escalating whirlpool & collect gold chests (+25)!".to_string(),
            banner_rgb: (0.08, 0.30, 0.52),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.04, 0.14, 0.26),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 6. BUBBLE BUMPER (Variable-Mass Inflation + Popping Needles)
// ===========================================================================

#[derive(Debug, Clone)]
struct Bubble {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    ix: f32,
    iy: f32,
    radius: f32,
    inflate_cd: f32,
    alive: bool,
    survived: f32,
    kos: u32,
    last_hit_by: Option<PlayerId>,
}

#[derive(Debug, Clone)]
struct Needle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
}

pub struct BubbleBumper {
    bubbles: Vec<Bubble>,
    needles: Vec<Needle>,
    ring_r: f32,
    linger: Option<f32>,
    initial: usize,
}

impl BubbleBumper {
    pub fn new() -> Self {
        Self {
            bubbles: Vec::new(),
            needles: Vec::new(),
            ring_r: 0.44,
            linger: None,
            initial: 0,
        }
    }
}

impl Default for BubbleBumper {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for BubbleBumper {
    fn name(&self) -> &'static str {
        "BUBBLE BUMPER"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.bubbles.clear();
        self.ring_r = 0.44;
        self.linger = None;
        self.initial = players.len();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            let r = if n == 1 { 0.0 } else { 0.24 };
            self.bubbles.push(Bubble {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * r,
                y: 0.5 + a.sin() * r,
                vx: 0.0,
                vy: 0.0,
                ix: 0.0,
                iy: 0.0,
                radius: 0.032,
                inflate_cd: 0.0,
                alive: true,
                survived: 0.0,
                kos: 0,
                last_hit_by: None,
            });
        }
        let mut rng = rand::rng();
        self.needles = (0..3)
            .map(|_| Needle {
                x: rng.random_range(0.20..=0.80),
                y: rng.random_range(0.20..=0.80),
                vx: rng.random_range(-0.18..=0.18),
                vy: rng.random_range(-0.18..=0.18),
            })
            .collect();
        outbox.broadcast(ServerMsg::pad(
            "Tap INFLATE! to grow mass & knock rivals out — watch out for red needles!",
            "INFLATE!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(b) = self.bubbles.iter_mut().find(|b| b.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            b.ix = ix;
            b.iy = iy;
        }
        if is_action(json) && b.inflate_cd <= 0.0 && b.alive {
            b.radius = (b.radius + 0.022).min(0.068);
            b.inflate_cd = 0.25;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(b) = self.bubbles.iter_mut().find(|b| b.id == *id) {
            b.ix = 0.0;
            b.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        self.ring_r = (self.ring_r - 0.008 * dt).max(0.24);
        for nd in &mut self.needles {
            nd.x += nd.vx * dt;
            nd.y += nd.vy * dt;
            if nd.x < 0.14 || nd.x > 0.86 {
                nd.vx = -nd.vx;
            }
            if nd.y < 0.14 || nd.y > 0.86 {
                nd.vy = -nd.vy;
            }
        }

        let drag = (-3.2 * dt).exp();
        for b in &mut self.bubbles {
            if !b.alive {
                continue;
            }
            b.survived += dt;
            b.inflate_cd = (b.inflate_cd - dt).max(0.0);
            // Slowly deflate back toward base size
            b.radius = (b.radius - 0.012 * dt).max(0.032);
            let move_spd = 0.42 - (b.radius - 0.032) * 3.8;
            b.vx = b.vx * drag + b.ix * move_spd * dt * 4.5;
            b.vy = b.vy * drag + b.iy * move_spd * dt * 4.5;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
        }

        // Variable-mass elastic bubble-bubble collisions (m ~ r^2)
        let n = self.bubbles.len();
        for i in 0..n {
            if !self.bubbles[i].alive {
                continue;
            }
            for j in (i + 1)..n {
                if !self.bubbles[j].alive {
                    continue;
                }
                let dx = self.bubbles[j].x - self.bubbles[i].x;
                let dy = self.bubbles[j].y - self.bubbles[i].y;
                let dist = (dx * dx + dy * dy).sqrt().max(0.001);
                let min_d = self.bubbles[i].radius + self.bubbles[j].radius;
                if dist < min_d {
                    let nx = dx / dist;
                    let ny = dy / dist;
                    let mi = self.bubbles[i].radius.powi(2);
                    let mj = self.bubbles[j].radius.powi(2);
                    let inv_sum = 1.0 / (mi + mj);
                    let push = 0.65;
                    self.bubbles[i].vx -= nx * push * (mj * inv_sum) * 2.0;
                    self.bubbles[i].vy -= ny * push * (mj * inv_sum) * 2.0;
                    self.bubbles[j].vx += nx * push * (mi * inv_sum) * 2.0;
                    self.bubbles[j].vy += ny * push * (mi * inv_sum) * 2.0;
                    let overlap = (min_d - dist) * 0.5;
                    self.bubbles[i].x -= nx * overlap;
                    self.bubbles[i].y -= ny * overlap;
                    self.bubbles[j].x += nx * overlap;
                    self.bubbles[j].y += ny * overlap;
                    self.bubbles[i].last_hit_by = Some(self.bubbles[j].id.clone());
                    self.bubbles[j].last_hit_by = Some(self.bubbles[i].id.clone());
                }
            }
        }

        // Ring-out & needle puncture checks
        let mut ko_credit: Vec<PlayerId> = Vec::new();
        for b in &mut self.bubbles {
            if !b.alive {
                continue;
            }
            let out_ring = ((b.x - 0.5).powi(2) + (b.y - 0.5).powi(2)).sqrt() > self.ring_r;
            let popped = b.radius > 0.044
                && self
                    .needles
                    .iter()
                    .any(|nd| (b.x - nd.x).powi(2) + (b.y - nd.y).powi(2) <= (b.radius + 0.015).powi(2));
            if out_ring || popped {
                b.alive = false;
                if out_ring && let Some(killer) = b.last_hit_by.clone() {
                    ko_credit.push(killer);
                }
                let msg = if popped {
                    "POPPED BY NEEDLE!\nWatch TV!"
                } else {
                    "RING OUT!\nWatch TV!"
                };
                outbox.send_to(b.id.clone(), ServerMsg::wait(msg));
            }
        }
        for k in ko_credit {
            if let Some(b) = self.bubbles.iter_mut().find(|b| b.id == k) {
                b.kos += 1;
            }
        }
        let alive_n = self.bubbles.iter().filter(|b| b.alive).count();
        if (self.initial > 1 && alive_n <= 1) || (self.initial == 1 && alive_n == 0) {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Bubbles settled! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.bubbles
            .iter()
            .map(|b| {
                let pts = (b.survived * 4.0).round() as i32
                    + (b.kos as i32) * 45
                    + if b.alive { 100 } else { 0 };
                (b.id.clone(), pts.min(250))
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        for nd in &self.needles {
            entities.push(ArenaEntity {
                x: nd.x,
                y: nd.y,
                radius: 0.016,
                rgb: (0.98, 0.20, 0.22),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        for b in self.bubbles.iter().filter(|b| b.alive) {
            entities.push(ArenaEntity {
                x: b.x,
                y: b.y,
                radius: b.radius,
                rgb: b.rgb,
                label: Some(format!("{} ({})", b.name, b.kos)),
                is_circle: true,
                border_rgb: Some((0.88, 0.96, 1.0)),
            });
        }
        TvView {
            headline: "BUBBLE BUMPER!".to_string(),
            subtext: "Tap INFLATE! for heavy knockback — red needles POP inflated bubbles!"
                .to_string(),
            banner_rgb: (0.20, 0.36, 0.56),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.06, 0.10, 0.16),
                ring_radius: Some(self.ring_r),
                ring_rgb: (0.35, 0.78, 0.95),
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
    fn bubble_bumper_inflates_and_increases_mass_radius() {
        let mut g = BubbleBumper::new();
        let mut out = Outbox::default();
        let ps = vec![PlayerSnapshot {
            id: "p1".into(),
            name: "A".into(),
            color_rgb: (1.0, 0.0, 0.0),
            color_hex: "#f00",
            connected: true,
        }];
        g.on_enter(&ps, &mut out);
        let r0 = g.bubbles[0].radius;
        g.on_input(&"p1".into(), &json!({"dash": true}), &mut out);
        assert!(g.bubbles[0].radius > r0);
    }

    #[test]
    fn seesaw_cliff_tilts_under_offcenter_weight() {
        let mut g = SeesawCliff::new();
        let mut out = Outbox::default();
        let ps = vec![PlayerSnapshot {
            id: "p1".into(),
            name: "A".into(),
            color_rgb: (1.0, 0.0, 0.0),
            color_hex: "#f00",
            connected: true,
        }];
        g.on_enter(&ps, &mut out);
        g.players[0].s = 0.32;
        g.boulder_s = 0.25;
        for _ in 0..10 {
            g.update(0.05, &mut out);
        }
        assert!(g.angle > 0.05, "beam should tilt toward positive weight");
    }
}
