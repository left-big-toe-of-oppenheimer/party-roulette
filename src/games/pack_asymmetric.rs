//! Asymmetric & Social Deduction Microgames (6 flagship hidden-role party games):
//! 1. `UndercoverSpy`  — Everyone gets a secret location except 1 SPY; write clues & vote them out!
//! 2. `DefusalManual`  — Co-op Bomb Defusal! Experts see secret manual rules on phones & shout to the Defuser!
//! 3. `WavelengthSync` — 1 Psychic sees a secret spectrum target & writes a clue; everyone guesses the band!
//! 4. `MafiaNight`     — Rapid Night/Day Mafia! Mafia steals, Detective investigates, town votes!
//! 5. `SecretTarget`   — 2D Arena Assassin Ring where every phone secretly names a different rival to tag!
//! 6. `BribeVault`     — 3-round Split / Steal / Shield Prisoner's Dilemma showdown!

use std::collections::{HashMap, HashSet};

use rand::RngExt;

use crate::games::{
    ArenaEntity, BotHint, Microgame, TvArena, TvEntry, TvSpotlight, TvView,
};
use crate::net::{Choice, PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

fn parse_stick(json: &serde_json::Value) -> Option<(f32, f32)> {
    let dx = json.get("dx")?.as_f64()? as f32;
    let dy = json.get("dy")?.as_f64()? as f32;
    if !dx.is_finite() || !dy.is_finite() {
        return None;
    }
    let len = (dx * dx + dy * dy).sqrt();
    if len > 1.0 {
        Some((dx / len, dy / len))
    } else {
        Some((dx, dy))
    }
}

fn is_action(json: &serde_json::Value) -> bool {
    json.get("dash").and_then(|v| v.as_bool()) == Some(true)
}

// ===========================================================================
// 1. UNDERCOVER SPY (Hidden Location + Clue Bluffing + Vote)
// ===========================================================================

const SPY_LOCATIONS: &[&str] = &[
    "SUBMARINE",
    "HAUNTED HOTEL",
    "SPACE STATION",
    "PIRATE SHIP",
    "BANK VAULT",
    "VOLCANO LAIR",
    "CASINO",
    "ZOO",
    "WATER PARK",
    "AIRPLANE",
    "MOVIE SET",
    "DESERT ISLAND",
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum SpyPhase {
    Clues { remaining: f32 },
    Voting { remaining: f32 },
    Reveal { elapsed: f32 },
}

pub struct UndercoverSpy {
    location: &'static str,
    spy_id: Option<PlayerId>,
    players: Vec<PlayerSnapshot>,
    expected: HashSet<PlayerId>,
    clues: HashMap<PlayerId, String>,
    votes: HashMap<PlayerId, PlayerId>,
    phase: SpyPhase,
}

impl UndercoverSpy {
    pub fn new() -> Self {
        let loc = SPY_LOCATIONS[rand::rng().random_range(0..SPY_LOCATIONS.len())];
        Self {
            location: loc,
            spy_id: None,
            players: Vec::new(),
            expected: HashSet::new(),
            clues: HashMap::new(),
            votes: HashMap::new(),
            phase: SpyPhase::Clues { remaining: 13.0 },
        }
    }

    fn enter_voting(&mut self, outbox: &mut Outbox) {
        self.phase = SpyPhase::Voting { remaining: 12.0 };
        for voter in &self.players {
            let options: Vec<Choice> = self
                .players
                .iter()
                .filter(|p| p.id != voter.id || self.players.len() == 1)
                .map(|p| Choice {
                    id: p.id.clone(),
                    label: p.name.clone(),
                    color: Some(p.color_hex.to_string()),
                })
                .collect();
            outbox.send_to(
                voter.id.clone(),
                ServerMsg::vote("Who is the UNDERCOVER SPY?", options),
            );
        }
    }

    fn vote_counts(&self) -> HashMap<PlayerId, u32> {
        let mut counts = HashMap::new();
        for tgt in self.votes.values() {
            *counts.entry(tgt.clone()).or_insert(0) += 1;
        }
        counts
    }

    fn spy_caught(&self) -> bool {
        let Some(spy) = &self.spy_id else {
            return false;
        };
        let counts = self.vote_counts();
        let top = counts.values().copied().max().unwrap_or(0);
        top > 0 && counts.get(spy).copied().unwrap_or(0) == top
    }
}

impl Default for UndercoverSpy {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for UndercoverSpy {
    fn name(&self) -> &'static str {
        "UNDERCOVER SPY"
    }
    fn phone_mode(&self) -> &'static str {
        "text"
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
        self.clues.clear();
        self.votes.clear();
        self.phase = SpyPhase::Clues { remaining: 13.0 };
        self.spy_id = if players.is_empty() {
            None
        } else {
            let idx = rand::rng().random_range(0..players.len());
            Some(players[idx].id.clone())
        };
        for p in players {
            if self.spy_id.as_deref() == Some(p.id.as_str()) {
                outbox.send_to(
                    p.id.clone(),
                    ServerMsg::text("SECRET: YOU ARE THE SPY! Type a vague clue to blend in!"),
                );
            } else {
                outbox.send_to(
                    p.id.clone(),
                    ServerMsg::text(format!(
                        "SECRET LOCATION: {}! Type a 1-3 word clue (don't make it too obvious!)",
                        self.location
                    )),
                );
            }
        }
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, outbox: &mut Outbox) {
        match self.phase {
            SpyPhase::Clues { .. } => {
                if self.clues.contains_key(id) {
                    return;
                }
                let Some(txt) = json.get("text").and_then(|v| v.as_str()) else {
                    return;
                };
                let clean: String = txt.trim().chars().take(28).collect();
                if clean.is_empty() {
                    return;
                }
                self.clues.insert(id.clone(), clean);
                outbox.send_to(id.clone(), ServerMsg::wait("Clue submitted! Watch TV."));
                if !self.expected.is_empty()
                    && self.expected.iter().all(|p| self.clues.contains_key(p))
                {
                    self.enter_voting(outbox);
                }
            }
            SpyPhase::Voting { .. } => {
                if self.votes.contains_key(id) {
                    return;
                }
                let Some(choice) = json.get("choice").and_then(|v| v.as_str()) else {
                    return;
                };
                let valid = self.players.iter().any(|p| p.id == choice)
                    && (choice != id || self.players.len() == 1);
                if !valid {
                    return;
                }
                self.votes.insert(id.clone(), choice.to_string());
                outbox.send_to(id.clone(), ServerMsg::wait("Accusation locked! Watch TV."));
                if !self.expected.is_empty()
                    && self.expected.iter().all(|p| self.votes.contains_key(p))
                {
                    self.phase = SpyPhase::Reveal { elapsed: 0.0 };
                    outbox.broadcast(ServerMsg::wait("SPY REVEAL! Look at the TV!"));
                }
            }
            SpyPhase::Reveal { .. } => {}
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected.remove(id);
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        match &mut self.phase {
            SpyPhase::Clues { remaining } => {
                *remaining -= dt;
                if *remaining <= 0.0 {
                    self.enter_voting(outbox);
                }
                false
            }
            SpyPhase::Voting { remaining } => {
                *remaining -= dt;
                if *remaining <= 0.0 {
                    self.phase = SpyPhase::Reveal { elapsed: 0.0 };
                    outbox.broadcast(ServerMsg::wait("SPY REVEAL! Look at the TV!"));
                }
                false
            }
            SpyPhase::Reveal { elapsed } => {
                *elapsed += dt;
                *elapsed >= 4.0
            }
        }
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Case closed! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let caught = self.spy_caught();
        self.players
            .iter()
            .map(|p| {
                let mut pts = if self.clues.contains_key(&p.id) { 35 } else { 0 };
                let is_spy = self.spy_id.as_deref() == Some(p.id.as_str());
                if is_spy {
                    if !caught {
                        pts += 175;
                    }
                } else {
                    if self.votes.get(&p.id) == self.spy_id.as_ref() {
                        pts += 110;
                    }
                    if caught {
                        pts += 55;
                    }
                }
                (p.id.clone(), pts.min(240))
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        match self.phase {
            SpyPhase::Clues { remaining } => {
                let entries = self
                    .players
                    .iter()
                    .map(|p| TvEntry {
                        name: p.name.clone(),
                        color_rgb: p.color_rgb,
                        status: if self.clues.contains_key(&p.id) {
                            "CLUE LOCKED".to_string()
                        } else {
                            "Typing secret clue...".to_string()
                        },
                        progress: if self.clues.contains_key(&p.id) { 1.0 } else { 0.2 },
                        active: self.clues.contains_key(&p.id),
                        eliminated: false,
                    })
                    .collect();
                TvView {
                    headline: "UNDERCOVER SPY — WRITE CLUES!".to_string(),
                    subtext: format!(
                        "Check your phone privately! One of you is the SPY... ({:.0}s left)",
                        remaining.max(0.0)
                    ),
                    banner_rgb: (0.18, 0.22, 0.36),
                    spotlight: Some(TvSpotlight {
                        text: "SHHH! CHECK YOUR PHONE!".to_string(),
                        text_rgb: (1.0, 0.92, 0.40),
                        bg_rgb: (0.14, 0.16, 0.28),
                    }),
                    entries,
                    gallery: Vec::new(),
                    arena: None,
                }
            }
            SpyPhase::Voting { remaining } => {
                let entries = self
                    .players
                    .iter()
                    .map(|p| TvEntry {
                        name: p.name.clone(),
                        color_rgb: p.color_rgb,
                        status: format!(
                            "Clue: \"{}\"",
                            self.clues.get(&p.id).map(String::as_str).unwrap_or("(silent)")
                        ),
                        progress: if self.votes.contains_key(&p.id) { 1.0 } else { 0.0 },
                        active: self.votes.contains_key(&p.id),
                        eliminated: false,
                    })
                    .collect();
                TvView {
                    headline: "SPOT THE UNDERCOVER SPY!".to_string(),
                    subtext: format!(
                        "Read the clues & vote out the bluff! ({:.0}s left)",
                        remaining.max(0.0)
                    ),
                    banner_rgb: (0.48, 0.18, 0.24),
                    spotlight: None,
                    entries,
                    gallery: Vec::new(),
                    arena: None,
                }
            }
            SpyPhase::Reveal { .. } => {
                let spy_name = self
                    .spy_id
                    .as_ref()
                    .and_then(|sid| self.players.iter().find(|p| p.id == *sid))
                    .map(|p| p.name.as_str())
                    .unwrap_or("Nobody");
                let caught = self.spy_caught();
                let counts = self.vote_counts();
                let entries = self
                    .players
                    .iter()
                    .map(|p| {
                        let is_spy = self.spy_id.as_deref() == Some(p.id.as_str());
                        let v = counts.get(&p.id).copied().unwrap_or(0);
                        TvEntry {
                            name: p.name.clone(),
                            color_rgb: if is_spy { (0.94, 0.22, 0.24) } else { p.color_rgb },
                            status: if is_spy {
                                format!("THE SPY! ({v} votes)")
                            } else {
                                format!("Crew ({v} votes)")
                            },
                            progress: (v as f32 / self.players.len().max(1) as f32).clamp(0.0, 1.0),
                            active: is_spy,
                            eliminated: is_spy && caught,
                        }
                    })
                    .collect();
                TvView {
                    headline: format!("LOCATION WAS: {}", self.location),
                    subtext: if caught {
                        format!("CAUGHT! {spy_name} was the SPY! Crew wins!")
                    } else {
                        format!("FOOLED! {spy_name} was the SPY and escaped!")
                    },
                    banner_rgb: if caught { (0.14, 0.48, 0.28) } else { (0.64, 0.16, 0.20) },
                    spotlight: Some(TvSpotlight {
                        text: format!("SPY: {spy_name}"),
                        text_rgb: (1.0, 1.0, 1.0),
                        bg_rgb: if caught { (0.18, 0.56, 0.30) } else { (0.78, 0.18, 0.22) },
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
// 2. BOMB MANUAL CO-OP (Keep Talking & Nobody Explodes — Defuser vs Experts)
// ===========================================================================

const WIRE_NAMES: &[(&str, &str)] = &[
    ("RED WIRE", "#e74c3c"),
    ("BLUE WIRE", "#3498db"),
    ("GOLD WIRE", "#f1c40f"),
    ("GREEN WIRE", "#2ecc71"),
];

struct BombPuzzle {
    serial: &'static str,
    clue: &'static str,
    correct: usize,
}

const BOMB_PUZZLES: &[BombPuzzle] = &[
    BombPuzzle {
        serial: "SN-482B (EVEN)",
        clue: "RULE: If serial is EVEN, cut BLUE! If ODD, cut RED!",
        correct: 1,
    },
    BombPuzzle {
        serial: "SN-917X (ODD)",
        clue: "RULE: If serial ends in X, cut GOLD! Otherwise cut GREEN!",
        correct: 2,
    },
    BombPuzzle {
        serial: "SN-305G (ODD)",
        clue: "RULE: If serial contains a 0, cut GREEN! Otherwise cut BLUE!",
        correct: 3,
    },
    BombPuzzle {
        serial: "SN-771R (ODD)",
        clue: "RULE: If serial has double 7s, cut RED! Otherwise cut GOLD!",
        correct: 0,
    },
    BombPuzzle {
        serial: "SN-624A (EVEN)",
        clue: "RULE: If serial starts with 6, cut GOLD! Otherwise cut RED!",
        correct: 2,
    },
    BombPuzzle {
        serial: "SN-119K (ODD)",
        clue: "RULE: If serial has double 1s, cut BLUE! Otherwise cut GREEN!",
        correct: 1,
    },
];

pub struct DefusalManual {
    players: Vec<PlayerSnapshot>,
    defuser_idx: usize,
    puzzles: Vec<usize>,
    stage: usize,
    defused: u32,
    strikes: u32,
    defuser_bonus: HashMap<PlayerId, i32>,
    round_token: usize,
    linger: Option<f32>,
}

impl DefusalManual {
    pub fn new() -> Self {
        let mut rng = rand::rng();
        let mut pool: Vec<usize> = (0..BOMB_PUZZLES.len()).collect();
        let mut puzzles = Vec::with_capacity(3);
        for _ in 0..3 {
            let i = rng.random_range(0..pool.len());
            puzzles.push(pool.remove(i));
        }
        Self {
            players: Vec::new(),
            defuser_idx: 0,
            puzzles,
            stage: 0,
            defused: 0,
            strikes: 0,
            defuser_bonus: HashMap::new(),
            round_token: 0,
            linger: None,
        }
    }

    fn current_puzzle(&self) -> &'static BombPuzzle {
        let idx = self.puzzles.get(self.stage).copied().unwrap_or(0);
        &BOMB_PUZZLES[idx % BOMB_PUZZLES.len()]
    }

    fn send_stage_roles(&mut self, outbox: &mut Outbox) {
        self.round_token += 1;
        if self.players.is_empty() {
            return;
        }
        let puzzle = self.current_puzzle();
        let defuser_id = self.players[self.defuser_idx % self.players.len()].id.clone();
        let wire_opts: Vec<Choice> = WIRE_NAMES
            .iter()
            .enumerate()
            .map(|(i, &(lbl, hex))| Choice {
                id: i.to_string(),
                label: lbl.to_string(),
                color: Some(hex.to_string()),
            })
            .collect();

        for p in &self.players {
            if p.id == defuser_id {
                let msg = if self.players.len() == 1 {
                    format!("DEFUSER! {} — Cut the safe wire!", puzzle.clue)
                } else {
                    "YOU ARE THE DEFUSER! Ask the Experts which wire to cut!".to_string()
                };
                outbox.send_to(p.id.clone(), ServerMsg::buttons(msg, wire_opts.clone()));
            } else {
                outbox.send_to(
                    p.id.clone(),
                    ServerMsg::wait(format!(
                        "EXPERT MANUAL (Stage {}/3)\n\n{}\n\nRead TV serial & shout the wire to {}!",
                        self.stage + 1,
                        puzzle.clue,
                        self.players[self.defuser_idx % self.players.len()].name
                    )),
                );
            }
        }
    }
}

impl Default for DefusalManual {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for DefusalManual {
    fn name(&self) -> &'static str {
        "CO-OP: BOMB MANUAL"
    }
    fn phone_mode(&self) -> &'static str {
        "buttons"
    }
    fn duration_secs(&self) -> f32 {
        24.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = players.to_vec();
        self.defuser_idx = if players.is_empty() {
            0
        } else {
            rand::rng().random_range(0..players.len())
        };
        self.stage = 0;
        self.defused = 0;
        self.strikes = 0;
        self.defuser_bonus.clear();
        self.linger = None;
        self.send_stage_roles(outbox);
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, outbox: &mut Outbox) {
        if self.linger.is_some() || self.players.is_empty() {
            return;
        }
        let defuser_id = &self.players[self.defuser_idx % self.players.len()].id;
        if id != defuser_id {
            return;
        }
        let choice = json
            .get("choice")
            .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
            .map(|c| c as usize);
        let Some(c) = choice else {
            return;
        };
        if c == self.current_puzzle().correct {
            self.defused += 1;
            *self.defuser_bonus.entry(id.clone()).or_insert(0) += 25;
            self.stage += 1;
            if self.stage >= self.puzzles.len() {
                self.linger = Some(1.4);
                outbox.broadcast(ServerMsg::wait("ALL 3 BOMBS DEFUSED! TEAM VICTORY!"));
            } else {
                // Rotate Defuser so everyone gets to cut wires!
                self.defuser_idx = (self.defuser_idx + 1) % self.players.len();
                self.send_stage_roles(outbox);
            }
        } else {
            self.strikes += 1;
            if self.strikes >= 3 {
                self.linger = Some(1.4);
                outbox.broadcast(ServerMsg::wait("BOOM!! 3 STRIKES! Watch TV."));
            }
        }
    }
    fn on_player_leave(&mut self, _id: &PlayerId, _outbox: &mut Outbox) {}
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        if let Some(l) = &mut self.linger {
            *l -= dt;
            return *l <= 0.0;
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Bomb squad debrief! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let team_pts = (self.defused as i32) * 55
            + if self.defused >= 3 { 55 } else { 0 }
            - (self.strikes as i32) * 15;
        self.players
            .iter()
            .map(|p| {
                let bonus = self.defuser_bonus.get(&p.id).copied().unwrap_or(0);
                (p.id.clone(), (team_pts + bonus).clamp(0, 240))
            })
            .collect()
    }
    fn bot_hint(&self) -> BotHint {
        BotHint::Choice {
            correct: self.current_puzzle().correct,
            num_options: 4,
            round_token: self.round_token,
        }
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let puzzle = self.current_puzzle();
        let defuser_name = self
            .players
            .get(self.defuser_idx % self.players.len().max(1))
            .map(|p| p.name.as_str())
            .unwrap_or("Defuser");
        let entries = self
            .players
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let is_def = !self.players.is_empty() && i == (self.defuser_idx % self.players.len());
                TvEntry {
                    name: p.name.clone(),
                    color_rgb: if is_def { (0.96, 0.78, 0.14) } else { p.color_rgb },
                    status: if is_def {
                        "DEFUSER (Cutting wires!)".to_string()
                    } else {
                        "EXPERT (Read manual aloud!)".to_string()
                    },
                    progress: (self.defused as f32 / 3.0).clamp(0.0, 1.0),
                    active: is_def,
                    eliminated: self.strikes >= 3,
                }
            })
            .collect();
        TvView {
            headline: format!(
                "CO-OP BOMB MANUAL ({}/3)  |  STRIKES: {}/3",
                self.defused, self.strikes
            ),
            subtext: format!(
                "Experts: check your phone manual & tell {defuser_name} which wire to cut!"
            ),
            banner_rgb: if self.strikes >= 2 {
                (0.66, 0.14, 0.14)
            } else {
                (0.20, 0.30, 0.44)
            },
            spotlight: Some(TvSpotlight {
                text: format!("SERIAL: {}", puzzle.serial),
                text_rgb: (1.0, 0.94, 0.30),
                bg_rgb: (0.14, 0.14, 0.22),
            }),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

// ===========================================================================
// 3. MIND MELD / WAVELENGTH SYNC (Psychic Spectrum Clue + Team Guess)
// ===========================================================================

struct Spectrum {
    left: &'static str,
    right: &'static str,
    bands: [&'static str; 4],
}

const SPECTRUMS: &[Spectrum] = &[
    Spectrum {
        left: "FREEZING",
        right: "SCORCHING",
        bands: ["1: FREEZING", "2: COOL", "3: WARM", "4: SCORCHING"],
    },
    Spectrum {
        left: "TINY",
        right: "GIGANTIC",
        bands: ["1: TINY", "2: SMALL", "3: BIG", "4: GIGANTIC"],
    },
    Spectrum {
        left: "CHEAP",
        right: "LUXURY",
        bands: ["1: DIRT CHEAP", "2: BUDGET", "3: FANCY", "4: BILLIONAIRE"],
    },
    Spectrum {
        left: "HERO",
        right: "VILLAIN",
        bands: ["1: PURE HERO", "2: ANTI-HERO", "3: TROUBLEMAKER", "4: PURE VILLAIN"],
    },
    Spectrum {
        left: "BORING",
        right: "CHAOTIC",
        bands: ["1: SNOOZE", "2: CHILL", "3: WILD", "4: TOTAL CHAOS"],
    },
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum MeldPhase {
    Clue { remaining: f32 },
    Guess { remaining: f32 },
    Reveal { elapsed: f32 },
}

pub struct WavelengthSync {
    spectrum_idx: usize,
    target_band: usize,
    psychic_id: Option<PlayerId>,
    clue: String,
    players: Vec<PlayerSnapshot>,
    guessers: HashSet<PlayerId>,
    guesses: HashMap<PlayerId, usize>,
    phase: MeldPhase,
}

impl WavelengthSync {
    pub fn new() -> Self {
        let mut rng = rand::rng();
        Self {
            spectrum_idx: rng.random_range(0..SPECTRUMS.len()),
            target_band: rng.random_range(0..4),
            psychic_id: None,
            clue: String::new(),
            players: Vec::new(),
            guessers: HashSet::new(),
            guesses: HashMap::new(),
            phase: MeldPhase::Clue { remaining: 11.0 },
        }
    }

    fn enter_guessing(&mut self, outbox: &mut Outbox) {
        self.phase = MeldPhase::Guess { remaining: 11.0 };
        if self.clue.is_empty() {
            self.clue = "(telepathic silence)".to_string();
        }
        let sp = &SPECTRUMS[self.spectrum_idx % SPECTRUMS.len()];
        let colors = ["#3498db", "#2ecc71", "#f1c40f", "#e74c3c"];
        let options: Vec<Choice> = sp
            .bands
            .iter()
            .enumerate()
            .map(|(i, lbl)| Choice {
                id: i.to_string(),
                label: (*lbl).to_string(),
                color: Some(colors[i].to_string()),
            })
            .collect();
        for p in &self.players {
            if self.psychic_id.as_deref() == Some(p.id.as_str()) && self.players.len() > 1 {
                outbox.send_to(
                    p.id.clone(),
                    ServerMsg::wait("Clue sent! Watch your friends try to read your mind!"),
                );
            } else {
                outbox.send_to(
                    p.id.clone(),
                    ServerMsg::buttons(
                        format!("CLUE: \"{}\" — Where on {} <-> {}?", self.clue, sp.left, sp.right),
                        options.clone(),
                    ),
                );
            }
        }
    }
}

impl Default for WavelengthSync {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for WavelengthSync {
    fn name(&self) -> &'static str {
        "MIND MELD"
    }
    fn phone_mode(&self) -> &'static str {
        "text"
    }
    fn duration_secs(&self) -> f32 {
        26.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = players.to_vec();
        self.guesses.clear();
        self.clue.clear();
        self.phase = MeldPhase::Clue { remaining: 11.0 };
        self.psychic_id = if players.is_empty() {
            None
        } else {
            Some(players[rand::rng().random_range(0..players.len())].id.clone())
        };
        self.guessers = players
            .iter()
            .filter(|p| {
                p.connected
                    && (self.psychic_id.as_deref() != Some(p.id.as_str()) || players.len() == 1)
            })
            .map(|p| p.id.clone())
            .collect();
        let sp = &SPECTRUMS[self.spectrum_idx % SPECTRUMS.len()];
        for p in players {
            if self.psychic_id.as_deref() == Some(p.id.as_str()) {
                outbox.send_to(
                    p.id.clone(),
                    ServerMsg::text(format!(
                        "YOU ARE THE PSYCHIC! Spectrum: {} <-> {}. SECRET TARGET: [{}] — Write a clue!",
                        sp.left, sp.right, sp.bands[self.target_band]
                    )),
                );
            } else {
                outbox.send_to(
                    p.id.clone(),
                    ServerMsg::wait("Waiting for the Psychic to write a mind-meld clue..."),
                );
            }
        }
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, outbox: &mut Outbox) {
        match self.phase {
            MeldPhase::Clue { .. } => {
                if self.psychic_id.as_deref() != Some(id.as_str()) {
                    return;
                }
                let Some(txt) = json.get("text").and_then(|v| v.as_str()) else {
                    return;
                };
                let clean: String = txt.trim().chars().take(28).collect();
                if clean.is_empty() {
                    return;
                }
                self.clue = clean;
                self.enter_guessing(outbox);
            }
            MeldPhase::Guess { .. } => {
                if self.guesses.contains_key(id)
                    || (self.psychic_id.as_deref() == Some(id.as_str()) && self.players.len() > 1)
                {
                    return;
                }
                let choice = json
                    .get("choice")
                    .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
                    .map(|c| c as usize);
                let Some(c) = choice.filter(|&c| c < 4) else {
                    return;
                };
                self.guesses.insert(id.clone(), c);
                outbox.send_to(id.clone(), ServerMsg::wait("Guess locked! Look at the TV."));
                if !self.guessers.is_empty()
                    && self.guessers.iter().all(|g| self.guesses.contains_key(g))
                {
                    self.phase = MeldPhase::Reveal { elapsed: 0.0 };
                    outbox.broadcast(ServerMsg::wait("MIND MELD REVEAL! Look at the TV!"));
                }
            }
            MeldPhase::Reveal { .. } => {}
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.guessers.remove(id);
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        match &mut self.phase {
            MeldPhase::Clue { remaining } => {
                *remaining -= dt;
                if *remaining <= 0.0 {
                    self.enter_guessing(outbox);
                }
                false
            }
            MeldPhase::Guess { remaining } => {
                *remaining -= dt;
                if *remaining <= 0.0 {
                    self.phase = MeldPhase::Reveal { elapsed: 0.0 };
                    outbox.broadcast(ServerMsg::wait("MIND MELD REVEAL! Look at the TV!"));
                }
                false
            }
            MeldPhase::Reveal { elapsed } => {
                *elapsed += dt;
                *elapsed >= 4.0
            }
        }
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Telepathy closed! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let exact_count = self
            .guesses
            .values()
            .filter(|&&g| g == self.target_band)
            .count() as i32;
        let close_count = self
            .guesses
            .values()
            .filter(|&&g| g.abs_diff(self.target_band) == 1)
            .count() as i32;
        self.players
            .iter()
            .map(|p| {
                if self.psychic_id.as_deref() == Some(p.id.as_str()) && self.players.len() > 1 {
                    let pts = (exact_count * 75 + close_count * 35).min(240);
                    (p.id.clone(), pts)
                } else {
                    let pts = match self.guesses.get(&p.id).copied() {
                        Some(g) if g == self.target_band => 180,
                        Some(g) if g.abs_diff(self.target_band) == 1 => 90,
                        Some(_) => 20,
                        None => 0,
                    };
                    (p.id.clone(), pts)
                }
            })
            .collect()
    }
    fn bot_hint(&self) -> BotHint {
        if matches!(self.phase, MeldPhase::Guess { .. }) {
            BotHint::Choice {
                correct: self.target_band,
                num_options: 4,
                round_token: 1,
            }
        } else {
            BotHint::None
        }
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let sp = &SPECTRUMS[self.spectrum_idx % SPECTRUMS.len()];
        let psychic_name = self
            .psychic_id
            .as_ref()
            .and_then(|pid| self.players.iter().find(|p| p.id == *pid))
            .map(|p| p.name.as_str())
            .unwrap_or("Psychic");
        match self.phase {
            MeldPhase::Clue { remaining } => TvView {
                headline: format!("MIND MELD: {}  <--->  {}", sp.left, sp.right),
                subtext: format!(
                    "{psychic_name} is the PSYCHIC — writing a secret spectrum clue ({:.0}s)!",
                    remaining.max(0.0)
                ),
                banner_rgb: (0.34, 0.18, 0.52),
                spotlight: Some(TvSpotlight {
                    text: format!("{psychic_name} IS THINKING..."),
                    text_rgb: (1.0, 1.0, 1.0),
                    bg_rgb: (0.24, 0.14, 0.40),
                }),
                entries: Vec::new(),
                gallery: Vec::new(),
                arena: None,
            },
            MeldPhase::Guess { remaining } => TvView {
                headline: format!("{}  <--->  {}", sp.left, sp.right),
                subtext: format!(
                    "{psychic_name}'s clue — tap the matching band! ({:.0}s left)",
                    remaining.max(0.0)
                ),
                banner_rgb: (0.26, 0.22, 0.56),
                spotlight: Some(TvSpotlight {
                    text: format!("CLUE: \"{}\"", self.clue),
                    text_rgb: (1.0, 0.94, 0.30),
                    bg_rgb: (0.16, 0.18, 0.34),
                }),
                entries: Vec::new(),
                gallery: Vec::new(),
                arena: None,
            },
            MeldPhase::Reveal { .. } => {
                let entries = self
                    .players
                    .iter()
                    .map(|p| {
                        let is_psy = self.psychic_id.as_deref() == Some(p.id.as_str());
                        let status = if is_psy && self.players.len() > 1 {
                            "PSYCHIC".to_string()
                        } else if let Some(g) = self.guesses.get(&p.id).copied() {
                            if g == self.target_band {
                                format!("BULLSEYE! ({})", sp.bands[g])
                            } else {
                                sp.bands[g].to_string()
                            }
                        } else {
                            "No guess".to_string()
                        };
                        TvEntry {
                            name: p.name.clone(),
                            color_rgb: p.color_rgb,
                            status,
                            progress: if self.guesses.get(&p.id) == Some(&self.target_band) {
                                1.0
                            } else {
                                0.3
                            },
                            active: self.guesses.get(&p.id) == Some(&self.target_band),
                            eliminated: false,
                        }
                    })
                    .collect();
                TvView {
                    headline: format!("TARGET WAS: {}", sp.bands[self.target_band]),
                    subtext: format!("Clue by {psychic_name}: \"{}\"", self.clue),
                    banner_rgb: (0.16, 0.44, 0.34),
                    spotlight: Some(TvSpotlight {
                        text: sp.bands[self.target_band].to_string(),
                        text_rgb: (1.0, 1.0, 1.0),
                        bg_rgb: (0.18, 0.58, 0.36),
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
// 4. MIDNIGHT MAFIA (1-Round Night Action + Detective Intel + Day Trial)
// ===========================================================================

#[derive(Debug, Clone, Copy, PartialEq)]
enum MafiaPhase {
    Night { remaining: f32 },
    DayVote { remaining: f32 },
    Reveal { elapsed: f32 },
}

pub struct MafiaNight {
    players: Vec<PlayerSnapshot>,
    expected: HashSet<PlayerId>,
    mafia_id: Option<PlayerId>,
    detective_id: Option<PlayerId>,
    robbed_id: Option<PlayerId>,
    detective_checked: Option<PlayerId>,
    day_votes: HashMap<PlayerId, PlayerId>,
    phase: MafiaPhase,
}

impl MafiaNight {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            expected: HashSet::new(),
            mafia_id: None,
            detective_id: None,
            robbed_id: None,
            detective_checked: None,
            day_votes: HashMap::new(),
            phase: MafiaPhase::Night { remaining: 9.0 },
        }
    }

    fn enter_day(&mut self, outbox: &mut Outbox) {
        self.phase = MafiaPhase::DayVote { remaining: 13.0 };
        for voter in &self.players {
            let options: Vec<Choice> = self
                .players
                .iter()
                .filter(|p| p.id != voter.id || self.players.len() == 1)
                .map(|p| Choice {
                    id: p.id.clone(),
                    label: p.name.clone(),
                    color: Some(p.color_hex.to_string()),
                })
                .collect();
            let extra = if self.detective_id.as_deref() == Some(voter.id.as_str())
                && let Some(chk) = &self.detective_checked
            {
                let cname = self
                    .players
                    .iter()
                    .find(|p| p.id == *chk)
                    .map(|p| p.name.as_str())
                    .unwrap_or("Suspect");
                let verdict = if self.mafia_id.as_deref() == Some(chk.as_str()) {
                    "IS THE MAFIA!!"
                } else {
                    "is INNOCENT!"
                };
                format!("INTEL: {cname} {verdict} — Vote to arrest!")
            } else {
                "DAY TRIAL! Vote who to arrest as the MAFIA!".to_string()
            };
            outbox.send_to(voter.id.clone(), ServerMsg::vote(extra, options));
        }
    }

    fn mafia_caught(&self) -> bool {
        let Some(mafia) = &self.mafia_id else {
            return false;
        };
        let mut counts: HashMap<&PlayerId, u32> = HashMap::new();
        for tgt in self.day_votes.values() {
            *counts.entry(tgt).or_insert(0) += 1;
        }
        let top = counts.values().copied().max().unwrap_or(0);
        top > 0 && counts.get(mafia).copied().unwrap_or(0) == top
    }
}

impl Default for MafiaNight {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for MafiaNight {
    fn name(&self) -> &'static str {
        "MIDNIGHT MAFIA"
    }
    fn phone_mode(&self) -> &'static str {
        "vote"
    }
    fn duration_secs(&self) -> f32 {
        27.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.players = players.to_vec();
        self.expected = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();
        self.robbed_id = None;
        self.detective_checked = None;
        self.day_votes.clear();
        self.phase = MafiaPhase::Night { remaining: 9.0 };
        if players.is_empty() {
            self.mafia_id = None;
            self.detective_id = None;
            return;
        }
        let m_idx = rand::rng().random_range(0..players.len());
        self.mafia_id = Some(players[m_idx].id.clone());
        self.detective_id = if players.len() >= 2 {
            Some(players[(m_idx + 1) % players.len()].id.clone())
        } else {
            None
        };
        for p in players {
            let options: Vec<Choice> = players
                .iter()
                .filter(|o| o.id != p.id || players.len() == 1)
                .map(|o| Choice {
                    id: o.id.clone(),
                    label: o.name.clone(),
                    color: Some(o.color_hex.to_string()),
                })
                .collect();
            if self.mafia_id.as_deref() == Some(p.id.as_str()) {
                outbox.send_to(
                    p.id.clone(),
                    ServerMsg::vote("NIGHT: YOU ARE THE MAFIA! Pick who to rob!", options),
                );
            } else if self.detective_id.as_deref() == Some(p.id.as_str()) {
                outbox.send_to(
                    p.id.clone(),
                    ServerMsg::vote("NIGHT: YOU ARE DETECTIVE! Pick who to investigate!", options),
                );
            } else {
                outbox.send_to(
                    p.id.clone(),
                    ServerMsg::wait("NIGHT: You are a VILLAGER. Stay alert for the Day Trial!"),
                );
            }
        }
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, outbox: &mut Outbox) {
        let Some(choice) = json.get("choice").and_then(|v| v.as_str()) else {
            return;
        };
        if !self.players.iter().any(|p| p.id == choice) {
            return;
        }
        match self.phase {
            MafiaPhase::Night { .. } => {
                if self.mafia_id.as_deref() == Some(id.as_str()) && self.robbed_id.is_none() {
                    self.robbed_id = Some(choice.to_string());
                    outbox.send_to(id.clone(), ServerMsg::wait("Heist planned! Act innocent..."));
                } else if self.detective_id.as_deref() == Some(id.as_str())
                    && self.detective_checked.is_none()
                {
                    self.detective_checked = Some(choice.to_string());
                    outbox.send_to(
                        id.clone(),
                        ServerMsg::wait("Investigation complete! Wait for sunrise..."),
                    );
                }
                let night_done = self.robbed_id.is_some()
                    && (self.detective_id.is_none() || self.detective_checked.is_some());
                if night_done {
                    self.enter_day(outbox);
                }
            }
            MafiaPhase::DayVote { .. } => {
                if self.day_votes.contains_key(id)
                    || (choice == id && self.players.len() > 1)
                {
                    return;
                }
                self.day_votes.insert(id.clone(), choice.to_string());
                outbox.send_to(id.clone(), ServerMsg::wait("Vote cast! Look at the TV."));
                if !self.expected.is_empty()
                    && self.expected.iter().all(|p| self.day_votes.contains_key(p))
                {
                    self.phase = MafiaPhase::Reveal { elapsed: 0.0 };
                    outbox.broadcast(ServerMsg::wait("VERDICT IN! Look at the TV!"));
                }
            }
            MafiaPhase::Reveal { .. } => {}
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected.remove(id);
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        match &mut self.phase {
            MafiaPhase::Night { remaining } => {
                *remaining -= dt;
                if *remaining <= 0.0 {
                    self.enter_day(outbox);
                }
                false
            }
            MafiaPhase::DayVote { remaining } => {
                *remaining -= dt;
                if *remaining <= 0.0 {
                    self.phase = MafiaPhase::Reveal { elapsed: 0.0 };
                    outbox.broadcast(ServerMsg::wait("VERDICT IN! Look at the TV!"));
                }
                false
            }
            MafiaPhase::Reveal { elapsed } => {
                *elapsed += dt;
                *elapsed >= 4.0
            }
        }
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Town settles! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let caught = self.mafia_caught();
        self.players
            .iter()
            .map(|p| {
                let is_mafia = self.mafia_id.as_deref() == Some(p.id.as_str());
                let is_det = self.detective_id.as_deref() == Some(p.id.as_str());
                let pts = if is_mafia {
                    if !caught { 210 } else { 25 }
                } else {
                    let mut s = 20;
                    if self.day_votes.get(&p.id) == self.mafia_id.as_ref() {
                        s += 110;
                    }
                    if caught {
                        s += 55;
                    }
                    if is_det && self.detective_checked.is_some() {
                        s += 25;
                    }
                    s
                };
                (p.id.clone(), pts.min(240))
            })
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        match self.phase {
            MafiaPhase::Night { remaining } => TvView {
                headline: "MIDNIGHT MAFIA — NIGHT FALLS!".to_string(),
                subtext: format!(
                    "Mafia & Detective are acting secretly on their phones... ({:.0}s)",
                    remaining.max(0.0)
                ),
                banner_rgb: (0.10, 0.10, 0.24),
                spotlight: Some(TvSpotlight {
                    text: "NIGHT PHASE — CHECK YOUR PHONE!".to_string(),
                    text_rgb: (0.85, 0.88, 1.0),
                    bg_rgb: (0.08, 0.08, 0.18),
                }),
                entries: Vec::new(),
                gallery: Vec::new(),
                arena: None,
            },
            MafiaPhase::DayVote { remaining } => {
                let victim = self
                    .robbed_id
                    .as_ref()
                    .and_then(|vid| self.players.iter().find(|p| p.id == *vid))
                    .map(|p| p.name.as_str())
                    .unwrap_or("the town vault");
                TvView {
                    headline: "DAY TRIAL — ARREST THE MAFIA!".to_string(),
                    subtext: format!(
                        "{victim} was ROBBED last night! Detective: share your intel & VOTE! ({:.0}s)",
                        remaining.max(0.0)
                    ),
                    banner_rgb: (0.50, 0.26, 0.12),
                    spotlight: Some(TvSpotlight {
                        text: format!("ROBBED: {victim}!"),
                        text_rgb: (1.0, 0.94, 0.30),
                        bg_rgb: (0.44, 0.14, 0.18),
                    }),
                    entries: Vec::new(),
                    gallery: Vec::new(),
                    arena: None,
                }
            }
            MafiaPhase::Reveal { .. } => {
                let mafia_name = self
                    .mafia_id
                    .as_ref()
                    .and_then(|mid| self.players.iter().find(|p| p.id == *mid))
                    .map(|p| p.name.as_str())
                    .unwrap_or("Nobody");
                let caught = self.mafia_caught();
                TvView {
                    headline: if caught {
                        "MAFIA ARRESTED! TOWN WINS!".to_string()
                    } else {
                        "MAFIA ESCAPED WITH THE LOOT!".to_string()
                    },
                    subtext: format!("The Mafia mastermind was: {mafia_name}!"),
                    banner_rgb: if caught { (0.14, 0.48, 0.28) } else { (0.64, 0.14, 0.20) },
                    spotlight: Some(TvSpotlight {
                        text: format!("MAFIA: {mafia_name}"),
                        text_rgb: (1.0, 1.0, 1.0),
                        bg_rgb: if caught { (0.18, 0.56, 0.30) } else { (0.76, 0.16, 0.20) },
                    }),
                    entries: Vec::new(),
                    gallery: Vec::new(),
                    arena: None,
                }
            }
        }
    }
}

// ===========================================================================
// 5. ASSASSIN RING / SECRET TARGET (2D Arena With Private Phone Contracts)
// ===========================================================================

#[derive(Debug, Clone)]
struct Hunter {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    x: f32,
    y: f32,
    ix: f32,
    iy: f32,
    dash: f32,
    dash_cd: f32,
    stun: f32,
    target_idx: usize,
    contracts: u32,
}

pub struct SecretTarget {
    hunters: Vec<Hunter>,
}

impl SecretTarget {
    pub fn new() -> Self {
        Self {
            hunters: Vec::new(),
        }
    }

    fn send_contract(&self, idx: usize, outbox: &mut Outbox) {
        if self.hunters.is_empty() {
            return;
        }
        let h = &self.hunters[idx];
        let tgt_name = &self.hunters[h.target_idx % self.hunters.len()].name;
        outbox.send_to(
            h.id.clone(),
            ServerMsg::pad(
                format!("SECRET CONTRACT: Tag {tgt_name}! (+75) — Don't reveal who you hunt!"),
                "LUNGE!",
            ),
        );
    }
}

impl Default for SecretTarget {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for SecretTarget {
    fn name(&self) -> &'static str {
        "ASSASSIN RING"
    }
    fn phone_mode(&self) -> &'static str {
        "pad"
    }
    fn duration_secs(&self) -> f32 {
        20.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.hunters.clear();
        let n = players.len().max(1);
        for (i, p) in players.iter().enumerate() {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            self.hunters.push(Hunter {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                x: 0.5 + a.cos() * 0.34,
                y: 0.5 + a.sin() * 0.34,
                ix: 0.0,
                iy: 0.0,
                dash: 0.0,
                dash_cd: 0.0,
                stun: 0.0,
                target_idx: (i + 1) % n,
                contracts: 0,
            });
        }
        for i in 0..self.hunters.len() {
            self.send_contract(i, outbox);
        }
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        let Some(h) = self.hunters.iter_mut().find(|h| h.id == *id) else {
            return;
        };
        if let Some((ix, iy)) = parse_stick(json) {
            h.ix = ix;
            h.iy = iy;
        }
        if is_action(json) && h.dash_cd <= 0.0 && h.stun <= 0.0 {
            h.dash = 0.25;
            h.dash_cd = 1.1;
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        if let Some(h) = self.hunters.iter_mut().find(|h| h.id == *id) {
            h.ix = 0.0;
            h.iy = 0.0;
        }
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        let n = self.hunters.len();
        for h in &mut self.hunters {
            h.dash = (h.dash - dt).max(0.0);
            h.dash_cd = (h.dash_cd - dt).max(0.0);
            h.stun = (h.stun - dt).max(0.0);
            if h.stun > 0.0 {
                continue;
            }
            let spd = if h.dash > 0.0 { 0.60 } else { 0.35 };
            h.x = (h.x + h.ix * spd * dt).clamp(0.05, 0.95);
            h.y = (h.y + h.iy * spd * dt).clamp(0.05, 0.95);
        }
        if n <= 1 {
            // Solo practice: allow tagging center gold ring or staying active
            return false;
        }
        let mut completed: Vec<usize> = Vec::new();
        for i in 0..n {
            if self.hunters[i].stun > 0.0 {
                continue;
            }
            let t = self.hunters[i].target_idx % n;
            if t == i {
                continue;
            }
            let dx = self.hunters[i].x - self.hunters[t].x;
            let dy = self.hunters[i].y - self.hunters[t].y;
            if dx * dx + dy * dy <= 0.072_f32.powi(2) {
                completed.push(i);
            }
        }
        let mut rng = rand::rng();
        for i in completed {
            self.hunters[i].contracts += 1;
            let t = self.hunters[i].target_idx % n;
            // Respawn target at a safe random spot
            self.hunters[t].x = rng.random_range(0.12..=0.88);
            self.hunters[t].y = rng.random_range(0.12..=0.88);
            self.hunters[t].stun = 0.6;
            // Assign next secret target
            let mut next_t = (t + 1) % n;
            if next_t == i {
                next_t = (i + 1) % n;
            }
            self.hunters[i].target_idx = next_t;
            self.send_contract(i, outbox);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Contracts closed! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.hunters
            .iter()
            .map(|h| (h.id.clone(), ((h.contracts as i32) * 75).min(240)))
            .collect()
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let entities = self
            .hunters
            .iter()
            .map(|h| ArenaEntity {
                x: h.x,
                y: h.y,
                radius: 0.036,
                rgb: if h.stun > 0.0 {
                    (0.55, 0.55, 0.62)
                } else {
                    h.rgb
                },
                label: Some(format!("{} ({})", h.name, h.contracts)),
                is_circle: true,
                border_rgb: Some((1.0, 1.0, 1.0)),
            })
            .collect();
        TvView {
            headline: "ASSASSIN RING!".to_string(),
            subtext: "Check your phone for your SECRET TARGET (+75) — trust nobody!".to_string(),
            banner_rgb: (0.40, 0.12, 0.22),
            spotlight: None,
            entries: Vec::new(),
            gallery: Vec::new(),
            arena: Some(TvArena {
                bg_rgb: (0.06, 0.05, 0.10),
                ring_radius: None,
                ring_rgb: (0.0, 0.0, 0.0),
                rects: Vec::new(),
                entities,
            }),
        }
    }
}

// ===========================================================================
// 6. BRIBE OR BETRAY (3-Round Split / Steal / Shield Game Theory Showdown)
// ===========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PactChoice {
    Split,
    Steal,
    Shield,
}

#[derive(Debug, Clone)]
struct Schemer {
    id: PlayerId,
    name: String,
    rgb: (f32, f32, f32),
    choice: Option<PactChoice>,
    pts: i32,
}

pub struct BribeVault {
    schemers: Vec<Schemer>,
    round_idx: usize,
    round_timer: f32,
    summary: String,
}

impl BribeVault {
    pub fn new() -> Self {
        Self {
            schemers: Vec::new(),
            round_idx: 0,
            round_timer: 6.0,
            summary: "SPLIT shares gold, lone STEAL loots all, SHIELD traps greedy thieves!".into(),
        }
    }

    fn send_round(&self, outbox: &mut Outbox) {
        let options = vec![
            Choice {
                id: "0".into(),
                label: "SPLIT (+70)".into(),
                color: Some("#2ecc71".into()),
            },
            Choice {
                id: "1".into(),
                label: "STEAL (+110 lone)".into(),
                color: Some("#e74c3c".into()),
            },
            Choice {
                id: "2".into(),
                label: "SHIELD (+85 trap)".into(),
                color: Some("#3498db".into()),
            },
        ];
        outbox.broadcast(ServerMsg::buttons(
            format!(
                "ROUND {}/3: SPLIT peacefully, STEAL greedily, or SHIELD against thieves!",
                self.round_idx + 1
            ),
            options,
        ));
    }

    fn resolve_round(&mut self) {
        let stealers = self
            .schemers
            .iter()
            .filter(|s| s.choice == Some(PactChoice::Steal))
            .count();
        for s in &mut self.schemers {
            let gain = match s.choice {
                Some(PactChoice::Split) => {
                    if stealers == 0 {
                        75
                    } else if stealers == 1 {
                        25
                    } else {
                        50
                    }
                }
                Some(PactChoice::Steal) => {
                    if stealers == 1 {
                        105
                    } else {
                        0
                    }
                }
                Some(PactChoice::Shield) => {
                    if stealers >= 1 {
                        85
                    } else {
                        30
                    }
                }
                None => 0,
            };
            s.pts = (s.pts + gain).min(240);
            s.choice = None;
        }
        self.summary = if stealers == 0 {
            "PEACEFUL SPLIT! Everybody shared the gold (+75)!".to_string()
        } else if stealers == 1 {
            "LONE TRAITOR STRUCK (+105)! Shields caught the ambush (+85)!".to_string()
        } else {
            format!("{stealers} GREEDY THIEVES COLLIDED (0 pts)! Shields win (+85)!")
        };
    }
}

impl Default for BribeVault {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for BribeVault {
    fn name(&self) -> &'static str {
        "BRIBE OR BETRAY"
    }
    fn phone_mode(&self) -> &'static str {
        "buttons"
    }
    fn duration_secs(&self) -> f32 {
        20.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.schemers = players
            .iter()
            .map(|p| Schemer {
                id: p.id.clone(),
                name: p.name.clone(),
                rgb: p.color_rgb,
                choice: None,
                pts: 0,
            })
            .collect();
        self.round_idx = 0;
        self.round_timer = 6.0;
        self.summary = "Pick secretly: SPLIT, STEAL, or SHIELD!".into();
        self.send_round(outbox);
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, outbox: &mut Outbox) {
        let Some(s) = self.schemers.iter_mut().find(|s| s.id == *id) else {
            return;
        };
        if s.choice.is_some() {
            return;
        }
        let c = json
            .get("choice")
            .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|x| x.parse().ok())));
        s.choice = match c {
            Some(0) => Some(PactChoice::Split),
            Some(1) => Some(PactChoice::Steal),
            Some(2) => Some(PactChoice::Shield),
            _ => None,
        };
        if s.choice.is_some() {
            outbox.send_to(id.clone(), ServerMsg::wait("Secret pact locked! Watch TV."));
        }
    }
    fn on_player_leave(&mut self, _id: &PlayerId, _outbox: &mut Outbox) {}
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        self.round_timer -= dt;
        let all_picked = !self.schemers.is_empty() && self.schemers.iter().all(|s| s.choice.is_some());
        if self.round_timer <= 0.0 || (all_picked && self.round_timer <= 4.6) {
            self.resolve_round();
            self.round_idx += 1;
            if self.round_idx >= 3 {
                return true;
            }
            self.round_timer = 6.0;
            self.send_round(outbox);
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Vault sealed! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.schemers.iter().map(|s| (s.id.clone(), s.pts)).collect()
    }
    fn bot_hint(&self) -> BotHint {
        // Bots pick organically among the 3 social options (Split / Steal / Shield)
        let pick = rand::rng().random_range(0..3);
        BotHint::Choice {
            correct: pick,
            num_options: 3,
            round_token: self.round_idx + 1,
        }
    }
    fn tv_view(&self, _players: &[PlayerSnapshot]) -> TvView {
        let entries = self
            .schemers
            .iter()
            .map(|s| TvEntry {
                name: s.name.clone(),
                color_rgb: s.rgb,
                status: if s.choice.is_some() {
                    format!("LOCKED IN ({} pts)", s.pts)
                } else {
                    format!("Scheming... ({} pts)", s.pts)
                },
                progress: (s.pts as f32 / 240.0).clamp(0.0, 1.0),
                active: s.choice.is_some(),
                eliminated: false,
            })
            .collect();
        TvView {
            headline: format!("BRIBE OR BETRAY  ({}/3)", (self.round_idx + 1).min(3)),
            subtext: format!("{} ({:.1}s left)", self.summary, self.round_timer.max(0.0)),
            banner_rgb: (0.44, 0.30, 0.08),
            spotlight: Some(TvSpotlight {
                text: "SPLIT  |  STEAL  |  SHIELD".to_string(),
                text_rgb: (1.0, 0.94, 0.36),
                bg_rgb: (0.20, 0.16, 0.10),
            }),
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
    fn undercover_spy_awards_crew_when_spy_caught() {
        let mut g = UndercoverSpy::new();
        let mut out = Outbox::default();
        let ps = vec![snap("p1", "A"), snap("p2", "B"), snap("p3", "C")];
        g.on_enter(&ps, &mut out);
        let spy = g.spy_id.clone().unwrap_or_else(|| "p1".into());
        for p in &ps {
            g.on_input(&p.id, &json!({"text": "water"}), &mut out);
        }
        for p in &ps {
            if p.id != spy {
                g.on_input(&p.id, &json!({"choice": spy}), &mut out);
            }
        }
        let sc: HashMap<_, _> = g.scores().into_iter().collect();
        for p in &ps {
            if p.id != spy {
                assert!(sc[&p.id] >= 160);
            }
        }
    }

    #[test]
    fn defusal_manual_advances_stage_on_correct_wire() {
        let mut g = DefusalManual::new();
        let mut out = Outbox::default();
        let ps = vec![snap("p1", "Def"), snap("p2", "Exp")];
        g.on_enter(&ps, &mut out);
        let def_id = ps[g.defuser_idx].id.clone();
        let ans = g.current_puzzle().correct;
        g.on_input(&def_id, &json!({"choice": ans}), &mut out);
        assert_eq!(g.defused, 1);
    }

    #[test]
    fn wavelength_sync_rewards_exact_bullseye_and_psychic() {
        let mut g = WavelengthSync::new();
        let mut out = Outbox::default();
        let ps = vec![snap("p1", "Psy"), snap("p2", "G1")];
        g.on_enter(&ps, &mut out);
        let psy = g.psychic_id.clone().unwrap_or_else(|| "p1".into());
        let guesser = if psy == "p1" { "p2" } else { "p1" };
        g.on_input(&psy, &json!({"text": "Volcano"}), &mut out);
        let band = g.target_band;
        g.on_input(&guesser.into(), &json!({"choice": band}), &mut out);
        let sc: HashMap<_, _> = g.scores().into_iter().collect();
        assert_eq!(sc[guesser], 180);
        assert!(sc[&psy] >= 75);
    }

    #[test]
    fn bribe_vault_punishes_colliding_thieves_and_rewards_shields() {
        let mut g = BribeVault::new();
        let mut out = Outbox::default();
        let ps = vec![snap("p1", "T1"), snap("p2", "T2"), snap("p3", "S")];
        g.on_enter(&ps, &mut out);
        g.on_input(&"p1".into(), &json!({"choice": 1}), &mut out);
        g.on_input(&"p2".into(), &json!({"choice": 1}), &mut out);
        g.on_input(&"p3".into(), &json!({"choice": 2}), &mut out);
        g.resolve_round();
        let sc: HashMap<_, _> = g.scores().into_iter().collect();
        assert_eq!(sc["p1"], 0);
        assert_eq!(sc["p2"], 0);
        assert_eq!(sc["p3"], 85);
    }
}
