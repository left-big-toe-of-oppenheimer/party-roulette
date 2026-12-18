//! Real-World & Phone Sensor Microgames (6 flagship games):
//! 1. `ColorHunter`    — Point your rear camera at RED / GREEN / BLUE / YELLOW / WHITE objects!
//! 2. `LightHunter`    — Alternate between BRIGHT LIGHT (lamp/TV) and PITCH BLACK (cover lens)!
//! 3. `ScreamMeter`    — Match your microphone volume to shifting WHISPER / TALK / ROAR / SILENT bands!
//! 4. `TiltLabyrinth`  — Tilt your phone (gyroscope) to roll a marble around pit holes & grab stars!
//! 5. `StatueFreeze`   — Hold a pose completely still while accelerometer/gyro watches for micro-shakes!
//! 6. `PhotoScavenger` — Snap a real photo of a room prompt & vote on the TV gallery!
//!
//! Every game processes raw camera/mic/motion data locally on the phone and includes
//! a 100% playable automatic touch fallback when sensors are unavailable or skipped.

use std::collections::{HashMap, HashSet};

use rand::RngExt;

use crate::games::draw_vote::decode_png_data_url;
use crate::games::{
    ArenaEntity, ArenaRect, Microgame, TvArena, TvDrawing, TvEntry, TvSpotlight, TvView,
};
use crate::net::{Choice, PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

// ===========================================================================
// 1. COLOR HUNTER (Camera HSV Color Scavenger)
// ===========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetColor {
    Red,
    Green,
    Blue,
    Yellow,
    White,
}

impl TargetColor {
    const ALL: &'static [Self] = &[
        Self::Red,
        Self::Green,
        Self::Blue,
        Self::Yellow,
        Self::White,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Red => "RED",
            Self::Green => "GREEN",
            Self::Blue => "BLUE",
            Self::Yellow => "YELLOW",
            Self::White => "WHITE",
        }
    }

    pub fn rgb(self) -> (f32, f32, f32) {
        match self {
            Self::Red => (0.92, 0.20, 0.22),
            Self::Green => (0.16, 0.78, 0.34),
            Self::Blue => (0.20, 0.52, 0.96),
            Self::Yellow => (0.96, 0.82, 0.14),
            Self::White => (0.94, 0.96, 1.0),
        }
    }

    /// Returns true if an HSV reading (`h` in `0..360`, `s` in `0..1`, `v` in `0..1`)
    /// cleanly matches this real-world target color under indoor room lighting.
    pub fn matches_hsv(self, h: f32, s: f32, v: f32) -> bool {
        let h = h.rem_euclid(360.0);
        match self {
            Self::Red => s >= 0.32 && v >= 0.22 && (h <= 24.0 || h >= 332.0),
            Self::Green => s >= 0.26 && v >= 0.20 && (72.0..=165.0).contains(&h),
            Self::Blue => s >= 0.28 && v >= 0.20 && (185.0..=265.0).contains(&h),
            Self::Yellow => s >= 0.30 && v >= 0.36 && (36.0..=72.0).contains(&h),
            Self::White => s <= 0.22 && v >= 0.72,
        }
    }
}

#[derive(Debug, Clone)]
struct ColorPlayer {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    hold_secs: f32,
    locked: bool,
    pts: i32,
}

pub struct ColorHunter {
    players: Vec<ColorPlayer>,
    targets: Vec<TargetColor>,
    round_idx: usize,
    round_elapsed: f32,
}

impl ColorHunter {
    pub fn new() -> Self {
        let mut rng = rand::rng();
        let mut pool = TargetColor::ALL.to_vec();
        let mut targets = Vec::with_capacity(3);
        for _ in 0..3 {
            let idx = rng.random_range(0..pool.len());
            targets.push(pool.remove(idx));
        }
        Self {
            players: Vec::new(),
            targets,
            round_idx: 0,
            round_elapsed: 0.0,
        }
    }

    pub fn current_target(&self) -> TargetColor {
        self.targets
            .get(self.round_idx)
            .copied()
            .unwrap_or(TargetColor::Green)
    }

    fn broadcast_round(&self, outbox: &mut Outbox) {
        let t = self.current_target();
        outbox.broadcast(ServerMsg::sensor(
            "camera_color",
            format!("FIND SOMETHING {}! Hold it in the target ring!", t.name()),
            Some(t.name()),
        ));
    }
}

impl Default for ColorHunter {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for ColorHunter {
    fn name(&self) -> &'static str {
        "COLOR HUNTER"
    }
    fn phone_mode(&self) -> &'static str {
        "camera_color"
    }
    fn duration_secs(&self) -> f32 {
        24.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = players
            .iter()
            .map(|p| ColorPlayer {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                hold_secs: 0.0,
                locked: false,
                pts: 0,
            })
            .collect();
        self.round_idx = 0;
        self.round_elapsed = 0.0;
        self.broadcast_round(outbox);
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(p) = self.players.iter_mut().find(|p| p.id == *id) else {
            return;
        };
        if p.locked {
            return;
        }
        let target = self.targets.get(self.round_idx).copied().unwrap_or(TargetColor::Green);
        let matched = if let (Some(h), Some(s), Some(v)) = (
            json.get("h").and_then(|v| v.as_f64()),
            json.get("s").and_then(|v| v.as_f64()),
            json.get("v").and_then(|v| v.as_f64()),
        ) {
            target.matches_hsv(h as f32, s as f32, v as f32)
        } else {
            false
        };
        if matched {
            p.hold_secs = (p.hold_secs + 0.12).min(0.60);
            if p.hold_secs >= 0.55 {
                p.locked = true;
                let speed_bonus = ((8.0 - self.round_elapsed).clamp(0.0, 8.0) * 4.5).round() as i32;
                p.pts = (p.pts + 44 + speed_bonus).min(240);
            }
        } else {
            p.hold_secs = (p.hold_secs - 0.06).max(0.0);
        }
    }
    fn on_player_leave(&mut self, _id: &PlayerId, _outbox: &mut Outbox) {}
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        self.round_elapsed += dt;
        let all_locked = !self.players.is_empty() && self.players.iter().all(|p| p.locked);
        if self.round_elapsed >= 8.0 || (all_locked && self.round_elapsed >= 1.4) {
            self.round_idx += 1;
            if self.round_idx >= self.targets.len() {
                return true;
            }
            self.round_elapsed = 0.0;
            for p in &mut self.players {
                p.hold_secs = 0.0;
                p.locked = false;
            }
            self.broadcast_round(outbox);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Color hunt over! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players.iter().map(|p| (p.id.clone(), p.pts)).collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let t = self.current_target();
        let text_rgb = if t == TargetColor::White || t == TargetColor::Yellow {
            (0.08, 0.08, 0.12)
        } else {
            (1.0, 1.0, 1.0)
        };
        let entries = self
            .players
            .iter()
            .map(|p| {
                let status = if p.locked {
                    format!("FOUND! ({} pts)", p.pts)
                } else {
                    let pct = ((p.hold_secs / 0.55) * 100.0).round() as i32;
                    format!("Scanning {pct}% ({} pts)", p.pts)
                };
                TvEntry {
                    name: p.name.clone(),
                    color_rgb: if p.locked { (0.20, 0.86, 0.44) } else { p.rgb },
                    status,
                    progress: if p.locked { 1.0 } else { (p.hold_secs / 0.55).clamp(0.0, 1.0) },
                    active: p.locked || p.hold_secs > 0.05,
                    eliminated: false,
                }
            })
            .collect();
        TvView {
            headline: format!("COLOR HUNTER  ({}/{})", self.round_idx + 1, self.targets.len()),
            subtext: format!(
                "Point your camera at something {}! ({:.1}s left)",
                t.name(),
                (8.0 - self.round_elapsed).max(0.0)
            ),
            banner_rgb: (0.16, 0.24, 0.44),
            spotlight: Some(TvSpotlight {
                text: format!("FIND: {}", t.name()),
                text_rgb,
                bg_rgb: t.rgb(),
            }),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

// ===========================================================================
// 2. LIGHT & SHADOW (Camera Luminance Flip Challenge)
// ===========================================================================

#[derive(Debug, Clone)]
struct LumaPlayer {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    last_luma: f32,
    hold_secs: f32,
    locked: bool,
    pts: i32,
}

pub struct LightHunter {
    players: Vec<LumaPlayer>,
    want_bright: bool,
    round_idx: usize,
    round_elapsed: f32,
}

impl LightHunter {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            want_bright: rand::rng().random_bool(0.5),
            round_idx: 0,
            round_elapsed: 0.0,
        }
    }

    fn broadcast_round(&self, outbox: &mut Outbox) {
        let (target, msg) = if self.want_bright {
            ("BRIGHT", "POINT AT A BRIGHT LIGHT OR LAMP!")
        } else {
            ("DARK", "COVER YOUR CAMERA — PITCH BLACK!")
        };
        outbox.broadcast(ServerMsg::sensor("camera_luma", msg, Some(target)));
    }
}

impl Default for LightHunter {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for LightHunter {
    fn name(&self) -> &'static str {
        "LIGHT & SHADOW"
    }
    fn phone_mode(&self) -> &'static str {
        "camera_luma"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = players
            .iter()
            .map(|p| LumaPlayer {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                last_luma: 0.5,
                hold_secs: 0.0,
                locked: false,
                pts: 0,
            })
            .collect();
        self.round_idx = 0;
        self.round_elapsed = 0.0;
        self.broadcast_round(outbox);
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(p) = self.players.iter_mut().find(|p| p.id == *id) else {
            return;
        };
        let Some(luma) = json.get("luma").and_then(|v| v.as_f64()) else {
            return;
        };
        let luma = (luma as f32).clamp(0.0, 1.0);
        p.last_luma = luma;
        if p.locked {
            return;
        }
        let ok = if self.want_bright {
            luma >= 0.66
        } else {
            luma <= 0.24
        };
        if ok {
            p.hold_secs = (p.hold_secs + 0.12).min(0.45);
            if p.hold_secs >= 0.40 {
                p.locked = true;
                let speed = ((4.5 - self.round_elapsed).clamp(0.0, 4.5) * 5.5).round() as i32;
                p.pts = (p.pts + 35 + speed).min(240);
            }
        } else {
            p.hold_secs = (p.hold_secs - 0.05).max(0.0);
        }
    }
    fn on_player_leave(&mut self, _id: &PlayerId, _outbox: &mut Outbox) {}
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        self.round_elapsed += dt;
        let all_locked = !self.players.is_empty() && self.players.iter().all(|p| p.locked);
        if self.round_elapsed >= 4.5 || (all_locked && self.round_elapsed >= 1.1) {
            self.round_idx += 1;
            if self.round_idx >= 4 {
                return true;
            }
            self.want_bright = !self.want_bright;
            self.round_elapsed = 0.0;
            for p in &mut self.players {
                p.hold_secs = 0.0;
                p.locked = false;
            }
            self.broadcast_round(outbox);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Lights out! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players.iter().map(|p| (p.id.clone(), p.pts)).collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let (spot_text, spot_fg, spot_bg) = if self.want_bright {
            ("FIND BRIGHT LIGHT!", (0.10, 0.08, 0.02), (0.98, 0.88, 0.26))
        } else {
            ("COVER LENS: PITCH BLACK!", (0.92, 0.94, 1.0), (0.06, 0.06, 0.12))
        };
        let entries = self
            .players
            .iter()
            .map(|p| TvEntry {
                name: p.name.clone(),
                color_rgb: if p.locked { (0.20, 0.86, 0.44) } else { p.rgb },
                status: if p.locked {
                    format!("LOCKED! ({} pts)", p.pts)
                } else {
                    format!("Light {:.0}% ({} pts)", p.last_luma * 100.0, p.pts)
                },
                progress: if p.locked { 1.0 } else { p.last_luma },
                active: p.locked || p.hold_secs > 0.05,
                eliminated: false,
            })
            .collect();
        TvView {
            headline: format!("LIGHT & SHADOW  ({}/4)", self.round_idx + 1),
            subtext: format!(
                "{} ({:.1}s left)",
                if self.want_bright {
                    "Aim at a lamp or window!"
                } else {
                    "Cover camera with your hand!"
                },
                (4.5 - self.round_elapsed).max(0.0)
            ),
            banner_rgb: (0.24, 0.22, 0.36),
            spotlight: Some(TvSpotlight {
                text: spot_text.to_string(),
                text_rgb: spot_fg,
                bg_rgb: spot_bg,
            }),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

// ===========================================================================
// 3. SCREAM METER (Microphone Volume Target Band)
// ===========================================================================

const VOLUME_BANDS: &[(&str, f32)] = &[
    ("WHISPER!", 0.20),
    ("SPEAK UP!", 0.50),
    ("ROAR LOUD!", 0.82),
    ("DEAD SILENT!", 0.06),
];

#[derive(Debug, Clone)]
struct MicPlayer {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    db: f32,
    pts: f32,
}

pub struct ScreamMeter {
    players: Vec<MicPlayer>,
    band_idx: usize,
    band_timer: f32,
}

impl ScreamMeter {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            band_idx: rand::rng().random_range(0..VOLUME_BANDS.len()),
            band_timer: 4.5,
        }
    }

    pub fn current_target_db(&self) -> f32 {
        VOLUME_BANDS[self.band_idx % VOLUME_BANDS.len()].1
    }

    fn broadcast_band(&self, outbox: &mut Outbox) {
        let (lbl, tgt) = VOLUME_BANDS[self.band_idx % VOLUME_BANDS.len()];
        outbox.broadcast(ServerMsg::sensor(
            "mic_meter",
            format!("HIT THE GREEN ZONE: {lbl} ({:.0}%)", tgt * 100.0),
            Some(&format!("{:.2}", tgt)),
        ));
    }
}

impl Default for ScreamMeter {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for ScreamMeter {
    fn name(&self) -> &'static str {
        "SCREAM METER"
    }
    fn phone_mode(&self) -> &'static str {
        "mic_meter"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = players
            .iter()
            .map(|p| MicPlayer {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                db: 0.0,
                pts: 0.0,
            })
            .collect();
        self.band_timer = 4.5;
        self.broadcast_band(outbox);
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(p) = self.players.iter_mut().find(|p| p.id == *id) else {
            return;
        };
        if let Some(db) = json.get("db").and_then(|v| v.as_f64()) {
            p.db = (db as f32).clamp(0.0, 1.0);
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(p) = self.players.iter_mut().find(|p| p.id == *id) {
            p.db = 0.0;
        }
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        self.band_timer -= dt;
        if self.band_timer <= 0.0 {
            self.band_idx = (self.band_idx + 1) % VOLUME_BANDS.len();
            self.band_timer = 4.5;
            self.broadcast_band(outbox);
        }
        let target = self.current_target_db();
        for p in &mut self.players {
            if (p.db - target).abs() <= 0.16 {
                p.pts = (p.pts + 14.0 * dt).min(240.0);
            }
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Mics off! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.players
            .iter()
            .map(|p| (p.id.clone(), (p.pts.round() as i32).min(240)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let (lbl, tgt) = VOLUME_BANDS[self.band_idx % VOLUME_BANDS.len()];
        let target_y = 0.12 + tgt * 0.76;
        let rects = vec![ArenaRect {
            x: 0.5,
            y: target_y,
            w: 0.92,
            h: 0.24,
            rgb: (0.14, 0.54, 0.28),
            border_rgb: Some((0.55, 1.0, 0.65)),
            label: Some(format!("TARGET: {lbl}")),
        }];
        let n = self.players.len().max(1);
        let entities = self
            .players
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let x = (i as f32 + 0.5) / (n as f32);
                let y = 0.12 + p.db * 0.76;
                let in_band = (p.db - tgt).abs() <= 0.16;
                ArenaEntity {
                    x,
                    y,
                    radius: 0.042,
                    rgb: if in_band { (0.24, 0.96, 0.48) } else { p.rgb },
                    label: Some(format!("{} ({:.0})", p.name, p.pts)),
                    is_circle: true,
                    border_rgb: Some((1.0, 1.0, 1.0)),
                }
            })
            .collect();
        TvView {
            headline: format!("SCREAM METER: {lbl}"),
            subtext: format!(
                "Hold your voice inside the green band! Next shift in {:.1}s",
                self.band_timer.max(0.0)
            ),
            banner_rgb: (0.36, 0.18, 0.48),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.06, 0.06, 0.12),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects,
                entities,
            }),
        }
    }
}

// ===========================================================================
// 4. TILT LABYRINTH (Gyroscope Marble Physics Maze)
// ===========================================================================

#[derive(Debug, Clone)]
struct Marble {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    gx: f32,
    gy: f32,
    alive: bool,
    survived: f32,
    stars: u32,
}

const LABYRINTH_PITS: &[(f32, f32, f32)] = &[
    (0.30, 0.30, 0.055),
    (0.70, 0.30, 0.055),
    (0.30, 0.70, 0.055),
    (0.70, 0.70, 0.055),
];

pub struct TiltLabyrinth {
    marbles: Vec<Marble>,
    stars: Vec<(f32, f32)>,
    linger: Option<f32>,
    initial: usize,
}

impl TiltLabyrinth {
    pub fn new() -> Self {
        Self {
            marbles: Vec::new(),
            stars: Vec::new(),
            linger: None,
            initial: 0,
        }
    }

    fn spawn_star() -> (f32, f32) {
        let mut rng = rand::rng();
        for _ in 0..16 {
            let x = rng.random_range(0.10..=0.90);
            let y = rng.random_range(0.10..=0.90);
            let near_pit = LABYRINTH_PITS
                .iter()
                .any(|&(px, py, r)| (x - px).powi(2) + (y - py).powi(2) < (r + 0.09).powi(2));
            if !near_pit {
                return (x, y);
            }
        }
        (0.5, 0.5)
    }
}

impl Default for TiltLabyrinth {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for TiltLabyrinth {
    fn name(&self) -> &'static str {
        "TILT LABYRINTH"
    }
    fn phone_mode(&self) -> &'static str {
        "gyro_tilt"
    }
    fn duration_secs(&self) -> f32 {
        20.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.marbles.clear();
        self.linger = None;
        self.initial = players.len();
        self.stars = (0..4).map(|_| Self::spawn_star()).collect();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.marbles.push(Marble {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.14,
                y: 0.5 + a.sin() * 0.14,
                vx: 0.0,
                vy: 0.0,
                gx: 0.0,
                gy: 0.0,
                alive: true,
                survived: 0.0,
                stars: 0,
            });
        }
        outbox.broadcast(ServerMsg::sensor(
            "gyro_tilt",
            "Tilt your phone to roll your marble! Grab GOLD STARS (+35), dodge dark pits!",
            None,
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(m) = self.marbles.iter_mut().find(|m| m.id == *id) else {
            return;
        };
        let gx = json
            .get("gx")
            .or_else(|| json.get("dx"))
            .and_then(|v| v.as_f64());
        let gy = json
            .get("gy")
            .or_else(|| json.get("dy"))
            .and_then(|v| v.as_f64());
        if let (Some(x), Some(y)) = (gx, gy) {
            let mut x = x as f32;
            let mut y = y as f32;
            let len = (x * x + y * y).sqrt();
            if len > 1.0 {
                x /= len;
                y /= len;
            }
            m.gx = x;
            m.gy = y;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(m) = self.marbles.iter_mut().find(|m| m.id == *id) {
            m.gx = 0.0;
            m.gy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        let drag = (-2.2 * dt).exp();
        for m in &mut self.marbles {
            if !m.alive {
                continue;
            }
            m.survived += dt;
            m.vx = (m.vx + m.gx * 1.15 * dt) * drag;
            m.vy = (m.vy + m.gy * 1.15 * dt) * drag;
            m.x += m.vx * dt;
            m.y += m.vy * dt;
            if m.x < 0.05 || m.x > 0.95 {
                m.vx = -m.vx * 0.65;
                m.x = m.x.clamp(0.05, 0.95);
            }
            if m.y < 0.05 || m.y > 0.95 {
                m.vy = -m.vy * 0.65;
                m.y = m.y.clamp(0.05, 0.95);
            }
            for &(px, py, r) in LABYRINTH_PITS {
                if (m.x - px).powi(2) + (m.y - py).powi(2) <= r.powi(2) {
                    m.alive = false;
                    outbox.send_to(m.id.clone(), ServerMsg::wait("FELL IN A PIT!\nWatch TV!"));
                    break;
                }
            }
            if !m.alive {
                continue;
            }
            for s in &mut self.stars {
                if (m.x - s.0).powi(2) + (m.y - s.1).powi(2) <= 0.056_f32.powi(2) {
                    m.stars += 1;
                    *s = Self::spawn_star();
                }
            }
        }
        if self.initial > 0 && self.marbles.iter().all(|m| !m.alive) {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Maze complete! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.marbles
            .iter()
            .map(|m| {
                let pts = (m.survived * 3.0).round() as i32
                    + (m.stars as i32) * 35
                    + if m.alive { 60 } else { 0 };
                (m.id.clone(), pts.min(240))
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let mut entities = Vec::new();
        for &(px, py, r) in LABYRINTH_PITS {
            entities.push(ArenaEntity {
                x: px,
                y: py,
                radius: r,
                rgb: (0.04, 0.04, 0.08),
                label: None,
                is_circle: true,
                border_rgb: Some((0.88, 0.24, 0.24)),
            });
        }
        for &(sx, sy) in &self.stars {
            entities.push(ArenaEntity {
                x: sx,
                y: sy,
                radius: 0.024,
                rgb: (0.98, 0.82, 0.14),
                label: Some("*".to_string()),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        for m in self.marbles.iter().filter(|m| m.alive) {
            entities.push(ArenaEntity {
                x: m.x,
                y: m.y,
                radius: 0.032,
                rgb: m.rgb,
                label: Some(format!("{} ({})", m.name, m.stars)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            });
        }
        TvView {
            headline: "TILT LABYRINTH!".to_string(),
            subtext: "Tilt your phone to roll your marble — grab gold stars (+35), avoid pits!"
                .to_string(),
            banner_rgb: (0.44, 0.30, 0.14),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.18, 0.14, 0.10),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 5. STATUE FREEZE (Accelerometer + Gyro Stillness Challenge)
// ===========================================================================

const POSES: &[&str] = &[
    "HOLD PHONE ABOVE YOUR HEAD!",
    "STAND ON ONE FOOT!",
    "STRIKE A SUPERHERO POSE!",
    "HOLD PHONE AT ARM'S LENGTH!",
];

#[derive(Debug, Clone)]
struct Statue {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    hp: i32,
    hit_cd: f32,
    last_motion: f32,
    survived: f32,
}

pub struct StatueFreeze {
    statues: Vec<Statue>,
    frozen: bool,
    phase_timer: f32,
    pose_idx: usize,
    linger: Option<f32>,
    initial: usize,
}

impl StatueFreeze {
    pub fn new() -> Self {
        Self {
            statues: Vec::new(),
            frozen: false,
            phase_timer: 2.4,
            pose_idx: rand::rng().random_range(0..POSES.len()),
            linger: None,
            initial: 0,
        }
    }

    fn broadcast_phase(&self, outbox: &mut Outbox) {
        if self.frozen {
            outbox.broadcast(ServerMsg::sensor(
                "stillness",
                "FREEZE!! DON'T MOVE A MUSCLE!",
                Some("FREEZE"),
            ));
        } else {
            let pose = POSES[self.pose_idx % POSES.len()];
            outbox.broadcast(ServerMsg::sensor(
                "stillness",
                format!("GET READY: {pose}"),
                Some("POSE"),
            ));
        }
    }
}

impl Default for StatueFreeze {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for StatueFreeze {
    fn name(&self) -> &'static str {
        "STATUE FREEZE"
    }
    fn phone_mode(&self) -> &'static str {
        "stillness"
    }
    fn duration_secs(&self) -> f32 {
        18.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.statues = players
            .iter()
            .map(|p| Statue {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                hp: 3,
                hit_cd: 0.0,
                last_motion: 0.0,
                survived: 0.0,
            })
            .collect();
        self.frozen = false;
        self.phase_timer = 2.4;
        self.linger = None;
        self.initial = players.len();
        self.broadcast_phase(outbox);
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, outbox: &mut Outbox) {
        let Some(s) = self.statues.iter_mut().find(|s| s.id == *id) else {
            return;
        };
        let Some(motion) = json.get("motion").and_then(|v| v.as_f64()) else {
            return;
        };
        let motion = (motion as f32).clamp(0.0, 2.0);
        s.last_motion = motion;
        if self.frozen && s.hp > 0 && s.hit_cd <= 0.0 && motion > 0.24 {
            s.hp -= 1;
            s.hit_cd = 0.75;
            if s.hp <= 0 {
                outbox.send_to(s.id.clone(), ServerMsg::wait("SHATTERED!\nWatch TV!"));
            }
        }
    }
    fn on_player_leave(&mut self, _id: &PlayerId, _outbox: &mut Outbox) {}
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        self.phase_timer -= dt;
        if self.phase_timer <= 0.0 {
            self.frozen = !self.frozen;
            if !self.frozen {
                self.pose_idx = (self.pose_idx + 1) % POSES.len();
                self.phase_timer = 2.2;
            } else {
                self.phase_timer = 3.8;
            }
            self.broadcast_phase(outbox);
        }
        for s in &mut self.statues {
            s.hit_cd = (s.hit_cd - dt).max(0.0);
            if s.hp > 0 {
                s.survived += dt;
            }
        }
        if self.initial > 0 && self.statues.iter().all(|s| s.hp <= 0) {
            self.linger = Some(1.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Relax! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.statues
            .iter()
            .map(|s| {
                let pts = (s.survived * 5.0).round() as i32
                    + s.hp * 25
                    + if s.hp > 0 { 70 } else { 0 };
                (s.id.clone(), pts.min(240))
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let pose = POSES[self.pose_idx % POSES.len()];
        let (spot_text, spot_bg) = if self.frozen {
            ("FREEZE!! DON'T MOVE!", (0.78, 0.16, 0.22))
        } else {
            (pose, (0.16, 0.56, 0.34))
        };
        let entries = self
            .statues
            .iter()
            .map(|s| TvEntry {
                name: s.name.clone(),
                color_rgb: if s.hp > 0 { s.rgb } else { (0.35, 0.35, 0.42) },
                status: if s.hp > 0 {
                    format!("HP {}/3  (Shake {:.0}%)", s.hp, (s.last_motion * 100.0).min(100.0))
                } else {
                    "SHATTERED!".to_string()
                },
                progress: (s.hp as f32 / 3.0).clamp(0.0, 1.0),
                active: s.hp > 0 && !self.frozen,
                eliminated: s.hp <= 0,
            })
            .collect();
        TvView {
            headline: "STATUE FREEZE!".to_string(),
            subtext: format!(
                "{} ({:.1}s)",
                if self.frozen {
                    "Motion sensors armed — stay rock solid!"
                } else {
                    "Get into position!"
                },
                self.phase_timer.max(0.0)
            ),
            banner_rgb: if self.frozen { (0.58, 0.14, 0.20) } else { (0.14, 0.40, 0.28) },
            spotlight: Some(TvSpotlight {
                text: spot_text.to_string(),
                text_rgb: (1.0, 1.0, 1.0),
                bg_rgb: spot_bg,
            }),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

// ===========================================================================
// 6. PHOTO SCAVENGER (Real-World Snapshot + TV Gallery Vote)
// ===========================================================================

const PHOTO_PROMPTS: &[&str] = &[
    "Best coffee mug or cup in the room!",
    "The weirdest shoe or sock!",
    "Something bright GREEN!",
    "Your best shocked face!",
    "Something tiny!",
    "The coziest pillow or blanket!",
    "Something round!",
    "A snack or drink!",
    "Something older than you!",
    "The funniest object within 10 steps!",
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum SnapPhase {
    Snapping { remaining: f32 },
    Voting { remaining: f32 },
    Revealing { elapsed: f32 },
}

pub struct PhotoScavenger {
    prompt: String,
    phase: SnapPhase,
    players: Vec<PlayerSnapshot>,
    expected: HashSet<PlayerId>,
    photos: Vec<(PlayerId, Vec<u8>)>,
    submitted: HashSet<PlayerId>,
    votes: HashMap<PlayerId, PlayerId>,
}

impl PhotoScavenger {
    pub fn new() -> Self {
        let prompt = PHOTO_PROMPTS[rand::rng().random_range(0..PHOTO_PROMPTS.len())].to_string();
        Self {
            prompt,
            phase: SnapPhase::Snapping { remaining: 14.0 },
            players: Vec::new(),
            expected: HashSet::new(),
            photos: Vec::new(),
            submitted: HashSet::new(),
            votes: HashMap::new(),
        }
    }

    fn enter_voting(&mut self, outbox: &mut Outbox) {
        if self.photos.is_empty() {
            self.phase = SnapPhase::Revealing { elapsed: 0.0 };
            outbox.broadcast(ServerMsg::wait("No photos submitted! Look at the TV."));
            return;
        }
        self.phase = SnapPhase::Voting { remaining: 11.0 };
        for voter in &self.players {
            let options: Vec<Choice> = self
                .photos
                .iter()
                .enumerate()
                .filter(|(_, (owner, _))| *owner != voter.id || self.photos.len() == 1)
                .map(|(idx, (owner, _))| Choice {
                    id: owner.clone(),
                    label: format!("Photo #{}", idx + 1),
                    color: None,
                })
                .collect();
            outbox.send_to(
                voter.id.clone(),
                ServerMsg::vote(format!("Vote for the best: {}", self.prompt), options),
            );
        }
    }

    fn tally(&self) -> HashMap<PlayerId, u32> {
        let mut counts = HashMap::new();
        for target in self.votes.values() {
            *counts.entry(target.clone()).or_insert(0) += 1;
        }
        counts
    }
}

impl Default for PhotoScavenger {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for PhotoScavenger {
    fn name(&self) -> &'static str {
        "PHOTO SCAVENGER"
    }
    fn phone_mode(&self) -> &'static str {
        "camera_snap"
    }
    fn duration_secs(&self) -> f32 {
        30.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = players.to_vec();
        self.expected = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();
        self.photos.clear();
        self.submitted.clear();
        self.votes.clear();
        self.phase = SnapPhase::Snapping { remaining: 14.0 };
        outbox.broadcast(ServerMsg::sensor(
            "camera_snap",
            format!("SNAP A PHOTO: {}", self.prompt),
            None,
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, outbox: &mut Outbox) {
        match self.phase {
            SnapPhase::Snapping { .. } => {
                if self.submitted.contains(id) {
                    return;
                }
                let Some(url) = json.get("drawing").and_then(|v| v.as_str()) else {
                    return;
                };
                let Some(bytes) = decode_png_data_url(url) else {
                    return;
                };
                self.submitted.insert(id.clone());
                self.photos.push((id.clone(), bytes));
                outbox.send_to(
                    id.clone(),
                    ServerMsg::wait("Photo locked in! Waiting for others..."),
                );
                if !self.expected.is_empty() && self.expected.iter().all(|p| self.submitted.contains(p))
                {
                    self.enter_voting(outbox);
                }
            }
            SnapPhase::Voting { .. } => {
                if self.votes.contains_key(id) {
                    return;
                }
                let Some(choice) = json.get("choice").and_then(|v| v.as_str()) else {
                    return;
                };
                let valid = self.photos.iter().any(|(owner, _)| owner == choice)
                    && (choice != id || self.photos.len() == 1);
                if !valid {
                    return;
                }
                self.votes.insert(id.clone(), choice.to_string());
                outbox.send_to(id.clone(), ServerMsg::wait("Vote locked in! Look at the TV."));
                if !self.expected.is_empty()
                    && self.expected.iter().all(|p| self.votes.contains_key(p))
                {
                    self.phase = SnapPhase::Revealing { elapsed: 0.0 };
                    outbox.broadcast(ServerMsg::wait("PHOTO REVEAL! Look at the TV!"));
                }
            }
            SnapPhase::Revealing { .. } => {}
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected.remove(id);
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        match &mut self.phase {
            SnapPhase::Snapping { remaining } => {
                *remaining -= dt;
                if *remaining <= 0.0 {
                    self.enter_voting(outbox);
                }
                false
            }
            SnapPhase::Voting { remaining } => {
                *remaining -= dt;
                if *remaining <= 0.0 {
                    self.phase = SnapPhase::Revealing { elapsed: 0.0 };
                    outbox.broadcast(ServerMsg::wait("PHOTO REVEAL! Look at the TV!"));
                }
                false
            }
            SnapPhase::Revealing { elapsed } => {
                *elapsed += dt;
                *elapsed >= 4.0
            }
        }
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Gallery closed! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let counts = self.tally();
        let top = counts.values().copied().max().unwrap_or(0);
        self.players
            .iter()
            .map(|p| {
                let mut pts = 0;
                if self.submitted.contains(&p.id) {
                    pts += 30;
                }
                if self.votes.contains_key(&p.id) {
                    pts += 25;
                }
                let v = counts.get(&p.id).copied().unwrap_or(0);
                pts += ((v as i32) * 30).min(90);
                if top > 0 && v == top {
                    pts += 90;
                }
                (p.id.clone(), pts.min(240))
            })
            .collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        match self.phase {
            SnapPhase::Snapping { remaining } => TvView {
                headline: "PHOTO SCAVENGER!".to_string(),
                subtext: format!(
                    "Snap on your phone! {}/{} photos ready — {:.0}s left",
                    self.submitted.len(),
                    self.expected.len().max(1),
                    remaining.max(0.0)
                ),
                banner_rgb: (0.14, 0.36, 0.48),
                spotlight: Some(TvSpotlight {
                    text: self.prompt.clone(),
                    text_rgb: (1.0, 1.0, 1.0),
                    bg_rgb: (0.18, 0.24, 0.38),
                }),
                entries: Vec::new(),
                gallery: Vec::new(),
                arena: None,
            },
            SnapPhase::Voting { remaining } => {
                let gallery = self
                    .photos
                    .iter()
                    .enumerate()
                    .map(|(idx, (owner, bytes))| TvDrawing {
                        key: owner.clone(),
                        label: format!("Photo #{}", idx + 1),
                        png_bytes: bytes.clone(),
                        highlight: false,
                    })
                    .collect();
                TvView {
                    headline: "VOTE FOR THE BEST PHOTO!".to_string(),
                    subtext: format!("\"{}\" — {:.0}s left!", self.prompt, remaining.max(0.0)),
                    banner_rgb: (0.28, 0.22, 0.54),
                    spotlight: None,
                    entries: Vec::new(),
                    gallery,
                    arena: None,
                }
            }
            SnapPhase::Revealing { .. } => {
                let counts = self.tally();
                let top = counts.values().copied().max().unwrap_or(0);
                let gallery = self
                    .photos
                    .iter()
                    .map(|(owner, bytes)| {
                        let name = players
                            .iter()
                            .find(|p| p.id == *owner)
                            .map(|p| p.name.as_str())
                            .unwrap_or("Player");
                        let v = counts.get(owner).copied().unwrap_or(0);
                        let is_win = top > 0 && v == top;
                        TvDrawing {
                            key: owner.clone(),
                            label: if is_win {
                                format!("{name} ({v}v) WINNER!")
                            } else {
                                format!("{name} ({v}v)")
                            },
                            png_bytes: bytes.clone(),
                            highlight: is_win,
                        }
                    })
                    .collect();
                TvView {
                    headline: "PHOTO SCAVENGER REVEAL!".to_string(),
                    subtext: format!("Prompt: \"{}\"", self.prompt),
                    banner_rgb: (0.50, 0.34, 0.10),
                    spotlight: None,
                    entries: Vec::new(),
                    gallery,
                    arena: None,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn snap(id: &str, name: &str) -> PlayerSnapshot {
        PlayerSnapshot {
            id: id.into(),
            name: name.into(),
            color_rgb: (0.9, 0.3, 0.2),
            color_hex: "#e74c3c",
            connected: true,
        }
    }

    #[test]
    fn color_hunter_hsv_matches_and_locks_score() {
        assert!(TargetColor::Green.matches_hsv(120.0, 0.70, 0.65));
        assert!(!TargetColor::Green.matches_hsv(5.0, 0.80, 0.70));
        assert!(TargetColor::Red.matches_hsv(355.0, 0.75, 0.60));
        assert!(TargetColor::White.matches_hsv(0.0, 0.05, 0.90));

        let mut g = ColorHunter::new();
        g.targets = vec![TargetColor::Green, TargetColor::Red, TargetColor::Blue];
        let mut out = Outbox::default();
        g.on_enter(&[snap("p1", "Alice")], &mut out);
        for _ in 0..6 {
            g.on_input(&"p1".into(), &json!({"h": 120.0, "s": 0.75, "v": 0.65}), &mut out);
        }
        let sc = g.scores();
        assert!(sc[0].1 >= 44, "expected locked color score, got {}", sc[0].1);
    }

    #[test]
    fn light_hunter_scores_on_target_luma() {
        let mut g = LightHunter::new();
        g.want_bright = true;
        let mut out = Outbox::default();
        g.on_enter(&[snap("p1", "Alice")], &mut out);
        for _ in 0..5 {
            g.on_input(&"p1".into(), &json!({"luma": 0.88}), &mut out);
        }
        assert!(g.scores()[0].1 >= 35);
    }

    #[test]
    fn scream_meter_scores_inside_target_band() {
        let mut g = ScreamMeter::new();
        let mut out = Outbox::default();
        g.on_enter(&[snap("p1", "Alice")], &mut out);
        let tgt = g.current_target_db();
        g.on_input(&"p1".into(), &json!({"db": tgt}), &mut out);
        g.update(2.0, &mut out);
        assert!(g.scores()[0].1 >= 25);
    }

    #[test]
    fn statue_freeze_cracks_on_motion_during_freeze() {
        let mut g = StatueFreeze::new();
        let mut out = Outbox::default();
        g.on_enter(&[snap("p1", "Alice")], &mut out);
        g.frozen = true;
        g.on_input(&"p1".into(), &json!({"motion": 0.65}), &mut out);
        assert_eq!(g.statues[0].hp, 2);
    }
}
