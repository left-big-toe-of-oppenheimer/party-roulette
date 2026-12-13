//! Persistent user settings, CLI flags, game category packs, and all-time Hall of Fame.
//! Zero extra dependencies: uses serde/serde_json and standard XDG config paths.

use std::collections::HashMap;
use std::path::PathBuf;

use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};

use crate::games::{GameCategory, MicrogameKind};
use crate::net::DEFAULT_PORT;
use crate::state::{DEFAULT_ROUNDS, Player};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GamePack {
    #[default]
    All,
    ActionArena,
    SurvivalDodge,
    SportsTerritory,
    ReflexTiming,
    BrainTrivia,
    SocialCreative,
}

impl GamePack {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::ActionArena,
            Self::ActionArena => Self::SurvivalDodge,
            Self::SurvivalDodge => Self::SportsTerritory,
            Self::SportsTerritory => Self::ReflexTiming,
            Self::ReflexTiming => Self::BrainTrivia,
            Self::BrainTrivia => Self::SocialCreative,
            Self::SocialCreative => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "ALL 57 GAMES",
            Self::ActionArena => "ACTION ARENA (11)",
            Self::SurvivalDodge => "SURVIVAL & DODGE (12)",
            Self::SportsTerritory => "SPORTS & TERRITORY (11)",
            Self::ReflexTiming => "REFLEX & TIMING (11)",
            Self::BrainTrivia => "BRAIN & TRIVIA (7)",
            Self::SocialCreative => "SOCIAL & CREATIVE (5)",
        }
    }

    pub fn kinds(self) -> Vec<MicrogameKind> {
        match self {
            Self::All => MicrogameKind::all(),
            Self::ActionArena => MicrogameKind::by_category(GameCategory::ActionArena),
            Self::SurvivalDodge => MicrogameKind::by_category(GameCategory::SurvivalDodge),
            Self::SportsTerritory => MicrogameKind::by_category(GameCategory::SportsTerritory),
            Self::ReflexTiming => MicrogameKind::by_category(GameCategory::ReflexTiming),
            Self::BrainTrivia => MicrogameKind::by_category(GameCategory::BrainTrivia),
            Self::SocialCreative => MicrogameKind::by_category(GameCategory::SocialCreative),
        }
    }
}

#[derive(Resource, Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub rounds: usize,
    pub muted: bool,
    pub chaos_enabled: bool,
    pub game_pack: GamePack,
    pub windowed: bool,
    pub port: u16,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            rounds: DEFAULT_ROUNDS,
            muted: false,
            chaos_enabled: true,
            game_pack: GamePack::All,
            windowed: false,
            port: DEFAULT_PORT,
        }
    }
}

impl AppSettings {
    pub fn load() -> Self {
        let Some(path) = config_file("settings.json") else {
            return Self::default();
        };
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        match serde_json::from_str::<Self>(&raw) {
            Ok(mut s) => {
                s.rounds = s.rounds.clamp(1, MicrogameKind::all().len());
                s
            }
            Err(e) => {
                eprintln!("[config] ignoring malformed {}: {e}", path.display());
                Self::default()
            }
        }
    }

    pub fn save(&self) {
        let Some(path) = config_file("settings.json") else {
            return;
        };
        if let Some(parent) = path.parent()
            && let Err(e) = std::fs::create_dir_all(parent)
        {
            eprintln!("[config] cannot create {}: {e}", parent.display());
            return;
        }
        match serde_json::to_string_pretty(self) {
            Ok(json) => {
                if let Err(e) = std::fs::write(&path, json) {
                    eprintln!("[config] cannot write {}: {e}", path.display());
                }
            }
            Err(e) => eprintln!("[config] failed to serialize settings: {e}"),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlayerRecord {
    pub wins: u32,
    pub matches_played: u32,
    pub best_score: i32,
}

#[derive(Resource, Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HallOfFame {
    pub records: HashMap<String, PlayerRecord>,
}

impl HallOfFame {
    pub fn load() -> Self {
        let Some(path) = config_file("hall_of_fame.json") else {
            return Self::default();
        };
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = config_file("hall_of_fame.json") else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(&path, json);
        }
    }

    pub fn record_match(&mut self, players: &[Player]) {
        if players.is_empty() {
            return;
        }
        let max_score = players.iter().map(|p| p.total_score).max().unwrap_or(0);
        for p in players {
            let entry = self.records.entry(p.name.clone()).or_default();
            entry.matches_played += 1;
            if p.total_score > entry.best_score {
                entry.best_score = p.total_score;
            }
            if max_score > 0 && p.total_score == max_score {
                entry.wins += 1;
            }
        }
    }

    pub fn top_champions(&self, limit: usize) -> Vec<(&str, &PlayerRecord)> {
        let mut list: Vec<(&str, &PlayerRecord)> = self
            .records
            .iter()
            .map(|(name, rec)| (name.as_str(), rec))
            .collect();
        list.sort_by(|a, b| {
            b.1.wins
                .cmp(&a.1.wins)
                .then_with(|| b.1.best_score.cmp(&a.1.best_score))
                .then_with(|| a.0.cmp(b.0))
        });
        list.truncate(limit);
        list
    }
}

/// Action returned after parsing CLI flags.
#[derive(Debug, PartialEq, Eq)]
pub enum CliAction {
    Run,
    ExitOk(String),
}

pub fn apply_cli_and_env(settings: &mut AppSettings, args: &[String]) -> CliAction {
    if let Ok(env_port) = std::env::var("PARTY_ROULETTE_PORT")
        && let Ok(p) = env_port.parse::<u16>()
        && p > 0
    {
        settings.port = p;
    }

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                return CliAction::ExitOk(format!(
                    "Party Roulette v{}\n\
                     Local multiplayer TV + phone party game (57 microgames across 6 categories)\n\n\
                     USAGE:\n  party-roulette [OPTIONS]\n\n\
                     OPTIONS:\n  \
                     -p, --port <PORT>     Preferred HTTP/WebSocket port (default: {DEFAULT_PORT})\n  \
                     -r, --rounds <N>      Rounds per match (1..=57)\n  \
                     -w, --windowed        Start in windowed mode instead of borderless fullscreen\n  \
                     -m, --muted           Start with sound effects muted\n  \
                     -V, --version         Print version and exit\n  \
                     -h, --help            Print this help message and exit",
                    env!("CARGO_PKG_VERSION")
                ));
            }
            "-V" | "--version" => {
                return CliAction::ExitOk(format!(
                    "party-roulette {}",
                    env!("CARGO_PKG_VERSION")
                ));
            }
            "-w" | "--windowed" => settings.windowed = true,
            "-m" | "--muted" => settings.muted = true,
            "-p" | "--port" => {
                if let Some(val) = args.get(i + 1)
                    && let Ok(p) = val.parse::<u16>()
                    && p > 0
                {
                    settings.port = p;
                    i += 1;
                }
            }
            "-r" | "--rounds" => {
                if let Some(val) = args.get(i + 1)
                    && let Ok(r) = val.parse::<usize>()
                {
                    settings.rounds = r.clamp(1, MicrogameKind::all().len());
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    CliAction::Run
}

fn config_file(filename: &str) -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return Some(PathBuf::from(xdg).join("party-roulette").join(filename));
    }
    let home = std::env::var("HOME").ok()?;
    if home.is_empty() {
        return None;
    }
    Some(
        PathBuf::from(home)
            .join(".config")
            .join("party-roulette")
            .join(filename),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AwardStats;

    #[test]
    fn game_packs_cover_all_57_games() {
        let all = GamePack::All.kinds();
        let sum = GamePack::ActionArena.kinds().len()
            + GamePack::SurvivalDodge.kinds().len()
            + GamePack::SportsTerritory.kinds().len()
            + GamePack::ReflexTiming.kinds().len()
            + GamePack::BrainTrivia.kinds().len()
            + GamePack::SocialCreative.kinds().len();
        assert_eq!(all.len(), 57);
        assert_eq!(sum, all.len());
    }

    #[test]
    fn cli_flags_override_settings() {
        let mut s = AppSettings::default();
        let args: Vec<String> = [
            "party-roulette",
            "--port",
            "9000",
            "--rounds",
            "10",
            "--windowed",
            "--muted",
        ]
        .iter()
        .map(|x| x.to_string())
        .collect();
        assert_eq!(apply_cli_and_env(&mut s, &args), CliAction::Run);
        assert_eq!(s.port, 9000);
        assert_eq!(s.rounds, 10);
        assert!(s.windowed);
        assert!(s.muted);
    }

    #[test]
    fn hall_of_fame_tracks_wins_and_high_scores() {
        let mut hof = HallOfFame::default();
        let players = vec![
            Player {
                id: "p1".into(),
                name: "Alice".into(),
                color_idx: 0,
                connected: true,
                total_score: 420,
                last_round_score: 100,
                stats: AwardStats::default(),
            },
            Player {
                id: "p2".into(),
                name: "Bob".into(),
                color_idx: 1,
                connected: true,
                total_score: 300,
                last_round_score: 50,
                stats: AwardStats::default(),
            },
        ];
        hof.record_match(&players);
        let top = hof.top_champions(3);
        assert_eq!(top[0].0, "Alice");
        assert_eq!(top[0].1.wins, 1);
        assert_eq!(top[0].1.best_score, 420);
        assert_eq!(top[1].0, "Bob");
        assert_eq!(top[1].1.wins, 0);
    }
}
