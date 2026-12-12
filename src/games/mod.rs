//! Microgame abstraction, registry, and shared TV view / award stat models.
//! All microgames are pure Rust logic (no Bevy ECS queries), making them easy to test.

pub mod black_hole;
pub mod blind_timer;
pub mod bomb_pass;
pub mod brick_brawl;
pub mod bumper_arena;
pub mod coin_rush;
pub mod color_liar;
pub mod dodgeball;
pub mod draw_vote;
pub mod fake_news;
pub mod goal_rush;
pub mod higher_lower;
pub mod king_hill;
pub mod laser_arena;
pub mod laser_sweep;
pub mod lava_tiles;
pub mod memory_flash;
pub mod meteor_dodge;
pub mod most_likely;
pub mod paint_turf;
pub mod quick_math;
pub mod red_light;
pub mod shake_off;
pub mod spotlight_stealth;
pub mod tron_arena;
pub mod unique_bid;
pub mod zombie_tag;

use crate::net::PlayerId;
use crate::state::{Outbox, PlayerSnapshot};

/// Optional big focal block in the middle of the TV during Playing
/// (e.g. GREEN/RED light block, Stroop color word, or voting prompt).
#[derive(Debug, Clone)]
pub struct TvSpotlight {
    pub text: String,
    pub text_rgb: (f32, f32, f32),
    pub bg_rgb: (f32, f32, f32),
}

/// One submitted drawing shown on the TV gallery during Draw & Vote.
#[derive(Debug, Clone)]
pub struct TvDrawing {
    pub key: PlayerId,
    pub label: String,
    pub png_bytes: Vec<u8>,
    pub highlight: bool,
}

/// One 2D graphical entity inside a real-time arena microgame.
#[derive(Debug, Clone)]
pub struct ArenaEntity {
    /// Normalized 0.0..=1.0 coordinates inside the square arena.
    pub x: f32,
    pub y: f32,
    /// Radius in normalized arena units (e.g. 0.045 = 4.5% of arena size).
    pub radius: f32,
    pub rgb: (f32, f32, f32),
    pub label: Option<String>,
    pub is_circle: bool,
    pub border_rgb: Option<(f32, f32, f32)>,
}

/// One 2D rectangular shape rendered inside a real-time arena (walls, bricks, paddles, tiles).
#[derive(Debug, Clone)]
pub struct ArenaRect {
    /// Center coordinates in 0.0..=1.0 arena space.
    pub x: f32,
    pub y: f32,
    /// Width and height in 0.0..=1.0 arena space.
    pub w: f32,
    pub h: f32,
    pub rgb: (f32, f32, f32),
    pub border_rgb: Option<(f32, f32, f32)>,
    pub label: Option<String>,
}

/// Live 2D graphical playfield rendered on the TV for arcade microgames.
#[derive(Debug, Clone)]
pub struct TvArena {
    pub bg_rgb: (f32, f32, f32),
    /// Optional safe-zone circle centered at (0.5, 0.5) with radius in 0.0..=0.5.
    pub ring_radius: Option<f32>,
    pub ring_rgb: (f32, f32, f32),
    /// 2D rectangular geometry drawn behind circular entities (tiles, bricks, laser walls, paddles).
    pub rects: Vec<ArenaRect>,
    pub entities: Vec<ArenaEntity>,
}

/// One player row / bar displayed on the TV during Playing.
#[derive(Debug, Clone)]
pub struct TvEntry {
    pub name: String,
    pub color_rgb: (f32, f32, f32),
    pub status: String,
    /// 0.0..=1.0 progress bar fill.
    pub progress: f32,
    pub active: bool,
    pub eliminated: bool,
}

/// Plain-data snapshot rendered by `ui.rs` during Playing.
#[derive(Debug, Clone)]
pub struct TvView {
    pub headline: String,
    pub subtext: String,
    pub banner_rgb: (f32, f32, f32),
    pub spotlight: Option<TvSpotlight>,
    pub entries: Vec<TvEntry>,
    pub gallery: Vec<TvDrawing>,
    pub arena: Option<TvArena>,
}

/// Per-player stat contribution from a single round, used for end-of-night awards.
#[derive(Debug, Clone, Default)]
pub struct PlayerStatDelta {
    pub id: PlayerId,
    pub fastest_reaction_ms: Option<u32>,
    pub votes_received: u32,
    pub hold_secs: f32,
    pub red_light_caught: u32,
    pub shake_energy: f32,
    pub kos: u32,
    pub laser_hits: u32,
    pub best_timing_err_ms: Option<u32>,
    pub fooled_count: u32,
}

/// All microgames in the rotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MicrogameKind {
    BumperArena,
    MeteorDodge,
    BombPass,
    LaserArena,
    KingHill,
    TronArena,
    CoinRush,
    ZombieTag,
    LaserSweep,
    BrickBrawl,
    LavaTiles,
    GoalRush,
    SpotlightStealth,
    PaintTurf,
    BlackHole,
    Dodgeball,
    RedLight,
    MostLikely,
    FakeNews,
    ColorLiar,
    QuickMath,
    MemoryFlash,
    HigherLower,
    UniqueBid,
    BlindTimer,
    DrawVote,
    ShakeOff,
}

impl MicrogameKind {
    pub fn all() -> Vec<Self> {
        vec![
            Self::BumperArena,
            Self::MeteorDodge,
            Self::BombPass,
            Self::LaserArena,
            Self::KingHill,
            Self::TronArena,
            Self::CoinRush,
            Self::ZombieTag,
            Self::LaserSweep,
            Self::BrickBrawl,
            Self::LavaTiles,
            Self::GoalRush,
            Self::SpotlightStealth,
            Self::PaintTurf,
            Self::BlackHole,
            Self::Dodgeball,
            Self::RedLight,
            Self::MostLikely,
            Self::FakeNews,
            Self::ColorLiar,
            Self::QuickMath,
            Self::MemoryFlash,
            Self::HigherLower,
            Self::UniqueBid,
            Self::BlindTimer,
            Self::DrawVote,
            Self::ShakeOff,
        ]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::BumperArena => "BUMPER ARENA",
            Self::MeteorDodge => "METEOR DODGE",
            Self::BombPass => "BOMB PASS",
            Self::LaserArena => "LASER ARENA",
            Self::KingHill => "KING OF THE HILL",
            Self::TronArena => "SNAKE ARENA",
            Self::CoinRush => "COIN RUSH",
            Self::ZombieTag => "ZOMBIE TAG",
            Self::LaserSweep => "LASER SWEEP",
            Self::BrickBrawl => "BRICK BRAWL",
            Self::LavaTiles => "FLOOR IS LAVA",
            Self::GoalRush => "GOAL RUSH",
            Self::SpotlightStealth => "VAULT HEIST",
            Self::PaintTurf => "PAINT TURF",
            Self::BlackHole => "GRAVITY WELL",
            Self::Dodgeball => "DODGEBALL",
            Self::RedLight => "RED LIGHT, GREEN LIGHT",
            Self::MostLikely => "WHO'S MOST LIKELY TO...",
            Self::FakeNews => "FAKE NEWS",
            Self::ColorLiar => "COLOR LIAR",
            Self::QuickMath => "QUICK MATH",
            Self::MemoryFlash => "MEMORY FLASH",
            Self::HigherLower => "HIGHER OR LOWER",
            Self::UniqueBid => "MIND AUCTION",
            Self::BlindTimer => "BLIND TIMER",
            Self::DrawVote => "DRAW & VOTE",
            Self::ShakeOff => "SHAKE OFF",
        }
    }

    pub fn instructions(self) -> &'static str {
        match self {
            Self::BumperArena => "Steer with the stick & DASH to knock friends off the shrinking ring!",
            Self::MeteorDodge => "Steer & DASH to dodge red meteors and grab golden stars!",
            Self::BombPass => "Tag a friend to pass the ticking BOMB before it explodes!",
            Self::LaserArena => "Aim with the stick & FIRE! Duck behind pillars for cover!",
            Self::KingHill => "Hold the moving golden Crown Zone & SHOVE rivals out!",
            Self::TronArena => "Leave a neon trail & cut off rivals — don't crash!",
            Self::CoinRush => "Grab coins & ruby gems — dash into rivals to STEAL!",
            Self::ZombieTag => "Run from the green zombies — or hunt humans if infected!",
            Self::LaserSweep => "Slip through sweeping laser walls — or PHASE! through them!",
            Self::BrickBrawl => "Deflect bouncing balls with your paddle to smash bricks!",
            Self::LavaTiles => "Stay off cracking yellow & red lava tiles — LEAP! over gaps!",
            Self::GoalRush => "Steer & KICK! the soccer ball into the moving golden GOAL!",
            Self::SpotlightStealth => "Steal cyan GEMs & hide on corner SAFE pads from searchlights!",
            Self::PaintTurf => "Paint the 6x6 board in your color — tap SPLASH! for a 3x3 burst!",
            Self::BlackHole => "Fight the growing black hole pull & grab cyan orbs!",
            Self::Dodgeball => "Grab a gold ball, aim with the stick & tap THROW!",
            Self::RedLight => "Hold on GREEN. Release on RED or you're out!",
            Self::MostLikely => "Vote for the friend who fits the prompt best!",
            Self::FakeNews => "Write a convincing lie, then spot the real truth!",
            Self::ColorLiar => "Tap the INK COLOR of the word — ignore what it says!",
            Self::QuickMath => "Solve 5 rapid math puzzles — fastest correct tap wins!",
            Self::MemoryFlash => "Memorize the 5 flashing colors & tap them back in order!",
            Self::HigherLower => "Bet whether the next 1-100 number is Higher or Lower!",
            Self::UniqueBid => "Pick 1-4: lowest UNIQUE number wins, duplicates cancel out!",
            Self::BlindTimer => "Hold & release at the exact target time with no clock!",
            Self::DrawVote => "Sketch the prompt on your phone, then vote for the best art!",
            Self::ShakeOff => "Shake your phone (or mash the button) as fast as you can!",
        }
    }

    pub fn build(self, prompt: Option<String>) -> Box<dyn Microgame> {
        match self {
            Self::BumperArena => Box::new(bumper_arena::BumperArena::new()),
            Self::MeteorDodge => Box::new(meteor_dodge::MeteorDodge::new()),
            Self::BombPass => Box::new(bomb_pass::BombPass::new()),
            Self::LaserArena => Box::new(laser_arena::LaserArena::new()),
            Self::KingHill => Box::new(king_hill::KingHill::new()),
            Self::TronArena => Box::new(tron_arena::TronArena::new()),
            Self::CoinRush => Box::new(coin_rush::CoinRush::new()),
            Self::ZombieTag => Box::new(zombie_tag::ZombieTag::new()),
            Self::LaserSweep => Box::new(laser_sweep::LaserSweep::new()),
            Self::BrickBrawl => Box::new(brick_brawl::BrickBrawl::new()),
            Self::LavaTiles => Box::new(lava_tiles::LavaTiles::new()),
            Self::GoalRush => Box::new(goal_rush::GoalRush::new()),
            Self::SpotlightStealth => Box::new(spotlight_stealth::SpotlightStealth::new()),
            Self::PaintTurf => Box::new(paint_turf::PaintTurf::new()),
            Self::BlackHole => Box::new(black_hole::BlackHole::new()),
            Self::Dodgeball => Box::new(dodgeball::Dodgeball::new()),
            Self::RedLight => Box::new(red_light::RedLight::new()),
            Self::MostLikely => Box::new(most_likely::MostLikely::new(prompt)),
            Self::FakeNews => Box::new(fake_news::FakeNews::new()),
            Self::ColorLiar => Box::new(color_liar::ColorLiar::new()),
            Self::QuickMath => Box::new(quick_math::QuickMath::new()),
            Self::MemoryFlash => Box::new(memory_flash::MemoryFlash::new()),
            Self::HigherLower => Box::new(higher_lower::HigherLower::new()),
            Self::UniqueBid => Box::new(unique_bid::UniqueBid::new()),
            Self::BlindTimer => Box::new(blind_timer::BlindTimer::new()),
            Self::DrawVote => Box::new(draw_vote::DrawVote::new()),
            Self::ShakeOff => Box::new(shake_off::ShakeOff::new()),
        }
    }
}

pub trait Microgame: Send + Sync {
    fn name(&self) -> &'static str;
    fn phone_mode(&self) -> &'static str;
    fn duration_secs(&self) -> f32;
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox);
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, outbox: &mut Outbox);
    /// Called if a phone disconnects mid-round so the game can release held inputs
    /// and stop waiting on that player.
    fn on_player_leave(&mut self, _id: &PlayerId, _outbox: &mut Outbox) {}
    /// Advances game state by `dt` seconds. Returns `true` to end the round early.
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool;
    fn on_exit(&mut self, outbox: &mut Outbox);
    /// Points awarded to each player for this round.
    fn scores(&self) -> Vec<(PlayerId, i32)>;
    /// Optional stats for end-of-night awards.
    fn stats_deltas(&self) -> Vec<PlayerStatDelta> {
        Vec::new()
    }
    /// Current TV display model.
    fn tv_view(&self, players: &[PlayerSnapshot]) -> TvView;
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn make_players(count: usize) -> Vec<PlayerSnapshot> {
        (0..count)
            .map(|i| PlayerSnapshot {
                id: format!("p{i}"),
                name: format!("Player{i}"),
                color_rgb: (0.8, 0.3, 0.2),
                color_hex: "#cc4d33",
                connected: true,
            })
            .collect()
    }

    fn assert_view_finite(kind: MicrogameKind, view: &TvView) {
        for e in &view.entries {
            assert!(
                e.progress.is_finite(),
                "{kind:?} produced non-finite progress"
            );
        }
        if let Some(arena) = &view.arena {
            for r in &arena.rects {
                assert!(
                    r.x.is_finite() && r.y.is_finite() && r.w.is_finite() && r.h.is_finite(),
                    "{kind:?} produced non-finite rect"
                );
            }
            for e in &arena.entities {
                assert!(
                    e.x.is_finite() && e.y.is_finite() && e.radius.is_finite(),
                    "{kind:?} produced non-finite entity"
                );
            }
        }
    }

    #[test]
    fn all_27_games_survive_adversarial_inputs_and_edge_cases() {
        let adversarial = [
            json!({}),
            json!({"down": "not_bool"}),
            json!({"choice": 999_999}),
            json!({"choice": "unknown_id"}),
            json!({"dx": 1e30, "dy": -1e30, "dash": true}),
            json!({"dx": "NaN", "dy": null}),
            json!({"shake": 99999.0}),
            json!({"shake": -50.0}),
            json!({"text": "   \n\t  "}),
            json!({"text": "A".repeat(200)}),
            json!({"drawing": "not_a_data_url"}),
            json!({"drawing": "data:image/png;base64,!!!invalid!!!"}),
        ];

        for kind in MicrogameKind::all() {
            for &player_count in &[0usize, 1, 12] {
                let players = make_players(player_count);
                let mut game = kind.build(Some("Test prompt?".into()));
                let mut outbox = Outbox::default();

                game.on_enter(&players, &mut outbox);
                assert_view_finite(kind, &game.tv_view(&players));

                // Hammer with adversarial inputs from real and unknown player ids
                for (i, payload) in adversarial.iter().enumerate() {
                    let id = if player_count > 0 {
                        format!("p{}", i % player_count)
                    } else {
                        "ghost".to_string()
                    };
                    game.on_input(&id, payload, &mut outbox);
                }

                // Simulate mid-round disconnect
                if player_count > 1 {
                    game.on_player_leave(&"p0".to_string(), &mut outbox);
                }

                // Step 30 frames (1.5s) and verify finite views
                for _ in 0..30 {
                    let _ = game.update(0.05, &mut outbox);
                }
                assert_view_finite(kind, &game.tv_view(&players));

                let _ = game.scores();
                let _ = game.stats_deltas();
                game.on_exit(&mut outbox);
            }
        }
    }
}
