//! Heist & Pirate Expansion Pack — 8 new minigames:
//! HEIST & CO-OP:
//! 1. LaserVaultCoop — Stand on pressure switch to drop laser gate while teammates grab diamond
//! 2. SafeCracker    — Spinning vault lock dial; tap LOCK! on 3 green tumbler pins
//! 3. MuseumSwap     — Carry fragile art to exit without exceeding the motion-sensor speed limit
//! 4. BombDefusal    — 4-wire bomb with TV logic clues; cut the safe wire!
//!
//! PIRATES & BUILDING:
//! 5. KrakenAttack   — Co-op naval battle against a sweeping-tentacle Kraken
//! 6. SinkingShip    — Co-op! Patch rising hull leaks before the ship sinks
//! 7. TreasureDig    — Hot/cold sonar rings guide you to buried X treasure; DIG! first
//! 8. WindRegatta    — Sailboats move fastest tacking across shifting wind to hit buoys

use std::collections::{HashMap, HashSet};

use rand::RngExt;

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
// 1. LASER VAULT CO-OP (Pressure Switch + Diamond Extraction)
// ===========================================================================

#[derive(Debug, Clone)]
struct VaultAgent {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    carrying: bool,
    pts: i32,
}

pub struct LaserVaultCoop {
    agents: Vec<VaultAgent>,
    gate_open: bool,
    heists_done: u32,
}

impl LaserVaultCoop {
    pub fn new() -> Self {
        Self {
            agents: Vec::new(),
            gate_open: false,
            heists_done: 0,
        }
    }
}

impl Default for LaserVaultCoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for LaserVaultCoop {
    fn name(&self) -> &'static str {
        "LASER VAULT CO-OP"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        20.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.agents.clear();
        self.gate_open = false;
        self.heists_done = 0;
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            self.agents.push(VaultAgent {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.14,
                y: 0.25 + (i as f32 / n as f32) * 0.50,
                ix: 0.0,
                iy: 0.0,
                carrying: false,
                pts: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Stand on the BLUE SWITCH to open the laser gate so teammates grab the DIAMOND!",
            "DASH!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if let Some(a) = self.agents.iter_mut().find(|a| a.id == *id)
            && let Some((ix, iy)) = parse_stick(json)
        {
            a.ix = ix;
            a.iy = iy;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(a) = self.agents.iter_mut().find(|a| a.id == *id) {
            a.ix = 0.0;
            a.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        // Solo fallback: gate cycles automatically if only 1 player!
        let solo = self.agents.len() <= 1;
        let on_switch = self
            .agents
            .iter()
            .any(|a| (a.x - 0.34).powi(2) + (a.y - 0.20).powi(2) <= 0.095_f32.powi(2));
        self.gate_open = on_switch || solo;

        let mut delivered = false;
        for a in &mut self.agents {
            let nx = (a.x + a.ix * 0.36 * dt).clamp(0.05, 0.95);
            let ny = (a.y + a.iy * 0.36 * dt).clamp(0.06, 0.94);
            // Solid laser barrier at x = 0.60 when gate is closed
            if !self.gate_open && (a.x < 0.58 && nx >= 0.58 || a.x > 0.62 && nx <= 0.62) {
                a.y = ny;
            } else {
                a.x = nx;
                a.y = ny;
            }
            // Credit switch holder slightly over time
            if (a.x - 0.34).powi(2) + (a.y - 0.20).powi(2) <= 0.095_f32.powi(2) {
                a.pts = (a.pts + if dt > 0.0 { 1 } else { 0 }).min(240);
            }
            if !a.carrying && (a.x - 0.84).powi(2) + (a.y - 0.50).powi(2) <= 0.10_f32.powi(2) {
                a.carrying = true;
            }
            if a.carrying && a.x <= 0.16 {
                a.carrying = false;
                a.pts = (a.pts + 55).min(240);
                delivered = true;
            }
        }
        if delivered {
            self.heists_done += 1;
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Vault sealed! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let team_bonus = (self.heists_done as i32 * 30).min(90);
        self.agents
            .iter()
            .map(|a| (a.id.clone(), (a.pts + team_bonus).min(240)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut rects = vec![
            ArenaRect {
                x: 0.08,
                y: 0.50,
                w: 0.12,
                h: 0.80,
                rgb: (0.16, 0.58, 0.32),
                border_rgb: Some((0.40, 0.95, 0.55)),
                label: Some("EXIT".into()),
            },
            ArenaRect {
                x: 0.34,
                y: 0.20,
                w: 0.14,
                h: 0.14,
                rgb: if self.gate_open { (0.20, 0.85, 0.95) } else { (0.18, 0.38, 0.68) },
                border_rgb: Some((1.0, 1.0, 1.0)),
                label: Some("SWITCH".into()),
            },
            ArenaRect {
                x: 0.84,
                y: 0.50,
                w: 0.14,
                h: 0.14,
                rgb: (0.25, 0.88, 0.96),
                border_rgb: Some((1.0, 1.0, 1.0)),
                label: Some("DIAMOND".into()),
            },
        ];
        if !self.gate_open {
            rects.push(ArenaRect {
                x: 0.60,
                y: 0.50,
                w: 0.03,
                h: 0.92,
                rgb: (0.95, 0.18, 0.18),
                border_rgb: Some((1.0, 0.70, 0.20)),
                label: Some("LASER".into()),
            });
        }
        let entities = self
            .agents
            .iter()
            .map(|a| ArenaEntity {
                x: a.x,
                y: a.y,
                radius: 0.032,
                rgb: a.rgb,
                label: Some(if a.carrying {
                    format!("{} [GEM]", a.name)
                } else {
                    a.name.clone()
                }),
                is_circle: true,
                border_rgb: Some(if a.carrying { (0.30, 0.95, 1.0) } else { (1.0, 1.0, 1.0) }),
            })
            .collect();
        TvView {
            headline: format!("LASER VAULT CO-OP!  HEISTS: {}", self.heists_done),
            subtext: "Hold the BLUE SWITCH to disable lasers while teammates haul DIAMONDS to EXIT!"
                .to_string(),
            banner_rgb: (0.14, 0.28, 0.48),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.06, 0.08, 0.14),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 2. SAFE CRACKER (Spinning Tumbler Dial Precision Timing)
// ===========================================================================

#[derive(Debug, Clone)]
struct Cracker {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    pins_locked: u32,
    target_angle: f32,
    dial_angle: f32,
    speed: f32,
    pts: i32,
}

pub struct SafeCracker {
    crackers: Vec<Cracker>,
}

impl SafeCracker {
    pub fn new() -> Self {
        Self {
            crackers: Vec::new(),
        }
    }
}

impl Default for SafeCracker {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for SafeCracker {
    fn name(&self) -> &'static str {
        "SAFE CRACKER"
    }
    fn phone_mode(&self) -> &'static str {
        "hold"
    }
    fn duration_secs(&self) -> f32 {
        16.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.crackers.clear();
        let mut rng = rand::rng();
        for p in players {
            self.crackers.push(Cracker {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                pins_locked: 0,
                target_angle: rng.random_range(0.4..=5.8),
                dial_angle: 0.0,
                speed: 2.6,
                pts: 0,
            });
        }
        outbox.broadcast(ServerMsg::hold(
            "Tap LOCK! when the dial hits the glowing GREEN PIN!",
            "LOCK!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if json.get("down").and_then(|v| v.as_bool()) != Some(true) {
            return;
        }
        let Some(c) = self.crackers.iter_mut().find(|c| c.id == *id) else {
            return;
        };
        let mut diff = (c.dial_angle - c.target_angle).rem_euclid(std::f32::consts::TAU);
        if diff > std::f32::consts::PI {
            diff = std::f32::consts::TAU - diff;
        }
        if diff <= 0.42 {
            c.pins_locked += 1;
            c.pts = (c.pts + 45).min(240);
            let next_spd = (c.speed.abs() + 0.45).min(5.4);
            c.speed = if c.speed >= 0.0 { -next_spd } else { next_spd };
            c.target_angle = rand::rng().random_range(0.4..=5.8);
        } else {
            c.pts = (c.pts - 10).max(0);
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        for c in &mut self.crackers {
            c.dial_angle = (c.dial_angle + c.speed * dt).rem_euclid(std::f32::consts::TAU);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Safe cracked! Check the TV."));
    }
    fn bot_hint(&self) -> BotHint {
        let on_pin = self.crackers.first().is_some_and(|c| {
            let mut d = (c.dial_angle - c.target_angle).rem_euclid(std::f32::consts::TAU);
            if d > std::f32::consts::PI {
                d = std::f32::consts::TAU - d;
            }
            d <= 0.34
        });
        BotHint::Hold {
            should_hold: on_pin,
            target_secs: None,
        }
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.crackers
            .iter()
            .map(|c| (c.id.clone(), c.pts))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        let n = self.crackers.len().max(1);
        for (i, c) in self.crackers.iter().enumerate() {
            let cx = ((i as f32) + 0.5) / (n as f32);
            let cy = 0.52;
            let r = (0.34 / (n as f32)).clamp(0.08, 0.17);
            entities.push(ArenaEntity {
                x: cx,
                y: cy,
                radius: r,
                rgb: (0.16, 0.18, 0.26),
                label: Some(format!("{} ({})", c.name, c.pins_locked)),
                is_circle: true,
                border_rgb: Some(c.rgb),
            });
            entities.push(ArenaEntity {
                x: cx + c.target_angle.cos() * r,
                y: cy + c.target_angle.sin() * r,
                radius: 0.024,
                rgb: (0.20, 0.92, 0.45),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
            entities.push(ArenaEntity {
                x: cx + c.dial_angle.cos() * r,
                y: cy + c.dial_angle.sin() * r,
                radius: 0.018,
                rgb: (0.98, 0.84, 0.16),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "SAFE CRACKER!".to_string(),
            subtext: "Tap LOCK! when the gold needle overlaps the green tumbler pin (+45)!".to_string(),
            banner_rgb: (0.22, 0.28, 0.38),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.07, 0.08, 0.12),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 3. MUSEUM SWAP (Speed-Limit Motion Sensor Stealth Haul)
// ===========================================================================

#[derive(Debug, Clone)]
struct Thief {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    alarm_t: f32,
    pts: i32,
}

pub struct MuseumSwap {
    thieves: Vec<Thief>,
    sensor_active: bool,
    sensor_t: f32,
}

impl MuseumSwap {
    pub fn new() -> Self {
        Self {
            thieves: Vec::new(),
            sensor_active: false,
            sensor_t: 2.2,
        }
    }
}

impl Default for MuseumSwap {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for MuseumSwap {
    fn name(&self) -> &'static str {
        "MUSEUM SWAP"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.thieves.clear();
        self.sensor_active = false;
        self.sensor_t = 2.0;
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            self.thieves.push(Thief {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.10,
                y: 0.20 + (i as f32 / n as f32) * 0.60,
                ix: 0.0,
                iy: 0.0,
                alarm_t: 0.0,
                pts: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Carry art to the RIGHT exit! Move SLOWLY when RED MOTION SENSORS activate!",
            "CREEP!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if let Some(t) = self.thieves.iter_mut().find(|t| t.id == *id)
            && let Some((ix, iy)) = parse_stick(json)
        {
            t.ix = ix;
            t.iy = iy;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(t) = self.thieves.iter_mut().find(|t| t.id == *id) {
            t.ix = 0.0;
            t.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        self.sensor_t -= dt;
        if self.sensor_t <= 0.0 {
            self.sensor_active = !self.sensor_active;
            self.sensor_t = if self.sensor_active { 1.8 } else { 2.4 };
        }
        for t in &mut self.thieves {
            t.alarm_t = (t.alarm_t - dt).max(0.0);
            if t.alarm_t > 0.0 {
                continue;
            }
            let mag = (t.ix * t.ix + t.iy * t.iy).sqrt();
            if self.sensor_active && mag > 0.55 {
                // Caught by motion sensor! Pushed back toward start
                t.alarm_t = 0.9;
                t.x = (t.x - 0.16).max(0.08);
                continue;
            }
            t.x = (t.x + t.ix * 0.34 * dt).clamp(0.06, 0.94);
            t.y = (t.y + t.iy * 0.34 * dt).clamp(0.08, 0.92);
            if t.x >= 0.88 {
                t.pts = (t.pts + 75).min(240);
                t.x = 0.10;
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Gallery closed! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.thieves
            .iter()
            .map(|t| (t.id.clone(), (t.pts + (t.x * 40.0).round() as i32).min(240)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = vec![ArenaRect {
            x: 0.92,
            y: 0.50,
            w: 0.12,
            h: 0.86,
            rgb: (0.18, 0.68, 0.38),
            border_rgb: Some((1.0, 1.0, 1.0)),
            label: Some("EXIT +75".into()),
        }];
        let entities = self
            .thieves
            .iter()
            .map(|t| ArenaEntity {
                x: t.x,
                y: t.y,
                radius: 0.032,
                rgb: if t.alarm_t > 0.0 { (0.95, 0.20, 0.20) } else { t.rgb },
                label: Some(format!("{} ({})", t.name, t.pts)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            })
            .collect();
        TvView {
            headline: if self.sensor_active {
                "RED SENSORS ON — FREEZE / CREEP!".to_string()
            } else {
                "MUSEUM SWAP — COAST CLEAR!".to_string()
            },
            subtext: "Deliver paintings to EXIT (+75), don't run fast during RED SENSORS!".to_string(),
            banner_rgb: if self.sensor_active { (0.68, 0.14, 0.16) } else { (0.18, 0.42, 0.30) },
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: if self.sensor_active { (0.18, 0.06, 0.08) } else { (0.08, 0.10, 0.14) },
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 4. BOMB DEFUSAL (Logic Deduction Wire-Cutting)
// ===========================================================================

const WIRE_PUZZLES: &[(&str, usize)] = &[
    ("Clue: NOT Red, NOT Blue, NOT Yellow!", 2), // Green
    ("Clue: Cut the FIRST wire on the left!", 0), // Red
    ("Clue: Cut the wire between Blue and Yellow!", 2), // Green
    ("Clue: NOT Green, NOT Red, and NOT the rightmost wire!", 1), // Blue
    ("Clue: Cut the RIGHTMOST wire!", 3), // Yellow
    ("Clue: Cut the sky-colored wire!", 1), // Blue
];

pub struct BombDefusal {
    idx: usize,
    elapsed: f32,
    pause: f32,
    ans: HashMap<PlayerId, Option<i32>>,
    total: HashMap<PlayerId, i32>,
    expected: HashSet<PlayerId>,
}

impl BombDefusal {
    pub fn new() -> Self {
        Self {
            idx: 0,
            elapsed: 0.0,
            pause: 0.0,
            ans: HashMap::new(),
            total: HashMap::new(),
            expected: HashSet::new(),
        }
    }
    fn wire_choices() -> Vec<Choice> {
        vec![
            Choice { id: "0".into(), label: "CUT RED".into(), color: Some("#e74c3c".into()) },
            Choice { id: "1".into(), label: "CUT BLUE".into(), color: Some("#3498db".into()) },
            Choice { id: "2".into(), label: "CUT GREEN".into(), color: Some("#2ecc71".into()) },
            Choice { id: "3".into(), label: "CUT YELLOW".into(), color: Some("#f1c40f".into()) },
        ]
    }
}

impl Default for BombDefusal {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for BombDefusal {
    fn name(&self) -> &'static str {
        "BOMB DEFUSAL"
    }
    fn phone_mode(&self) -> &'static str {
        "buttons"
    }
    fn duration_secs(&self) -> f32 {
        22.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.idx = rand::rng().random_range(0..WIRE_PUZZLES.len());
        self.elapsed = 0.0;
        self.pause = 0.0;
        self.ans.clear();
        self.total.clear();
        self.expected = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();
        for p in players {
            self.total.insert(p.id.clone(), 0);
        }
        outbox.broadcast(ServerMsg::buttons(
            "Read the clue on TV & cut the SAFE WIRE!",
            Self::wire_choices(),
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if self.pause > 0.0 || self.ans.contains_key(id) {
            return;
        }
        let Some(c) = json.get("choice").and_then(|v| v.as_u64()) else {
            return;
        };
        let (_, ok) = WIRE_PUZZLES[self.idx % WIRE_PUZZLES.len()];
        if c as usize == ok {
            let pts = (55.0 - self.elapsed * 10.0).round().clamp(20.0, 55.0) as i32;
            *self.total.entry(id.clone()).or_insert(0) += pts;
            self.ans.insert(id.clone(), Some(pts));
        } else {
            self.ans.insert(id.clone(), None);
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected.remove(id);
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        if self.pause > 0.0 {
            self.pause -= dt;
            if self.pause <= 0.0 {
                self.idx += 1;
                if self.ans.len() >= 4 && self.elapsed > 18.0 {
                    return true;
                }
                self.elapsed = 0.0;
                self.ans.clear();
            }
            return false;
        }
        self.elapsed += dt;
        let all = !self.expected.is_empty()
            && self.expected.iter().all(|id| self.ans.contains_key(id));
        if all || self.elapsed >= 4.2 {
            self.pause = 0.8;
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Bomb disarmed! Check the TV."));
    }
    fn bot_hint(&self) -> BotHint {
        if self.pause > 0.0 {
            return BotHint::None;
        }
        BotHint::Choice {
            correct: WIRE_PUZZLES[self.idx % WIRE_PUZZLES.len()].1,
            num_options: 4,
            round_token: self.idx,
        }
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.total
            .iter()
            .map(|(k, &v)| (k.clone(), v.min(240)))
            .collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let (clue, ok) = WIRE_PUZZLES[self.idx % WIRE_PUZZLES.len()];
        let names = ["RED", "BLUE", "GREEN", "YELLOW"];
        let spot = if self.pause > 0.0 {
            TvSpotlight {
                text: format!("SAFE WIRE: {}!", names[ok]),
                text_rgb: (0.20, 0.92, 0.48),
                bg_rgb: (0.10, 0.14, 0.22),
            }
        } else {
            TvSpotlight {
                text: clue.to_string(),
                text_rgb: (1.0, 0.90, 0.25),
                bg_rgb: (0.24, 0.10, 0.12),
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
                    active: matches!(self.ans.get(&p.id), Some(Some(_))),
                    eliminated: matches!(self.ans.get(&p.id), Some(None)),
                }
            })
            .collect();
        TvView {
            headline: "BOMB DEFUSAL!".to_string(),
            subtext: "Read the logic clue & cut the safe wire fast!".to_string(),
            banner_rgb: (0.52, 0.14, 0.14),
            spotlight: Some(spot),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

// ===========================================================================
// 5. KRAKEN ATTACK (Co-op Naval Battle vs Sweeping Tentacles!)
// ===========================================================================

#[derive(Debug, Clone)]
struct Sailor {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    cd: f32,
    stun: f32,
    hits: i32,
}

pub struct KrakenAttack {
    sailors: Vec<Sailor>,
    shots: Vec<(PlayerId, f32, f32, f32, f32)>,
    kraken_hp: i32,
    tentacle_angle: f32,
    linger: Option<f32>,
}

impl KrakenAttack {
    pub fn new() -> Self {
        Self {
            sailors: Vec::new(),
            shots: Vec::new(),
            kraken_hp: 20,
            tentacle_angle: 0.0,
            linger: None,
        }
    }
}

impl Default for KrakenAttack {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for KrakenAttack {
    fn name(&self) -> &'static str {
        "CO-OP: KRAKEN ATTACK"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        20.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.sailors.clear();
        self.shots.clear();
        self.linger = None;
        let n = players.len().max(1);
        self.kraken_hp = (n as i32) * 12;
        self.tentacle_angle = 0.0;
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.sailors.push(Sailor {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.36,
                y: 0.5 + a.sin() * 0.36,
                ix: 0.0,
                iy: 0.0,
                cd: 0.0,
                stun: 0.0,
                hits: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "CO-OP! Dodge sweeping Kraken tentacles & FIRE! cannons together (+100 ALL)!",
            "FIRE!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(s) = self.sailors.iter_mut().find(|s| s.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            s.ix = ix;
            s.iy = iy;
        }
        if is_action(json) && s.cd <= 0.0 && s.stun <= 0.0 && self.kraken_hp > 0 {
            s.cd = 0.48;
            let dx = 0.5 - s.x;
            let dy = 0.5 - s.y;
            let len = (dx * dx + dy * dy).sqrt().max(0.01);
            self.shots
                .push((s.id.clone(), s.x, s.y, (dx / len) * 0.78, (dy / len) * 0.78));
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(s) = self.sailors.iter_mut().find(|s| s.id == *id) {
            s.ix = 0.0;
            s.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        self.tentacle_angle += dt * 1.35;
        for s in &mut self.sailors {
            s.cd = (s.cd - dt).max(0.0);
            s.stun = (s.stun - dt).max(0.0);
            let spd = if s.stun > 0.0 { 0.14 } else { 0.35 };
            s.x = (s.x + s.ix * spd * dt).clamp(0.06, 0.94);
            s.y = (s.y + s.iy * spd * dt).clamp(0.06, 0.94);
            if s.stun <= 0.0 && self.kraken_hp > 0 {
                for k in 0..3 {
                    let a = self.tentacle_angle + (k as f32) * (std::f32::consts::TAU / 3.0);
                    let tx = 0.5 + a.cos() * 0.28;
                    let ty = 0.5 + a.sin() * 0.28;
                    if (s.x - tx).powi(2) + (s.y - ty).powi(2) <= 0.072_f32.powi(2) {
                        s.stun = 1.0;
                    }
                }
            }
        }
        let mut credits = Vec::new();
        for sh in &mut self.shots {
            sh.1 += sh.3 * dt;
            sh.2 += sh.4 * dt;
            if self.kraken_hp > 0 && (sh.1 - 0.5).powi(2) + (sh.2 - 0.5).powi(2) <= 0.095_f32.powi(2)
            {
                self.kraken_hp = (self.kraken_hp - 1).max(0);
                credits.push(sh.0.clone());
                sh.1 = -2.0;
            }
        }
        self.shots
            .retain(|s| (-0.05..=1.05).contains(&s.1) && (-0.05..=1.05).contains(&s.2));
        for owner in credits {
            if let Some(s) = self.sailors.iter_mut().find(|s| s.id == owner) {
                s.hits += 1;
            }
        }
        if self.kraken_hp <= 0 {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Kraken battle over! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let bonus = if self.kraken_hp <= 0 { 100 } else { 0 };
        self.sailors
            .iter()
            .map(|s| (s.id.clone(), (bonus + s.hits * 9).min(240)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        if self.kraken_hp > 0 {
            for k in 0..3 {
                let a = self.tentacle_angle + (k as f32) * (std::f32::consts::TAU / 3.0);
                for seg in 1..=3 {
                    let r = 0.095 * (seg as f32);
                    entities.push(ArenaEntity {
                        x: 0.5 + a.cos() * r,
                        y: 0.5 + a.sin() * r,
                        radius: if seg == 3 { 0.040 } else { 0.024 },
                        rgb: (0.62, 0.22, 0.72),
                        label: None,
                        is_circle: true,
                        border_rgb: Some((0.95, 0.45, 0.90)),
                    });
                }
            }
            entities.push(ArenaEntity {
                x: 0.5,
                y: 0.5,
                radius: 0.090,
                rgb: (0.48, 0.14, 0.58),
                label: Some(format!("KRAKEN {}", self.kraken_hp)),
                is_circle: true,
                border_rgb: Some((1.0, 0.85, 0.22)),
            });
        }
        for sh in &self.shots {
            entities.push(ArenaEntity {
                x: sh.1,
                y: sh.2,
                radius: 0.016,
                rgb: (0.14, 0.14, 0.18),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 0.78, 0.20)),
            });
        }
        for s in &self.sailors {
            entities.push(ArenaEntity {
                x: s.x,
                y: s.y,
                radius: 0.032,
                rgb: if s.stun > 0.0 { (0.55, 0.58, 0.68) } else { s.rgb },
                label: Some(format!("{} ({})", s.name, s.hits)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: format!("CO-OP KRAKEN ATTACK!  HP: {}", self.kraken_hp),
            subtext: "Sink the Kraken together for +100 ALL — dodge purple tentacles!".to_string(),
            banner_rgb: (0.28, 0.14, 0.48),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.04, 0.16, 0.28),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 6. SINKING SHIP (Co-op! Patch Hull Leaks Before Flood Hits 100%)
// ===========================================================================

#[derive(Debug, Clone)]
struct Crew {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    patches: u32,
}

pub struct SinkingShip {
    crew: Vec<Crew>,
    leaks: Vec<(f32, f32)>,
    water: f32, // 0.0..=100.0
    spawn_t: f32,
    linger: Option<f32>,
}

impl SinkingShip {
    pub fn new() -> Self {
        Self {
            crew: Vec::new(),
            leaks: Vec::new(),
            water: 10.0,
            spawn_t: 1.0,
            linger: None,
        }
    }
    fn rand_leak() -> (f32, f32) {
        let mut rng = rand::rng();
        (rng.random_range(0.14..=0.86), rng.random_range(0.16..=0.84))
    }
}

impl Default for SinkingShip {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for SinkingShip {
    fn name(&self) -> &'static str {
        "CO-OP: SINKING SHIP"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.crew.clear();
        self.leaks = vec![Self::rand_leak(), Self::rand_leak()];
        self.water = 10.0;
        self.spawn_t = 1.6;
        self.linger = None;
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.crew.push(Crew {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.22,
                y: 0.5 + a.sin() * 0.22,
                ix: 0.0,
                iy: 0.0,
                patches: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "CO-OP! Rush to cyan HULL LEAKS & tap PATCH! Keep water under 100%!",
            "PATCH!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(c) = self.crew.iter_mut().find(|c| c.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            c.ix = ix;
            c.iy = iy;
        }
        if is_action(json)
            && let Some(pos) = self
                .leaks
                .iter()
                .position(|&(lx, ly)| (c.x - lx).powi(2) + (c.y - ly).powi(2) <= 0.11_f32.powi(2))
        {
            self.leaks.swap_remove(pos);
            c.patches += 1;
            self.water = (self.water - 8.0).max(0.0);
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(c) = self.crew.iter_mut().find(|c| c.id == *id) {
            c.ix = 0.0;
            c.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        self.spawn_t -= dt;
        if self.spawn_t <= 0.0 && self.leaks.len() < 6 {
            self.spawn_t = 1.65;
            self.leaks.push(Self::rand_leak());
        }
        self.water = (self.water + (self.leaks.len() as f32) * 1.75 * dt).min(100.0);
        for c in &mut self.crew {
            c.x = (c.x + c.ix * 0.40 * dt).clamp(0.06, 0.94);
            c.y = (c.y + c.iy * 0.40 * dt).clamp(0.06, 0.94);
            // Walking right over a leak also patches it smoothly!
            if let Some(pos) = self
                .leaks
                .iter()
                .position(|&(lx, ly)| (c.x - lx).powi(2) + (c.y - ly).powi(2) <= 0.062_f32.powi(2))
            {
                self.leaks.swap_remove(pos);
                c.patches += 1;
                self.water = (self.water - 7.0).max(0.0);
            }
        }
        if self.water >= 100.0 {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Voyage over! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let saved = if self.water < 100.0 { 100 } else { 0 };
        self.crew
            .iter()
            .map(|c| (c.id.clone(), (saved + (c.patches as i32) * 20).min(240)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        for &(lx, ly) in &self.leaks {
            entities.push(ArenaEntity {
                x: lx,
                y: ly,
                radius: 0.038,
                rgb: (0.18, 0.84, 0.96),
                label: Some("LEAK!".into()),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        for c in &self.crew {
            entities.push(ArenaEntity {
                x: c.x,
                y: c.y,
                radius: 0.032,
                rgb: c.rgb,
                label: Some(format!("{} ({})", c.name, c.patches)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: format!("CO-OP SINKING SHIP!  FLOOD: {:.0}%", self.water),
            subtext: "Patch cyan hull leaks together — keep flood below 100% for +100 ALL!".to_string(),
            banner_rgb: if self.water > 70.0 { (0.65, 0.16, 0.18) } else { (0.12, 0.36, 0.56) },
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.24, 0.16, 0.10),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 7. TREASURE DIG (Hot/Cold Sonar Buried Treasure Hunt)
// ===========================================================================

#[derive(Debug, Clone)]
struct Digger {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    cd: f32,
    pts: i32,
}

pub struct TreasureDig {
    diggers: Vec<Digger>,
    chest_x: f32,
    chest_y: f32,
    reveal_t: f32,
}

impl TreasureDig {
    pub fn new() -> Self {
        Self {
            diggers: Vec::new(),
            chest_x: 0.5,
            chest_y: 0.5,
            reveal_t: 0.0,
        }
    }
    fn hide_chest(&mut self) {
        let mut rng = rand::rng();
        self.chest_x = rng.random_range(0.14..=0.86);
        self.chest_y = rng.random_range(0.14..=0.86);
        self.reveal_t = 0.0;
    }
}

impl Default for TreasureDig {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for TreasureDig {
    fn name(&self) -> &'static str {
        "TREASURE DIG"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.diggers.clear();
        self.hide_chest();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.diggers.push(Digger {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.30,
                y: 0.5 + a.sin() * 0.30,
                ix: 0.0,
                iy: 0.0,
                cd: 0.0,
                pts: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Watch your glow turn GOLD when close to buried treasure — tap DIG! (+60)!",
            "DIG!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(d) = self.diggers.iter_mut().find(|d| d.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            d.ix = ix;
            d.iy = iy;
        }
        if is_action(json) && d.cd <= 0.0 {
            d.cd = 0.45;
            let dist = ((d.x - self.chest_x).powi(2) + (d.y - self.chest_y).powi(2)).sqrt();
            if dist <= 0.12 {
                d.pts = (d.pts + 60).min(240);
                self.reveal_t = 0.6;
            }
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(d) = self.diggers.iter_mut().find(|d| d.id == *id) {
            d.ix = 0.0;
            d.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        if self.reveal_t > 0.0 {
            self.reveal_t -= dt;
            if self.reveal_t <= 0.0 {
                self.hide_chest();
            }
        }
        for d in &mut self.diggers {
            d.cd = (d.cd - dt).max(0.0);
            d.x = (d.x + d.ix * 0.36 * dt).clamp(0.06, 0.94);
            d.y = (d.y + d.iy * 0.36 * dt).clamp(0.06, 0.94);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Hunt complete! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let best_d = self
            .diggers
            .iter()
            .map(|d| ((d.x - self.chest_x).powi(2) + (d.y - self.chest_y).powi(2)).sqrt())
            .fold(f32::MAX, f32::min);
        self.diggers
            .iter()
            .map(|d| {
                let dist = ((d.x - self.chest_x).powi(2) + (d.y - self.chest_y).powi(2)).sqrt();
                let prox = if (dist - best_d).abs() < 0.02 { 25 } else { 0 };
                (d.id.clone(), (d.pts + prox).min(240))
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        if self.reveal_t > 0.0 {
            entities.push(ArenaEntity {
                x: self.chest_x,
                y: self.chest_y,
                radius: 0.048,
                rgb: (0.98, 0.84, 0.16),
                label: Some("FOUND!".into()),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        for d in &self.diggers {
            let dist = ((d.x - self.chest_x).powi(2) + (d.y - self.chest_y).powi(2)).sqrt();
            let (tag, border) = if dist < 0.12 {
                ("HOT!!", (1.0, 0.88, 0.12))
            } else if dist < 0.28 {
                ("WARM", (0.98, 0.52, 0.16))
            } else {
                ("COLD", (0.35, 0.65, 0.95))
            };
            entities.push(ArenaEntity {
                x: d.x,
                y: d.y,
                radius: 0.034,
                rgb: d.rgb,
                label: Some(format!("{} [{tag}:{}]", d.name, d.pts)),
                is_circle: true,
                border_rgb: Some(border),
            });
        }
        TvView {
            headline: "TREASURE DIG!".to_string(),
            subtext: "Follow HOT/WARM/COLD sonar borders & tap DIG! on the buried chest (+60)!"
                .to_string(),
            banner_rgb: (0.56, 0.42, 0.14),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.36, 0.28, 0.14),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 8. WIND REGATTA (Sailboat Tacking Physics + Ocean Buoys)
// ===========================================================================

#[derive(Debug, Clone)]
struct Yacht {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    pts: i32,
}

pub struct WindRegatta {
    yachts: Vec<Yacht>,
    buoy_x: f32,
    buoy_y: f32,
    wind_angle: f32,
    wind_t: f32,
}

impl WindRegatta {
    pub fn new() -> Self {
        Self {
            yachts: Vec::new(),
            buoy_x: 0.5,
            buoy_y: 0.5,
            wind_angle: 0.0,
            wind_t: 4.5,
        }
    }
    fn next_buoy(&mut self) {
        let mut rng = rand::rng();
        self.buoy_x = rng.random_range(0.14..=0.86);
        self.buoy_y = rng.random_range(0.14..=0.86);
    }
}

impl Default for WindRegatta {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for WindRegatta {
    fn name(&self) -> &'static str {
        "WIND REGATTA"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.yachts.clear();
        self.wind_angle = 0.0;
        self.wind_t = 4.5;
        self.next_buoy();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.yachts.push(Yacht {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.28,
                y: 0.5 + a.sin() * 0.28,
                ix: 0.0,
                iy: 0.0,
                pts: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Catch the WIND to race faster & tag golden buoys first (+45)!",
            "TACK!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if let Some(y) = self.yachts.iter_mut().find(|y| y.id == *id)
            && let Some((ix, iy)) = parse_stick(json)
        {
            y.ix = ix;
            y.iy = iy;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(y) = self.yachts.iter_mut().find(|y| y.id == *id) {
            y.ix = 0.0;
            y.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        self.wind_t -= dt;
        if self.wind_t <= 0.0 {
            self.wind_t = 4.5;
            self.wind_angle = rand::rng().random_range(0.0..std::f32::consts::TAU);
        }
        let wx = self.wind_angle.cos();
        let wy = self.wind_angle.sin();
        let mut hit = false;
        for y in &mut self.yachts {
            let len = (y.ix * y.ix + y.iy * y.iy).sqrt();
            // Sailing physics: sailing directly into headwind stalls; beam/broad reach surges!
            let sail_mult = if len > 0.1 {
                let dot = (y.ix / len) * wx + (y.iy / len) * wy;
                if dot < -0.65 {
                    0.45 // dead into the wind (in irons!)
                } else {
                    1.0 + (dot + 0.5).clamp(0.0, 1.0) * 0.45
                }
            } else {
                1.0
            };
            y.x = (y.x + y.ix * 0.34 * sail_mult * dt).clamp(0.06, 0.94);
            y.y = (y.y + y.iy * 0.34 * sail_mult * dt).clamp(0.06, 0.94);
            if (y.x - self.buoy_x).powi(2) + (y.y - self.buoy_y).powi(2) <= 0.068_f32.powi(2) {
                y.pts = (y.pts + 45).min(240);
                hit = true;
            }
        }
        if hit {
            self.next_buoy();
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Regatta finished! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.yachts.iter().map(|y| (y.id.clone(), y.pts)).collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = vec![ArenaEntity {
            x: self.buoy_x,
            y: self.buoy_y,
            radius: 0.036,
            rgb: (0.98, 0.84, 0.16),
            label: Some("BUOY +45".into()),
            is_circle: true,
            border_rgb: Some((1.0, 1.0, 1.0)),
        }];
        for y in &self.yachts {
            entities.push(ArenaEntity {
                x: y.x,
                y: y.y,
                radius: 0.032,
                rgb: y.rgb,
                label: Some(format!("{} ({})", y.name, y.pts)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: format!("WIND REGATTA!  WIND {:3.0} deg", self.wind_angle.to_degrees()),
            subtext: "Sail WITH or ACROSS the wind to surge — headwinds stall your sails!".to_string(),
            banner_rgb: (0.08, 0.38, 0.58),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.04, 0.20, 0.36),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}
