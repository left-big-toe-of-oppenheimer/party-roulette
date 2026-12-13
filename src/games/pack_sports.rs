//! Sports & Territory Pack: 6 competitive 2D arena scoring microgames.
//! 13. HotZones       — 3 simultaneous scoring zones (+10, +20, +40/sec)
//! 14. AirHockey      — Hyper-fast puck with top & bottom goals (+75/goal)
//! 15. GemDelivery    — Carry the heavy center diamond to the drop pad; bumps drop it
//! 16. CheckpointRace — Race to touch glowing numbered checkpoints first (+50)
//! 17. BountyHunter   — Tag the glowing GOLD BOUNTY player to steal it (+65)
//! 18. BalloonPop     — Pop cyan (+20) & gold (+50) balloons; dodge red bomb balloons (-20)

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
struct Racer {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    dash: f32,
    dash_cd: f32,
    pts: f32,
}

fn spawn_racers(players: &[PlayerSnapshot], r: f32) -> Vec<Racer> {
    let n = players.len().max(1);
    players
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            let rad = if n == 1 { 0.0 } else { r };
            Racer {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * rad,
                y: 0.5 + a.sin() * rad,
                ix: 0.0,
                iy: 0.0,
                dash: 0.0,
                dash_cd: 0.0,
                pts: 0.0,
            }
        })
        .collect()
}

fn input_racer(list: &mut [Racer], id: &PlayerId, json: &serde_json::Value) {
    let Some(r) = list.iter_mut().find(|r| r.id == *id) else {
        return;
    };
    if let Some((ix, iy)) = parse_stick(json) {
        r.ix = ix;
        r.iy = iy;
    }
    if is_dash(json) && r.dash_cd <= 0.0 {
        r.dash = 0.28;
        r.dash_cd = 1.1;
    }
}

fn leave_racer(list: &mut [Racer], id: &PlayerId) {
    if let Some(r) = list.iter_mut().find(|r| r.id == *id) {
        r.ix = 0.0;
        r.iy = 0.0;
    }
}

fn step_racers(list: &mut [Racer], dt: f32, base_spd: f32) {
    for r in list {
        r.dash = (r.dash - dt).max(0.0);
        r.dash_cd = (r.dash_cd - dt).max(0.0);
        let spd = if r.dash > 0.0 { base_spd * 1.65 } else { base_spd };
        r.x = (r.x + r.ix * spd * dt).clamp(0.05, 0.95);
        r.y = (r.y + r.iy * spd * dt).clamp(0.05, 0.95);
    }
}

// ===========================================================================
// 13. HOT ZONES (+10, +20, +40 Simultaneous Scoring Zones)
// ===========================================================================

#[derive(Debug, Clone)]
struct Zone {
    x: f32,
    y: f32,
    rate: f32,
    rgb: (f32, f32, f32),
    label: &'static str,
}

pub struct HotZones {
    players: Vec<Racer>,
    zones: Vec<Zone>,
    shuffle_t: f32,
}

impl HotZones {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            zones: Vec::new(),
            shuffle_t: 4.5,
        }
    }
    fn roll_zones(&mut self) {
        let mut rng = rand::rng();
        let specs: [(f32, (f32, f32, f32), &str); 3] = [
            (4.0, (0.20, 0.45, 0.72), "+4"),
            (7.0, (0.18, 0.56, 0.34), "+7"),
            (11.0, (0.76, 0.58, 0.10), "+11"),
        ];
        self.zones = specs
            .iter()
            .map(|&(rate, rgb, label)| Zone {
                x: rng.random_range(0.18..=0.82),
                y: rng.random_range(0.18..=0.82),
                rate,
                rgb,
                label,
            })
            .collect();
        self.shuffle_t = 4.5;
    }
}

impl Default for HotZones {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for HotZones {
    fn name(&self) -> &'static str {
        "HOT ZONES"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = spawn_racers(players, 0.26);
        self.roll_zones();
        outbox.broadcast(ServerMsg::pad(
            "Stand in the +40 GOLD zone for maximum points!",
            "DASH!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        input_racer(&mut self.players, id, json);
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        leave_racer(&mut self.players, id);
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        self.shuffle_t -= dt;
        if self.shuffle_t <= 0.0 {
            self.roll_zones();
        }
        step_racers(&mut self.players, dt, 0.36);
        for p in &mut self.players {
            for z in &self.zones {
                if (p.x - z.x).abs() <= 0.10 && (p.y - z.y).abs() <= 0.10 {
                    p.pts += z.rate * dt;
                }
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Zones closed! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players
            .iter()
            .map(|p| (p.id.clone(), (p.pts.round() as i32).min(240)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = self
            .zones
            .iter()
            .map(|z| ArenaRect {
                x: z.x,
                y: z.y,
                w: 0.20,
                h: 0.20,
                rgb: z.rgb,
                border_rgb: Some((1.0, 1.0, 1.0)),
                label: Some(z.label.to_string()),
            })
            .collect();
        let entities = self
            .players
            .iter()
            .map(|p| ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.034,
                rgb: p.rgb,
                label: Some(format!("{} ({:.0})", p.name, p.pts)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            })
            .collect();
        TvView {
            headline: "HOT ZONES!".to_string(),
            subtext: format!("Stand in +10 / +20 / +40 zones — shifting in {:.1}s!", self.shuffle_t.max(0.0)),
            banner_rgb: (0.42, 0.30, 0.10),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.06, 0.07, 0.12),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 14. AIR HOCKEY (Double-Goal Hyper Puck)
// ===========================================================================

pub struct AirHockey {
    players: Vec<Racer>,
    px: f32,
    py: f32,
    pvx: f32,
    pvy: f32,
    last_touch: Option<(PlayerId, (f32, f32, f32))>,
}

impl AirHockey {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            px: 0.5,
            py: 0.5,
            pvx: 0.25,
            pvy: 0.20,
            last_touch: None,
        }
    }
    fn reset_puck(&mut self) {
        let mut rng = rand::rng();
        self.px = 0.5;
        self.py = 0.5;
        self.pvx = rng.random_range(-0.35..=0.35);
        self.pvy = if rng.random_bool(0.5) { 0.30 } else { -0.30 };
        self.last_touch = None;
    }
}

impl Default for AirHockey {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for AirHockey {
    fn name(&self) -> &'static str {
        "AIR HOCKEY"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        20.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = spawn_racers(players, 0.28);
        self.reset_puck();
        outbox.broadcast(ServerMsg::pad(
            "Slam the hyper puck into EITHER glowing goal (+75 pts)!",
            "SLAM!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        input_racer(&mut self.players, id, json);
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        leave_racer(&mut self.players, id);
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        step_racers(&mut self.players, dt, 0.38);
        self.px += self.pvx * dt;
        self.py += self.pvy * dt;
        let drag = (-0.35 * dt).exp();
        self.pvx *= drag;
        self.pvy *= drag;

        for p in &self.players {
            let dx = self.px - p.x;
            let dy = self.py - p.y;
            let d2 = dx * dx + dy * dy;
            if d2 < 0.062_f32.powi(2) && d2 > 1e-6 {
                let d = d2.sqrt();
                let spd = if p.dash > 0.0 { 1.10 } else { 0.72 };
                self.pvx = (dx / d) * spd;
                self.pvy = (dy / d) * spd;
                self.px = p.x + (dx / d) * 0.064;
                self.py = p.y + (dy / d) * 0.064;
                self.last_touch = Some((p.id.clone(), p.rgb));
            }
        }

        // Top or bottom goal
        if (self.py < 0.045 || self.py > 0.955) && (self.px - 0.5).abs() < 0.20 {
            if let Some((who, _)) = self.last_touch.clone()
                && let Some(p) = self.players.iter_mut().find(|p| p.id == who)
            {
                p.pts += 75.0;
            }
            self.reset_puck();
            return false;
        }
        if self.px < 0.03 || self.px > 0.97 {
            self.pvx = -self.pvx;
            self.px = self.px.clamp(0.03, 0.97);
        }
        if self.py < 0.03 || self.py > 0.97 {
            self.pvy = -self.pvy;
            self.py = self.py.clamp(0.03, 0.97);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Buzzer! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players
            .iter()
            .map(|p| {
                let touch_bonus = if self
                    .last_touch
                    .as_ref()
                    .is_some_and(|(id, _)| *id == p.id)
                {
                    20
                } else {
                    0
                };
                (p.id.clone(), (p.pts.round() as i32 + touch_bonus).min(240))
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = vec![
            ArenaRect {
                x: 0.5,
                y: 0.025,
                w: 0.40,
                h: 0.04,
                rgb: (0.90, 0.25, 0.30),
                border_rgb: Some((1.0, 1.0, 1.0)),
                label: Some("GOAL".to_string()),
            },
            ArenaRect {
                x: 0.5,
                y: 0.975,
                w: 0.40,
                h: 0.04,
                rgb: (0.20, 0.65, 0.95),
                border_rgb: Some((1.0, 1.0, 1.0)),
                label: Some("GOAL".to_string()),
            },
        ];
        let mut entities = vec![ArenaEntity {
            x: self.px,
            y: self.py,
            radius: 0.024,
            rgb: self.last_touch.as_ref().map(|(_, c)| *c).unwrap_or((1.0, 1.0, 1.0)),
            label: None,
            is_circle: true,
            border_rgb: Some((1.0, 1.0, 1.0)),
        }];
        for p in &self.players {
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.036,
                rgb: p.rgb,
                label: Some(format!("{} ({:.0})", p.name, p.pts)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "AIR HOCKEY!".to_string(),
            subtext: "Slam the hyper puck into either glowing GOAL (+75 pts)!".to_string(),
            banner_rgb: (0.12, 0.34, 0.54),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.06, 0.12, 0.20),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 15. GEM DELIVERY (Capture & Carry)
// ===========================================================================

pub struct GemDelivery {
    players: Vec<Racer>,
    gem_x: f32,
    gem_y: f32,
    carrier: Option<usize>,
    drop_x: f32,
    drop_y: f32,
    steal_cd: f32,
}

impl GemDelivery {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            gem_x: 0.5,
            gem_y: 0.5,
            carrier: None,
            drop_x: 0.14,
            drop_y: 0.14,
            steal_cd: 0.0,
        }
    }
    fn next_drop(&mut self) {
        let spots = [(0.14, 0.14), (0.86, 0.14), (0.14, 0.86), (0.86, 0.86)];
        let (dx, dy) = spots[rand::rng().random_range(0..4)];
        self.drop_x = dx;
        self.drop_y = dy;
    }
}

impl Default for GemDelivery {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for GemDelivery {
    fn name(&self) -> &'static str {
        "GEM DELIVERY"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        20.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = spawn_racers(players, 0.32);
        self.gem_x = 0.5;
        self.gem_y = 0.5;
        self.carrier = None;
        self.steal_cd = 0.0;
        self.next_drop();
        outbox.broadcast(ServerMsg::pad(
            "Grab the cyan GEM & deliver it to the green DROP pad!",
            "DASH!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        input_racer(&mut self.players, id, json);
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(idx) = self.players.iter().position(|p| p.id == *id) {
            self.players[idx].ix = 0.0;
            self.players[idx].iy = 0.0;
            if self.carrier == Some(idx) {
                self.carrier = None;
            }
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        self.steal_cd = (self.steal_cd - dt).max(0.0);
        for (i, p) in self.players.iter_mut().enumerate() {
            p.dash = (p.dash - dt).max(0.0);
            p.dash_cd = (p.dash_cd - dt).max(0.0);
            let carry_mult = if self.carrier == Some(i) { 0.85 } else { 1.0 };
            let spd = if p.dash > 0.0 { 0.56 } else { 0.35 } * carry_mult;
            p.x = (p.x + p.ix * spd * dt).clamp(0.05, 0.95);
            p.y = (p.y + p.iy * spd * dt).clamp(0.05, 0.95);
        }

        if let Some(c) = self.carrier {
            self.gem_x = self.players[c].x;
            self.gem_y = self.players[c].y;
            // Check rival steal
            if self.steal_cd <= 0.0 {
                for j in 0..self.players.len() {
                    if j == c {
                        continue;
                    }
                    if (self.players[j].x - self.gem_x).powi(2)
                        + (self.players[j].y - self.gem_y).powi(2)
                        <= 0.072_f32.powi(2)
                    {
                        self.carrier = Some(j);
                        self.steal_cd = 0.65;
                        break;
                    }
                }
            }
            // Check delivery
            if let Some(c) = self.carrier
                && (self.players[c].x - self.drop_x).abs() <= 0.09
                && (self.players[c].y - self.drop_y).abs() <= 0.09
            {
                self.players[c].pts += 80.0;
                self.carrier = None;
                self.gem_x = 0.5;
                self.gem_y = 0.5;
                self.next_drop();
            }
        } else {
            for (i, p) in self.players.iter().enumerate() {
                if (p.x - self.gem_x).powi(2) + (p.y - self.gem_y).powi(2) <= 0.068_f32.powi(2) {
                    self.carrier = Some(i);
                    self.steal_cd = 0.5;
                    break;
                }
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Delivery complete! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players
            .iter()
            .map(|p| (p.id.clone(), (p.pts.round() as i32).min(240)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let rects = vec![ArenaRect {
            x: self.drop_x,
            y: self.drop_y,
            w: 0.18,
            h: 0.18,
            rgb: (0.14, 0.52, 0.28),
            border_rgb: Some((0.55, 1.0, 0.65)),
            label: Some("DROP".to_string()),
        }];
        let mut entities: Vec<ArenaEntity> = self
            .players
            .iter()
            .map(|p| ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.036,
                rgb: p.rgb,
                label: Some(format!("{} ({:.0})", p.name, p.pts)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            })
            .collect();
        entities.push(ArenaEntity {
            x: self.gem_x,
            y: self.gem_y,
            radius: 0.024,
            rgb: (0.20, 0.90, 0.98),
            label: Some("GEM".to_string()),
            is_circle: false,
            border_rgb: Some((1.0, 1.0, 1.0)),
        });
        TvView {
            headline: "GEM DELIVERY!".to_string(),
            subtext: "Carry the cyan GEM to the green DROP pad (+80 pts)!".to_string(),
            banner_rgb: (0.12, 0.40, 0.48),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.05, 0.07, 0.12),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 16. CHECKPOINT RACE (Sequential Flag Sprint)
// ===========================================================================

pub struct CheckpointRace {
    players: Vec<Racer>,
    cp_x: f32,
    cp_y: f32,
    cp_num: u32,
}

impl CheckpointRace {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            cp_x: 0.5,
            cp_y: 0.5,
            cp_num: 1,
        }
    }
    fn next_cp(&mut self) {
        let mut rng = rand::rng();
        self.cp_x = rng.random_range(0.14..=0.86);
        self.cp_y = rng.random_range(0.14..=0.86);
        self.cp_num += 1;
    }
}

impl Default for CheckpointRace {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for CheckpointRace {
    fn name(&self) -> &'static str {
        "CHECKPOINT RACE"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = spawn_racers(players, 0.30);
        self.cp_num = 0;
        self.next_cp();
        outbox.broadcast(ServerMsg::pad(
            "Be FIRST to touch each golden CHECKPOINT (+45 pts)!",
            "TURBO!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        input_racer(&mut self.players, id, json);
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        leave_racer(&mut self.players, id);
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        step_racers(&mut self.players, dt, 0.38);
        let mut hit = false;
        for p in &mut self.players {
            if (p.x - self.cp_x).powi(2) + (p.y - self.cp_y).powi(2) <= 0.088_f32.powi(2) {
                p.pts += 45.0;
                hit = true;
                break;
            }
        }
        if hit {
            self.next_cp();
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Finish line! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players
            .iter()
            .map(|p| (p.id.clone(), (p.pts.round() as i32).min(240)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = vec![ArenaEntity {
            x: self.cp_x,
            y: self.cp_y,
            radius: 0.060,
            rgb: (0.96, 0.78, 0.12),
            label: Some("*".to_string()),
            is_circle: true,
            border_rgb: Some((1.0, 1.0, 1.0)),
        }];
        for p in &self.players {
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.034,
                rgb: p.rgb,
                label: Some(format!("{} ({:.0})", p.name, p.pts)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: format!("CHECKPOINT RACE  #{}", self.cp_num),
            subtext: "Race to touch the golden CHECKPOINT first (+45 pts)!".to_string(),
            banner_rgb: (0.44, 0.32, 0.10),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.06, 0.07, 0.12),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 17. BOUNTY HUNTER (Hold the Crown / Tag to Steal)
// ===========================================================================

pub struct BountyHunter {
    players: Vec<Racer>,
    target_idx: usize,
    steal_cd: f32,
}

impl BountyHunter {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            target_idx: 0,
            steal_cd: 0.0,
        }
    }
}

impl Default for BountyHunter {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for BountyHunter {
    fn name(&self) -> &'static str {
        "BOUNTY HUNTER"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = spawn_racers(players, 0.30);
        self.target_idx = if players.is_empty() {
            0
        } else {
            rand::rng().random_range(0..players.len())
        };
        self.steal_cd = 0.6;
        outbox.broadcast(ServerMsg::pad(
            "Tag the GOLD BOUNTY to steal it (+50)! Hold it for +22/sec!",
            "DASH!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        input_racer(&mut self.players, id, json);
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        leave_racer(&mut self.players, id);
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        if self.players.is_empty() {
            return false;
        }
        self.steal_cd = (self.steal_cd - dt).max(0.0);
        step_racers(&mut self.players, dt, 0.35);
        self.players[self.target_idx].pts += 10.0 * dt;

        if self.steal_cd <= 0.0 {
            let tx = self.players[self.target_idx].x;
            let ty = self.players[self.target_idx].y;
            for j in 0..self.players.len() {
                if j == self.target_idx {
                    continue;
                }
                if (self.players[j].x - tx).powi(2) + (self.players[j].y - ty).powi(2)
                    <= 0.078_f32.powi(2)
                {
                    self.target_idx = j;
                    self.players[j].pts += 35.0;
                    self.steal_cd = 0.85;
                    break;
                }
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Bounty settled! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players
            .iter()
            .map(|p| (p.id.clone(), (p.pts.round() as i32).min(240)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        if let Some(t) = self.players.get(self.target_idx) {
            entities.push(ArenaEntity {
                x: t.x,
                y: t.y,
                radius: 0.058,
                rgb: (0.96, 0.78, 0.12),
                label: None,
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        for (i, p) in self.players.iter().enumerate() {
            let is_t = i == self.target_idx;
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.036,
                rgb: p.rgb,
                label: Some(if is_t {
                    format!("{} [BOUNTY {:.0}]", p.name, p.pts)
                } else {
                    format!("{} ({:.0})", p.name, p.pts)
                }),
                is_circle: true,
                border_rgb: Some(if is_t { (1.0, 0.90, 0.20) } else { (1.0, 1.0, 1.0) }),
            });
        }
        TvView {
            headline: "BOUNTY HUNTER!".to_string(),
            subtext: "Hold the GOLD BOUNTY for +22/sec — tag to steal (+50)!".to_string(),
            banner_rgb: (0.48, 0.34, 0.08),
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
// 18. BALLOON POP (Drifting Good & Bomb Balloons)
// ===========================================================================

#[derive(Debug, Clone)]
struct Balloon {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    pts: i32, // +20 cyan, +50 gold, -20 red bomb
}

pub struct BalloonPop {
    players: Vec<Racer>,
    balloons: Vec<Balloon>,
}

impl BalloonPop {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            balloons: Vec::new(),
        }
    }
    fn random_balloon() -> Balloon {
        let mut rng = rand::rng();
        let roll = rng.random_range(0..10);
        let pts = if roll < 2 {
            25
        } else if roll < 4 {
            -10
        } else {
            10
        };
        Balloon {
            x: rng.random_range(0.10..=0.90),
            y: rng.random_range(0.10..=0.90),
            vx: rng.random_range(-0.14..=0.14),
            vy: rng.random_range(-0.14..=0.14),
            pts,
        }
    }
}

impl Default for BalloonPop {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for BalloonPop {
    fn name(&self) -> &'static str {
        "BALLOON POP"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = spawn_racers(players, 0.28);
        self.balloons = (0..8).map(|_| Self::random_balloon()).collect();
        outbox.broadcast(ServerMsg::pad(
            "Pop cyan (+10) & gold (+25) balloons — avoid RED (-10)!",
            "POP!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        input_racer(&mut self.players, id, json);
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        leave_racer(&mut self.players, id);
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        step_racers(&mut self.players, dt, 0.38);
        for b in &mut self.balloons {
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            if b.x < 0.06 || b.x > 0.94 {
                b.vx = -b.vx;
                b.x = b.x.clamp(0.06, 0.94);
            }
            if b.y < 0.06 || b.y > 0.94 {
                b.vy = -b.vy;
                b.y = b.y.clamp(0.06, 0.94);
            }
            for p in &mut self.players {
                if (p.x - b.x).powi(2) + (p.y - b.y).powi(2) <= 0.064_f32.powi(2) {
                    p.pts = (p.pts + b.pts as f32).max(0.0);
                    *b = Self::random_balloon();
                    break;
                }
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("All popped! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players
            .iter()
            .map(|p| (p.id.clone(), (p.pts.round() as i32).min(240)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities: Vec<ArenaEntity> = self
            .balloons
            .iter()
            .map(|b| {
                let (rgb, lbl) = if b.pts >= 50 {
                    ((0.98, 0.82, 0.14), Some("*".to_string()))
                } else if b.pts < 0 {
                    ((0.90, 0.18, 0.22), Some("!".to_string()))
                } else {
                    ((0.24, 0.80, 0.95), None)
                };
                ArenaEntity {
                    x: b.x,
                    y: b.y,
                    radius: 0.028,
                    rgb,
                    label: lbl,
                    is_circle: true,
                    border_rgb: Some((1.0, 1.0, 1.0)),
                }
            })
            .collect();
        for p in &self.players {
            entities.push(ArenaEntity {
                x: p.x,
                y: p.y,
                radius: 0.034,
                rgb: p.rgb,
                label: Some(format!("{} ({:.0})", p.name, p.pts)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "BALLOON POP!".to_string(),
            subtext: "Pop cyan (+20) & gold (+50) balloons — avoid RED bombs (-20)!".to_string(),
            banner_rgb: (0.18, 0.36, 0.56),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.06, 0.08, 0.14),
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
    fn checkpoint_race_awards_points_on_touch() {
        let mut g = CheckpointRace::new();
        let mut out = Outbox::default();
        let ps = vec![PlayerSnapshot {
            id: "p1".into(),
            name: "A".into(),
            color_rgb: (1.0, 0.0, 0.0),
            color_hex: "#f00",
            connected: true,
        }];
        g.on_enter(&ps, &mut out);
        g.players[0].x = g.cp_x;
        g.players[0].y = g.cp_y;
        g.update(0.05, &mut out);
        assert_eq!(g.scores()[0].1, 45);
    }
}
