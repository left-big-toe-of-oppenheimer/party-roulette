//! Reflex & Timing Pack: 6 fast-reaction & rhythm microgames.
//! 19. QuickDraw    — Wild West standoff: wait for DRAW!, early tap = FOUL!
//! 20. ButtonMash   — 10-second turbo button-mashing race
//! 21. OddOneOut    — 5 rounds: tap the 1 word that doesn't belong
//! 22. SimonReverse — Watch 4 flashing colors, tap them back in REVERSE order
//! 23. RhythmTap    — 6 rhythmic beats: tap right on the golden BEAT window
//! 24. DontBlink    — Tap ONLY when GOLD STAR! flashes; decoys penalize

use std::collections::{HashMap, HashSet};

use rand::RngExt;
use rand::seq::SliceRandom;

use crate::games::{Microgame, PlayerStatDelta, TvEntry, TvSpotlight, TvView};
use crate::net::{Choice, PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const FOUR_COLORS: [(&str, &str, (f32, f32, f32)); 4] = [
    ("RED", "#e74c3c", (0.91, 0.30, 0.24)),
    ("BLUE", "#3498db", (0.20, 0.60, 0.86)),
    ("GREEN", "#2ecc71", (0.18, 0.80, 0.44)),
    ("YELLOW", "#f1c40f", (0.95, 0.77, 0.06)),
];

fn color_choices() -> Vec<Choice> {
    FOUR_COLORS
        .iter()
        .enumerate()
        .map(|(i, &(name, hex, _))| Choice {
            id: i.to_string(),
            label: name.to_string(),
            color: Some(hex.to_string()),
        })
        .collect()
}

// ===========================================================================
// 19. QUICK DRAW (Wild West Reaction)
// ===========================================================================

#[derive(Debug, Clone, Copy)]
enum DrawStatus {
    Waiting,
    Foul,
    Shot { ms: u32, pts: i32 },
}

pub struct QuickDraw {
    wait_secs: f32,
    elapsed: f32,
    drawn: bool,
    draw_elapsed: f32,
    expected: HashSet<PlayerId>,
    status: HashMap<PlayerId, DrawStatus>,
    linger: Option<f32>,
}

impl QuickDraw {
    pub fn new() -> Self {
        Self {
            wait_secs: 3.5,
            elapsed: 0.0,
            drawn: false,
            draw_elapsed: 0.0,
            expected: HashSet::new(),
            status: HashMap::new(),
            linger: None,
        }
    }
}

impl Default for QuickDraw {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for QuickDraw {
    fn name(&self) -> &'static str {
        "QUICK DRAW"
    }
    fn phone_mode(&self) -> &'static str {
        "hold"
    }
    fn duration_secs(&self) -> f32 {
        12.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.wait_secs = rand::rng().random_range(2.2..=5.2);
        self.elapsed = 0.0;
        self.drawn = false;
        self.draw_elapsed = 0.0;
        self.linger = None;
        self.status.clear();
        self.expected = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();
        for p in players {
            self.status.insert(p.id.clone(), DrawStatus::Waiting);
        }
        outbox.broadcast(ServerMsg::hold(
            "WAIT FOR 'DRAW!' ON THE TV — DON'T TAP EARLY!",
            "FIRE!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, outbox: &mut Outbox) {
        if json.get("down").and_then(|v| v.as_bool()) != Some(true) {
            return;
        }
        let st = self.status.entry(id.clone()).or_insert(DrawStatus::Waiting);
        if !matches!(*st, DrawStatus::Waiting) {
            return;
        }
        if !self.drawn {
            *st = DrawStatus::Foul;
            outbox.send_to(id.clone(), ServerMsg::wait("FOUL!\nYou fired too early!"));
        } else {
            let ms = (self.draw_elapsed * 1000.0).round() as u32;
            let pts = (160.0 - self.draw_elapsed * 90.0)
                .round()
                .clamp(40.0, 160.0) as i32;
            *st = DrawStatus::Shot { ms, pts };
            outbox.send_to(
                id.clone(),
                ServerMsg::wait(format!("BANG! {ms}ms (+{pts} pts)")),
            );
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected.remove(id);
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        self.elapsed += dt;
        if !self.drawn && self.elapsed >= self.wait_secs {
            self.drawn = true;
            self.draw_elapsed = 0.0;
        } else if self.drawn {
            self.draw_elapsed += dt;
        }
        let all_done = !self.expected.is_empty()
            && self
                .expected
                .iter()
                .all(|id| !matches!(self.status.get(id), Some(DrawStatus::Waiting) | None));
        if all_done || (self.drawn && self.draw_elapsed >= 3.0) {
            self.linger = Some(2.2);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Holster up! Check the TV."));
    }
    fn bot_hint(&self) -> crate::games::BotHint {
        crate::games::BotHint::QuickDraw { ready: self.drawn }
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let best_ms = self
            .status
            .values()
            .filter_map(|st| match *st {
                DrawStatus::Shot { ms, .. } => Some(ms),
                _ => None,
            })
            .min();
        self.status
            .iter()
            .map(|(id, st)| match *st {
                DrawStatus::Shot { ms, pts } => {
                    let bonus = if best_ms == Some(ms) { 40 } else { 0 };
                    (id.clone(), pts + bonus)
                }
                _ => (id.clone(), 0),
            })
            .collect()
    }
    fn stats_deltas(&self) -> Vec<PlayerStatDelta> {
        self.status
            .iter()
            .filter_map(|(id, st)| match *st {
                DrawStatus::Shot { ms, .. } => Some(PlayerStatDelta {
                    id: id.clone(),
                    fastest_reaction_ms: Some(ms),
                    ..Default::default()
                }),
                _ => None,
            })
            .collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let (banner_rgb, spot) = if self.drawn {
            (
                (0.14, 0.50, 0.24),
                TvSpotlight {
                    text: "DRAW! TAP NOW!".to_string(),
                    text_rgb: (1.0, 1.0, 1.0),
                    bg_rgb: (0.16, 0.72, 0.34),
                },
            )
        } else {
            (
                (0.42, 0.26, 0.12),
                TvSpotlight {
                    text: "STEADY... WAIT...".to_string(),
                    text_rgb: (0.98, 0.84, 0.22),
                    bg_rgb: (0.20, 0.14, 0.10),
                },
            )
        };
        let entries = players
            .iter()
            .map(|p| match self.status.get(&p.id).copied() {
                Some(DrawStatus::Shot { ms, pts }) => TvEntry {
                    name: p.name.clone(),
                    color_rgb: p.color_rgb,
                    status: format!("{ms}ms  (+{pts} pts!)"),
                    progress: (pts as f32 / 140.0).clamp(0.1, 1.0),
                    active: true,
                    eliminated: false,
                },
                Some(DrawStatus::Foul) => TvEntry {
                    name: p.name.clone(),
                    color_rgb: p.color_rgb,
                    status: "FOUL! Too early!".to_string(),
                    progress: 0.0,
                    active: false,
                    eliminated: true,
                },
                _ => TvEntry {
                    name: p.name.clone(),
                    color_rgb: p.color_rgb,
                    status: "Ready...".to_string(),
                    progress: 0.05,
                    active: false,
                    eliminated: false,
                },
            })
            .collect();
        TvView {
            headline: "QUICK DRAW!".to_string(),
            subtext: "Wait for DRAW! — fastest finger wins, early tap is a FOUL!".to_string(),
            banner_rgb,
            spotlight: Some(spot),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

// ===========================================================================
// 20. BUTTON MASH (10-Second Turbo Sprint)
// ===========================================================================

pub struct ButtonMash {
    taps: HashMap<PlayerId, u32>,
}

impl ButtonMash {
    pub fn new() -> Self {
        Self {
            taps: HashMap::new(),
        }
    }
}

impl Default for ButtonMash {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for ButtonMash {
    fn name(&self) -> &'static str {
        "BUTTON MASH"
    }
    fn phone_mode(&self) -> &'static str {
        "hold"
    }
    fn duration_secs(&self) -> f32 {
        10.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.taps.clear();
        for p in players {
            self.taps.insert(p.id.clone(), 0);
        }
        outbox.broadcast(ServerMsg::hold(
            "MASH THE BUTTON AS FAST AS YOU CAN!",
            "TAP! TAP! TAP!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if json.get("down").and_then(|v| v.as_bool()) == Some(true) {
            *self.taps.entry(id.clone()).or_insert(0) += 1;
        }
    }
    fn update(&mut self, _dt: f32, _outbox: &mut Outbox) -> bool {
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Hands off! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let max_t = self.taps.values().copied().max().unwrap_or(0);
        self.taps
            .iter()
            .map(|(id, &t)| {
                let mut pts = (t as i32 * 3).min(150);
                if max_t > 0 && t == max_t {
                    pts += 50;
                }
                (id.clone(), pts)
            })
            .collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let top = self.taps.values().copied().max().unwrap_or(20).max(20) as f32;
        let entries = players
            .iter()
            .map(|p| {
                let t = self.taps.get(&p.id).copied().unwrap_or(0);
                TvEntry {
                    name: p.name.clone(),
                    color_rgb: p.color_rgb,
                    status: format!("{t} taps"),
                    progress: (t as f32 / top).clamp(0.0, 1.0),
                    active: t > 0,
                    eliminated: false,
                }
            })
            .collect();
        TvView {
            headline: "BUTTON MASH!".to_string(),
            subtext: "10 seconds — mash your phone button as fast as possible!".to_string(),
            banner_rgb: (0.56, 0.24, 0.12),
            spotlight: Some(TvSpotlight {
                text: "MASH! MASH! MASH!".to_string(),
                text_rgb: (0.98, 0.85, 0.20),
                bg_rgb: (0.28, 0.12, 0.10),
            }),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

// ===========================================================================
// 21. ODD ONE OUT (5-Round Category Speed Spotter)
// ===========================================================================

const ODD_SETS: &[(&str, [&str; 4], usize)] = &[
    ("Which is NOT a fruit?", ["APPLE", "BANANA", "CARROT", "GRAPE"], 2),
    ("Which is NOT a planet?", ["MARS", "VENUS", "PLUTO", "SATURN"], 2),
    ("Which is NOT an animal?", ["TIGER", "CACTUS", "EAGLE", "SHARK"], 1),
    ("Which is NOT a country?", ["PARIS", "JAPAN", "BRAZIL", "EGYPT"], 0),
    ("Which is NOT a sport?", ["TENNIS", "SOCCER", "PIANO", "BOXING"], 2),
    ("Which is NOT a drink?", ["COFFEE", "JUICE", "WATER", "BREAD"], 3),
    ("Which is NOT a color?", ["PURPLE", "SILVER", "ORANGE", "CIRCLE"], 3),
    ("Which is NOT a vehicle?", ["TRAIN", "HOUSE", "TRUCK", "PLANE"], 1),
    ("Which is NOT an ocean?", ["PACIFIC", "NILE", "ARCTIC", "INDIAN"], 1),
    ("Which is NOT a season?", ["SPRING", "WINTER", "MONDAY", "AUTUMN"], 2),
];

pub struct OddOneOut {
    deck: Vec<usize>,
    idx: usize,
    elapsed: f32,
    pause: f32,
    expected: HashSet<PlayerId>,
    answered: HashMap<PlayerId, Option<i32>>,
    total: HashMap<PlayerId, i32>,
}

impl OddOneOut {
    pub fn new() -> Self {
        let mut deck: Vec<usize> = (0..ODD_SETS.len()).collect();
        deck.shuffle(&mut rand::rng());
        deck.truncate(5);
        Self {
            deck,
            idx: 0,
            elapsed: 0.0,
            pause: 0.0,
            expected: HashSet::new(),
            answered: HashMap::new(),
            total: HashMap::new(),
        }
    }
    fn push_opts(&self, outbox: &mut Outbox) {
        let (prompt, words, _) = ODD_SETS[self.deck[self.idx]];
        let opts = words
            .iter()
            .enumerate()
            .map(|(i, w)| Choice {
                id: i.to_string(),
                label: (*w).to_string(),
                color: Some(FOUR_COLORS[i].1.to_string()),
            })
            .collect();
        outbox.broadcast(ServerMsg::buttons(prompt, opts));
    }
}

impl Default for OddOneOut {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for OddOneOut {
    fn name(&self) -> &'static str {
        "ODD ONE OUT"
    }
    fn phone_mode(&self) -> &'static str {
        "buttons"
    }
    fn duration_secs(&self) -> f32 {
        26.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        let mut deck: Vec<usize> = (0..ODD_SETS.len()).collect();
        deck.shuffle(&mut rand::rng());
        deck.truncate(5);
        self.deck = deck;
        self.idx = 0;
        self.elapsed = 0.0;
        self.pause = 0.0;
        self.answered.clear();
        self.total.clear();
        self.expected = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();
        for p in players {
            self.total.insert(p.id.clone(), 0);
        }
        self.push_opts(outbox);
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if self.pause > 0.0 || self.answered.contains_key(id) {
            return;
        }
        let Some(c) = json.get("choice").and_then(|v| v.as_u64()) else {
            return;
        };
        let (_, _, odd_idx) = ODD_SETS[self.deck[self.idx]];
        if c as usize == odd_idx {
            let pts = (45.0 - self.elapsed * 8.0).round().clamp(15.0, 45.0) as i32;
            *self.total.entry(id.clone()).or_insert(0) += pts;
            self.answered.insert(id.clone(), Some(pts));
        } else {
            self.answered.insert(id.clone(), None);
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected.remove(id);
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if self.pause > 0.0 {
            self.pause -= dt;
            if self.pause <= 0.0 {
                self.idx += 1;
                if self.idx >= self.deck.len() {
                    return true;
                }
                self.elapsed = 0.0;
                self.answered.clear();
                self.push_opts(outbox);
            }
            return false;
        }
        self.elapsed += dt;
        let all = !self.expected.is_empty()
            && self.expected.iter().all(|id| self.answered.contains_key(id));
        if all || self.elapsed >= 4.0 {
            self.pause = 0.7;
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Round over! Check the TV."));
    }
    fn bot_hint(&self) -> crate::games::BotHint {
        if self.pause > 0.0 || self.idx >= self.deck.len() {
            return crate::games::BotHint::None;
        }
        crate::games::BotHint::Choice {
            correct: ODD_SETS[self.deck[self.idx]].2,
            num_options: 4,
            round_token: self.idx,
        }
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.total.iter().map(|(k, &v)| (k.clone(), v)).collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let (prompt, words, odd_idx) = ODD_SETS[self.deck[self.idx.min(self.deck.len() - 1)]];
        let spot = if self.pause > 0.0 {
            TvSpotlight {
                text: format!("ODD ONE: {}", words[odd_idx]),
                text_rgb: (0.20, 0.88, 0.48),
                bg_rgb: (0.12, 0.16, 0.24),
            }
        } else {
            TvSpotlight {
                text: prompt.to_string(),
                text_rgb: (1.0, 1.0, 1.0),
                bg_rgb: (0.18, 0.16, 0.34),
            }
        };
        let entries = players
            .iter()
            .map(|p| {
                let pts = self.total.get(&p.id).copied().unwrap_or(0);
                let (st, act, bad) = match self.answered.get(&p.id) {
                    Some(Some(g)) => (format!("{pts} pts (+{g}!)"), true, false),
                    Some(None) => (format!("{pts} pts (WRONG!)"), false, true),
                    None => (format!("{pts} pts"), false, false),
                };
                TvEntry {
                    name: p.name.clone(),
                    color_rgb: p.color_rgb,
                    status: st,
                    progress: (pts as f32 / 500.0).clamp(0.0, 1.0),
                    active: act,
                    eliminated: bad,
                }
            })
            .collect();
        TvView {
            headline: format!("ODD ONE OUT  ({}/{})", (self.idx + 1).min(5), 5),
            subtext: "Tap the 1 word that doesn't belong!".to_string(),
            banner_rgb: (0.24, 0.20, 0.48),
            spotlight: Some(spot),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

// ===========================================================================
// 22. SIMON REVERSE (Tap 4 Flashed Colors BACKWARDS!)
// ===========================================================================

#[derive(Debug, Clone, Copy, PartialEq)]
enum RevPhase {
    Showing(f32),
    Input(f32),
    Done(f32),
}

pub struct SimonReverse {
    seq: Vec<usize>,
    phase: RevPhase,
    expected: HashSet<PlayerId>,
    prog: HashMap<PlayerId, (usize, bool, bool, i32)>,
}

impl SimonReverse {
    pub fn new() -> Self {
        let mut rng = rand::rng();
        Self {
            seq: (0..4).map(|_| rng.random_range(0..4)).collect(),
            phase: RevPhase::Showing(0.0),
            expected: HashSet::new(),
            prog: HashMap::new(),
        }
    }
}

impl Default for SimonReverse {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for SimonReverse {
    fn name(&self) -> &'static str {
        "SIMON REVERSE"
    }
    fn phone_mode(&self) -> &'static str {
        "buttons"
    }
    fn duration_secs(&self) -> f32 {
        19.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        let mut rng = rand::rng();
        self.seq = (0..4).map(|_| rng.random_range(0..4)).collect();
        self.phase = RevPhase::Showing(0.0);
        self.prog.clear();
        self.expected = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();
        for p in players {
            self.prog.insert(p.id.clone(), (0, false, false, 0));
        }
        outbox.broadcast(ServerMsg::wait(
            "WATCH 4 COLORS!\nThen tap them BACKWARDS!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, outbox: &mut Outbox) {
        let RevPhase::Input(elapsed) = self.phase else {
            return;
        };
        let Some(c) = json.get("choice").and_then(|v| v.as_u64()) else {
            return;
        };
        let entry = self.prog.entry(id.clone()).or_insert((0, false, false, 0));
        if entry.1 || entry.2 {
            return;
        }
        let rev_idx = self.seq.len().saturating_sub(1 + entry.0);
        if self.seq.get(rev_idx) == Some(&(c as usize)) {
            entry.0 += 1;
            entry.3 += 25;
            if entry.0 >= self.seq.len() {
                entry.2 = true;
                entry.3 += (50.0 - elapsed * 3.0).round().clamp(15.0, 50.0) as i32;
                outbox.send_to(id.clone(), ServerMsg::wait("PERFECT REVERSE 4/4!"));
            }
        } else {
            entry.1 = true;
            outbox.send_to(id.clone(), ServerMsg::wait("WRONG! Remember: BACKWARDS!"));
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected.remove(id);
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        match &mut self.phase {
            RevPhase::Showing(e) => {
                *e += dt;
                if *e >= 4.2 {
                    self.phase = RevPhase::Input(0.0);
                    outbox.broadcast(ServerMsg::buttons(
                        "Tap the 4 colors in REVERSE ORDER!",
                        color_choices(),
                    ));
                }
                false
            }
            RevPhase::Input(e) => {
                *e += dt;
                let all = !self.expected.is_empty()
                    && self
                        .expected
                        .iter()
                        .all(|id| self.prog.get(id).is_some_and(|p| p.1 || p.2));
                if all || *e >= 11.0 {
                    self.phase = RevPhase::Done(1.2);
                }
                false
            }
            RevPhase::Done(l) => {
                *l -= dt;
                *l <= 0.0
            }
        }
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Round over! Check the TV."));
    }
    fn bot_hint(&self) -> crate::games::BotHint {
        crate::games::BotHint::Sequence {
            active: matches!(self.phase, RevPhase::Input(_)),
            steps: self.seq.iter().rev().copied().collect(),
        }
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.prog.iter().map(|(k, v)| (k.clone(), v.3)).collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        match self.phase {
            RevPhase::Showing(e) => {
                let idx = (e / 1.05) as usize;
                let within = e % 1.05;
                let spot = if idx < self.seq.len() && within < 0.78 {
                    let (name, _, rgb) = FOUR_COLORS[self.seq[idx]];
                    TvSpotlight {
                        text: format!("#{}  {name}", idx + 1),
                        text_rgb: (1.0, 1.0, 1.0),
                        bg_rgb: rgb,
                    }
                } else {
                    TvSpotlight {
                        text: "...".to_string(),
                        text_rgb: (0.6, 0.6, 0.7),
                        bg_rgb: (0.10, 0.10, 0.16),
                    }
                };
                TvView {
                    headline: "SIMON REVERSE — WATCH!".to_string(),
                    subtext: "Memorize all 4 — you will tap them BACKWARDS!".to_string(),
                    banner_rgb: (0.34, 0.14, 0.44),
                    spotlight: Some(spot),
                    entries: Vec::new(),
                    gallery: Vec::new(),
                    arena: None,
                }
            }
            _ => {
                let entries = players
                    .iter()
                    .map(|p| {
                        let (step, fail, done, pts) =
                            self.prog.get(&p.id).copied().unwrap_or((0, false, false, 0));
                        TvEntry {
                            name: p.name.clone(),
                            color_rgb: p.color_rgb,
                            status: if done {
                                format!("PERFECT REVERSE! ({pts} pts)")
                            } else if fail {
                                format!("MISSED at {step}/4 ({pts} pts)")
                            } else {
                                format!("Reverse step {step}/4...")
                            },
                            progress: step as f32 / 4.0,
                            active: done,
                            eliminated: fail,
                        }
                    })
                    .collect();
                TvView {
                    headline: "TAP IN REVERSE ORDER!".to_string(),
                    subtext: "Last color FIRST -> first color LAST!".to_string(),
                    banner_rgb: (0.16, 0.36, 0.44),
                    spotlight: Some(TvSpotlight {
                        text: "GO! BACKWARDS!".to_string(),
                        text_rgb: (0.98, 0.85, 0.20),
                        bg_rgb: (0.14, 0.18, 0.28),
                    }),
                    entries,
                    gallery: Vec::new(),
                    arena: None,
                }
            }
        }
    }
}

// ===========================================================================
// 23. RHYTHM TAP (6-Beat Timing Challenge)
// ===========================================================================

pub struct RhythmTap {
    elapsed: f32,
    tapped_beat: HashMap<PlayerId, usize>,
    pts: HashMap<PlayerId, i32>,
    last_grade: HashMap<PlayerId, &'static str>,
}

const BEAT_PERIOD: f32 = 2.0;
const TOTAL_BEATS: usize = 6;

impl RhythmTap {
    pub fn new() -> Self {
        Self {
            elapsed: 0.0,
            tapped_beat: HashMap::new(),
            pts: HashMap::new(),
            last_grade: HashMap::new(),
        }
    }
}

impl Default for RhythmTap {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for RhythmTap {
    fn name(&self) -> &'static str {
        "RHYTHM TAP"
    }
    fn phone_mode(&self) -> &'static str {
        "hold"
    }
    fn duration_secs(&self) -> f32 {
        (TOTAL_BEATS as f32) * BEAT_PERIOD + 1.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.elapsed = 0.0;
        self.tapped_beat.clear();
        self.pts.clear();
        self.last_grade.clear();
        for p in players {
            self.pts.insert(p.id.clone(), 0);
        }
        outbox.broadcast(ServerMsg::hold(
            "Tap right when the TV flashes BEAT! (6 beats)",
            "TAP ON BEAT!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if json.get("down").and_then(|v| v.as_bool()) != Some(true) {
            return;
        }
        let beat_num = ((self.elapsed + BEAT_PERIOD * 0.5) / BEAT_PERIOD).floor() as usize;
        if beat_num == 0 || beat_num > TOTAL_BEATS {
            return;
        }
        if self.tapped_beat.get(id) == Some(&beat_num) {
            return;
        }
        self.tapped_beat.insert(id.clone(), beat_num);
        let target_t = (beat_num as f32) * BEAT_PERIOD;
        let err = (self.elapsed - target_t).abs();
        let (gain, grade) = if err <= 0.16 {
            (35, "PERFECT! +35")
        } else if err <= 0.34 {
            (18, "GOOD +18")
        } else {
            (0, "OFF BEAT!")
        };
        *self.pts.entry(id.clone()).or_insert(0) += gain;
        self.last_grade.insert(id.clone(), grade);
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        self.elapsed += dt;
        self.elapsed >= (TOTAL_BEATS as f32) * BEAT_PERIOD + 0.8
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Beat dropped! Check the TV."));
    }
    fn bot_hint(&self) -> crate::games::BotHint {
        let nearest = ((self.elapsed + BEAT_PERIOD * 0.5) / BEAT_PERIOD).floor() as usize;
        let target_t = (nearest as f32) * BEAT_PERIOD;
        let on_beat =
            (1..=TOTAL_BEATS).contains(&nearest) && (self.elapsed - target_t).abs() <= 0.14;
        crate::games::BotHint::Hold {
            should_hold: on_beat,
            target_secs: None,
        }
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.pts.iter().map(|(k, &v)| (k.clone(), v)).collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let nearest = ((self.elapsed + BEAT_PERIOD * 0.5) / BEAT_PERIOD).floor() as usize;
        let target_t = (nearest as f32) * BEAT_PERIOD;
        let on_beat = (1..=TOTAL_BEATS).contains(&nearest) && (self.elapsed - target_t).abs() <= 0.20;
        let spot = if on_beat {
            TvSpotlight {
                text: format!("BEAT #{nearest} — TAP NOW!"),
                text_rgb: (0.08, 0.08, 0.12),
                bg_rgb: (0.98, 0.84, 0.14),
            }
        } else {
            TvSpotlight {
                text: format!("GET READY... (Beat {}/{TOTAL_BEATS})", nearest.min(TOTAL_BEATS)),
                text_rgb: (0.85, 0.88, 0.95),
                bg_rgb: (0.14, 0.16, 0.28),
            }
        };
        let entries = players
            .iter()
            .map(|p| {
                let pts = self.pts.get(&p.id).copied().unwrap_or(0);
                let g = self.last_grade.get(&p.id).copied().unwrap_or("");
                TvEntry {
                    name: p.name.clone(),
                    color_rgb: p.color_rgb,
                    status: format!("{pts} pts   {g}"),
                    progress: (pts as f32 / 210.0).clamp(0.0, 1.0),
                    active: g.starts_with("PERFECT"),
                    eliminated: g.starts_with("OFF"),
                }
            })
            .collect();
        TvView {
            headline: "RHYTHM TAP!".to_string(),
            subtext: "Tap right when the TV flashes gold on every 2.0s beat!".to_string(),
            banner_rgb: (0.34, 0.18, 0.48),
            spotlight: Some(spot),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

// ===========================================================================
// 24. DON'T BLINK (Spot GOLD STAR Among Rapid Decoys)
// ===========================================================================

const DECOYS: [&str; 4] = ["BLUE SQUARE", "RED CIRCLE", "GREEN TRIANGLE", "PURPLE DIAMOND"];

pub struct DontBlink {
    flash_idx: usize,
    flash_timer: f32,
    is_target: bool,
    label: &'static str,
    tapped_this_flash: HashSet<PlayerId>,
    pts: HashMap<PlayerId, i32>,
}

impl DontBlink {
    pub fn new() -> Self {
        Self {
            flash_idx: 0,
            flash_timer: 0.0,
            is_target: false,
            label: "BLUE SQUARE",
            tapped_this_flash: HashSet::new(),
            pts: HashMap::new(),
        }
    }
    fn roll_flash(&mut self) {
        let mut rng = rand::rng();
        self.flash_idx += 1;
        self.flash_timer = 0.95;
        self.tapped_this_flash.clear();
        self.is_target = rng.random_bool(0.35);
        self.label = if self.is_target {
            "GOLD STAR! TAP!"
        } else {
            DECOYS[rng.random_range(0..DECOYS.len())]
        };
    }
}

impl Default for DontBlink {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for DontBlink {
    fn name(&self) -> &'static str {
        "DON'T BLINK"
    }
    fn phone_mode(&self) -> &'static str {
        "hold"
    }
    fn duration_secs(&self) -> f32 {
        15.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.flash_idx = 0;
        self.pts.clear();
        for p in players {
            self.pts.insert(p.id.clone(), 0);
        }
        self.roll_flash();
        outbox.broadcast(ServerMsg::hold(
            "Tap ONLY when GOLD STAR appears! Decoys lose -20 pts!",
            "TAP ON GOLD STAR!",
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if json.get("down").and_then(|v| v.as_bool()) != Some(true) {
            return;
        }
        if !self.tapped_this_flash.insert(id.clone()) {
            return;
        }
        let e = self.pts.entry(id.clone()).or_insert(0);
        if self.is_target {
            *e += 40;
        } else {
            *e = (*e - 20).max(0);
        }
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        self.flash_timer -= dt;
        if self.flash_timer <= 0.0 {
            self.roll_flash();
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Eyes can rest! Check the TV."));
    }
    fn bot_hint(&self) -> crate::games::BotHint {
        crate::games::BotHint::Hold {
            should_hold: self.is_target,
            target_secs: None,
        }
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.pts.iter().map(|(k, &v)| (k.clone(), v)).collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let spot = if self.is_target {
            TvSpotlight {
                text: self.label.to_string(),
                text_rgb: (0.08, 0.08, 0.12),
                bg_rgb: (0.98, 0.82, 0.14),
            }
        } else {
            TvSpotlight {
                text: self.label.to_string(),
                text_rgb: (1.0, 1.0, 1.0),
                bg_rgb: (0.18, 0.20, 0.34),
            }
        };
        let entries = players
            .iter()
            .map(|p| {
                let pts = self.pts.get(&p.id).copied().unwrap_or(0);
                TvEntry {
                    name: p.name.clone(),
                    color_rgb: p.color_rgb,
                    status: format!("{pts} pts"),
                    progress: (pts as f32 / 200.0).clamp(0.0, 1.0),
                    active: self.tapped_this_flash.contains(&p.id) && self.is_target,
                    eliminated: self.tapped_this_flash.contains(&p.id) && !self.is_target,
                }
            })
            .collect();
        TvView {
            headline: "DON'T BLINK!".to_string(),
            subtext: "Tap ONLY on GOLD STAR (+40) — ignore decoys (-20)!".to_string(),
            banner_rgb: (0.18, 0.24, 0.44),
            spotlight: Some(spot),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn quick_draw_fouls_early_and_scores_after_draw() {
        let mut g = QuickDraw::new();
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
        g.wait_secs = 2.0;
        // p1 fires early -> foul
        g.on_input(&"p1".into(), &json!({"down": true}), &mut out);
        g.update(2.1, &mut out);
        g.on_input(&"p2".into(), &json!({"down": true}), &mut out);
        let sc: HashMap<_, _> = g.scores().into_iter().collect();
        assert_eq!(sc["p1"], 0);
        assert!(sc["p2"] >= 35);
    }
}
