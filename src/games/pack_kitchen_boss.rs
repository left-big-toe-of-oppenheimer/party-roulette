//! Kitchen & Factory Chaos + Asymmetric 1-vs-All Pack — 8 new minigames:
//! KITCHEN & FACTORY:
//! 1. PizzaAssembly   — Touch DOUGH -> SAUCE -> CHEESE in order, then bake at OVEN (+55)
//! 2. ConveyorSort    — Shove moving gold/cyan crates into matching left/right chutes (+35)
//! 3. PotionBrewing   — 4-herb cauldron recipe recall/speed matching (`buttons`)
//! 4. ReactorMeltdown — Co-op! Cool down overheating corner reactor cores before meltdown
//!
//! ASYMMETRIC 1-VS-ALL:
//! 5. GiantKaiju      — 1 giant stomping Kaiju vs missile-firing choppers (fair rotation!)
//! 6. GhostMansion    — 1 invisible Ghost hunted by explorer flashlight cones
//! 7. SecretSaboteur  — Crew repairs glowing nodes while 1 secret Saboteur overloads them
//! 8. PuppetMaster    — 1 Puppet Master triggers sweeping arena traps while runners grab coins

use std::collections::HashMap;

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
// 1. PIZZA ASSEMBLY (DOUGH -> SAUCE -> CHEESE -> OVEN)
// ===========================================================================

#[derive(Debug, Clone)]
struct Chef {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    stage: u8, // 0=need dough, 1=need sauce, 2=need cheese, 3=need oven
    pts: i32,
}

type StationSpec = (f32, f32, &'static str, (f32, f32, f32));

const STATIONS: [StationSpec; 4] = [
    (0.18, 0.24, "1:DOUGH", (0.86, 0.76, 0.56)),
    (0.82, 0.24, "2:SAUCE", (0.88, 0.22, 0.20)),
    (0.18, 0.76, "3:CHEESE", (0.96, 0.82, 0.16)),
    (0.82, 0.76, "4:OVEN", (0.20, 0.72, 0.36)),
];

pub struct PizzaAssembly {
    chefs: Vec<Chef>,
}

impl PizzaAssembly {
    pub fn new() -> Self {
        Self { chefs: Vec::new() }
    }
}

impl Default for PizzaAssembly {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for PizzaAssembly {
    fn name(&self) -> &'static str {
        "PIZZA ASSEMBLY"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.chefs.clear();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.chefs.push(Chef {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.14,
                y: 0.5 + a.sin() * 0.14,
                ix: 0.0,
                iy: 0.0,
                stage: 0,
                pts: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Touch 1:DOUGH -> 2:SAUCE -> 3:CHEESE -> 4:OVEN in order (+55 per pizza)!",
            "DASH!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if let Some(c) = self.chefs.iter_mut().find(|c| c.id == *id)
            && let Some((ix, iy)) = parse_stick(json)
        {
            c.ix = ix;
            c.iy = iy;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(c) = self.chefs.iter_mut().find(|c| c.id == *id) {
            c.ix = 0.0;
            c.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        for c in &mut self.chefs {
            c.x = (c.x + c.ix * 0.42 * dt).clamp(0.06, 0.94);
            c.y = (c.y + c.iy * 0.42 * dt).clamp(0.06, 0.94);
            let (sx, sy, _, _) = STATIONS[c.stage as usize];
            if (c.x - sx).powi(2) + (c.y - sy).powi(2) <= 0.105_f32.powi(2) {
                c.stage += 1;
                if c.stage >= 4 {
                    c.stage = 0;
                    c.pts = (c.pts + 55).min(240);
                }
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Order up! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.chefs
            .iter()
            .map(|c| (c.id.clone(), (c.pts + (c.stage as i32) * 10).min(240)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = STATIONS
            .iter()
            .map(|&(sx, sy, lbl, rgb)| ArenaRect {
                x: sx,
                y: sy,
                w: 0.18,
                h: 0.14,
                rgb,
                border_rgb: Some((1.0, 1.0, 1.0)),
                label: Some(lbl.into()),
            })
            .collect();
        let entities = self
            .chefs
            .iter()
            .map(|c| ArenaEntity {
                x: c.x,
                y: c.y,
                radius: 0.032,
                rgb: c.rgb,
                label: Some(format!("{} [S{}:{}]", c.name, c.stage + 1, c.pts)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            })
            .collect();
        TvView {
            headline: "PIZZA ASSEMBLY!".to_string(),
            subtext: "Hit 1:DOUGH -> 2:SAUCE -> 3:CHEESE -> 4:OVEN in order (+55)!".to_string(),
            banner_rgb: (0.62, 0.24, 0.14),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.14, 0.11, 0.09),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 2. CONVEYOR SORT (Shove Gold/Cyan Crates into Matching Chutes)
// ===========================================================================

#[derive(Debug, Clone)]
struct Crate {
    x: f32,
    y: f32,
    vx: f32,
    is_gold: bool,
    owner: Option<PlayerId>,
}

#[derive(Debug, Clone)]
struct Sorter {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    pts: i32,
}

pub struct ConveyorSort {
    sorters: Vec<Sorter>,
    crates: Vec<Crate>,
    spawn_t: f32,
}

impl ConveyorSort {
    pub fn new() -> Self {
        Self {
            sorters: Vec::new(),
            crates: Vec::new(),
            spawn_t: 0.6,
        }
    }
}

impl Default for ConveyorSort {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for ConveyorSort {
    fn name(&self) -> &'static str {
        "CONVEYOR SORT"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.sorters.clear();
        self.crates.clear();
        self.spawn_t = 0.4;
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            self.sorters.push(Sorter {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: if i % 2 == 0 { 0.36 } else { 0.64 },
                y: 0.25 + (i as f32 / n as f32) * 0.50,
                ix: 0.0,
                iy: 0.0,
                pts: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Shove GOLD crates LEFT & CYAN crates RIGHT into matching chutes (+35)!",
            "SHOVE!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if let Some(s) = self.sorters.iter_mut().find(|s| s.id == *id)
            && let Some((ix, iy)) = parse_stick(json)
        {
            s.ix = ix;
            s.iy = iy;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(s) = self.sorters.iter_mut().find(|s| s.id == *id) {
            s.ix = 0.0;
            s.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        self.spawn_t -= dt;
        if self.spawn_t <= 0.0 && self.crates.len() < 7 {
            self.spawn_t = 1.1;
            self.crates.push(Crate {
                x: 0.50,
                y: 0.06,
                vx: 0.0,
                is_gold: rand::rng().random_bool(0.5),
                owner: None,
            });
        }
        for s in &mut self.sorters {
            s.x = (s.x + s.ix * 0.42 * dt).clamp(0.14, 0.86);
            s.y = (s.y + s.iy * 0.42 * dt).clamp(0.08, 0.92);
            for c in &mut self.crates {
                let dx = c.x - s.x;
                let dy = c.y - s.y;
                if dx * dx + dy * dy <= 0.068_f32.powi(2) {
                    let push = if dx >= 0.0 { 0.68 } else { -0.68 };
                    c.vx = push + s.ix * 0.35;
                    c.owner = Some(s.id.clone());
                }
            }
        }
        let mut awards = Vec::new();
        for c in &mut self.crates {
            c.y += 0.16 * dt;
            c.x += c.vx * dt;
            c.vx *= (-1.1 * dt).exp();
            if c.x <= 0.12 {
                if c.is_gold
                    && let Some(owner) = c.owner.clone()
                {
                    awards.push((owner, 35));
                }
                c.y = 2.0;
            } else if c.x >= 0.88 {
                if !c.is_gold
                    && let Some(owner) = c.owner.clone()
                {
                    awards.push((owner, 35));
                }
                c.y = 2.0;
            }
        }
        self.crates.retain(|c| c.y <= 1.05);
        for (id, pts) in awards {
            if let Some(s) = self.sorters.iter_mut().find(|s| s.id == id) {
                s.pts = (s.pts + pts).min(240);
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Shift over! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.sorters.iter().map(|s| (s.id.clone(), s.pts)).collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = vec![
            ArenaRect {
                x: 0.07,
                y: 0.50,
                w: 0.12,
                h: 0.88,
                rgb: (0.88, 0.72, 0.14),
                border_rgb: Some((1.0, 1.0, 1.0)),
                label: Some("GOLD".into()),
            },
            ArenaRect {
                x: 0.93,
                y: 0.50,
                w: 0.12,
                h: 0.88,
                rgb: (0.18, 0.78, 0.92),
                border_rgb: Some((1.0, 1.0, 1.0)),
                label: Some("CYAN".into()),
            },
            ArenaRect {
                x: 0.50,
                y: 0.50,
                w: 0.16,
                h: 0.94,
                rgb: (0.18, 0.20, 0.26),
                border_rgb: None,
                label: None,
            },
        ];
        let mut entities = Vec::new();
        for c in &self.crates {
            entities.push(ArenaEntity {
                x: c.x,
                y: c.y,
                radius: 0.028,
                rgb: if c.is_gold { (0.98, 0.84, 0.18) } else { (0.20, 0.88, 0.98) },
                label: None,
                is_circle: false,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        for s in &self.sorters {
            entities.push(ArenaEntity {
                x: s.x,
                y: s.y,
                radius: 0.032,
                rgb: s.rgb,
                label: Some(format!("{} ({})", s.name, s.pts)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "CONVEYOR SORT!".to_string(),
            subtext: "Shove GOLD crates LEFT & CYAN crates RIGHT (+35 each)!".to_string(),
            banner_rgb: (0.28, 0.30, 0.42),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.09, 0.10, 0.14),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 3. POTION BREWING (4-Herb Cauldron Recipe Matching)
// ===========================================================================

const HERBS: [&str; 4] = ["FIRE ROOT", "ICE MINT", "STAR MOSS", "MOON BERRY"];

pub struct PotionBrewing {
    recipe: Vec<usize>,
    showing: f32,
    prog: HashMap<PlayerId, (usize, i32, bool)>, // (step, pts, exploded)
}

impl PotionBrewing {
    pub fn new() -> Self {
        Self {
            recipe: Vec::new(),
            showing: 2.8,
            prog: HashMap::new(),
        }
    }
    fn herb_choices() -> Vec<Choice> {
        vec![
            Choice { id: "0".into(), label: "FIRE ROOT".into(), color: Some("#e74c3c".into()) },
            Choice { id: "1".into(), label: "ICE MINT".into(), color: Some("#3498db".into()) },
            Choice { id: "2".into(), label: "STAR MOSS".into(), color: Some("#2ecc71".into()) },
            Choice { id: "3".into(), label: "MOON BERRY".into(), color: Some("#9b59b6".into()) },
        ]
    }
}

impl Default for PotionBrewing {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for PotionBrewing {
    fn name(&self) -> &'static str {
        "POTION BREWING"
    }
    fn phone_mode(&self) -> &'static str {
        "buttons"
    }
    fn duration_secs(&self) -> f32 {
        16.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        let mut rng = rand::rng();
        self.recipe = (0..6).map(|_| rng.random_range(0..4)).collect();
        self.showing = 2.8;
        self.prog.clear();
        for p in players {
            self.prog.insert(p.id.clone(), (0, 0, false));
        }
        outbox.broadcast(ServerMsg::wait("Study the 6-herb potion recipe on TV!"));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if self.showing > 0.0 {
            return;
        }
        let Some(c) = json.get("choice").and_then(|v| v.as_u64()) else {
            return;
        };
        let entry = self.prog.entry(id.clone()).or_insert((0, 0, false));
        if entry.2 || entry.0 >= self.recipe.len() {
            return;
        }
        if self.recipe[entry.0] == c as usize {
            entry.0 += 1;
            entry.1 = (entry.1 + 35).min(240);
        } else {
            entry.2 = true;
        }
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if self.showing > 0.0 {
            self.showing -= dt;
            if self.showing <= 0.0 {
                outbox.broadcast(ServerMsg::buttons(
                    "Add the 6 herbs in EXACT TV recipe order!",
                    Self::herb_choices(),
                ));
            }
            return false;
        }
        !self.prog.is_empty()
            && self
                .prog
                .values()
                .all(|&(step, _, boom)| boom || step >= self.recipe.len())
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Brewing complete! Check the TV."));
    }
    fn bot_hint(&self) -> BotHint {
        BotHint::Sequence {
            active: self.showing <= 0.0,
            steps: self.recipe.clone(),
        }
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.prog.iter().map(|(k, v)| (k.clone(), v.1)).collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let recipe_str = self
            .recipe
            .iter()
            .map(|&i| HERBS[i])
            .collect::<Vec<_>>()
            .join("  ->  ");
        let entries = players
            .iter()
            .map(|p| {
                let (step, pts, boom) = self.prog.get(&p.id).copied().unwrap_or((0, 0, false));
                TvEntry {
                    name: p.name.clone(),
                    color_rgb: p.color_rgb,
                    status: if boom {
                        format!("BOOM! ({pts} pts)")
                    } else if step >= self.recipe.len() {
                        format!("MASTER BREWER! ({pts} pts)")
                    } else {
                        format!("{step}/{} herbs", self.recipe.len())
                    },
                    progress: (step as f32 / self.recipe.len().max(1) as f32).clamp(0.0, 1.0),
                    active: step >= self.recipe.len(),
                    eliminated: boom,
                }
            })
            .collect();
        TvView {
            headline: "POTION BREWING!".to_string(),
            subtext: "Tap the 6 herbs in exact order — one mistake explodes your cauldron!".to_string(),
            banner_rgb: (0.36, 0.14, 0.52),
            spotlight: Some(TvSpotlight {
                text: recipe_str,
                text_rgb: (0.98, 0.90, 0.30),
                bg_rgb: (0.16, 0.08, 0.26),
            }),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

// ===========================================================================
// 4. REACTOR MELTDOWN (Co-op! Vent 4 Overheating Corner Cores)
// ===========================================================================

#[derive(Debug, Clone)]
struct Tech {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    vents: u32,
}

const CORES: [(f32, f32); 4] = [(0.18, 0.22), (0.82, 0.22), (0.18, 0.78), (0.82, 0.78)];

pub struct ReactorMeltdown {
    techs: Vec<Tech>,
    heat: [f32; 4],
    melted: bool,
    linger: Option<f32>,
}

impl ReactorMeltdown {
    pub fn new() -> Self {
        Self {
            techs: Vec::new(),
            heat: [20.0; 4],
            melted: false,
            linger: None,
        }
    }
}

impl Default for ReactorMeltdown {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for ReactorMeltdown {
    fn name(&self) -> &'static str {
        "CO-OP: REACTOR MELTDOWN"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.techs.clear();
        self.heat = [15.0, 25.0, 20.0, 30.0];
        self.melted = false;
        self.linger = None;
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.techs.push(Tech {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.16,
                y: 0.5 + a.sin() * 0.16,
                ix: 0.0,
                iy: 0.0,
                vents: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "CO-OP! Stand on overheating corner CORES & tap VENT! Don't let any hit 100%!",
            "VENT!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(t) = self.techs.iter_mut().find(|t| t.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            t.ix = ix;
            t.iy = iy;
        }
        if is_action(json) {
            for (i, &(cx, cy)) in CORES.iter().enumerate() {
                if (t.x - cx).powi(2) + (t.y - cy).powi(2) <= 0.13_f32.powi(2) && self.heat[i] > 15.0
                {
                    self.heat[i] = (self.heat[i] - 32.0).max(0.0);
                    t.vents += 1;
                }
            }
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(t) = self.techs.iter_mut().find(|t| t.id == *id) {
            t.ix = 0.0;
            t.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        let mut rng = rand::rng();
        for h in &mut self.heat {
            *h = (*h + rng.random_range(2.2..=4.8) * dt).min(100.0);
        }
        for t in &mut self.techs {
            t.x = (t.x + t.ix * 0.42 * dt).clamp(0.06, 0.94);
            t.y = (t.y + t.iy * 0.42 * dt).clamp(0.06, 0.94);
            for (i, &(cx, cy)) in CORES.iter().enumerate() {
                if (t.x - cx).powi(2) + (t.y - cy).powi(2) <= 0.11_f32.powi(2) {
                    self.heat[i] = (self.heat[i] - 28.0 * dt).max(0.0);
                }
            }
        }
        if self.heat.iter().any(|&h| h >= 100.0) {
            self.melted = true;
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Reactor stabilized! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let saved = if !self.melted { 100 } else { 0 };
        self.techs
            .iter()
            .map(|t| (t.id.clone(), (saved + (t.vents as i32) * 18).min(240)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = CORES
            .iter()
            .enumerate()
            .map(|(i, &(cx, cy))| {
                let h = self.heat[i];
                let rgb = if h > 70.0 {
                    (0.95, 0.18, 0.14)
                } else if h > 40.0 {
                    (0.95, 0.65, 0.14)
                } else {
                    (0.18, 0.68, 0.48)
                };
                ArenaRect {
                    x: cx,
                    y: cy,
                    w: 0.18,
                    h: 0.16,
                    rgb,
                    border_rgb: Some((1.0, 1.0, 1.0)),
                    label: Some(format!("CORE {:.0}%", h)),
                }
            })
            .collect();
        let entities = self
            .techs
            .iter()
            .map(|t| ArenaEntity {
                x: t.x,
                y: t.y,
                radius: 0.032,
                rgb: t.rgb,
                label: Some(format!("{} ({})", t.name, t.vents)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            })
            .collect();
        TvView {
            headline: if self.melted {
                "MELTDOWN!".to_string()
            } else {
                "CO-OP REACTOR MELTDOWN!".to_string()
            },
            subtext: "Keep all 4 corner cores below 100% together for +100 ALL!".to_string(),
            banner_rgb: if self.melted { (0.72, 0.12, 0.12) } else { (0.22, 0.36, 0.24) },
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.07, 0.09, 0.12),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 5. GIANT KAIJU (1-vs-All: Stomping Monster vs Missile Choppers)
// ===========================================================================

#[derive(Debug, Clone)]
struct KaijuActor {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    cd: f32,
    shield: f32,
    pts: i32,
}

pub struct GiantKaiju {
    actors: Vec<KaijuActor>,
    kaiju_idx: usize,
    swap_t: f32,
    swap_interval: f32,
    missiles: Vec<(PlayerId, f32, f32, f32, f32)>,
}

impl GiantKaiju {
    pub fn new() -> Self {
        Self {
            actors: Vec::new(),
            kaiju_idx: 0,
            swap_t: 6.0,
            swap_interval: 6.0,
            missiles: Vec::new(),
        }
    }
}

impl Default for GiantKaiju {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for GiantKaiju {
    fn name(&self) -> &'static str {
        "1vALL: GIANT KAIJU"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.actors.clear();
        self.missiles.clear();
        self.kaiju_idx = 0;
        let n = players.len().max(1);
        self.swap_interval = (18.0 / n as f32).clamp(3.5, 6.0);
        self.swap_t = self.swap_interval;
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.actors.push(KaijuActor {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.30,
                y: 0.5 + a.sin() * 0.30,
                ix: 0.0,
                iy: 0.0,
                cd: 0.0,
                shield: 0.5,
                pts: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "KAIJU stomps choppers (+40)! Choppers FIRE! missiles at the Kaiju (+25)!",
            "FIRE / STOMP!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(idx) = self.actors.iter().position(|a| a.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            self.actors[idx].ix = ix;
            self.actors[idx].iy = iy;
        }
        if is_action(json) && self.actors[idx].cd <= 0.0 {
            if idx == self.kaiju_idx {
                self.actors[idx].cd = 0.85;
                let (kx, ky) = (self.actors[idx].x, self.actors[idx].y);
                let mut stomps = 0;
                for j in 0..self.actors.len() {
                    if j == idx || self.actors[j].shield > 0.0 {
                        continue;
                    }
                    if (self.actors[j].x - kx).powi(2) + (self.actors[j].y - ky).powi(2)
                        <= 0.16_f32.powi(2)
                    {
                        self.actors[j].shield = 1.2;
                        stomps += 1;
                    }
                }
                self.actors[idx].pts = (self.actors[idx].pts + stomps * 40).min(240);
            } else if let Some((kx, ky)) = self.actors.get(self.kaiju_idx).map(|k| (k.x, k.y)) {
                self.actors[idx].cd = 0.55;
                let dx = kx - self.actors[idx].x;
                let dy = ky - self.actors[idx].y;
                let len = (dx * dx + dy * dy).sqrt().max(0.01);
                self.missiles.push((
                    self.actors[idx].id.clone(),
                    self.actors[idx].x,
                    self.actors[idx].y,
                    (dx / len) * 0.72,
                    (dy / len) * 0.72,
                ));
            }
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
        self.swap_t -= dt;
        if self.swap_t <= 0.0 {
            self.swap_t = self.swap_interval;
            self.kaiju_idx = (self.kaiju_idx + 1) % self.actors.len();
        }
        for (i, a) in self.actors.iter_mut().enumerate() {
            a.cd = (a.cd - dt).max(0.0);
            a.shield = (a.shield - dt).max(0.0);
            let spd = if i == self.kaiju_idx { 0.28 } else { 0.38 };
            a.x = (a.x + a.ix * spd * dt).clamp(0.06, 0.94);
            a.y = (a.y + a.iy * spd * dt).clamp(0.06, 0.94);
        }
        let (kx, ky) = (self.actors[self.kaiju_idx].x, self.actors[self.kaiju_idx].y);
        let mut credits = Vec::new();
        for m in &mut self.missiles {
            m.1 += m.3 * dt;
            m.2 += m.4 * dt;
            if (m.1 - kx).powi(2) + (m.2 - ky).powi(2) <= 0.088_f32.powi(2) {
                credits.push(m.0.clone());
                m.1 = -2.0;
            }
        }
        self.missiles
            .retain(|m| (-0.05..=1.05).contains(&m.1) && (-0.05..=1.05).contains(&m.2));
        for id in credits {
            if let Some(a) = self.actors.iter_mut().find(|a| a.id == id) {
                a.pts = (a.pts + 25).min(240);
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("City saved! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.actors.iter().map(|a| (a.id.clone(), a.pts)).collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        for m in &self.missiles {
            entities.push(ArenaEntity {
                x: m.1,
                y: m.2,
                radius: 0.015,
                rgb: (1.0, 0.84, 0.18),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        for (i, a) in self.actors.iter().enumerate() {
            let boss = i == self.kaiju_idx;
            entities.push(ArenaEntity {
                x: a.x,
                y: a.y,
                radius: if boss { 0.078 } else { 0.028 },
                rgb: if boss { (0.20, 0.78, 0.32) } else { a.rgb },
                label: Some(if boss {
                    format!("{} [BOSS {}]", a.name, a.pts)
                } else {
                    format!("{} ({})", a.name, a.pts)
                }),
                is_circle: true,
                border_rgb: Some(if boss { (1.0, 0.85, 0.18) } else { (1.0, 1.0, 1.0) }),
            });
        }
        TvView {
            headline: "1vALL: GIANT KAIJU!".to_string(),
            subtext: "Kaiju stomps choppers (+40) — Choppers fire missiles (+25)!".to_string(),
            banner_rgb: (0.18, 0.44, 0.22),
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
// 6. GHOST MANSION (1 Invisible Ghost vs Flashlight Explorers)
// ===========================================================================

#[derive(Debug, Clone)]
struct SpookActor {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    cd: f32,
    shield: f32,
    pts: i32,
}

pub struct GhostMansion {
    actors: Vec<SpookActor>,
    ghost_idx: usize,
    swap_t: f32,
    swap_interval: f32,
    reveal_t: f32,
}

impl GhostMansion {
    pub fn new() -> Self {
        Self {
            actors: Vec::new(),
            ghost_idx: 0,
            swap_t: 6.0,
            swap_interval: 6.0,
            reveal_t: 0.0,
        }
    }
}

impl Default for GhostMansion {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for GhostMansion {
    fn name(&self) -> &'static str {
        "1vALL: GHOST MANSION"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.actors.clear();
        self.ghost_idx = 0;
        self.reveal_t = 0.0;
        let n = players.len().max(1);
        self.swap_interval = (18.0 / n as f32).clamp(3.5, 6.0);
        self.swap_t = self.swap_interval;
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.actors.push(SpookActor {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.30,
                y: 0.5 + a.sin() * 0.30,
                ix: 0.0,
                iy: 0.0,
                cd: 0.0,
                shield: 0.4,
                pts: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "GHOST is nearly invisible — spook explorers! Explorers tap FLASH! to zap!",
            "FLASH / SPOOK!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(idx) = self.actors.iter().position(|a| a.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            self.actors[idx].ix = ix;
            self.actors[idx].iy = iy;
        }
        if is_action(json) && self.actors[idx].cd <= 0.0 {
            self.actors[idx].cd = 0.75;
            if idx != self.ghost_idx
                && let Some(g) = self.actors.get(self.ghost_idx)
                && (g.x - self.actors[idx].x).powi(2) + (g.y - self.actors[idx].y).powi(2)
                    <= 0.18_f32.powi(2)
            {
                self.actors[idx].pts = (self.actors[idx].pts + 45).min(240);
                self.reveal_t = 1.2;
            }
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
        self.reveal_t = (self.reveal_t - dt).max(0.0);
        self.swap_t -= dt;
        if self.swap_t <= 0.0 {
            self.swap_t = self.swap_interval;
            self.ghost_idx = (self.ghost_idx + 1) % self.actors.len();
        }
        for (i, a) in self.actors.iter_mut().enumerate() {
            a.cd = (a.cd - dt).max(0.0);
            a.shield = (a.shield - dt).max(0.0);
            let spd = if i == self.ghost_idx { 0.40 } else { 0.34 };
            a.x = (a.x + a.ix * spd * dt).clamp(0.06, 0.94);
            a.y = (a.y + a.iy * spd * dt).clamp(0.06, 0.94);
        }
        let (gx, gy) = (self.actors[self.ghost_idx].x, self.actors[self.ghost_idx].y);
        let mut spooks = 0;
        for j in 0..self.actors.len() {
            if j == self.ghost_idx || self.actors[j].shield > 0.0 {
                continue;
            }
            if (self.actors[j].x - gx).powi(2) + (self.actors[j].y - gy).powi(2) <= 0.075_f32.powi(2)
            {
                self.actors[j].shield = 1.3;
                spooks += 1;
                self.reveal_t = 0.8;
            }
        }
        self.actors[self.ghost_idx].pts = (self.actors[self.ghost_idx].pts + spooks * 40).min(240);
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Lights on! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.actors.iter().map(|a| (a.id.clone(), a.pts)).collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        for (i, a) in self.actors.iter().enumerate() {
            let is_ghost = i == self.ghost_idx;
            let near_explorer = is_ghost
                && self.actors.iter().enumerate().any(|(j, o)| {
                    j != i && (o.x - a.x).powi(2) + (o.y - a.y).powi(2) <= 0.22_f32.powi(2)
                });
            if is_ghost && !near_explorer && self.reveal_t <= 0.0 {
                continue; // Ghost vanishes in the dark!
            }
            entities.push(ArenaEntity {
                x: a.x,
                y: a.y,
                radius: 0.034,
                rgb: if is_ghost { (0.85, 0.95, 1.0) } else { a.rgb },
                label: Some(if is_ghost {
                    format!("{} [GHOST {}]", a.name, a.pts)
                } else {
                    format!("{} ({})", a.name, a.pts)
                }),
                is_circle: true,
                border_rgb: Some(if is_ghost { (0.45, 0.90, 1.0) } else { (1.0, 0.92, 0.45) }),
            });
        }
        TvView {
            headline: "1vALL: GHOST MANSION!".to_string(),
            subtext: "Ghost vanishes in the dark! Explorers tap FLASH! nearby to zap (+45)!"
                .to_string(),
            banner_rgb: (0.16, 0.14, 0.34),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.04, 0.04, 0.08),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 7. SECRET SABOTEUR (Crew Repairs Nodes vs 1 Secret Traitor)
// ===========================================================================

#[derive(Debug, Clone)]
struct CrewActor {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    pts: i32,
}

const NODES: [(f32, f32); 4] = [(0.22, 0.24), (0.78, 0.24), (0.22, 0.76), (0.78, 0.76)];

pub struct SecretSaboteur {
    actors: Vec<CrewActor>,
    saboteur_idx: usize,
    node_hp: [f32; 4], // 0 = sabotaged, 100 = repaired
}

impl SecretSaboteur {
    pub fn new() -> Self {
        Self {
            actors: Vec::new(),
            saboteur_idx: 0,
            node_hp: [50.0; 4],
        }
    }
}

impl Default for SecretSaboteur {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for SecretSaboteur {
    fn name(&self) -> &'static str {
        "1vALL: SECRET SABOTEUR"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.actors.clear();
        self.node_hp = [55.0; 4];
        let n = players.len().max(1);
        self.saboteur_idx = rand::rng().random_range(0..n);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.actors.push(CrewActor {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.18,
                y: 0.5 + a.sin() * 0.18,
                ix: 0.0,
                iy: 0.0,
                pts: 0,
            });
            // Send secret role directly to each phone!
            let msg = if i == self.saboteur_idx && n > 1 {
                ServerMsg::pad(
                    "SECRET: YOU ARE THE SABOTEUR! Tap SABOTAGE! near nodes to drain them!",
                    "SABOTAGE!",
                )
            } else {
                ServerMsg::pad(
                    "CREW: Stand by corner NODES & tap REPAIR! to keep them green!",
                    "REPAIR!",
                )
            };
            outbox.send_to(p.id.clone(), msg);
        }
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(idx) = self.actors.iter().position(|a| a.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            self.actors[idx].ix = ix;
            self.actors[idx].iy = iy;
        }
        if is_action(json) {
            let is_sab = idx == self.saboteur_idx && self.actors.len() > 1;
            let (ax, ay) = (self.actors[idx].x, self.actors[idx].y);
            for (k, &(nx, ny)) in NODES.iter().enumerate() {
                if (ax - nx).powi(2) + (ay - ny).powi(2) <= 0.13_f32.powi(2) {
                    if is_sab {
                        self.node_hp[k] = (self.node_hp[k] - 28.0).max(0.0);
                    } else {
                        self.node_hp[k] = (self.node_hp[k] + 22.0).min(100.0);
                    }
                    self.actors[idx].pts = (self.actors[idx].pts + 18).min(140);
                }
            }
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(a) = self.actors.iter_mut().find(|a| a.id == *id) {
            a.ix = 0.0;
            a.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        for a in &mut self.actors {
            a.x = (a.x + a.ix * 0.38 * dt).clamp(0.06, 0.94);
            a.y = (a.y + a.iy * 0.38 * dt).clamp(0.06, 0.94);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Saboteur revealed! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let broken = self.node_hp.iter().filter(|&&h| h < 45.0).count();
        let sab_won = broken >= 2;
        self.actors
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let is_sab = i == self.saboteur_idx && self.actors.len() > 1;
                let bonus = if (is_sab && sab_won) || (!is_sab && !sab_won) {
                    100
                } else {
                    0
                };
                (a.id.clone(), (a.pts + bonus).min(240))
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = NODES
            .iter()
            .enumerate()
            .map(|(i, &(nx, ny))| {
                let h = self.node_hp[i];
                ArenaRect {
                    x: nx,
                    y: ny,
                    w: 0.16,
                    h: 0.14,
                    rgb: if h >= 50.0 { (0.18, 0.72, 0.42) } else { (0.88, 0.20, 0.22) },
                    border_rgb: Some((1.0, 1.0, 1.0)),
                    label: Some(format!("NODE {:.0}%", h)),
                }
            })
            .collect();
        let entities = self
            .actors
            .iter()
            .map(|a| ArenaEntity {
                x: a.x,
                y: a.y,
                radius: 0.032,
                rgb: a.rgb,
                label: Some(a.name.clone()),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            })
            .collect();
        TvView {
            headline: "SECRET SABOTEUR!".to_string(),
            subtext: "Check your PHONE for your secret role! Crew: keep nodes GREEN! Saboteur: break 2+!"
                .to_string(),
            banner_rgb: (0.44, 0.16, 0.34),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.07, 0.08, 0.12),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 8. PUPPET MASTER (1 Trap-Triggering Master vs Coin Runners)
// ===========================================================================

#[derive(Debug, Clone)]
struct PuppetActor {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    shield: f32,
    pts: i32,
}

pub struct PuppetMaster {
    actors: Vec<PuppetActor>,
    master_idx: usize,
    swap_t: f32,
    swap_interval: f32,
    trap_y: f32,
    trap_active: f32,
    trap_cd: f32,
    coins: Vec<(f32, f32)>,
}

impl PuppetMaster {
    pub fn new() -> Self {
        Self {
            actors: Vec::new(),
            master_idx: 0,
            swap_t: 6.0,
            swap_interval: 6.0,
            trap_y: 0.5,
            trap_active: 0.0,
            trap_cd: 0.0,
            coins: Vec::new(),
        }
    }
    fn rand_coin() -> (f32, f32) {
        let mut rng = rand::rng();
        (rng.random_range(0.12..=0.88), rng.random_range(0.14..=0.86))
    }
}

impl Default for PuppetMaster {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for PuppetMaster {
    fn name(&self) -> &'static str {
        "1vALL: PUPPET MASTER"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.actors.clear();
        self.master_idx = 0;
        self.trap_y = 0.5;
        self.trap_active = 0.0;
        self.trap_cd = 0.0;
        self.coins = (0..5).map(|_| Self::rand_coin()).collect();
        let n = players.len().max(1);
        self.swap_interval = (18.0 / n as f32).clamp(3.5, 6.0);
        self.swap_t = self.swap_interval;
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.actors.push(PuppetActor {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.26,
                y: 0.5 + a.sin() * 0.26,
                ix: 0.0,
                iy: 0.0,
                shield: 0.4,
                pts: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "PUPPET MASTER aims the laser lane & taps TRAP! Runners grab gold coins (+25)!",
            "TRAP / DASH!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(idx) = self.actors.iter().position(|a| a.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            self.actors[idx].ix = ix;
            self.actors[idx].iy = iy;
        }
        if is_action(json) && idx == self.master_idx && self.trap_cd <= 0.0 {
            self.trap_active = 0.45;
            self.trap_cd = 1.1;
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
        self.swap_t -= dt;
        if self.swap_t <= 0.0 {
            self.swap_t = self.swap_interval;
            self.master_idx = (self.master_idx + 1) % self.actors.len();
        }
        self.trap_active = (self.trap_active - dt).max(0.0);
        self.trap_cd = (self.trap_cd - dt).max(0.0);
        let my = self.actors[self.master_idx].iy;
        self.trap_y = (self.trap_y + my * 0.55 * dt).clamp(0.12, 0.88);

        let mut trap_hits = 0;
        for (i, a) in self.actors.iter_mut().enumerate() {
            a.shield = (a.shield - dt).max(0.0);
            if i == self.master_idx {
                continue;
            }
            a.x = (a.x + a.ix * 0.38 * dt).clamp(0.06, 0.94);
            a.y = (a.y + a.iy * 0.38 * dt).clamp(0.06, 0.94);
            if self.trap_active > 0.0 && a.shield <= 0.0 && (a.y - self.trap_y).abs() < 0.08 {
                a.shield = 1.2;
                trap_hits += 1;
            }
            for c in &mut self.coins {
                if (a.x - c.0).powi(2) + (a.y - c.1).powi(2) <= 0.056_f32.powi(2) {
                    a.pts = (a.pts + 25).min(240);
                    *c = Self::rand_coin();
                }
            }
        }
        self.actors[self.master_idx].pts =
            (self.actors[self.master_idx].pts + trap_hits * 45).min(240);
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Show's over! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.actors.iter().map(|a| (a.id.clone(), a.pts)).collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = vec![ArenaRect {
            x: 0.5,
            y: self.trap_y,
            w: 0.96,
            h: if self.trap_active > 0.0 { 0.12 } else { 0.04 },
            rgb: if self.trap_active > 0.0 {
                (0.96, 0.18, 0.18)
            } else {
                (0.55, 0.20, 0.25)
            },
            border_rgb: Some((1.0, 0.85, 0.22)),
            label: Some(if self.trap_active > 0.0 { "ZAP!!" } else { "TRAP AIM" }.into()),
        }];
        let mut entities = Vec::new();
        for &(cx, cy) in &self.coins {
            entities.push(ArenaEntity {
                x: cx,
                y: cy,
                radius: 0.022,
                rgb: (0.98, 0.84, 0.16),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        for (i, a) in self.actors.iter().enumerate() {
            if i == self.master_idx {
                continue;
            }
            entities.push(ArenaEntity {
                x: a.x,
                y: a.y,
                radius: 0.032,
                rgb: if a.shield > 0.0 { (0.58, 0.60, 0.70) } else { a.rgb },
                label: Some(format!("{} ({})", a.name, a.pts)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        let master_name = self
            .actors
            .get(self.master_idx)
            .map(|a| a.name.as_str())
            .unwrap_or("MASTER");
        TvView {
            headline: format!("PUPPET MASTER: {master_name}!"),
            subtext: "Master aims & triggers TRAP! (+45) — Runners grab gold coins (+25)!".to_string(),
            banner_rgb: (0.48, 0.14, 0.30),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.07, 0.06, 0.11),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}
