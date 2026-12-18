//! Shared game state, player roster, scoring, awards, prompts, and outgoing message queue.
//! All logic lives in plain functions/methods so it is easy to test.

use std::collections::HashMap;

use bevy::prelude::*;
use rand::RngExt;
use rand::seq::{IndexedRandom, SliceRandom};

use crate::games::{GameCategory, Microgame, MicrogameKind, PlayerStatDelta};
use crate::net::{Outgoing, PlayerId, SensorCaps, ServerMsg};

pub const INTRO_SECS: f32 = 7.0;
pub const RESULTS_SECS: f32 = 6.0;
pub const DEFAULT_ROUNDS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChaosModifier {
    #[default]
    None,
    // --- Scoring & Stakes Variants ---
    DoublePoints,
    ReversedResults,
    ComebackBonus,
    WinnerTakesAll,
    LeaderBounty,
    RobinHood,
    // --- Gameplay / Physics / Input Variants ---
    TurboMode,
    SlowMoMode,
    MirrorControls,
    BlitzRound,
}

impl ChaosModifier {
    /// Rolls a context-aware Chaos mini-variant for `kind` on rounds 2+.
    pub fn roll(round_index: usize, kind: MicrogameKind) -> Self {
        // Keep round 1 normal so everyone warms up; 75% chance of a mini-variant on rounds 2+.
        if round_index <= 1 {
            return Self::None;
        }
        let mut rng = rand::rng();
        if !rng.random_bool(0.75) {
            return Self::None;
        }

        let mut pool = vec![
            Self::DoublePoints,
            Self::ReversedResults,
            Self::ComebackBonus,
            Self::WinnerTakesAll,
            Self::LeaderBounty,
            Self::RobinHood,
        ];
        match kind.category() {
            GameCategory::ActionArena
            | GameCategory::SurvivalDodge
            | GameCategory::SportsTerritory
            | GameCategory::HeistCoop
            | GameCategory::KitchenFactory
            | GameCategory::OneVsAll => {
                pool.push(Self::TurboMode);
                pool.push(Self::SlowMoMode);
                pool.push(Self::MirrorControls);
                pool.push(Self::BlitzRound);
            }
            GameCategory::ReflexTiming | GameCategory::PiratesBuilding => {
                pool.push(Self::TurboMode);
                pool.push(Self::SlowMoMode);
                pool.push(Self::BlitzRound);
            }
            GameCategory::BrainTrivia
            | GameCategory::SocialCreative
            | GameCategory::SensorRealWorld
            | GameCategory::AsymmetricDeduction => {}
        }

        pool.choose(&mut rng).copied().unwrap_or(Self::None)
    }

    /// Simulation speed multiplier applied to `game.update(dt * time_scale)`.
    pub fn time_scale(self) -> f32 {
        match self {
            Self::TurboMode => 1.45,
            Self::SlowMoMode => 0.68,
            Self::BlitzRound => 1.20,
            _ => 1.0,
        }
    }

    /// Round duration multiplier applied to `phase_timer`.
    pub fn duration_scale(self) -> f32 {
        match self {
            Self::BlitzRound => 0.60,
            _ => 1.0,
        }
    }

    /// Transforms incoming phone JSON payloads for input-altering variants (e.g. Mirror Controls).
    pub fn transform_input(self, json: &serde_json::Value) -> serde_json::Value {
        if self != Self::MirrorControls {
            return json.clone();
        }
        let mut out = json.clone();
        if let Some(obj) = out.as_object_mut() {
            if let Some(dx) = obj.get("dx").and_then(|v| v.as_f64()) {
                obj.insert("dx".into(), serde_json::Value::from(-dx));
            }
            if let Some(dy) = obj.get("dy").and_then(|v| v.as_f64()) {
                obj.insert("dy".into(), serde_json::Value::from(-dy));
            }
        }
        out
    }

    /// Compact HUD badge displayed beside the round timer during gameplay.
    pub fn short_tag(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::DoublePoints => Some("2x POINTS"),
            Self::ReversedResults => Some("OPPOSITE DAY"),
            Self::ComebackBonus => Some("UNDERDOG +75"),
            Self::WinnerTakesAll => Some("WINNER TAKES ALL"),
            Self::LeaderBounty => Some("LEADER BOUNTY +70"),
            Self::RobinHood => Some("ROBIN HOOD 1.5x"),
            Self::TurboMode => Some("TURBO 1.45x"),
            Self::SlowMoMode => Some("SLOW-MO 0.68x"),
            Self::MirrorControls => Some("MIRROR STICK!"),
            Self::BlitzRound => Some("BLITZ 1.5x"),
        }
    }

    pub fn banner(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::None => None,
            Self::DoublePoints => Some(("CHAOS: DOUBLE POINTS!", "All round points are doubled!")),
            Self::ReversedResults => Some((
                "CHAOS: OPPOSITE DAY!",
                "Round rankings are REVERSED — worst gets best!",
            )),
            Self::ComebackBonus => Some((
                "CHAOS: UNDERDOG BOOST!",
                "Last-place player(s) get +75 bonus points!",
            )),
            Self::WinnerTakesAll => Some((
                "CHAOS: WINNER TAKES ALL!",
                "Only #1 keeps their points (+80 jackpot) — everyone else gets 0!",
            )),
            Self::LeaderBounty => Some((
                "CHAOS: LEADER BOUNTY!",
                "Outscore the current match leader to claim +70 bounty points!",
            )),
            Self::RobinHood => Some((
                "CHAOS: ROBIN HOOD!",
                "Bottom half of the leaderboard earns 1.5x points this round!",
            )),
            Self::TurboMode => Some((
                "VARIANT: TURBO 1.45x!",
                "Everything runs 45% faster — hold on tight!",
            )),
            Self::SlowMoMode => Some((
                "VARIANT: MATRIX SLOW-MO!",
                "Bullet-time physics at 0.68x speed — surgical precision!",
            )),
            Self::MirrorControls => Some((
                "VARIANT: MIRROR WORLD!",
                "Your thumbstick is INVERTED (left=right, up=down)!",
            )),
            Self::BlitzRound => Some((
                "VARIANT: BLITZ ROUND!",
                "60% timer, 1.2x speed, and 1.5x points — pure sprint!",
            )),
        }
    }
}

/// Applies the active round's ChaosModifier to raw microgame scores.
pub fn apply_chaos_modifier(
    modifier: ChaosModifier,
    raw_scores: &[(PlayerId, i32)],
    players: &[Player],
) -> Vec<(PlayerId, i32)> {
    match modifier {
        ChaosModifier::None
        | ChaosModifier::TurboMode
        | ChaosModifier::SlowMoMode
        | ChaosModifier::MirrorControls => raw_scores.to_vec(),
        ChaosModifier::DoublePoints => raw_scores
            .iter()
            .map(|(id, pts)| (id.clone(), pts * 2))
            .collect(),
        ChaosModifier::BlitzRound => raw_scores
            .iter()
            .map(|(id, pts)| (id.clone(), ((*pts as f32) * 1.5).round() as i32))
            .collect(),
        ChaosModifier::ReversedResults => {
            if raw_scores.len() <= 1 {
                return raw_scores.to_vec();
            }
            let mut by_score = raw_scores.to_vec();
            by_score.sort_by_key(|(_, pts)| *pts);
            let sorted_pts: Vec<i32> = by_score.iter().map(|(_, pts)| *pts).collect();
            by_score
                .into_iter()
                .enumerate()
                .map(|(i, (id, _))| (id, sorted_pts[sorted_pts.len() - 1 - i]))
                .collect()
        }
        ChaosModifier::ComebackBonus => {
            let min_total = players.iter().map(|p| p.total_score).min();
            let mut out = raw_scores.to_vec();
            if let Some(min_score) = min_total {
                for (id, pts) in &mut out {
                    if players
                        .iter()
                        .any(|p| p.id == *id && p.total_score == min_score)
                    {
                        *pts += 75;
                    }
                }
            }
            out
        }
        ChaosModifier::WinnerTakesAll => {
            let max_pts = raw_scores.iter().map(|(_, pts)| *pts).max().unwrap_or(0);
            if max_pts <= 0 {
                return raw_scores.to_vec();
            }
            raw_scores
                .iter()
                .map(|(id, pts)| {
                    if *pts == max_pts {
                        (id.clone(), pts + 80)
                    } else {
                        (id.clone(), 0)
                    }
                })
                .collect()
        }
        ChaosModifier::LeaderBounty => {
            let max_total = players.iter().map(|p| p.total_score).max();
            let leader_ids: Vec<&str> = match max_total {
                Some(mt) => players
                    .iter()
                    .filter(|p| p.total_score == mt)
                    .map(|p| p.id.as_str())
                    .collect(),
                None => Vec::new(),
            };
            let leader_round_score = raw_scores
                .iter()
                .filter(|(id, _)| leader_ids.contains(&id.as_str()))
                .map(|(_, pts)| *pts)
                .max()
                .unwrap_or(0);
            raw_scores
                .iter()
                .map(|(id, pts)| {
                    let is_leader = leader_ids.contains(&id.as_str());
                    if !is_leader && *pts > leader_round_score {
                        (id.clone(), pts + 70)
                    } else {
                        (id.clone(), *pts)
                    }
                })
                .collect()
        }
        ChaosModifier::RobinHood => {
            if players.len() <= 1 {
                return raw_scores.to_vec();
            }
            let mut totals: Vec<i32> = players.iter().map(|p| p.total_score).collect();
            totals.sort_unstable();
            let median = totals[totals.len() / 2];
            raw_scores
                .iter()
                .map(|(id, pts)| {
                    let is_underdog = players
                        .iter()
                        .any(|p| p.id == *id && p.total_score < median);
                    if is_underdog {
                        (id.clone(), ((*pts as f32) * 1.5).round() as i32)
                    } else {
                        (id.clone(), *pts)
                    }
                })
                .collect()
        }
    }
}

const FALLBACK_PROMPTS: &str = include_str!("../assets/prompts.txt");

/// Vivid player colors (TV RGB + phone CSS hex).
pub const PALETTE: &[((f32, f32, f32), &str)] = &[
    ((0.91, 0.30, 0.24), "#e74c3c"), // Red
    ((0.20, 0.60, 0.86), "#3498db"), // Blue
    ((0.18, 0.80, 0.44), "#2ecc71"), // Green
    ((0.95, 0.77, 0.06), "#f1c40f"), // Yellow
    ((0.61, 0.35, 0.71), "#9b59b6"), // Purple
    ((0.90, 0.49, 0.13), "#e67e22"), // Orange
    ((0.10, 0.74, 0.61), "#1abc9c"), // Teal
    ((0.95, 0.40, 0.65), "#f266a6"), // Pink
    ((0.55, 0.82, 0.25), "#8cd140"), // Lime
    ((0.35, 0.75, 0.95), "#59bff2"), // Sky
];

pub fn palette_color(idx: usize) -> Color {
    let ((r, g, b), _) = PALETTE[idx % PALETTE.len()];
    Color::srgb(r, g, b)
}

pub fn palette_hex(idx: usize) -> &'static str {
    PALETTE[idx % PALETTE.len()].1
}

pub fn palette_rgb(idx: usize) -> (f32, f32, f32) {
    PALETTE[idx % PALETTE.len()].0
}

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GameState {
    #[default]
    Lobby,
    Intro,
    Playing,
    Results,
    Final,
}

#[derive(Debug, Clone, Default)]
pub struct AwardStats {
    pub fastest_reaction_ms: Option<u32>,
    pub votes_received: u32,
    pub total_hold_secs: f32,
    pub red_light_caught: u32,
    pub shake_energy: f32,
    pub kos: u32,
    pub laser_hits: u32,
    pub best_timing_err_ms: Option<u32>,
    pub fooled_count: u32,
}

#[derive(Debug, Clone)]
pub struct Award {
    pub title: &'static str,
    pub winner_name: String,
    pub detail: String,
    pub color_idx: usize,
}

#[derive(Debug, Clone)]
pub struct Player {
    pub id: PlayerId,
    pub name: String,
    pub color_idx: usize,
    pub connected: bool,
    pub is_bot: bool,
    pub sensors: SensorCaps,
    pub total_score: i32,
    pub last_round_score: i32,
    pub stats: AwardStats,
}

/// Lightweight read-only view of a player passed to microgames.
#[derive(Debug, Clone)]
pub struct PlayerSnapshot {
    pub id: PlayerId,
    pub name: String,
    pub color_rgb: (f32, f32, f32),
    pub color_hex: &'static str,
    pub connected: bool,
}

#[derive(Resource, Default)]
pub struct Players {
    pub list: Vec<Player>,
    pub version: u64,
}

impl Players {
    /// Adds a new player or reconnects an existing player with the same id.
    pub fn upsert_join(&mut self, id: PlayerId, name: String) -> &Player {
        self.version = self.version.wrapping_add(1);
        if let Some(pos) = self.list.iter().position(|p| p.id == id) {
            self.list[pos].name = name;
            self.list[pos].connected = true;
            return &self.list[pos];
        }
        let color_idx = self.list.len();
        self.list.push(Player {
            id,
            name,
            color_idx,
            connected: true,
            is_bot: false,
            sensors: SensorCaps::default(),
            total_score: 0,
            last_round_score: 0,
            stats: AwardStats::default(),
        });
        &self.list[self.list.len() - 1]
    }

    /// Synchronizes AI bot players in the roster to match `count` and `skill`.
    pub fn sync_bots(&mut self, count: usize, skill: crate::config::BotSkill) {
        let count = count.min(6);
        let existing_bots: Vec<(String, String)> = self
            .list
            .iter()
            .filter(|p| p.is_bot)
            .map(|p| (p.id.clone(), p.name.clone()))
            .collect();
        let desired: Vec<(String, String)> = (1..=count)
            .map(|i| (format!("bot-{i}"), format!("BOT-{i} [{}]", skill.label())))
            .collect();
        if existing_bots == desired {
            return;
        }
        self.list.retain(|p| !p.is_bot);
        for (id, name) in desired {
            let color_idx = self.list.len();
            self.list.push(Player {
                id,
                name,
                color_idx,
                connected: true,
                is_bot: true,
                sensors: SensorCaps::default(),
                total_score: 0,
                last_round_score: 0,
                stats: AwardStats::default(),
            });
        }
        self.version = self.version.wrapping_add(1);
    }

    pub fn update_sensors(&mut self, id: &str, caps: SensorCaps) {
        if let Some(p) = self.list.iter_mut().find(|p| p.id == id)
            && p.sensors != caps
        {
            p.sensors = caps;
            self.version = self.version.wrapping_add(1);
        }
    }

    pub fn mark_left(&mut self, id: &str) {
        if let Some(p) = self.list.iter_mut().find(|p| p.id == id) {
            p.connected = false;
            self.version = self.version.wrapping_add(1);
        }
    }

    pub fn remove_offline(&mut self) {
        let before = self.list.len();
        self.list.retain(|p| p.connected);
        if self.list.len() != before {
            self.version = self.version.wrapping_add(1);
        }
    }

    pub fn connected_count(&self) -> usize {
        self.list.iter().filter(|p| p.connected).count()
    }

    pub fn snapshots(&self) -> Vec<PlayerSnapshot> {
        self.list
            .iter()
            .map(|p| PlayerSnapshot {
                id: p.id.clone(),
                name: p.name.clone(),
                color_rgb: palette_rgb(p.color_idx),
                color_hex: palette_hex(p.color_idx),
                connected: p.connected,
            })
            .collect()
    }

    pub fn apply_round_scores(&mut self, scores: &[(PlayerId, i32)]) {
        for p in &mut self.list {
            p.last_round_score = 0;
        }
        for (id, pts) in scores {
            if let Some(p) = self.list.iter_mut().find(|p| p.id == *id) {
                p.last_round_score = *pts;
                p.total_score += *pts;
            }
        }
        self.version = self.version.wrapping_add(1);
    }

    pub fn apply_stat_deltas(&mut self, deltas: &[PlayerStatDelta]) {
        for d in deltas {
            if let Some(p) = self.list.iter_mut().find(|p| p.id == d.id) {
                if let Some(ms) = d.fastest_reaction_ms {
                    p.stats.fastest_reaction_ms = Some(
                        p.stats
                            .fastest_reaction_ms
                            .map(|prev| prev.min(ms))
                            .unwrap_or(ms),
                    );
                }
                p.stats.votes_received += d.votes_received;
                p.stats.total_hold_secs += d.hold_secs;
                p.stats.red_light_caught += d.red_light_caught;
                p.stats.shake_energy += d.shake_energy;
                p.stats.kos += d.kos;
                p.stats.laser_hits += d.laser_hits;
                p.stats.fooled_count += d.fooled_count;
                if let Some(err) = d.best_timing_err_ms {
                    p.stats.best_timing_err_ms = Some(
                        p.stats
                            .best_timing_err_ms
                            .map(|prev| prev.min(err))
                            .unwrap_or(err),
                    );
                }
            }
        }
    }

    pub fn reset_scores(&mut self) {
        for p in &mut self.list {
            p.total_score = 0;
            p.last_round_score = 0;
            p.stats = AwardStats::default();
        }
        // Drop disconnected players when starting a brand new match.
        self.list.retain(|p| p.connected);
        self.version = self.version.wrapping_add(1);
    }

    pub fn sorted_by_score(&self) -> Vec<&Player> {
        let mut refs: Vec<&Player> = self.list.iter().collect();
        refs.sort_by(|a, b| {
            b.total_score
                .cmp(&a.total_score)
                .then_with(|| a.name.cmp(&b.name))
        });
        refs
    }
}

/// Computes fun end-of-night superlative awards from accumulated match stats.
pub fn compute_awards(players: &[Player]) -> Vec<Award> {
    let mut awards = Vec::new();

    if let Some(best) = players
        .iter()
        .filter_map(|p| p.stats.fastest_reaction_ms.map(|ms| (p, ms)))
        .min_by_key(|(_, ms)| *ms)
    {
        awards.push(Award {
            title: "FASTEST FINGER",
            winner_name: best.0.name.clone(),
            detail: format!("{}ms in Color Liar", best.1),
            color_idx: best.0.color_idx,
        });
    }

    if let Some(best) = players
        .iter()
        .filter(|p| p.stats.votes_received > 0)
        .max_by_key(|p| p.stats.votes_received)
    {
        let n = best.stats.votes_received;
        let word = if n == 1 { "vote" } else { "votes" };
        awards.push(Award {
            title: "MOST VOTED CRIMINAL",
            winner_name: best.name.clone(),
            detail: format!("Targeted with {n} {word}"),
            color_idx: best.color_idx,
        });
    }

    if let Some(best) = players
        .iter()
        .filter(|p| p.stats.total_hold_secs > 0.1)
        .max_by(|a, b| a.stats.total_hold_secs.total_cmp(&b.stats.total_hold_secs))
    {
        awards.push(Award {
            title: "IRON THUMB",
            winner_name: best.name.clone(),
            detail: format!("{:.1}s held on Green Light", best.stats.total_hold_secs),
            color_idx: best.color_idx,
        });
    }

    if let Some(best) = players
        .iter()
        .filter(|p| p.stats.red_light_caught > 0)
        .max_by_key(|p| p.stats.red_light_caught)
    {
        let n = best.stats.red_light_caught;
        let word = if n == 1 { "time" } else { "times" };
        awards.push(Award {
            title: "TRIGGER HAPPY",
            winner_name: best.name.clone(),
            detail: format!("Caught on Red {n} {word}"),
            color_idx: best.color_idx,
        });
    }

    if let Some(best) = players
        .iter()
        .filter(|p| p.stats.shake_energy > 0.5)
        .max_by(|a, b| a.stats.shake_energy.total_cmp(&b.stats.shake_energy))
    {
        awards.push(Award {
            title: "HUMAN PAINT MIXER",
            winner_name: best.name.clone(),
            detail: format!("{:.0} PWR shake energy", best.stats.shake_energy * 10.0),
            color_idx: best.color_idx,
        });
    }

    if let Some(best) = players
        .iter()
        .filter(|p| p.stats.kos > 0)
        .max_by_key(|p| p.stats.kos)
    {
        let n = best.stats.kos;
        let word = if n == 1 { "KO" } else { "KOs" };
        awards.push(Award {
            title: "RING BULLY",
            winner_name: best.name.clone(),
            detail: format!("{n} {word} in Bumper Arena"),
            color_idx: best.color_idx,
        });
    }

    if let Some(best) = players
        .iter()
        .filter(|p| p.stats.laser_hits > 0)
        .max_by_key(|p| p.stats.laser_hits)
    {
        let n = best.stats.laser_hits;
        let word = if n == 1 { "hit" } else { "hits" };
        awards.push(Award {
            title: "SHARPSHOOTER",
            winner_name: best.name.clone(),
            detail: format!("{n} laser {word}"),
            color_idx: best.color_idx,
        });
    }

    if let Some((best, err_ms)) = players
        .iter()
        .filter_map(|p| p.stats.best_timing_err_ms.map(|e| (p, e)))
        .min_by_key(|(_, e)| *e)
    {
        awards.push(Award {
            title: "HUMAN STOPWATCH",
            winner_name: best.name.clone(),
            detail: format!("Off by only {err_ms}ms in Blind Timer"),
            color_idx: best.color_idx,
        });
    }

    if let Some(best) = players
        .iter()
        .filter(|p| p.stats.fooled_count > 0)
        .max_by_key(|p| p.stats.fooled_count)
    {
        let n = best.stats.fooled_count;
        let word = if n == 1 { "friend" } else { "friends" };
        awards.push(Award {
            title: "MASTER LIAR",
            winner_name: best.name.clone(),
            detail: format!("Fooled {n} {word} in Fake News"),
            color_idx: best.color_idx,
        });
    }

    awards
}

/// Prompt deck loaded from `assets/prompts.txt` at startup.
#[derive(Resource)]
pub struct PromptBank {
    all: Vec<String>,
    deck: Vec<String>,
}

impl PromptBank {
    pub fn load() -> Self {
        let raw = match std::fs::read_to_string("assets/prompts.txt") {
            Ok(s) => s,
            Err(_) => FALLBACK_PROMPTS.to_string(),
        };
        let all: Vec<String> = raw
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(ToString::to_string)
            .collect();
        let mut bank = Self {
            all,
            deck: Vec::new(),
        };
        bank.refill();
        bank
    }

    fn refill(&mut self) {
        self.deck = self.all.clone();
        self.deck.shuffle(&mut rand::rng());
    }

    pub fn next_prompt(&mut self) -> Option<String> {
        if self.deck.is_empty() && !self.all.is_empty() {
            self.refill();
        }
        self.deck.pop()
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }
}

/// Outgoing phone messages queued by game systems and flushed once per frame.
#[derive(Resource, Default)]
pub struct Outbox {
    pub queue: Vec<Outgoing>,
    pub per_player: HashMap<PlayerId, ServerMsg>,
    pub broadcast_state: Option<ServerMsg>,
}

impl Outbox {
    pub fn send_to(&mut self, id: PlayerId, msg: ServerMsg) {
        self.per_player.insert(id.clone(), msg.clone());
        self.queue.push(Outgoing::To(id, msg.to_json()));
    }

    pub fn broadcast(&mut self, msg: ServerMsg) {
        self.per_player.clear();
        self.broadcast_state = Some(msg.clone());
        self.queue.push(Outgoing::Broadcast(msg.to_json()));
    }

    /// Re-syncs a freshly joined or reconnected phone with its name, color, and current screen.
    pub fn sync_player(&mut self, player: &Player) {
        let mut msg = self
            .per_player
            .get(&player.id)
            .cloned()
            .or_else(|| self.broadcast_state.clone())
            .unwrap_or_else(|| ServerMsg::wait("You're in! Look at the TV."));
        msg.name = Some(player.name.clone());
        msg.color = Some(palette_hex(player.color_idx).to_string());
        self.queue
            .push(Outgoing::To(player.id.clone(), msg.to_json()));
    }
}

/// Global pause flag (freezes timers & gameplay updates when `Esc` is pressed mid-match).
#[derive(Resource, Default)]
pub struct PauseState {
    pub paused: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LobbyMenuTab {
    #[default]
    Settings,
    Games,
}

/// Interactive Lobby console menu state (Match Settings + Minigame & Playlist Picker).
#[derive(Resource, Default)]
pub struct LobbyMenuState {
    pub open: bool,
    pub tab: LobbyMenuTab,
    pub settings_cursor: usize,
    pub game_cursor: usize,
    pub version: u64,
    // Key-repeat hold timers (seconds) for rapid arrow scrolling.
    pub hold_up: f32,
    pub hold_down: f32,
    pub hold_left: f32,
    pub hold_right: f32,
}

/// Manages round order, round index, and phase timers.
#[derive(Resource)]
pub struct RoundManager {
    pub queue: Vec<MicrogameKind>,
    pub round_index: usize,
    pub total_rounds: usize,
    pub chaos_enabled: bool,
    pub current_kind: Option<MicrogameKind>,
    pub current_modifier: ChaosModifier,
    pub phase_timer: f32,
    pub last_game_name: String,
    pub last_round_scores: Vec<(PlayerId, i32)>,
}

impl Default for RoundManager {
    fn default() -> Self {
        Self {
            queue: Vec::new(),
            round_index: 0,
            total_rounds: DEFAULT_ROUNDS,
            chaos_enabled: true,
            current_kind: None,
            current_modifier: ChaosModifier::None,
            phase_timer: 0.0,
            last_game_name: String::new(),
            last_round_scores: Vec::new(),
        }
    }
}

/// Sampling weight for Traditional Roulette mode: strongly favors never-played games,
/// smoothly decaying as a game is played more often.
pub fn roulette_weight(play_count: u32) -> f64 {
    16.0 / ((play_count as f64) + 1.0).powi(2)
}

impl RoundManager {
    /// Builds a match queue using weighted random sampling without replacement
    /// that strongly favors never-played and least-played minigames.
    pub fn start_new_match_weighted(
        &mut self,
        total_rounds: usize,
        mut pool: Vec<MicrogameKind>,
        play_history: &HashMap<String, u32>,
        chaos_enabled: bool,
    ) {
        if pool.is_empty() {
            pool = MicrogameKind::all();
        }
        let mut rng = rand::rng();
        let mut queue = Vec::with_capacity(total_rounds);
        let mut virtual_counts: HashMap<MicrogameKind, u32> = pool
            .iter()
            .map(|&k| (k, play_history.get(k.name()).copied().unwrap_or(0)))
            .collect();

        while queue.len() < total_rounds {
            let mut remaining = pool.clone();
            while !remaining.is_empty() && queue.len() < total_rounds {
                let total_w: f64 = remaining
                    .iter()
                    .map(|k| roulette_weight(virtual_counts.get(k).copied().unwrap_or(0)))
                    .sum();
                let mut roll = rng.random_range(0.0..total_w.max(1e-6));
                let mut pick_idx = remaining.len() - 1;
                for (i, k) in remaining.iter().enumerate() {
                    let w = roulette_weight(virtual_counts.get(k).copied().unwrap_or(0));
                    if roll <= w {
                        pick_idx = i;
                        break;
                    }
                    roll -= w;
                }
                let chosen = remaining.swap_remove(pick_idx);
                *virtual_counts.entry(chosen).or_insert(0) += 1;
                queue.push(chosen);
            }
        }
        self.start_custom_queue(queue, chaos_enabled);
    }

    /// Starts a match with an explicit ordered sequence of minigames (Single Game or Custom Playlist).
    pub fn start_custom_queue(&mut self, queue: Vec<MicrogameKind>, chaos_enabled: bool) {
        let queue = if queue.is_empty() {
            vec![MicrogameKind::SwordDuel]
        } else {
            queue
        };
        self.total_rounds = queue.len();
        self.queue = queue;
        self.round_index = 0;
        self.chaos_enabled = chaos_enabled;
        self.current_kind = None;
        self.current_modifier = ChaosModifier::None;
        self.phase_timer = 0.0;
        self.last_game_name.clear();
        self.last_round_scores.clear();
    }

    #[cfg(test)]
    pub fn start_new_match(
        &mut self,
        total_rounds: usize,
        pool: Vec<MicrogameKind>,
        chaos_enabled: bool,
    ) {
        self.start_new_match_weighted(total_rounds, pool, &HashMap::new(), chaos_enabled);
    }

    /// Pops the next microgame kind for the upcoming round, or None if the match is over.
    pub fn advance_round(&mut self) -> Option<MicrogameKind> {
        if self.round_index >= self.queue.len() {
            self.current_kind = None;
            self.current_modifier = ChaosModifier::None;
            return None;
        }
        let kind = self.queue[self.round_index];
        self.round_index += 1;
        self.current_kind = Some(kind);
        self.current_modifier = if self.chaos_enabled {
            ChaosModifier::roll(self.round_index, kind)
        } else {
            ChaosModifier::None
        };
        Some(kind)
    }

    pub fn has_more_rounds(&self) -> bool {
        self.round_index < self.queue.len()
    }
}

/// Holds the currently running microgame instance.
#[derive(Resource, Default)]
pub struct ActiveGame {
    pub game: Option<Box<dyn Microgame>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_join_reconnect_scoring_and_awards() {
        let mut players = Players::default();
        players.upsert_join("p1".into(), "Alice".into());
        players.upsert_join("p2".into(), "Bob".into());
        assert_eq!(players.connected_count(), 2);

        players.mark_left("p1");
        assert_eq!(players.connected_count(), 1);

        let p = players.upsert_join("p1".into(), "Alice2".into());
        assert_eq!(p.color_idx, 0);
        assert_eq!(p.name, "Alice2");
        assert!(p.connected);

        players.apply_round_scores(&[("p2".into(), 100), ("p1".into(), 50)]);
        players.apply_stat_deltas(&[
            PlayerStatDelta {
                id: "p1".into(),
                fastest_reaction_ms: Some(320),
                votes_received: 2,
                hold_secs: 4.5,
                red_light_caught: 0,
                shake_energy: 0.0,
                kos: 0,
                laser_hits: 0,
                best_timing_err_ms: None,
                fooled_count: 0,
            },
            PlayerStatDelta {
                id: "p2".into(),
                fastest_reaction_ms: Some(500),
                votes_received: 1,
                hold_secs: 2.0,
                red_light_caught: 1,
                shake_energy: 0.0,
                kos: 0,
                laser_hits: 0,
                best_timing_err_ms: None,
                fooled_count: 0,
            },
        ]);

        let awards = compute_awards(&players.list);
        assert_eq!(awards.len(), 4);
        assert_eq!(awards[0].title, "FASTEST FINGER");
        assert_eq!(awards[0].winner_name, "Alice2");
        assert_eq!(awards[1].title, "MOST VOTED CRIMINAL");
        assert_eq!(awards[1].winner_name, "Alice2");
    }

    #[test]
    fn prompts_load_all_forty() {
        let mut bank = PromptBank::load();
        assert_eq!(bank.len(), 40);
        assert!(bank.next_prompt().is_some());
    }

    #[test]
    fn round_manager_advances_expected_rounds() {
        let mut rm = RoundManager::default();
        rm.start_new_match(3, MicrogameKind::all(), true);
        assert!(rm.advance_round().is_some());
        assert!(rm.advance_round().is_some());
        assert!(rm.advance_round().is_some());
        assert!(rm.advance_round().is_none());
    }

    #[test]
    fn chaos_modifiers_transform_scores() {
        let mut players = Players::default();
        players.upsert_join("p1".into(), "Alice".into());
        players.upsert_join("p2".into(), "Bob".into());
        players.apply_round_scores(&[("p1".into(), 100), ("p2".into(), 20)]);

        let raw = vec![("p1".into(), 80), ("p2".into(), 10)];

        let doubled: HashMap<_, _> =
            apply_chaos_modifier(ChaosModifier::DoublePoints, &raw, &players.list)
                .into_iter()
                .collect();
        assert_eq!(doubled["p1"], 160);
        assert_eq!(doubled["p2"], 20);

        let reversed: HashMap<_, _> =
            apply_chaos_modifier(ChaosModifier::ReversedResults, &raw, &players.list)
                .into_iter()
                .collect();
        assert_eq!(reversed["p1"], 10);
        assert_eq!(reversed["p2"], 80);

        let comeback: HashMap<_, _> =
            apply_chaos_modifier(ChaosModifier::ComebackBonus, &raw, &players.list)
                .into_iter()
                .collect();
        assert_eq!(comeback["p1"], 80);
        assert_eq!(comeback["p2"], 85); // last place got +75

        let wta: HashMap<_, _> =
            apply_chaos_modifier(ChaosModifier::WinnerTakesAll, &raw, &players.list)
                .into_iter()
                .collect();
        assert_eq!(wta["p1"], 160); // 80 + 80 jackpot
        assert_eq!(wta["p2"], 0);

        let raw_upset = vec![("p1".into(), 40), ("p2".into(), 90)];
        let bounty: HashMap<_, _> =
            apply_chaos_modifier(ChaosModifier::LeaderBounty, &raw_upset, &players.list)
                .into_iter()
                .collect();
        assert_eq!(bounty["p1"], 40);
        assert_eq!(bounty["p2"], 160); // beat leader p1 -> +70 bounty

        let robin: HashMap<_, _> =
            apply_chaos_modifier(ChaosModifier::RobinHood, &raw, &players.list)
                .into_iter()
                .collect();
        assert_eq!(robin["p1"], 80);
        assert_eq!(robin["p2"], 15); // 10 * 1.5

        let blitz: HashMap<_, _> =
            apply_chaos_modifier(ChaosModifier::BlitzRound, &raw, &players.list)
                .into_iter()
                .collect();
        assert_eq!(blitz["p1"], 120);
        assert_eq!(blitz["p2"], 15);

        let mirrored = ChaosModifier::MirrorControls
            .transform_input(&serde_json::json!({"dx": 0.75, "dy": -0.5, "dash": true}));
        assert_eq!(mirrored["dx"].as_f64(), Some(-0.75));
        assert_eq!(mirrored["dy"].as_f64(), Some(0.5));
        assert_eq!(mirrored["dash"].as_bool(), Some(true));
    }

    #[test]
    fn weighted_roulette_strongly_favors_unplayed_games() {
        let mut history = HashMap::new();
        let pool = vec![
            MicrogameKind::SwordDuel,
            MicrogameKind::QuicksandPit,
            MicrogameKind::ColorLiar,
            MicrogameKind::BumperArena,
        ];
        // Mark 3 games as heavily played, leave QuicksandPit never played!
        history.insert(MicrogameKind::SwordDuel.name().to_string(), 8);
        history.insert(MicrogameKind::ColorLiar.name().to_string(), 8);
        history.insert(MicrogameKind::BumperArena.name().to_string(), 8);

        let mut picked_unplayed = 0usize;
        for _ in 0..80 {
            let mut rm = RoundManager::default();
            rm.start_new_match_weighted(1, pool.clone(), &history, false);
            if rm.advance_round() == Some(MicrogameKind::QuicksandPit) {
                picked_unplayed += 1;
            }
        }
        // Weight of unplayed (16.0) vs 3 played-8-times (3 * 16/81 = 0.59): > 96% expected!
        assert!(
            picked_unplayed >= 65,
            "expected unplayed game to be picked almost every time, got {picked_unplayed}/80"
        );
    }

    #[test]
    fn sync_bots_adds_and_updates_without_touching_humans() {
        let mut players = Players::default();
        players.upsert_join("h1".into(), "Alice".into());
        players.sync_bots(3, crate::config::BotSkill::Hard);
        assert_eq!(players.list.len(), 4);
        assert_eq!(players.list.iter().filter(|p| p.is_bot).count(), 3);
        players.sync_bots(1, crate::config::BotSkill::Pro);
        assert_eq!(players.list.len(), 2);
        assert!(players.list[1].name.contains("PRO"));
    }
}
