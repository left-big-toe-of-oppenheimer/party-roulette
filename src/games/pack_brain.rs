//! Brain, Trivia & Social Pack: 6 trivia, word, psychology & creative microgames.
//! 25. TrueOrFalse   — 5 wild facts with normal (+35) & DOUBLE DOWN (+70 / -20) bets
//! 26. WordScramble  — 5 scrambled words; fastest correct tap wins
//! 27. CapitalQuiz   — 5 world capitals; fastest correct tap wins
//! 28. MajorityRules — 4 fun A-vs-B dilemmas; vote with the majority (+60)
//! 29. MinorityRules — 4 choices; pick the SMALLEST non-zero group (+80)
//! 30. AcronymBattle — Write the funniest meaning for a 3-letter acronym, then vote!

use std::collections::{HashMap, HashSet};

use rand::RngExt;
use rand::seq::SliceRandom;

use crate::games::{Microgame, TvEntry, TvSpotlight, TvView};
use crate::net::{Choice, PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const BTN_HEX: [&str; 4] = ["#e74c3c", "#3498db", "#2ecc71", "#f39c12"];

// ===========================================================================
// 25. TRUE OR FALSE (With Double-Down Risk!)
// ===========================================================================

const TF_FACTS: &[(&str, bool)] = &[
    ("Octopuses have three hearts.", true),
    ("Goldfish only have a 3-second memory.", false),
    ("Venus spins backwards compared to most planets.", true),
    ("The Great Wall of China is visible from the Moon.", false),
    ("Sharks existed before trees on Earth.", true),
    ("Bulls get angry specifically at the color red.", false),
    ("A day on Venus is longer than a year on Venus.", true),
    ("Lightning never strikes the same place twice.", false),
    ("Wombat poop is cube-shaped.", true),
    ("Humans only use 10 percent of their brains.", false),
];

pub struct TrueOrFalse {
    deck: Vec<usize>,
    idx: usize,
    elapsed: f32,
    reveal: f32,
    expected: HashSet<PlayerId>,
    picks: HashMap<PlayerId, usize>, // 0=TRUE, 1=FALSE, 2=2x TRUE, 3=2x FALSE
    last_delta: HashMap<PlayerId, i32>,
    total: HashMap<PlayerId, i32>,
}

impl TrueOrFalse {
    pub fn new() -> Self {
        let mut deck: Vec<usize> = (0..TF_FACTS.len()).collect();
        deck.shuffle(&mut rand::rng());
        deck.truncate(5);
        Self {
            deck,
            idx: 0,
            elapsed: 0.0,
            reveal: 0.0,
            expected: HashSet::new(),
            picks: HashMap::new(),
            last_delta: HashMap::new(),
            total: HashMap::new(),
        }
    }
    fn choices() -> Vec<Choice> {
        vec![
            Choice { id: "0".into(), label: "TRUE (+25)".into(), color: Some("#2ecc71".into()) },
            Choice { id: "1".into(), label: "FALSE (+25)".into(), color: Some("#e74c3c".into()) },
            Choice { id: "2".into(), label: "2x TRUE (+50/-15)".into(), color: Some("#1abc9c".into()) },
            Choice { id: "3".into(), label: "2x FALSE (+50/-15)".into(), color: Some("#9b59b6".into()) },
        ]
    }
    fn resolve(&mut self) {
        let (_, is_true) = TF_FACTS[self.deck[self.idx]];
        self.last_delta.clear();
        for (id, &c) in &self.picks {
            let guessed_true = c == 0 || c == 2;
            let doubled = c >= 2;
            let delta = if guessed_true == is_true {
                if doubled { 50 } else { 25 }
            } else if doubled {
                -15
            } else {
                0
            };
            self.last_delta.insert(id.clone(), delta);
            let e = self.total.entry(id.clone()).or_insert(0);
            *e = (*e + delta).max(0);
        }
    }
}

impl Default for TrueOrFalse {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for TrueOrFalse {
    fn name(&self) -> &'static str {
        "TRUE OR FALSE"
    }
    fn phone_mode(&self) -> &'static str {
        "buttons"
    }
    fn duration_secs(&self) -> f32 {
        28.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        let mut deck: Vec<usize> = (0..TF_FACTS.len()).collect();
        deck.shuffle(&mut rand::rng());
        deck.truncate(5);
        self.deck = deck;
        self.idx = 0;
        self.elapsed = 0.0;
        self.reveal = 0.0;
        self.picks.clear();
        self.last_delta.clear();
        self.total.clear();
        self.expected = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();
        for p in players {
            self.total.insert(p.id.clone(), 0);
        }
        outbox.broadcast(ServerMsg::buttons("TRUE or FALSE? Double down if sure!", Self::choices()));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if self.reveal > 0.0 || self.picks.contains_key(id) {
            return;
        }
        if let Some(c) = json.get("choice").and_then(|v| v.as_u64())
            && c < 4
        {
            self.picks.insert(id.clone(), c as usize);
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected.remove(id);
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        if self.reveal > 0.0 {
            self.reveal -= dt;
            if self.reveal <= 0.0 {
                self.idx += 1;
                if self.idx >= self.deck.len() {
                    return true;
                }
                self.elapsed = 0.0;
                self.picks.clear();
                self.last_delta.clear();
            }
            return false;
        }
        self.elapsed += dt;
        let all = !self.expected.is_empty()
            && self.expected.iter().all(|id| self.picks.contains_key(id));
        if all || self.elapsed >= 4.2 {
            self.resolve();
            self.reveal = 1.2;
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Fact check complete! Check the TV."));
    }
    fn bot_hint(&self) -> crate::games::BotHint {
        if self.reveal > 0.0 || self.idx >= self.deck.len() {
            return crate::games::BotHint::None;
        }
        let (_, is_true) = TF_FACTS[self.deck[self.idx]];
        crate::games::BotHint::Choice {
            correct: if is_true { 2 } else { 3 },
            num_options: 4,
            round_token: self.idx,
        }
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.total.iter().map(|(k, &v)| (k.clone(), v)).collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let (fact, is_true) = TF_FACTS[self.deck[self.idx.min(self.deck.len() - 1)]];
        let spot = if self.reveal > 0.0 {
            TvSpotlight {
                text: if is_true { "IT'S TRUE!".into() } else { "IT'S FALSE!".into() },
                text_rgb: (1.0, 1.0, 1.0),
                bg_rgb: if is_true { (0.14, 0.56, 0.28) } else { (0.64, 0.16, 0.20) },
            }
        } else {
            TvSpotlight {
                text: fact.to_string(),
                text_rgb: (1.0, 1.0, 1.0),
                bg_rgb: (0.14, 0.18, 0.32),
            }
        };
        let entries = players
            .iter()
            .map(|p| {
                let pts = self.total.get(&p.id).copied().unwrap_or(0);
                let (st, act, bad) = if self.reveal > 0.0 {
                    match self.last_delta.get(&p.id).copied() {
                        Some(d) if d > 0 => (format!("{pts} pts (+{d}!)"), true, false),
                        Some(d) if d < 0 => (format!("{pts} pts ({d}!)"), false, true),
                        _ => (format!("{pts} pts (0)"), false, true),
                    }
                } else if self.picks.contains_key(&p.id) {
                    (format!("{pts} pts (LOCKED)"), true, false)
                } else {
                    (format!("{pts} pts"), false, false)
                };
                TvEntry {
                    name: p.name.clone(),
                    color_rgb: p.color_rgb,
                    status: st,
                    progress: (pts as f32 / 350.0).clamp(0.0, 1.0),
                    active: act,
                    eliminated: bad,
                }
            })
            .collect();
        TvView {
            headline: format!("TRUE OR FALSE  ({}/{})", (self.idx + 1).min(5), 5),
            subtext: "Guess TRUE or FALSE — use 2x buttons to double down!".to_string(),
            banner_rgb: (0.18, 0.28, 0.48),
            spotlight: Some(spot),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

// ===========================================================================
// 26. WORD SCRAMBLE (5-Round Speed Anagram)
// ===========================================================================

const SCRAMBLES: &[(&str, [&str; 4], usize)] = &[
    ("Z P I Z A", ["PIZZA", "PLAZA", "PRIZE", "PASTA"], 0),
    ("T R O B O", ["ROTOR", "ROBOT", "BOOTH", "ORBIT"], 1),
    ("G A M O N", ["MAGMA", "MASON", "MANGO", "MANOR"], 2),
    ("T I G R E", ["TIGER", "RIDGE", "TIGHT", "TRITE"], 0),
    ("C O E A N", ["CANOE", "CRANE", "ACORN", "OCEAN"], 3),
    ("P L E P A", ["MAPLE", "APPLE", "LAPEL", "PEARL"], 1),
    ("H A S R K", ["SPARK", "SHARK", "SHARP", "STARK"], 1),
    ("S I M U C", ["MAGIC", "MIMIC", "MUSIC", "MUCUS"], 2),
    ("D L O U C", ["COULD", "CROWD", "CLOUD", "CLOWN"], 2),
    ("R A I N T", ["TRAIN", "TRAIT", "GRAIN", "BRAIN"], 0),
];

pub struct WordScramble {
    deck: Vec<usize>,
    idx: usize,
    elapsed: f32,
    pause: f32,
    expected: HashSet<PlayerId>,
    ans: HashMap<PlayerId, Option<i32>>,
    total: HashMap<PlayerId, i32>,
}

impl WordScramble {
    pub fn new() -> Self {
        let mut deck: Vec<usize> = (0..SCRAMBLES.len()).collect();
        deck.shuffle(&mut rand::rng());
        deck.truncate(5);
        Self {
            deck,
            idx: 0,
            elapsed: 0.0,
            pause: 0.0,
            expected: HashSet::new(),
            ans: HashMap::new(),
            total: HashMap::new(),
        }
    }
    fn push(&self, outbox: &mut Outbox) {
        let (scram, words, _) = SCRAMBLES[self.deck[self.idx]];
        let opts = words
            .iter()
            .enumerate()
            .map(|(i, w)| Choice {
                id: i.to_string(),
                label: (*w).to_string(),
                color: Some(BTN_HEX[i].to_string()),
            })
            .collect();
        outbox.broadcast(ServerMsg::buttons(format!("Unscramble: {scram}"), opts));
    }
}

impl Default for WordScramble {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for WordScramble {
    fn name(&self) -> &'static str {
        "WORD SCRAMBLE"
    }
    fn phone_mode(&self) -> &'static str {
        "buttons"
    }
    fn duration_secs(&self) -> f32 {
        26.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        let mut deck: Vec<usize> = (0..SCRAMBLES.len()).collect();
        deck.shuffle(&mut rand::rng());
        deck.truncate(5);
        self.deck = deck;
        self.idx = 0;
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
        self.push(outbox);
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if self.pause > 0.0 || self.ans.contains_key(id) {
            return;
        }
        let Some(c) = json.get("choice").and_then(|v| v.as_u64()) else {
            return;
        };
        let (_, _, ok_idx) = SCRAMBLES[self.deck[self.idx]];
        if c as usize == ok_idx {
            let pts = (45.0 - self.elapsed * 8.0).round().clamp(15.0, 45.0) as i32;
            *self.total.entry(id.clone()).or_insert(0) += pts;
            self.ans.insert(id.clone(), Some(pts));
        } else {
            self.ans.insert(id.clone(), None);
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
                self.ans.clear();
                self.push(outbox);
            }
            return false;
        }
        self.elapsed += dt;
        let all = !self.expected.is_empty()
            && self.expected.iter().all(|id| self.ans.contains_key(id));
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
            correct: SCRAMBLES[self.deck[self.idx]].2,
            num_options: 4,
            round_token: self.idx,
        }
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.total.iter().map(|(k, &v)| (k.clone(), v)).collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let (scram, words, ok_idx) = SCRAMBLES[self.deck[self.idx.min(self.deck.len() - 1)]];
        let spot = if self.pause > 0.0 {
            TvSpotlight {
                text: format!("WORD: {}", words[ok_idx]),
                text_rgb: (0.20, 0.88, 0.48),
                bg_rgb: (0.10, 0.14, 0.22),
            }
        } else {
            TvSpotlight {
                text: scram.to_string(),
                text_rgb: (0.98, 0.85, 0.20),
                bg_rgb: (0.16, 0.14, 0.30),
            }
        };
        let entries = players
            .iter()
            .map(|p| {
                let pts = self.total.get(&p.id).copied().unwrap_or(0);
                let (st, act, bad) = match self.ans.get(&p.id) {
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
            headline: format!("WORD SCRAMBLE  ({}/{})", (self.idx + 1).min(5), 5),
            subtext: "Unscramble the letters on your phone!".to_string(),
            banner_rgb: (0.26, 0.18, 0.46),
            spotlight: Some(spot),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

// ===========================================================================
// 27. CAPITAL QUIZ (5-Round World Geography)
// ===========================================================================

const CAPITALS: &[(&str, [&str; 4], usize)] = &[
    ("JAPAN", ["KYOTO", "TOKYO", "OSAKA", "SEOUL"], 1),
    ("BRAZIL", ["RIO", "SAO PAULO", "BRASILIA", "LIMA"], 2),
    ("EGYPT", ["CAIRO", "ALEXANDRIA", "TUNIS", "AMMAN"], 0),
    ("AUSTRALIA", ["SYDNEY", "MELBOURNE", "PERTH", "CANBERRA"], 3),
    ("CANADA", ["TORONTO", "OTTAWA", "VANCOUVER", "MONTREAL"], 1),
    ("ITALY", ["MILAN", "VENICE", "ROME", "NAPLES"], 2),
    ("SOUTH KOREA", ["SEOUL", "BUSAN", "TOKYO", "TAIPEI"], 0),
    ("MEXICO", ["CANCUN", "GUADALAJARA", "MONTERREY", "MEXICO CITY"], 3),
    ("SPAIN", ["BARCELONA", "MADRID", "SEVILLE", "LISBON"], 1),
    ("SWITZERLAND", ["ZURICH", "GENEVA", "BERN", "BASEL"], 2),
];

pub struct CapitalQuiz {
    deck: Vec<usize>,
    idx: usize,
    elapsed: f32,
    pause: f32,
    expected: HashSet<PlayerId>,
    ans: HashMap<PlayerId, Option<i32>>,
    total: HashMap<PlayerId, i32>,
}

impl CapitalQuiz {
    pub fn new() -> Self {
        let mut deck: Vec<usize> = (0..CAPITALS.len()).collect();
        deck.shuffle(&mut rand::rng());
        deck.truncate(5);
        Self {
            deck,
            idx: 0,
            elapsed: 0.0,
            pause: 0.0,
            expected: HashSet::new(),
            ans: HashMap::new(),
            total: HashMap::new(),
        }
    }
    fn push(&self, outbox: &mut Outbox) {
        let (country, cities, _) = CAPITALS[self.deck[self.idx]];
        let opts = cities
            .iter()
            .enumerate()
            .map(|(i, c)| Choice {
                id: i.to_string(),
                label: (*c).to_string(),
                color: Some(BTN_HEX[i].to_string()),
            })
            .collect();
        outbox.broadcast(ServerMsg::buttons(format!("Capital of {country}?"), opts));
    }
}

impl Default for CapitalQuiz {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for CapitalQuiz {
    fn name(&self) -> &'static str {
        "CAPITAL QUIZ"
    }
    fn phone_mode(&self) -> &'static str {
        "buttons"
    }
    fn duration_secs(&self) -> f32 {
        26.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        let mut deck: Vec<usize> = (0..CAPITALS.len()).collect();
        deck.shuffle(&mut rand::rng());
        deck.truncate(5);
        self.deck = deck;
        self.idx = 0;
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
        self.push(outbox);
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if self.pause > 0.0 || self.ans.contains_key(id) {
            return;
        }
        let Some(c) = json.get("choice").and_then(|v| v.as_u64()) else {
            return;
        };
        let (_, _, ok_idx) = CAPITALS[self.deck[self.idx]];
        if c as usize == ok_idx {
            let pts = (45.0 - self.elapsed * 8.0).round().clamp(15.0, 45.0) as i32;
            *self.total.entry(id.clone()).or_insert(0) += pts;
            self.ans.insert(id.clone(), Some(pts));
        } else {
            self.ans.insert(id.clone(), None);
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
                self.ans.clear();
                self.push(outbox);
            }
            return false;
        }
        self.elapsed += dt;
        let all = !self.expected.is_empty()
            && self.expected.iter().all(|id| self.ans.contains_key(id));
        if all || self.elapsed >= 4.2 {
            self.pause = 0.7;
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Passport stamped! Check the TV."));
    }
    fn bot_hint(&self) -> crate::games::BotHint {
        if self.pause > 0.0 || self.idx >= self.deck.len() {
            return crate::games::BotHint::None;
        }
        crate::games::BotHint::Choice {
            correct: CAPITALS[self.deck[self.idx]].2,
            num_options: 4,
            round_token: self.idx,
        }
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.total.iter().map(|(k, &v)| (k.clone(), v)).collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let (country, cities, ok_idx) = CAPITALS[self.deck[self.idx.min(self.deck.len() - 1)]];
        let spot = if self.pause > 0.0 {
            TvSpotlight {
                text: format!("{country} -> {}", cities[ok_idx]),
                text_rgb: (0.20, 0.88, 0.48),
                bg_rgb: (0.10, 0.16, 0.24),
            }
        } else {
            TvSpotlight {
                text: format!("CAPITAL OF {country}?"),
                text_rgb: (1.0, 1.0, 1.0),
                bg_rgb: (0.12, 0.22, 0.36),
            }
        };
        let entries = players
            .iter()
            .map(|p| {
                let pts = self.total.get(&p.id).copied().unwrap_or(0);
                let (st, act, bad) = match self.ans.get(&p.id) {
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
            headline: format!("CAPITAL QUIZ  ({}/{})", (self.idx + 1).min(5), 5),
            subtext: "Tap the capital city as fast as you can!".to_string(),
            banner_rgb: (0.12, 0.36, 0.44),
            spotlight: Some(spot),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

// ===========================================================================
// 28. MAJORITY RULES (4-Turn Party Dilemmas)
// ===========================================================================

const DILEMMAS: &[(&str, &str, &str)] = &[
    ("Pineapple on pizza?", "YES! Delicious", "NO! Crime"),
    ("Cats or Dogs?", "CATS", "DOGS"),
    ("Time travel: Past or Future?", "THE PAST", "THE FUTURE"),
    ("Coffee or Tea?", "COFFEE", "TEA"),
    ("Beach or Mountains?", "BEACH", "MOUNTAINS"),
    ("Early Bird or Night Owl?", "EARLY BIRD", "NIGHT OWL"),
    ("Superpower: Fly or Invisible?", "FLY", "INVISIBLE"),
    ("Movies at Home or Theater?", "HOME COUCH", "THEATER"),
];

pub struct MajorityRules {
    deck: Vec<usize>,
    idx: usize,
    elapsed: f32,
    reveal: f32,
    expected: HashSet<PlayerId>,
    picks: HashMap<PlayerId, usize>,
    win_side: Option<usize>,
    total: HashMap<PlayerId, i32>,
}

impl MajorityRules {
    pub fn new() -> Self {
        let mut deck: Vec<usize> = (0..DILEMMAS.len()).collect();
        deck.shuffle(&mut rand::rng());
        deck.truncate(4);
        Self {
            deck,
            idx: 0,
            elapsed: 0.0,
            reveal: 0.0,
            expected: HashSet::new(),
            picks: HashMap::new(),
            win_side: None,
            total: HashMap::new(),
        }
    }
    fn push(&self, outbox: &mut Outbox) {
        let (q, a, b) = DILEMMAS[self.deck[self.idx]];
        let opts = vec![
            Choice { id: "0".into(), label: a.into(), color: Some("#3498db".into()) },
            Choice { id: "1".into(), label: b.into(), color: Some("#e67e22".into()) },
        ];
        outbox.broadcast(ServerMsg::vote(q, opts));
    }
}

impl Default for MajorityRules {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for MajorityRules {
    fn name(&self) -> &'static str {
        "MAJORITY RULES"
    }
    fn phone_mode(&self) -> &'static str {
        "vote"
    }
    fn duration_secs(&self) -> f32 {
        28.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        let mut deck: Vec<usize> = (0..DILEMMAS.len()).collect();
        deck.shuffle(&mut rand::rng());
        deck.truncate(4);
        self.deck = deck;
        self.idx = 0;
        self.elapsed = 0.0;
        self.reveal = 0.0;
        self.picks.clear();
        self.win_side = None;
        self.total.clear();
        self.expected = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();
        for p in players {
            self.total.insert(p.id.clone(), 0);
        }
        self.push(outbox);
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if self.reveal > 0.0 || self.picks.contains_key(id) {
            return;
        }
        if let Some(s) = json.get("choice").and_then(|v| v.as_str())
            && let Ok(c) = s.parse::<usize>()
            && c < 2
        {
            self.picks.insert(id.clone(), c);
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected.remove(id);
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        if self.reveal > 0.0 {
            self.reveal -= dt;
            if self.reveal <= 0.0 {
                self.idx += 1;
                if self.idx >= self.deck.len() {
                    return true;
                }
                self.elapsed = 0.0;
                self.picks.clear();
                self.win_side = None;
                self.push(outbox);
            }
            return false;
        }
        self.elapsed += dt;
        let all = !self.expected.is_empty()
            && self.expected.iter().all(|id| self.picks.contains_key(id));
        if all || self.elapsed >= 5.0 {
            let c0 = self.picks.values().filter(|&&v| v == 0).count();
            let c1 = self.picks.values().filter(|&&v| v == 1).count();
            let win = if c0 > c1 {
                Some(0)
            } else if c1 > c0 {
                Some(1)
            } else {
                None // tie: everyone gets +30
            };
            self.win_side = win;
            for (id, &v) in &self.picks {
                let gain = match win {
                    Some(w) if w == v => 60,
                    None => 30,
                    _ => 0,
                };
                *self.total.entry(id.clone()).or_insert(0) += gain;
            }
            self.reveal = 1.6;
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Polls closed! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.total.iter().map(|(k, &v)| (k.clone(), v)).collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let (q, a, b) = DILEMMAS[self.deck[self.idx.min(self.deck.len() - 1)]];
        let spot = if self.reveal > 0.0 {
            let txt = match self.win_side {
                Some(0) => format!("MAJORITY: {a}!"),
                Some(1) => format!("MAJORITY: {b}!"),
                _ => "EXACT TIE! (+30 ALL)".to_string(),
            };
            TvSpotlight {
                text: txt,
                text_rgb: (0.98, 0.85, 0.20),
                bg_rgb: (0.16, 0.24, 0.36),
            }
        } else {
            TvSpotlight {
                text: q.to_string(),
                text_rgb: (1.0, 1.0, 1.0),
                bg_rgb: (0.20, 0.16, 0.36),
            }
        };
        let entries = players
            .iter()
            .map(|p| {
                let pts = self.total.get(&p.id).copied().unwrap_or(0);
                let voted = self.picks.contains_key(&p.id);
                TvEntry {
                    name: p.name.clone(),
                    color_rgb: p.color_rgb,
                    status: if voted { format!("{pts} pts (VOTED)") } else { format!("{pts} pts") },
                    progress: (pts as f32 / 240.0).clamp(0.0, 1.0),
                    active: voted,
                    eliminated: false,
                }
            })
            .collect();
        TvView {
            headline: format!("MAJORITY RULES  ({}/{})", (self.idx + 1).min(4), 4),
            subtext: "Vote with the crowd to score +60 pts!".to_string(),
            banner_rgb: (0.22, 0.30, 0.50),
            spotlight: Some(spot),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

// ===========================================================================
// 29. MINORITY RULES (Smallest Non-Zero Group Wins!)
// ===========================================================================

pub struct MinorityRules {
    turn: usize,
    elapsed: f32,
    reveal: f32,
    expected: HashSet<PlayerId>,
    picks: HashMap<PlayerId, usize>,
    win_opts: HashSet<usize>,
    total: HashMap<PlayerId, i32>,
}

impl MinorityRules {
    pub fn new() -> Self {
        Self {
            turn: 0,
            elapsed: 0.0,
            reveal: 0.0,
            expected: HashSet::new(),
            picks: HashMap::new(),
            win_opts: HashSet::new(),
            total: HashMap::new(),
        }
    }
    fn choices() -> Vec<Choice> {
        ["A", "B", "C", "D"]
            .iter()
            .enumerate()
            .map(|(i, l)| Choice {
                id: i.to_string(),
                label: (*l).to_string(),
                color: Some(BTN_HEX[i].to_string()),
            })
            .collect()
    }
}

impl Default for MinorityRules {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for MinorityRules {
    fn name(&self) -> &'static str {
        "MINORITY RULES"
    }
    fn phone_mode(&self) -> &'static str {
        "buttons"
    }
    fn duration_secs(&self) -> f32 {
        24.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.turn = 0;
        self.elapsed = 0.0;
        self.reveal = 0.0;
        self.picks.clear();
        self.win_opts.clear();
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
            "Pick A, B, C, or D — SMALLEST non-zero group wins +80!",
            Self::choices(),
        ));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, _outbox: &mut Outbox) {
        if self.reveal > 0.0 || self.picks.contains_key(id) {
            return;
        }
        if let Some(c) = json.get("choice").and_then(|v| v.as_u64())
            && c < 4
        {
            self.picks.insert(id.clone(), c as usize);
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected.remove(id);
    }
    fn update(&mut self, dt: f32, _outbox: &mut Outbox) -> bool {
        if self.reveal > 0.0 {
            self.reveal -= dt;
            if self.reveal <= 0.0 {
                self.turn += 1;
                if self.turn >= 4 {
                    return true;
                }
                self.elapsed = 0.0;
                self.picks.clear();
                self.win_opts.clear();
            }
            return false;
        }
        self.elapsed += dt;
        let all = !self.expected.is_empty()
            && self.expected.iter().all(|id| self.picks.contains_key(id));
        if all || self.elapsed >= 4.0 {
            let mut counts = [0usize; 4];
            for &c in self.picks.values() {
                if c < 4 {
                    counts[c] += 1;
                }
            }
            let min_nonzero = counts.iter().copied().filter(|&n| n > 0).min();
            self.win_opts.clear();
            if let Some(m) = min_nonzero {
                for (opt, &cnt) in counts.iter().enumerate() {
                    if cnt == m {
                        self.win_opts.insert(opt);
                    }
                }
            }
            for (id, &c) in &self.picks {
                if self.win_opts.contains(&c) {
                    *self.total.entry(id.clone()).or_insert(0) += 60;
                }
            }
            self.reveal = 1.4;
        }
        false
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Round over! Check the TV."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        self.total.iter().map(|(k, &v)| (k.clone(), v)).collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        let labels = ["A", "B", "C", "D"];
        let spot = if self.reveal > 0.0 {
            let mut wins: Vec<&str> = self.win_opts.iter().map(|&i| labels[i]).collect();
            wins.sort();
            TvSpotlight {
                text: if wins.is_empty() {
                    "NO PICKS!".to_string()
                } else {
                    format!("MINORITY WINNERS: {}!", wins.join(", "))
                },
                text_rgb: (0.98, 0.85, 0.20),
                bg_rgb: (0.16, 0.22, 0.34),
            }
        } else {
            TvSpotlight {
                text: "PICK A, B, C, OR D!".to_string(),
                text_rgb: (1.0, 1.0, 1.0),
                bg_rgb: (0.24, 0.14, 0.34),
            }
        };
        let entries = players
            .iter()
            .map(|p| {
                let pts = self.total.get(&p.id).copied().unwrap_or(0);
                let picked = self.picks.get(&p.id).copied();
                let won = self.reveal > 0.0 && picked.is_some_and(|c| self.win_opts.contains(&c));
                TvEntry {
                    name: p.name.clone(),
                    color_rgb: p.color_rgb,
                    status: if won {
                        format!("{pts} pts (+80 MINORITY!)")
                    } else if picked.is_some() {
                        format!("{pts} pts (LOCKED)")
                    } else {
                        format!("{pts} pts")
                    },
                    progress: (pts as f32 / 320.0).clamp(0.0, 1.0),
                    active: won,
                    eliminated: self.reveal > 0.0 && !won,
                }
            })
            .collect();
        TvView {
            headline: format!("MINORITY RULES  ({}/{})", (self.turn + 1).min(4), 4),
            subtext: "Pick the LEAST popular button to score +80 pts!".to_string(),
            banner_rgb: (0.34, 0.16, 0.44),
            spotlight: Some(spot),
            entries,
            gallery: Vec::new(),
            arena: None,
        }
    }
}

// ===========================================================================
// 30. ACRONYM BATTLE (Write Funniest Meaning + Vote!)
// ===========================================================================

const ACRONYMS: &[&str] = &[
    "S.O.S.", "V.I.P.", "B.R.B.", "W.F.H.", "F.O.M.O.", "G.O.A.T.", "Y.O.L.O.", "T.G.I.F.",
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum AcroPhase {
    Writing(f32),
    Voting(f32),
    Reveal(f32),
}

pub struct AcronymBattle {
    acronym: String,
    phase: AcroPhase,
    players: Vec<PlayerSnapshot>,
    expected: HashSet<PlayerId>,
    entries: HashMap<PlayerId, String>,
    votes: HashMap<PlayerId, PlayerId>,
}

impl AcronymBattle {
    pub fn new() -> Self {
        let ac = ACRONYMS[rand::rng().random_range(0..ACRONYMS.len())].to_string();
        Self {
            acronym: ac,
            phase: AcroPhase::Writing(20.0),
            players: Vec::new(),
            expected: HashSet::new(),
            entries: HashMap::new(),
            votes: HashMap::new(),
        }
    }
    fn start_voting(&mut self, outbox: &mut Outbox) {
        if self.entries.is_empty() {
            self.phase = AcroPhase::Reveal(0.0);
            outbox.broadcast(ServerMsg::wait("No acronyms submitted!"));
            return;
        }
        self.phase = AcroPhase::Voting(14.0);
        let allow_self = self.entries.len() <= 1;
        for voter in &self.players {
            let opts: Vec<Choice> = self
                .entries
                .iter()
                .filter(|(author, _)| allow_self || **author != voter.id)
                .map(|(author, text)| Choice {
                    id: author.clone(),
                    label: text.clone(),
                    color: None,
                })
                .collect();
            if opts.is_empty() {
                outbox.send_to(voter.id.clone(), ServerMsg::wait("Look at the TV!"));
            } else {
                outbox.send_to(
                    voter.id.clone(),
                    ServerMsg::vote(format!("Funniest meaning for {}?", self.acronym), opts),
                );
            }
        }
    }
}

impl Default for AcronymBattle {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for AcronymBattle {
    fn name(&self) -> &'static str {
        "ACRONYM BATTLE"
    }
    fn phone_mode(&self) -> &'static str {
        "text"
    }
    fn duration_secs(&self) -> f32 {
        40.0
    }
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.acronym = ACRONYMS[rand::rng().random_range(0..ACRONYMS.len())].to_string();
        self.phase = AcroPhase::Writing(20.0);
        self.players = players.to_vec();
        self.expected = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();
        self.entries.clear();
        self.votes.clear();
        outbox.broadcast(ServerMsg::text(format!(
            "What does {} REALLY stand for? Write the funniest answer!",
            self.acronym
        )));
    }
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, outbox: &mut Outbox) {
        match self.phase {
            AcroPhase::Writing(_) => {
                if self.entries.contains_key(id) {
                    return;
                }
                if let Some(raw) = json.get("text").and_then(|v| v.as_str()) {
                    let clean: String = raw
                        .trim()
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(32)
                        .collect();
                    if !clean.is_empty() {
                        self.entries.insert(id.clone(), clean);
                    }
                }
            }
            AcroPhase::Voting(_) => {
                if self.votes.contains_key(id) {
                    return;
                }
                if let Some(choice) = json.get("choice").and_then(|v| v.as_str())
                    && self.entries.contains_key(choice)
                    && (self.entries.len() <= 1 || choice != id.as_str())
                {
                    self.votes.insert(id.clone(), choice.to_string());
                    outbox.send_to(id.clone(), ServerMsg::wait("Vote locked in! Look at TV."));
                }
            }
            AcroPhase::Reveal(_) => {}
        }
    }
    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected.remove(id);
    }
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        match &mut self.phase {
            AcroPhase::Writing(rem) => {
                *rem -= dt;
                let all = !self.expected.is_empty()
                    && self.expected.iter().all(|id| self.entries.contains_key(id));
                if all || *rem <= 0.0 {
                    self.start_voting(outbox);
                }
                false
            }
            AcroPhase::Voting(rem) => {
                *rem -= dt;
                let all = !self.expected.is_empty()
                    && self.expected.iter().all(|id| self.votes.contains_key(id));
                if all || *rem <= 0.0 {
                    self.phase = AcroPhase::Reveal(0.0);
                    outbox.broadcast(ServerMsg::wait("Results on TV!"));
                }
                false
            }
            AcroPhase::Reveal(e) => {
                *e += dt;
                *e >= 4.5
            }
        }
    }
    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Round over! Check the scoreboard."));
    }
    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let mut counts: HashMap<&str, i32> = HashMap::new();
        for target in self.votes.values() {
            *counts.entry(target.as_str()).or_insert(0) += 1;
        }
        let max_votes = counts.values().copied().max().unwrap_or(0);
        self.players
            .iter()
            .map(|p| {
                let base = if self.entries.contains_key(&p.id) { 30 } else { 0 };
                let v = counts.get(p.id.as_str()).copied().unwrap_or(0);
                let win_bonus = if max_votes > 0 && v == max_votes { 80 } else { 0 };
                (p.id.clone(), base + win_bonus + (v * 30).min(90))
            })
            .collect()
    }
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        match self.phase {
            AcroPhase::Writing(rem) => {
                let entries = players
                    .iter()
                    .map(|p| {
                        let ok = self.entries.contains_key(&p.id);
                        TvEntry {
                            name: p.name.clone(),
                            color_rgb: p.color_rgb,
                            status: if ok { "SUBMITTED!".into() } else { "Writing...".into() },
                            progress: if ok { 1.0 } else { 0.15 },
                            active: ok,
                            eliminated: false,
                        }
                    })
                    .collect();
                TvView {
                    headline: "ACRONYM BATTLE!".to_string(),
                    subtext: format!("Write the funniest meaning ({:.0}s left)!", rem.max(0.0)),
                    banner_rgb: (0.40, 0.18, 0.44),
                    spotlight: Some(TvSpotlight {
                        text: format!("DEFINE: {}", self.acronym),
                        text_rgb: (0.98, 0.85, 0.20),
                        bg_rgb: (0.20, 0.12, 0.28),
                    }),
                    entries,
                    gallery: Vec::new(),
                    arena: None,
                }
            }
            AcroPhase::Voting(rem) => {
                let entries = players
                    .iter()
                    .map(|p| {
                        let ok = self.votes.contains_key(&p.id);
                        TvEntry {
                            name: p.name.clone(),
                            color_rgb: p.color_rgb,
                            status: if ok { "VOTED!".into() } else { "Picking favorite...".into() },
                            progress: if ok { 1.0 } else { 0.15 },
                            active: ok,
                            eliminated: false,
                        }
                    })
                    .collect();
                TvView {
                    headline: "VOTE FOR THE FUNNIEST!".to_string(),
                    subtext: format!("{}  —  {:.0}s left to vote!", self.acronym, rem.max(0.0)),
                    banner_rgb: (0.20, 0.28, 0.52),
                    spotlight: Some(TvSpotlight {
                        text: self.acronym.clone(),
                        text_rgb: (1.0, 1.0, 1.0),
                        bg_rgb: (0.14, 0.18, 0.34),
                    }),
                    entries,
                    gallery: Vec::new(),
                    arena: None,
                }
            }
            AcroPhase::Reveal(_) => {
                let mut counts: HashMap<&str, u32> = HashMap::new();
                for t in self.votes.values() {
                    *counts.entry(t.as_str()).or_insert(0) += 1;
                }
                let max_v = counts.values().copied().max().unwrap_or(0);
                let entries = players
                    .iter()
                    .map(|p| {
                        let txt = self.entries.get(&p.id).cloned().unwrap_or_else(|| "(none)".into());
                        let v = counts.get(p.id.as_str()).copied().unwrap_or(0);
                        TvEntry {
                            name: p.name.clone(),
                            color_rgb: p.color_rgb,
                            status: format!("\"{txt}\"  —  {v} votes"),
                            progress: if max_v > 0 { v as f32 / max_v as f32 } else { 0.1 },
                            active: max_v > 0 && v == max_v,
                            eliminated: false,
                        }
                    })
                    .collect();
                TvView {
                    headline: format!("{} — RESULTS!", self.acronym),
                    subtext: "+50 pts per vote received!".to_string(),
                    banner_rgb: (0.16, 0.44, 0.30),
                    spotlight: Some(TvSpotlight {
                        text: self.acronym.clone(),
                        text_rgb: (0.98, 0.85, 0.20),
                        bg_rgb: (0.12, 0.26, 0.20),
                    }),
                    entries,
                    gallery: Vec::new(),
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

    #[test]
    fn minority_rules_rewards_least_picked_group() {
        let mut g = MinorityRules::new();
        let mut out = Outbox::default();
        let ps = vec![
            PlayerSnapshot { id: "p1".into(), name: "A".into(), color_rgb: (1.0, 0.0, 0.0), color_hex: "#f00", connected: true },
            PlayerSnapshot { id: "p2".into(), name: "B".into(), color_rgb: (0.0, 1.0, 0.0), color_hex: "#0f0", connected: true },
            PlayerSnapshot { id: "p3".into(), name: "C".into(), color_rgb: (0.0, 0.0, 1.0), color_hex: "#00f", connected: true },
        ];
        g.on_enter(&ps, &mut out);
        g.on_input(&"p1".into(), &json!({"choice": 0}), &mut out);
        g.on_input(&"p2".into(), &json!({"choice": 0}), &mut out);
        g.on_input(&"p3".into(), &json!({"choice": 2}), &mut out);
        g.update(0.1, &mut out);
        let sc: HashMap<_, _> = g.scores().into_iter().collect();
        assert_eq!(sc["p3"], 60);
        assert_eq!(sc["p1"], 0);
    }
}
