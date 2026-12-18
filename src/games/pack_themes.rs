//! Themed Adventures Pack — 6 flagship games across 2 new categories (79 games total!):
//!
//! Category: HEIST & CO-OP
//! 1. BankEscape      — Dodge patrolling security drones, steal vault gold & haul to getaway van
//! 2. BossRaid        — True Co-op! Team up to destroy a laser Dreadnought (+100 team win bonus!)
//! 3. MeteorShield    — True Co-op! Defend the central Citadel Core from asteroid waves
//!
//! Category: PIRATES & BUILDING
//! 4. PirateBroadsides — Naval ship drift + perpendicular left/right cannon broadsides
//! 5. RaftRapids       — Whitewater river current, jagged boulders & floating treasure barrels
//! 6. TowerStack       — Live side-by-side physics tower stacking with swinging cranes!

use rand::RngExt;

use crate::games::{ArenaEntity, ArenaRect, ArenaVisualCue, BotHint, Microgame, TvArena, TvView};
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
// 1. BANK ESCAPE (Heist & Co-op — Vault Gold Haul vs Security Drones)
// ===========================================================================

#[derive(Debug, Clone)]
struct Robber {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    carrying: bool,
    dash: f32,
    dash_cd: f32,
    stun: f32,
    pts: i32,
}

#[derive(Debug, Clone)]
struct Drone {
    cx: f32,
    cy: f32,
    r: f32,
    angle: f32,
    speed: f32,
}

pub struct BankEscape {
    robbers: Vec<Robber>,
    drones: Vec<Drone>,
}

impl BankEscape {
    pub fn new() -> Self {
        Self {
            robbers: Vec::new(),
            drones: Vec::new(),
        }
    }
}

impl Default for BankEscape {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for BankEscape {
    fn arena_visual_cue(&self) -> ArenaVisualCue {
        let source = self
            .drones
            .first()
            .map(|d| (d.cx + d.angle.cos() * d.r, d.cy + d.angle.sin() * d.r))
            .unwrap_or((0.5, 0.5));
        ArenaVisualCue::SecurityScan {
            source,
            activity: if self.drones.is_empty() { 0.0 } else { 1.0 },
        }
    }

    fn name(&self) -> &'static str {
        "BANK ESCAPE"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        20.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.robbers.clear();
        self.drones = vec![
            Drone { cx: 0.50, cy: 0.50, r: 0.22, angle: 0.0, speed: 1.75 },
            Drone { cx: 0.50, cy: 0.50, r: 0.22, angle: std::f32::consts::PI, speed: 1.75 },
            Drone { cx: 0.50, cy: 0.50, r: 0.34, angle: 1.2, speed: -1.35 },
        ];
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let y = 0.22 + (i as f32 / n as f32) * 0.56;
            self.robbers.push(Robber {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.12,
                y,
                ix: 0.0,
                iy: 0.0,
                carrying: false,
                dash: 0.0,
                dash_cd: 0.0,
                stun: 0.0,
                pts: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Grab GOLD from the center vault & haul it to the green VAN (+45)!",
            "DASH!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(r) = self.robbers.iter_mut().find(|r| r.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            r.ix = ix;
            r.iy = iy;
        }
        if is_action(json) && r.dash_cd <= 0.0 && r.stun <= 0.0 {
            r.dash = 0.28;
            r.dash_cd = 1.1;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(r) = self.robbers.iter_mut().find(|r| r.id == *id) {
            r.ix = 0.0;
            r.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        for d in &mut self.drones {
            d.angle += d.speed * dt;
        }
        for r in &mut self.robbers {
            r.dash = (r.dash - dt).max(0.0);
            r.dash_cd = (r.dash_cd - dt).max(0.0);
            r.stun = (r.stun - dt).max(0.0);
            if r.stun > 0.0 {
                continue;
            }
            let base = if r.carrying { 0.28 } else { 0.36 };
            let spd = if r.dash > 0.0 { 0.54 } else { base };
            r.x = (r.x + r.ix * spd * dt).clamp(0.05, 0.95);
            r.y = (r.y + r.iy * spd * dt).clamp(0.06, 0.94);

            // Pick up gold from center vault
            if !r.carrying && (r.x - 0.5).powi(2) + (r.y - 0.5).powi(2) <= 0.11_f32.powi(2) {
                r.carrying = true;
            }
            // Drop off at left getaway van
            if r.carrying && r.x <= 0.14 {
                r.carrying = false;
                r.pts = (r.pts + 45).min(250);
            }
            // Security drone capture drops gold & stuns briefly
            if r.dash <= 0.0
                && self.drones.iter().any(|d| {
                    let dx = d.cx + d.angle.cos() * d.r;
                    let dy = d.cy + d.angle.sin() * d.r;
                    (r.x - dx).powi(2) + (r.y - dy).powi(2) <= 0.065_f32.powi(2)
                })
            {
                r.carrying = false;
                r.stun = 1.1;
                r.x = 0.12;
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Getaway complete! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.robbers.iter().map(|r| (r.id.clone(), r.pts)).collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = vec![
            ArenaRect {
                x: 0.08,
                y: 0.50,
                w: 0.12,
                h: 0.80,
                rgb: (0.16, 0.62, 0.34),
                border_rgb: Some((0.40, 0.95, 0.60)),
                label: Some("VAN".into()),
            },
            ArenaRect {
                x: 0.50,
                y: 0.50,
                w: 0.16,
                h: 0.16,
                rgb: (0.88, 0.72, 0.14),
                border_rgb: Some((1.0, 1.0, 1.0)),
                label: Some("VAULT".into()),
            },
        ];
        let mut entities = Vec::new();
        for d in &self.drones {
            entities.push(ArenaEntity {
                x: d.cx + d.angle.cos() * d.r,
                y: d.cy + d.angle.sin() * d.r,
                radius: 0.036,
                rgb: (0.95, 0.20, 0.22),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 0.85, 0.20)),
            });
        }
        for r in &self.robbers {
            entities.push(ArenaEntity {
                x: r.x,
                y: r.y,
                radius: 0.032,
                rgb: if r.stun > 0.0 { (0.55, 0.55, 0.65) } else { r.rgb },
                label: Some(if r.carrying {
                    format!("{} [GOLD]", r.name)
                } else {
                    format!("{} ({})", r.name, r.pts)
                }),
                is_circle: true,
                border_rgb: Some(if r.carrying { (1.0, 0.88, 0.18) } else { (1.0, 1.0, 1.0) }),
            });
        }
        TvView {
            headline: "BANK ESCAPE!".to_string(),
            subtext: "Steal GOLD from the center VAULT & deliver to the green VAN (+45)!".to_string(),
            banner_rgb: (0.20, 0.38, 0.24),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.08, 0.09, 0.14),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 2. BOSS RAID (True Co-op! Defeat the Central Dreadnought Together!)
// ===========================================================================

#[derive(Debug, Clone)]
struct Raider {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    cd: f32,
    stun: f32,
    dmg: i32,
}

#[derive(Debug, Clone)]
struct Bolt {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    from_boss: bool,
    owner: Option<PlayerId>,
}

pub struct BossRaid {
    raiders: Vec<Raider>,
    bolts: Vec<Bolt>,
    boss_hp: i32,
    boss_max_hp: i32,
    boss_angle: f32,
    boss_fire_t: f32,
    linger: Option<f32>,
}

impl BossRaid {
    pub fn new() -> Self {
        Self {
            raiders: Vec::new(),
            bolts: Vec::new(),
            boss_hp: 100,
            boss_max_hp: 100,
            boss_angle: 0.0,
            boss_fire_t: 0.8,
            linger: None,
        }
    }
}

impl Default for BossRaid {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for BossRaid {
    fn arena_visual_cue(&self) -> ArenaVisualCue {
        ArenaVisualCue::BossEnergy {
            center: (0.5, 0.5),
            health_ratio: if self.boss_max_hp > 0 {
                self.boss_hp as f32 / self.boss_max_hp as f32
            } else {
                0.0
            },
        }
    }

    fn name(&self) -> &'static str {
        "CO-OP: BOSS RAID"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        20.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.raiders.clear();
        self.bolts.clear();
        self.linger = None;
        let n = players.len().max(1);
        // Scale Boss HP cleanly by player count so 1 to 12 players get a fair co-op fight!
        self.boss_max_hp = (n as i32) * 14;
        self.boss_hp = self.boss_max_hp;
        self.boss_angle = 0.0;
        self.boss_fire_t = 0.8;
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.raiders.push(Raider {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.36,
                y: 0.5 + a.sin() * 0.36,
                ix: 0.0,
                iy: 0.0,
                cd: 0.0,
                stun: 0.0,
                dmg: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "CO-OP! Tap FIRE! to blast the central BOSS! Defeat it together for +100 ALL!",
            "FIRE!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(r) = self.raiders.iter_mut().find(|r| r.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            r.ix = ix;
            r.iy = iy;
        }
        if is_action(json) && r.cd <= 0.0 && r.stun <= 0.0 && self.boss_hp > 0 {
            r.cd = 0.42;
            // Auto-aim toward the central boss!
            let dx = 0.5 - r.x;
            let dy = 0.5 - r.y;
            let len = (dx * dx + dy * dy).sqrt().max(0.01);
            self.bolts.push(Bolt {
                x: r.x,
                y: r.y,
                vx: (dx / len) * 0.82,
                vy: (dy / len) * 0.82,
                from_boss: false,
                owner: Some(r.id.clone()),
            });
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(r) = self.raiders.iter_mut().find(|r| r.id == *id) {
            r.ix = 0.0;
            r.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        self.boss_angle += dt * 1.1;
        self.boss_fire_t -= dt;
        if self.boss_fire_t <= 0.0 && self.boss_hp > 0 {
            self.boss_fire_t = 0.72;
            for k in 0..4 {
                let a = self.boss_angle + (k as f32) * std::f32::consts::FRAC_PI_2;
                self.bolts.push(Bolt {
                    x: 0.5 + a.cos() * 0.08,
                    y: 0.5 + a.sin() * 0.08,
                    vx: a.cos() * 0.40,
                    vy: a.sin() * 0.40,
                    from_boss: true,
                    owner: None,
                });
            }
        }
        for r in &mut self.raiders {
            r.cd = (r.cd - dt).max(0.0);
            r.stun = (r.stun - dt).max(0.0);
            let spd = if r.stun > 0.0 { 0.14 } else { 0.36 };
            r.x = (r.x + r.ix * spd * dt).clamp(0.06, 0.94);
            r.y = (r.y + r.iy * spd * dt).clamp(0.06, 0.94);
        }
        let mut dmg_credits: Vec<PlayerId> = Vec::new();
        for b in &mut self.bolts {
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            if !b.from_boss && self.boss_hp > 0 {
                if (b.x - 0.5).powi(2) + (b.y - 0.5).powi(2) <= 0.095_f32.powi(2) {
                    self.boss_hp = (self.boss_hp - 1).max(0);
                    if let Some(owner) = b.owner.clone() {
                        dmg_credits.push(owner);
                    }
                    b.x = -2.0;
                }
            } else if b.from_boss {
                for r in &mut self.raiders {
                    if r.stun <= 0.0
                        && (r.x - b.x).powi(2) + (r.y - b.y).powi(2) <= 0.048_f32.powi(2)
                    {
                        r.stun = 1.1;
                        b.x = -2.0;
                        break;
                    }
                }
            }
        }
        self.bolts
            .retain(|b| (-0.05..=1.05).contains(&b.x) && (-0.05..=1.05).contains(&b.y));
        for owner in dmg_credits {
            if let Some(r) = self.raiders.iter_mut().find(|r| r.id == owner) {
                r.dmg += 1;
            }
        }
        if self.boss_hp <= 0 {
            self.linger = Some(1.3);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        let msg = if self.boss_hp <= 0 {
            "BOSS DEFEATED! +100 CO-OP VICTORY!"
        } else {
            "Boss escaped! Check the TV."
        };
        outbox.broadcast(ServerMsg::wait(msg));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let coop_bonus = if self.boss_hp <= 0 { 100 } else { 0 };
        self.raiders
            .iter()
            .map(|r| (r.id.clone(), (coop_bonus + r.dmg * 8).min(240)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        if self.boss_hp > 0 {
            entities.push(ArenaEntity {
                x: 0.5,
                y: 0.5,
                radius: 0.095,
                rgb: (0.85, 0.16, 0.24),
                label: Some(format!("BOSS {}/{}", self.boss_hp, self.boss_max_hp)),
                is_circle: true,
                border_rgb: Some((1.0, 0.82, 0.20)),
            });
        }
        for b in &self.bolts {
            entities.push(ArenaEntity {
                x: b.x,
                y: b.y,
                radius: if b.from_boss { 0.020 } else { 0.015 },
                rgb: if b.from_boss { (1.0, 0.28, 0.18) } else { (0.25, 0.95, 1.0) },
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        for r in &self.raiders {
            entities.push(ArenaEntity {
                x: r.x,
                y: r.y,
                radius: 0.032,
                rgb: if r.stun > 0.0 { (0.55, 0.55, 0.65) } else { r.rgb },
                label: Some(format!("{} ({})", r.name, r.dmg)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: if self.boss_hp <= 0 {
                "CO-OP VICTORY! BOSS DESTROYED!".to_string()
            } else {
                format!("CO-OP BOSS RAID!  HP: {}/{}", self.boss_hp, self.boss_max_hp)
            },
            subtext: "Work together! Defeat the boss for +100 ALL + individual damage bonus!"
                .to_string(),
            banner_rgb: if self.boss_hp <= 0 { (0.16, 0.62, 0.34) } else { (0.52, 0.14, 0.22) },
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.07, 0.05, 0.11),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 3. METEOR SHIELD (True Co-op! Protect the Central Citadel Core!)
// ===========================================================================

#[derive(Debug, Clone)]
struct Defender {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    pulse: f32,
    pulse_cd: f32,
    blocks: u32,
}

#[derive(Debug, Clone)]
struct Rock {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
}

pub struct MeteorShield {
    defenders: Vec<Defender>,
    rocks: Vec<Rock>,
    core_hp: i32,
    spawn_t: f32,
    linger: Option<f32>,
}

impl MeteorShield {
    pub fn new() -> Self {
        Self {
            defenders: Vec::new(),
            rocks: Vec::new(),
            core_hp: 5,
            spawn_t: 0.7,
            linger: None,
        }
    }
}

impl Default for MeteorShield {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for MeteorShield {
    fn name(&self) -> &'static str {
        "CO-OP: METEOR SHIELD"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.defenders.clear();
        self.rocks.clear();
        self.core_hp = 8;
        self.spawn_t = 0.85;
        self.linger = None;
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.defenders.push(Defender {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.22,
                y: 0.5 + a.sin() * 0.22,
                ix: 0.0,
                iy: 0.0,
                pulse: 0.0,
                pulse_cd: 0.0,
                blocks: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "CO-OP! Intercept red meteors before they hit the GOLD CORE! Tap SHIELD!",
            "SHIELD!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(d) = self.defenders.iter_mut().find(|d| d.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            d.ix = ix;
            d.iy = iy;
        }
        if is_action(json) && d.pulse_cd <= 0.0 {
            d.pulse = 0.30;
            d.pulse_cd = 0.80;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(d) = self.defenders.iter_mut().find(|d| d.id == *id) {
            d.ix = 0.0;
            d.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        self.spawn_t -= dt;
        if self.spawn_t <= 0.0 {
            self.spawn_t = 0.88;
            let a = rand::rng().random_range(0.0..std::f32::consts::TAU);
            let x = 0.5 + a.cos() * 0.52;
            let y = 0.5 + a.sin() * 0.52;
            self.rocks.push(Rock {
                x,
                y,
                vx: -a.cos() * 0.21,
                vy: -a.sin() * 0.21,
            });
        }
        for d in &mut self.defenders {
            d.pulse = (d.pulse - dt).max(0.0);
            d.pulse_cd = (d.pulse_cd - dt).max(0.0);
            d.x = (d.x + d.ix * 0.40 * dt).clamp(0.06, 0.94);
            d.y = (d.y + d.iy * 0.40 * dt).clamp(0.06, 0.94);
        }
        for rock in &mut self.rocks {
            rock.x += rock.vx * dt;
            rock.y += rock.vy * dt;
            // Check player interception
            let mut blocked = false;
            for d in &mut self.defenders {
                let reach = if d.pulse > 0.0 { 0.11 } else { 0.062 };
                if (d.x - rock.x).powi(2) + (d.y - rock.y).powi(2) <= reach * reach {
                    d.blocks += 1;
                    blocked = true;
                    break;
                }
            }
            if blocked {
                rock.x = -2.0;
                continue;
            }
            if (rock.x - 0.5).powi(2) + (rock.y - 0.5).powi(2) <= 0.085_f32.powi(2) {
                self.core_hp = (self.core_hp - 1).max(0);
                rock.x = -2.0;
            }
        }
        self.rocks.retain(|r| r.x > -1.0);
        if self.core_hp <= 0 {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        let msg = if self.core_hp > 0 {
            "CORE SAVED! +100 CO-OP VICTORY!"
        } else {
            "Core shattered! Check the TV."
        };
        outbox.broadcast(ServerMsg::wait(msg));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let coop_bonus = if self.core_hp > 0 { 100 } else { 0 };
        self.defenders
            .iter()
            .map(|d| (d.id.clone(), (coop_bonus + (d.blocks as i32) * 20).min(240)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = vec![ArenaEntity {
            x: 0.5,
            y: 0.5,
            radius: 0.075,
            rgb: if self.core_hp > 0 { (0.96, 0.80, 0.16) } else { (0.35, 0.35, 0.40) },
            label: Some(format!("CORE HP: {}", self.core_hp)),
            is_circle: true,
            border_rgb: Some((1.0, 1.0, 1.0)),
        }];
        for r in &self.rocks {
            entities.push(ArenaEntity {
                x: r.x,
                y: r.y,
                radius: 0.028,
                rgb: (0.95, 0.24, 0.18),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 0.72, 0.20)),
            });
        }
        for d in &self.defenders {
            entities.push(ArenaEntity {
                x: d.x,
                y: d.y,
                radius: if d.pulse > 0.0 { 0.058 } else { 0.032 },
                rgb: d.rgb,
                label: Some(format!("{} ({})", d.name, d.blocks)),
                is_circle: true,
                border_rgb: Some(if d.pulse > 0.0 { (0.30, 0.95, 1.0) } else { (1.0, 1.0, 1.0) }),
            });
        }
        TvView {
            headline: format!("CO-OP METEOR SHIELD!  CORE HP: {}", self.core_hp),
            subtext: "Block incoming meteors together! Keep Core alive for +100 ALL!".to_string(),
            banner_rgb: (0.14, 0.32, 0.54),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.05, 0.07, 0.14),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 4. PIRATE BROADSIDES (Naval Drift + Left/Right Perpendicular Cannons)
// ===========================================================================

#[derive(Debug, Clone)]
struct Ship {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    ix: f32,
    iy: f32,
    heading: f32,
    cd: f32,
    shield: f32,
    hits: u32,
}

#[derive(Debug, Clone)]
struct Cannonball {
    owner: PlayerId,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
}

pub struct PirateBroadsides {
    ships: Vec<Ship>,
    balls: Vec<Cannonball>,
}

impl PirateBroadsides {
    pub fn new() -> Self {
        Self {
            ships: Vec::new(),
            balls: Vec::new(),
        }
    }
}

impl Default for PirateBroadsides {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for PirateBroadsides {
    fn name(&self) -> &'static str {
        "PIRATE BROADSIDES"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.ships.clear();
        self.balls.clear();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.ships.push(Ship {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.30,
                y: 0.5 + a.sin() * 0.30,
                vx: 0.0,
                vy: 0.0,
                ix: 0.0,
                iy: 0.0,
                heading: a + std::f32::consts::FRAC_PI_2,
                cd: 0.0,
                shield: 0.5,
                hits: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Sail alongside rivals & tap FIRE! for LEFT + RIGHT broadside cannons (+50)!",
            "FIRE!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(s) = self.ships.iter_mut().find(|s| s.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            s.ix = ix;
            s.iy = iy;
            if ix * ix + iy * iy > 0.04 {
                s.heading = iy.atan2(ix);
            }
        }
        if is_action(json) && s.cd <= 0.0 {
            s.cd = 0.72;
            // Fire perpendicular port & starboard broadsides!
            for side in [-1.0_f32, 1.0_f32] {
                let a = s.heading + side * std::f32::consts::FRAC_PI_2;
                self.balls.push(Cannonball {
                    owner: s.id.clone(),
                    x: s.x + a.cos() * 0.04,
                    y: s.y + a.sin() * 0.04,
                    vx: a.cos() * 0.68,
                    vy: a.sin() * 0.68,
                    life: 1.5,
                });
            }
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(s) = self.ships.iter_mut().find(|s| s.id == *id) {
            s.ix = 0.0;
            s.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        let water_drag = (-2.6 * dt).exp();
        for s in &mut self.ships {
            s.cd = (s.cd - dt).max(0.0);
            s.shield = (s.shield - dt).max(0.0);
            s.vx = s.vx * water_drag + s.ix * 0.92 * dt;
            s.vy = s.vy * water_drag + s.iy * 0.92 * dt;
            s.x = (s.x + s.vx * dt).clamp(0.06, 0.94);
            s.y = (s.y + s.vy * dt).clamp(0.06, 0.94);
        }
        let mut credits = Vec::new();
        for b in &mut self.balls {
            b.life -= dt;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            for s in &mut self.ships {
                if s.id == b.owner || s.shield > 0.0 {
                    continue;
                }
                if (s.x - b.x).powi(2) + (s.y - b.y).powi(2) <= 0.056_f32.powi(2) {
                    s.shield = 1.0;
                    credits.push(b.owner.clone());
                    b.life = 0.0;
                    break;
                }
            }
        }
        self.balls
            .retain(|b| b.life > 0.0 && (-0.05..=1.05).contains(&b.x) && (-0.05..=1.05).contains(&b.y));
        for owner in credits {
            if let Some(s) = self.ships.iter_mut().find(|s| s.id == owner) {
                s.hits += 1;
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Ahoy! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.ships
            .iter()
            .map(|s| (s.id.clone(), ((s.hits as i32) * 50).min(250)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        for b in &self.balls {
            entities.push(ArenaEntity {
                x: b.x,
                y: b.y,
                radius: 0.017,
                rgb: (0.14, 0.14, 0.18),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 0.72, 0.20)),
            });
        }
        for s in &self.ships {
            entities.push(ArenaEntity {
                x: s.x,
                y: s.y,
                radius: 0.036,
                rgb: if s.shield > 0.0 { (0.65, 0.68, 0.78) } else { s.rgb },
                label: Some(format!("{} ({})", s.name, s.hits)),
                is_circle: true,
                border_rgb: Some((0.92, 0.76, 0.42)),
            });
            // Bow indicator
            entities.push(ArenaEntity {
                x: s.x + s.heading.cos() * 0.044,
                y: s.y + s.heading.sin() * 0.044,
                radius: 0.011,
                rgb: (1.0, 1.0, 1.0),
                label: None,
                is_circle: true,
                border_rgb: None,
            });
        }
        TvView {
            headline: "PIRATE BROADSIDES!".to_string(),
            subtext: "Line up parallel to rivals & FIRE! perpendicular cannon volleys (+50)!"
                .to_string(),
            banner_rgb: (0.10, 0.34, 0.56),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.05, 0.18, 0.32),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 5. RAFT RAPIDS (Whitewater River Current, Rocks & Treasure Barrels)
// ===========================================================================

#[derive(Debug, Clone)]
struct Rafter {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    paddle: f32,
    paddle_cd: f32,
    alive: bool,
    survived: f32,
    barrels: u32,
}

#[derive(Debug, Clone)]
struct RiverItem {
    x: f32,
    y: f32,
    is_barrel: bool,
}

pub struct RaftRapids {
    rafters: Vec<Rafter>,
    items: Vec<RiverItem>,
    spawn_t: f32,
    elapsed: f32,
    linger: Option<f32>,
    initial: usize,
}

impl RaftRapids {
    pub fn new() -> Self {
        Self {
            rafters: Vec::new(),
            items: Vec::new(),
            spawn_t: 0.5,
            elapsed: 0.0,
            linger: None,
            initial: 0,
        }
    }
}

impl Default for RaftRapids {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for RaftRapids {
    fn name(&self) -> &'static str {
        "RAFT RAPIDS"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.rafters.clear();
        self.items.clear();
        self.spawn_t = 0.5;
        self.elapsed = 0.0;
        self.linger = None;
        self.initial = players.len();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let x = 0.20 + (i as f32 / n as f32) * 0.60;
            self.rafters.push(Rafter {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x,
                y: 0.72,
                ix: 0.0,
                iy: 0.0,
                paddle: 0.0,
                paddle_cd: 0.0,
                alive: true,
                survived: 0.0,
                barrels: 0,
            });
        }
        outbox.broadcast(ServerMsg::pad(
            "Dodge river rocks & grab gold barrels (+25)! Tap PADDLE! to surge!",
            "PADDLE!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(r) = self.rafters.iter_mut().find(|r| r.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            r.ix = ix;
            r.iy = iy;
        }
        if is_action(json) && r.paddle_cd <= 0.0 && r.alive {
            r.paddle = 0.28;
            r.paddle_cd = 1.0;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(r) = self.rafters.iter_mut().find(|r| r.id == *id) {
            r.ix = 0.0;
            r.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        self.elapsed += dt;
        let flow = 0.34 + (self.elapsed / 18.0) * 0.26;
        self.spawn_t -= dt;
        if self.spawn_t <= 0.0 {
            self.spawn_t = (0.58 - (self.elapsed / 18.0) * 0.24).clamp(0.30, 0.58);
            let mut rng = rand::rng();
            self.items.push(RiverItem {
                x: rng.random_range(0.10..=0.90),
                y: 0.02,
                is_barrel: rng.random_bool(0.34),
            });
        }
        for it in &mut self.items {
            it.y += flow * dt;
        }
        self.items.retain(|it| it.y <= 1.06);

        for r in &mut self.rafters {
            if !r.alive {
                continue;
            }
            r.survived += dt;
            r.paddle = (r.paddle - dt).max(0.0);
            r.paddle_cd = (r.paddle_cd - dt).max(0.0);
            let spd = if r.paddle > 0.0 { 0.56 } else { 0.36 };
            r.x = (r.x + r.ix * spd * dt).clamp(0.06, 0.94);
            r.y = (r.y + (r.iy * spd + flow * 0.18) * dt).clamp(0.18, 0.92);

            for it in &mut self.items {
                if (r.x - it.x).powi(2) + (r.y - it.y).powi(2) <= 0.064_f32.powi(2) {
                    if it.is_barrel {
                        r.barrels += 1;
                        it.y = 2.0;
                    } else {
                        r.alive = false;
                        outbox.send_to(r.id.clone(), ServerMsg::wait("CAPSIZED ON ROCK!\nWatch TV!"));
                        break;
                    }
                }
            }
        }
        if self.initial > 0 && self.rafters.iter().filter(|r| r.alive).count() == 0 {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Calm waters ahead! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.rafters
            .iter()
            .map(|r| {
                let pts = (r.survived * 4.0).round() as i32
                    + (r.barrels as i32) * 25
                    + if r.alive { 80 } else { 0 };
                (r.id.clone(), pts.min(250))
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        for it in &self.items {
            entities.push(ArenaEntity {
                x: it.x,
                y: it.y,
                radius: if it.is_barrel { 0.025 } else { 0.038 },
                rgb: if it.is_barrel { (0.96, 0.80, 0.16) } else { (0.44, 0.38, 0.36) },
                label: None,
                is_circle: true,
                border_rgb: Some(if it.is_barrel { (1.0, 1.0, 1.0) } else { (0.85, 0.25, 0.20) }),
            });
        }
        for r in self.rafters.iter().filter(|r| r.alive) {
            entities.push(ArenaEntity {
                x: r.x,
                y: r.y,
                radius: 0.032,
                rgb: r.rgb,
                label: Some(format!("{} ({})", r.name, r.barrels)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "RAFT RAPIDS!".to_string(),
            subtext: "Dodge river rocks & collect floating gold barrels (+25)!".to_string(),
            banner_rgb: (0.08, 0.42, 0.56),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.04, 0.22, 0.36),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 6. TOWER STACK (Side-by-Side Swinging Crane Physics Tower Builder!)
// ===========================================================================

#[derive(Debug, Clone)]
struct Builder {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    col_x: f32,
    base_center: f32, // relative offset from col_x
    top_width: f32,
    floors: u32,
    crane_phase: f32,
    crane_speed: f32,
    crane_offset: f32,
    toppled_t: f32,
    best_floors: u32,
}

pub struct TowerStack {
    builders: Vec<Builder>,
}

impl TowerStack {
    pub fn new() -> Self {
        Self {
            builders: Vec::new(),
        }
    }
}

impl Default for TowerStack {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for TowerStack {
    fn name(&self) -> &'static str {
        "TOWER STACK"
    }
    fn phone_mode(&self) -> &'static str {
        "hold"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.builders.clear();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let col_x = ((i as f32) + 0.5) / (n as f32);
            self.builders.push(Builder {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                col_x,
                base_center: 0.0,
                top_width: (0.72 / (n as f32)).clamp(0.09, 0.20),
                floors: 1,
                crane_phase: (i as f32) * 0.8,
                crane_speed: 2.3,
                crane_offset: 0.0,
                toppled_t: 0.0,
                best_floors: 1,
            });
        }
        outbox.broadcast(ServerMsg::hold(
            "Tap DROP! when your swinging crane block lines up with your tower!",
            "DROP!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if json.get("down").and_then(|v| v.as_bool()) != Some(true) {
            return;
        }
        let Some(b) = self.builders.iter_mut().find(|b| b.id == *id) else {
            return;
        };
        if b.toppled_t > 0.0 {
            return;
        }
        let err = (b.crane_offset - b.base_center).abs();
        let half_w = b.top_width * 0.5;
        if err >= b.top_width * 0.92 {
            // Missed completely — tower topples and resets!
            b.toppled_t = 0.75;
            b.floors = 1;
            b.base_center = 0.0;
            b.crane_speed = 2.3;
        } else {
            // Trim overhang (perfect drops within 15% keep full width!)
            let trim = if err <= half_w * 0.25 { 0.0 } else { err * 0.65 };
            b.top_width = (b.top_width - trim).max(0.032);
            b.base_center = (b.base_center + b.crane_offset) * 0.5;
            b.floors += 1;
            b.best_floors = b.best_floors.max(b.floors);
            b.crane_speed = (b.crane_speed + 0.22).min(5.2);
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        let n = self.builders.len().max(1) as f32;
        let swing_amp = (0.38 / n).clamp(0.055, 0.14);
        for b in &mut self.builders {
            b.toppled_t = (b.toppled_t - dt).max(0.0);
            b.crane_phase += dt * b.crane_speed;
            b.crane_offset = b.crane_phase.sin() * swing_amp;
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Towers measured! Check the TV."));
    }
    fn bot_hint(&self) -> BotHint {
        // Signal true when the first builder's crane is aligned with its tower center.
        let aligned = self
            .builders
            .first()
            .is_some_and(|b| (b.crane_offset - b.base_center).abs() < b.top_width * 0.22);
        BotHint::Hold {
            should_hold: aligned,
            target_secs: None,
        }
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let max_h = self.builders.iter().map(|b| b.best_floors).max().unwrap_or(0);
        self.builders
            .iter()
            .map(|b| {
                let mut pts = ((b.best_floors.saturating_sub(1)) as i32) * 22;
                if max_h > 1 && b.best_floors == max_h {
                    pts += 40;
                }
                (b.id.clone(), pts.min(240))
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut rects = Vec::new();
        for b in &self.builders {
            let visible_floors = b.floors.min(10);
            let floor_h = 0.062;
            for f in 0..visible_floors {
                let y = 0.90 - (f as f32) * (floor_h + 0.006);
                rects.push(ArenaRect {
                    x: (b.col_x + b.base_center).clamp(0.04, 0.96),
                    y,
                    w: b.top_width,
                    h: floor_h,
                    rgb: if b.toppled_t > 0.0 {
                        (0.92, 0.22, 0.20)
                    } else {
                        b.rgb
                    },
                    border_rgb: Some((1.0, 1.0, 1.0)),
                    label: if f + 1 == visible_floors {
                        Some(format!("{} ({}F)", b.name, b.floors))
                    } else {
                        None
                    },
                });
            }
            // Swinging crane block above tower
            let crane_y = (0.90 - (visible_floors as f32) * (floor_h + 0.006) - 0.08).max(0.10);
            rects.push(ArenaRect {
                x: (b.col_x + b.crane_offset).clamp(0.04, 0.96),
                y: crane_y,
                w: b.top_width,
                h: floor_h,
                rgb: (0.98, 0.85, 0.20),
                border_rgb: Some((1.0, 1.0, 1.0)),
                label: None,
            });
        }
        TvView {
            headline: "TOWER STACK!".to_string(),
            subtext: "Tap DROP! when the gold block aligns with your tower — tallest wins (+40)!"
                .to_string(),
            banner_rgb: (0.28, 0.34, 0.56),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.07, 0.09, 0.16),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities: Vec::new(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tower_stack_increases_height_on_aligned_drop() {
        let mut g = TowerStack::new();
        let mut out = Outbox::default();
        let ps = vec![PlayerSnapshot {
            id: "p1".into(),
            name: "A".into(),
            color_rgb: (1.0, 0.0, 0.0),
            color_hex: "#f00",
            connected: true,
        }];
        g.on_enter(&ps, &mut out);
        g.builders[0].crane_offset = 0.0;
        g.on_input(&"p1".into(), &json!({"down": true}), &mut out);
        assert_eq!(g.builders[0].floors, 2);
        assert!(g.scores()[0].1 > 0);
    }

    #[test]
    fn boss_raid_awards_coop_bonus_when_boss_defeated() {
        let mut g = BossRaid::new();
        let mut out = Outbox::default();
        let ps = vec![PlayerSnapshot {
            id: "p1".into(),
            name: "A".into(),
            color_rgb: (1.0, 0.0, 0.0),
            color_hex: "#f00",
            connected: true,
        }];
        g.on_enter(&ps, &mut out);
        g.boss_hp = 0;
        let sc = g.scores();
        assert_eq!(sc[0].1, 100);
    }
}
