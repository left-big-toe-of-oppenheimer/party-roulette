//! Microgame: "Draw & Vote".
//! Phase 1: Phones sketch the prompt on a touch canvas and submit a 96x96 PNG.
//! Phase 2: All drawings appear on the TV; players vote for their favorite.
//! Phase 3: Artists and vote counts are revealed and the winning artist is crowned!

use std::collections::{HashMap, HashSet};

use rand::RngExt;

use crate::games::{Microgame, TvDrawing, TvEntry, TvSpotlight, TvView};
use crate::net::{Choice, PlayerId, ServerMsg};
use crate::state::{Outbox, PlayerSnapshot};

const DRAW_SECS: f32 = 18.0;
const VOTE_SECS: f32 = 12.0;
const REVEAL_SECS: f32 = 4.5;
const MAX_ROUND_SECS: f32 = 36.0;
const MAX_PNG_BYTES: usize = 64 * 1024;

const DRAW_PROMPTS: &[&str] = &[
    "A very suspicious cat",
    "A penguin driving a car",
    "An alien trying pizza for the first time",
    "A dinosaur doing yoga",
    "A shark wearing a tuxedo",
    "A grumpy potato",
    "A wizard who lost their hat",
    "A frog riding a skateboard",
    "A robot making pancakes",
    "A dog pretending to be a boss",
    "A haunted toaster",
    "A duck with sunglasses",
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Drawing { remaining: f32 },
    Voting { remaining: f32 },
    Revealing { elapsed: f32 },
}

pub struct DrawVote {
    prompt: String,
    phase: Phase,
    players: Vec<PlayerSnapshot>,
    expected_players: HashSet<PlayerId>,
    /// Ordered list of (artist_id, png_bytes) in submission order.
    drawings: Vec<(PlayerId, Vec<u8>)>,
    submitted: HashSet<PlayerId>,
    votes: HashMap<PlayerId, PlayerId>, // voter -> artist_id
}

impl DrawVote {
    pub fn new() -> Self {
        let prompt = DRAW_PROMPTS[rand::rng().random_range(0..DRAW_PROMPTS.len())].to_string();
        Self {
            prompt,
            phase: Phase::Drawing {
                remaining: DRAW_SECS,
            },
            players: Vec::new(),
            expected_players: HashSet::new(),
            drawings: Vec::new(),
            submitted: HashSet::new(),
            votes: HashMap::new(),
        }
    }

    fn enter_voting(&mut self, outbox: &mut Outbox) {
        if self.drawings.is_empty() {
            self.phase = Phase::Revealing { elapsed: 0.0 };
            outbox.broadcast(ServerMsg::wait("No drawings submitted!"));
            return;
        }
        self.phase = Phase::Voting {
            remaining: VOTE_SECS,
        };

        let allow_self = self.drawings.len() <= 1;
        for voter in &self.players {
            let options: Vec<Choice> = self
                .drawings
                .iter()
                .enumerate()
                .filter(|(_, (artist_id, _))| allow_self || *artist_id != voter.id)
                .map(|(idx, (artist_id, _))| Choice {
                    id: artist_id.clone(),
                    label: format!("Art #{}", idx + 1),
                    color: None,
                })
                .collect();

            if options.is_empty() {
                outbox.send_to(
                    voter.id.clone(),
                    ServerMsg::wait("Look at the TV while others vote!"),
                );
            } else {
                outbox.send_to(
                    voter.id.clone(),
                    ServerMsg::vote("Vote for the best drawing on the TV!", options),
                );
            }
        }
    }

    fn tally(&self) -> HashMap<PlayerId, u32> {
        let mut counts = HashMap::new();
        for target in self.votes.values() {
            *counts.entry(target.clone()).or_insert(0) += 1;
        }
        counts
    }

    fn winners(&self, counts: &HashMap<PlayerId, u32>) -> HashSet<PlayerId> {
        let max_v = counts.values().copied().max().unwrap_or(0);
        if max_v == 0 {
            return HashSet::new();
        }
        counts
            .iter()
            .filter(|(_, c)| **c == max_v)
            .map(|(id, _)| id.clone())
            .collect()
    }
}

impl Default for DrawVote {
    fn default() -> Self {
        Self::new()
    }
}

impl Microgame for DrawVote {
    fn name(&self) -> &'static str {
        "DRAW & VOTE"
    }

    fn phone_mode(&self) -> &'static str {
        "draw"
    }

    fn duration_secs(&self) -> f32 {
        MAX_ROUND_SECS
    }

    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox) {
        self.phase = Phase::Drawing {
            remaining: DRAW_SECS,
        };
        self.players = players.to_vec();
        self.expected_players = players
            .iter()
            .filter(|p| p.connected)
            .map(|p| p.id.clone())
            .collect();
        self.drawings.clear();
        self.submitted.clear();
        self.votes.clear();

        outbox.broadcast(ServerMsg::draw(format!("Draw: {}", self.prompt)));
    }

    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, outbox: &mut Outbox) {
        match self.phase {
            Phase::Drawing { .. } => {
                if self.submitted.contains(id) {
                    return;
                }
                let Some(data_url) = json.get("drawing").and_then(|v| v.as_str()) else {
                    return;
                };
                if let Some(png_bytes) = decode_png_data_url(data_url) {
                    self.submitted.insert(id.clone());
                    self.drawings.push((id.clone(), png_bytes));
                }
            }
            Phase::Voting { .. } => {
                if self.votes.contains_key(id) {
                    return;
                }
                let Some(choice) = json.get("choice").and_then(|v| v.as_str()) else {
                    return;
                };
                let valid = self.drawings.iter().any(|(artist, _)| artist == choice);
                if !valid {
                    return;
                }
                if self.drawings.len() > 1 && choice == id {
                    return;
                }
                self.votes.insert(id.clone(), choice.to_string());
                outbox.send_to(id.clone(), ServerMsg::wait("Vote locked in! Look at the TV."));
            }
            Phase::Revealing { .. } => {}
        }
    }

    fn on_player_leave(&mut self, id: &PlayerId, _outbox: &mut Outbox) {
        self.expected_players.remove(id);
    }

    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool {
        match &mut self.phase {
            Phase::Drawing { remaining } => {
                *remaining -= dt;
                let all_done = !self.expected_players.is_empty()
                    && self
                        .expected_players
                        .iter()
                        .all(|id| self.submitted.contains(id));
                if all_done || *remaining <= 0.0 {
                    self.enter_voting(outbox);
                }
                false
            }
            Phase::Voting { remaining } => {
                *remaining -= dt;
                let all_voted = !self.expected_players.is_empty()
                    && self
                        .expected_players
                        .iter()
                        .all(|id| self.votes.contains_key(id));
                if all_voted || *remaining <= 0.0 {
                    self.phase = Phase::Revealing { elapsed: 0.0 };
                    outbox.broadcast(ServerMsg::wait("Gallery reveal! Look at the TV!"));
                }
                false
            }
            Phase::Revealing { elapsed } => {
                *elapsed += dt;
                *elapsed >= REVEAL_SECS
            }
        }
    }

    fn on_exit(&mut self, outbox: &mut Outbox) {
        outbox.broadcast(ServerMsg::wait("Round over! Check the TV."));
    }

    fn scores(&self) -> Vec<(PlayerId, i32)> {
        let counts = self.tally();
        let winners = self.winners(&counts);
        let mut pts: HashMap<PlayerId, i32> = HashMap::new();

        for p in &self.players {
            pts.insert(p.id.clone(), 0);
        }
        // Submitting a drawing earns +30 participation points.
        for (artist, _) in &self.drawings {
            *pts.entry(artist.clone()).or_insert(0) += 30;
        }
        // Winning artist(s) get +120 points.
        for w in &winners {
            *pts.entry(w.clone()).or_insert(0) += 120;
        }
        // Voters who picked a winner get +50 points.
        for (voter, target) in &self.votes {
            if winners.contains(target) {
                *pts.entry(voter.clone()).or_insert(0) += 50;
            }
        }
        pts.into_iter().collect()
    }

    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView {
        match self.phase {
            Phase::Drawing { remaining } => {
                let done = self.submitted.len();
                let total = self.expected_players.len().max(players.len());
                let entries = players
                    .iter()
                    .map(|p| {
                        let is_done = self.submitted.contains(&p.id);
                        TvEntry {
                            name: p.name.clone(),
                            color_rgb: p.color_rgb,
                            status: if is_done {
                                "SUBMITTED!".to_string()
                            } else {
                                "Drawing...".to_string()
                            },
                            progress: if is_done { 1.0 } else { 0.15 },
                            active: is_done,
                            eliminated: false,
                        }
                    })
                    .collect();

                TvView {
                    headline: "DRAW & VOTE".to_string(),
                    subtext: format!(
                        "Draw on your phone! ({done}/{total} submitted, {:.0}s left)",
                        remaining.max(0.0)
                    ),
                    banner_rgb: (0.12, 0.42, 0.52),
                    spotlight: Some(TvSpotlight {
                        text: format!("DRAW: {}", self.prompt),
                        text_rgb: (1.0, 1.0, 1.0),
                        bg_rgb: (0.10, 0.24, 0.34),
                    }),
                    entries,
                    gallery: Vec::new(),
                    arena: None,
                }
            }
            Phase::Voting { remaining } => {
                let gallery = self
                    .drawings
                    .iter()
                    .enumerate()
                    .map(|(i, (artist_id, png_bytes))| TvDrawing {
                        key: artist_id.clone(),
                        label: format!("Art #{}", i + 1),
                        png_bytes: png_bytes.clone(),
                        highlight: false,
                    })
                    .collect();

                TvView {
                    headline: "VOTE FOR THE BEST ART!".to_string(),
                    subtext: format!(
                        "Prompt: \"{}\"  —  {:.0}s left to vote!",
                        self.prompt,
                        remaining.max(0.0)
                    ),
                    banner_rgb: (0.28, 0.22, 0.54),
                    spotlight: None,
                    entries: Vec::new(),
                    gallery,
                    arena: None,
                }
            }
            Phase::Revealing { .. } => {
                let counts = self.tally();
                let winners = self.winners(&counts);
                let gallery = self
                    .drawings
                    .iter()
                    .map(|(artist_id, png_bytes)| {
                        let artist_name = players
                            .iter()
                            .find(|p| p.id == *artist_id)
                            .map(|p| p.name.as_str())
                            .unwrap_or("Artist");
                        let votes = counts.get(artist_id).copied().unwrap_or(0);
                        let is_win = winners.contains(artist_id);
                        let label = if is_win {
                            format!("{artist_name} ({votes}v) WINNER!")
                        } else {
                            format!("{artist_name} ({votes}v)")
                        };
                        TvDrawing {
                            key: artist_id.clone(),
                            label,
                            png_bytes: png_bytes.clone(),
                            highlight: is_win,
                        }
                    })
                    .collect();

                TvView {
                    headline: "MASTERPIECE REVEAL!".to_string(),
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

/// Decodes a `data:image/png;base64,...` string into raw PNG bytes without external crates.
pub fn decode_png_data_url(data_url: &str) -> Option<Vec<u8>> {
    let b64 = data_url.strip_prefix("data:image/png;base64,")?;
    let bytes = decode_base64(b64)?;
    if bytes.len() < 8 || bytes.len() > MAX_PNG_BYTES {
        return None;
    }
    // Check PNG magic header
    if &bytes[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    Some(bytes)
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;

    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn base64_and_png_header_validation() {
        // Minimal 8-byte PNG signature in base64: iVBORw0KGgo=
        let decoded = decode_png_data_url("data:image/png;base64,iVBORw0KGgo=").expect("png");
        assert_eq!(&decoded[..8], b"\x89PNG\r\n\x1a\n");
        assert!(decode_png_data_url("data:image/jpeg;base64,AAAA").is_none());
    }

    #[test]
    fn draw_vote_full_flow_scores_winner_and_voter() {
        let mut game = DrawVote::new();
        let mut outbox = Outbox::default();
        let players = vec![
            PlayerSnapshot {
                id: "p1".into(),
                name: "Alice".into(),
                color_rgb: (1.0, 0.0, 0.0),
                color_hex: "#ff0000",
                connected: true,
            },
            PlayerSnapshot {
                id: "p2".into(),
                name: "Bob".into(),
                color_rgb: (0.0, 0.0, 1.0),
                color_hex: "#0000ff",
                connected: true,
            },
        ];

        game.on_enter(&players, &mut outbox);
        game.on_input(
            &"p1".into(),
            &json!({"drawing": "data:image/png;base64,iVBORw0KGgo="}),
            &mut outbox,
        );
        game.on_input(
            &"p2".into(),
            &json!({"drawing": "data:image/png;base64,iVBORw0KGgo="}),
            &mut outbox,
        );

        // Moves to Voting once all submitted
        game.update(0.1, &mut outbox);
        assert!(matches!(game.phase, Phase::Voting { .. }));

        game.on_input(&"p1".into(), &json!({"choice": "p2"}), &mut outbox);
        game.on_input(&"p2".into(), &json!({"choice": "p1"}), &mut outbox);
        game.update(0.1, &mut outbox);
        assert!(matches!(game.phase, Phase::Revealing { .. }));

        let scores: HashMap<_, _> = game.scores().into_iter().collect();
        // Tie: both got 1 vote -> 30 submit + 120 winner + 50 voted-for-winner = 200
        assert_eq!(scores["p1"], 200);
        assert_eq!(scores["p2"], 200);
    }
}
