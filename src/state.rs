//! Shared game state, player roster, scoring, awards, prompts, and outgoing message queue.
//! All logic lives in plain functions/methods so it is easy to test.

use std::collections::HashMap;

use bevy::prelude::*;
use rand::RngExt;
use rand::seq::SliceRandom;

use crate::games::{Microgame, MicrogameKind, PlayerStatDelta};
use crate::net::{Outgoing, PlayerId, ServerMsg};

pub const INTRO_SECS: f32 = 7.0;
pub const RESULTS_SECS: f32 = 6.0;
pub const DEFAULT_ROUNDS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChaosModifier {
    #[default]
    None,
    DoublePoints,
    ReversedResults,
    ComebackBonus,
}

impl ChaosModifier {
    pub fn roll(round_index: usize) -> Self {
        // Keep round 1 normal so everyone warms up; 70% chaos on rounds 2+.
        if round_index <= 1 {
            return Self::None;
        }
        let mut rng = rand::rng();
        if !rng.random_bool(0.70) {
            return Self::None;
        }
        match rng.random_range(0..3) {
            0 => Self::DoublePoints,
            1 => Self::ReversedResults,
            _ => Self::ComebackBonus,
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
        ChaosModifier::None => raw_scores.to_vec(),
        ChaosModifier::DoublePoints => raw_scores
            .iter()
            .map(|(id, pts)| (id.clone(), pts * 2))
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
            total_score: 0,
            last_round_score: 0,
            stats: AwardStats::default(),
        });
        &self.list[self.list.len() - 1]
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

impl RoundManager {
    pub fn start_new_match(
        &mut self,
        total_rounds: usize,
        mut pool: Vec<MicrogameKind>,
        chaos_enabled: bool,
    ) {
        if pool.is_empty() {
            pool = MicrogameKind::all();
        }
        let mut rng = rand::rng();
        let mut queue = Vec::with_capacity(total_rounds);
        while queue.len() < total_rounds {
            pool.shuffle(&mut rng);
            for &kind in &pool {
                if queue.len() < total_rounds {
                    queue.push(kind);
                }
            }
        }
        self.queue = queue;
        self.round_index = 0;
        self.total_rounds = total_rounds;
        self.chaos_enabled = chaos_enabled;
        self.current_kind = None;
        self.current_modifier = ChaosModifier::None;
        self.phase_timer = 0.0;
        self.last_game_name.clear();
        self.last_round_scores.clear();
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
            ChaosModifier::roll(self.round_index)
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
    }
}
