//! Microgame abstraction, 6-category registry (57 microgames total), and TV view models.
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
pub mod pack_action;
pub mod pack_asymmetric;
pub mod pack_brain;
pub mod pack_heist_pirate;
pub mod pack_kitchen_boss;
pub mod pack_physics;
pub mod pack_physics2;
pub mod pack_reflex;
pub mod pack_sensors;
pub mod pack_sports;
pub mod pack_survival;
pub mod pack_themes;
pub mod pack_vehicles_party;
pub mod paint_turf;
pub mod quick_math;
pub mod red_light;
pub mod shake_off;
pub mod spotlight_stealth;
pub mod tron_arena;
pub mod unique_bid;
pub mod zombie_tag;

use serde::{Deserialize, Serialize};

use crate::net::PlayerId;
use crate::state::{Outbox, PlayerSnapshot};

/// Optional structured hint exposed by microgames so AI bots can play every game intelligently.
#[derive(Debug, Clone, Default)]
pub enum BotHint {
    #[default]
    None,
    /// Exact winning button index `0..=3` for quiz / color / sequence games.
    Choice {
        correct: usize,
        num_options: usize,
        round_token: usize,
    },
    /// For hold-release / timing games (`RedLight`, `RhythmTap`, `DontBlink`, `BlindTimer`).
    Hold {
        should_hold: bool,
        target_secs: Option<f32>,
    },
    /// For `QuickDraw`: becomes `true` once FIRE! is live.
    QuickDraw {
        ready: bool,
    },
    /// For sequence recall (`MemoryFlash`, `SimonReverse`): full sequence to tap during input phase.
    Sequence {
        active: bool,
        steps: Vec<usize>,
    },
}

/// High-level genre category for filtering packs in the Lobby and display on Intro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GameCategory {
    ActionArena,
    SurvivalDodge,
    SportsTerritory,
    ReflexTiming,
    BrainTrivia,
    SocialCreative,
    HeistCoop,
    PiratesBuilding,
    KitchenFactory,
    OneVsAll,
    SensorRealWorld,
    AsymmetricDeduction,
}

impl GameCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::ActionArena => "ACTION ARENA",
            Self::SurvivalDodge => "SURVIVAL & DODGE",
            Self::SportsTerritory => "SPORTS & TERRITORY",
            Self::ReflexTiming => "REFLEX & TIMING",
            Self::BrainTrivia => "BRAIN & TRIVIA",
            Self::SocialCreative => "SOCIAL & CREATIVE",
            Self::HeistCoop => "HEIST & CO-OP",
            Self::PiratesBuilding => "PIRATES & BUILDING",
            Self::KitchenFactory => "KITCHEN & FACTORY",
            Self::OneVsAll => "1-VS-ALL BOSSES",
            Self::SensorRealWorld => "REAL-WORLD & SENSORS",
            Self::AsymmetricDeduction => "ASYMMETRIC & DEDUCTION",
        }
    }
}

/// Optional big focal block in the middle of the TV during Playing.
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
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub rgb: (f32, f32, f32),
    pub label: Option<String>,
    pub is_circle: bool,
    pub border_rgb: Option<(f32, f32, f32)>,
}

/// One 2D rectangular shape rendered inside a real-time arena.
#[derive(Debug, Clone)]
pub struct ArenaRect {
    pub x: f32,
    pub y: f32,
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
    pub ring_radius: Option<f32>,
    pub ring_rgb: (f32, f32, f32),
    pub rects: Vec<ArenaRect>,
    pub entities: Vec<ArenaEntity>,
}

/// One player row / bar displayed on the TV during Playing.
#[derive(Debug, Clone)]
pub struct TvEntry {
    pub name: String,
    pub color_rgb: (f32, f32, f32),
    pub status: String,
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

/// All 57 microgames in the Party Roulette catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MicrogameKind {
    // --- Action Arena (11) ---
    BumperArena,
    BombPass,
    LaserArena,
    TronArena,
    Dodgeball,
    SwordDuel,
    MagnetBrawl,
    TugOfWar,
    IceRink,
    SniperAlley,
    MeteorTag,
    WreckingChain,
    MagneticPolarity,
    BubbleBumper,
    TrampolineRoyale,
    TetherTug,
    ArtilleryIsland,
    LaserMirror,
    DemolitionDerby,
    // --- Survival & Dodge (17) ---
    MeteorDodge,
    ZombieTag,
    LaserSweep,
    LavaTiles,
    SpotlightStealth,
    BlackHole,
    SawbladeFactory,
    PoisonFog,
    Crossfire,
    QuicksandPit,
    ElectricFence,
    SpikeDrop,
    SeesawCliff,
    VortexWhirlpool,
    PendulumGauntlet,
    WindTunnel,
    NewtonCradle,
    // --- Sports & Territory (15) ---
    KingHill,
    CoinRush,
    BrickBrawl,
    GoalRush,
    PaintTurf,
    HotZones,
    AirHockey,
    GemDelivery,
    CheckpointRace,
    BountyHunter,
    BalloonPop,
    OrbitalSlingshot,
    PinballPanic,
    DominoAvalanche,
    BilliardBreak,
    DriftCircuit,
    VolleyballGravity,
    CurlingStones,
    // --- Reflex & Timing (13) ---
    RedLight,
    ColorLiar,
    MemoryFlash,
    BlindTimer,
    ShakeOff,
    QuickDraw,
    ButtonMash,
    OddOneOut,
    SimonReverse,
    RhythmTap,
    DontBlink,
    PassTheBeat,
    CopycatDance,
    // --- Brain & Trivia (8) ---
    QuickMath,
    HigherLower,
    UniqueBid,
    TrueOrFalse,
    WordScramble,
    CapitalQuiz,
    MinorityRules,
    AuctionHouse,
    // --- Social & Creative (6) ---
    MostLikely,
    DrawVote,
    FakeNews,
    MajorityRules,
    AcronymBattle,
    HotTakeCourt,
    // --- Heist & Co-op (7) ---
    BankEscape,
    BossRaid,
    MeteorShield,
    LaserVaultCoop,
    SafeCracker,
    MuseumSwap,
    BombDefusal,
    // --- Pirates & Building (7) ---
    PirateBroadsides,
    RaftRapids,
    TowerStack,
    KrakenAttack,
    SinkingShip,
    TreasureDig,
    WindRegatta,
    // --- Kitchen & Factory (4) ---
    PizzaAssembly,
    ConveyorSort,
    PotionBrewing,
    ReactorMeltdown,
    // --- 1-vs-All Bosses (4) ---
    GiantKaiju,
    GhostMansion,
    SecretSaboteur,
    PuppetMaster,
    // --- Real-World & Sensors (10) ---
    ColorHunter,
    LightHunter,
    ScreamMeter,
    TiltLabyrinth,
    StatueFreeze,
    PhotoScavenger,
    WhisperStealth,
    PitchHero,
    CompassDuel,
    MotionNinja,
    // --- Asymmetric & Social Deduction (6) ---
    UndercoverSpy,
    DefusalManual,
    WavelengthSync,
    MafiaNight,
    SecretTarget,
    BribeVault,
}

impl MicrogameKind {
    pub fn all() -> Vec<Self> {
        vec![
            Self::BumperArena,
            Self::BombPass,
            Self::LaserArena,
            Self::TronArena,
            Self::Dodgeball,
            Self::SwordDuel,
            Self::MagnetBrawl,
            Self::TugOfWar,
            Self::IceRink,
            Self::SniperAlley,
            Self::MeteorTag,
            Self::WreckingChain,
            Self::MagneticPolarity,
            Self::BubbleBumper,
            Self::TrampolineRoyale,
            Self::TetherTug,
            Self::ArtilleryIsland,
            Self::LaserMirror,
            Self::MeteorDodge,
            Self::ZombieTag,
            Self::LaserSweep,
            Self::LavaTiles,
            Self::SpotlightStealth,
            Self::BlackHole,
            Self::SawbladeFactory,
            Self::PoisonFog,
            Self::Crossfire,
            Self::QuicksandPit,
            Self::ElectricFence,
            Self::SpikeDrop,
            Self::SeesawCliff,
            Self::VortexWhirlpool,
            Self::PendulumGauntlet,
            Self::WindTunnel,
            Self::NewtonCradle,
            Self::KingHill,
            Self::CoinRush,
            Self::BrickBrawl,
            Self::GoalRush,
            Self::PaintTurf,
            Self::HotZones,
            Self::AirHockey,
            Self::GemDelivery,
            Self::CheckpointRace,
            Self::BountyHunter,
            Self::BalloonPop,
            Self::OrbitalSlingshot,
            Self::PinballPanic,
            Self::DominoAvalanche,
            Self::BilliardBreak,
            Self::RedLight,
            Self::ColorLiar,
            Self::MemoryFlash,
            Self::BlindTimer,
            Self::ShakeOff,
            Self::QuickDraw,
            Self::ButtonMash,
            Self::OddOneOut,
            Self::SimonReverse,
            Self::RhythmTap,
            Self::DontBlink,
            Self::QuickMath,
            Self::HigherLower,
            Self::UniqueBid,
            Self::TrueOrFalse,
            Self::WordScramble,
            Self::CapitalQuiz,
            Self::MinorityRules,
            Self::MostLikely,
            Self::DrawVote,
            Self::FakeNews,
            Self::MajorityRules,
            Self::AcronymBattle,
            Self::BankEscape,
            Self::BossRaid,
            Self::MeteorShield,
            Self::PirateBroadsides,
            Self::RaftRapids,
            Self::TowerStack,
            Self::DemolitionDerby,
            Self::DriftCircuit,
            Self::VolleyballGravity,
            Self::CurlingStones,
            Self::PassTheBeat,
            Self::CopycatDance,
            Self::AuctionHouse,
            Self::HotTakeCourt,
            Self::LaserVaultCoop,
            Self::SafeCracker,
            Self::MuseumSwap,
            Self::BombDefusal,
            Self::KrakenAttack,
            Self::SinkingShip,
            Self::TreasureDig,
            Self::WindRegatta,
            Self::PizzaAssembly,
            Self::ConveyorSort,
            Self::PotionBrewing,
            Self::ReactorMeltdown,
            Self::GiantKaiju,
            Self::GhostMansion,
            Self::SecretSaboteur,
            Self::PuppetMaster,
            Self::ColorHunter,
            Self::LightHunter,
            Self::ScreamMeter,
            Self::TiltLabyrinth,
            Self::StatueFreeze,
            Self::PhotoScavenger,
            Self::WhisperStealth,
            Self::PitchHero,
            Self::CompassDuel,
            Self::MotionNinja,
            Self::UndercoverSpy,
            Self::DefusalManual,
            Self::WavelengthSync,
            Self::MafiaNight,
            Self::SecretTarget,
            Self::BribeVault,
        ]
    }

    pub fn by_category(cat: GameCategory) -> Vec<Self> {
        Self::all()
            .into_iter()
            .filter(|k| k.category() == cat)
            .collect()
    }

    pub fn category(self) -> GameCategory {
        match self {
            Self::BumperArena
            | Self::BombPass
            | Self::LaserArena
            | Self::TronArena
            | Self::Dodgeball
            | Self::SwordDuel
            | Self::MagnetBrawl
            | Self::TugOfWar
            | Self::IceRink
            | Self::SniperAlley
            | Self::MeteorTag
            | Self::WreckingChain
            | Self::MagneticPolarity
            | Self::BubbleBumper
            | Self::TrampolineRoyale
            | Self::TetherTug
            | Self::ArtilleryIsland
            | Self::LaserMirror
            | Self::DemolitionDerby => GameCategory::ActionArena,

            Self::MeteorDodge
            | Self::ZombieTag
            | Self::LaserSweep
            | Self::LavaTiles
            | Self::SpotlightStealth
            | Self::BlackHole
            | Self::SawbladeFactory
            | Self::PoisonFog
            | Self::Crossfire
            | Self::QuicksandPit
            | Self::ElectricFence
            | Self::SpikeDrop
            | Self::SeesawCliff
            | Self::VortexWhirlpool
            | Self::PendulumGauntlet
            | Self::WindTunnel
            | Self::NewtonCradle => GameCategory::SurvivalDodge,

            Self::KingHill
            | Self::CoinRush
            | Self::BrickBrawl
            | Self::GoalRush
            | Self::PaintTurf
            | Self::HotZones
            | Self::AirHockey
            | Self::GemDelivery
            | Self::CheckpointRace
            | Self::BountyHunter
            | Self::BalloonPop
            | Self::OrbitalSlingshot
            | Self::PinballPanic
            | Self::DominoAvalanche
            | Self::BilliardBreak
            | Self::DriftCircuit
            | Self::VolleyballGravity
            | Self::CurlingStones => GameCategory::SportsTerritory,

            Self::RedLight
            | Self::ColorLiar
            | Self::MemoryFlash
            | Self::BlindTimer
            | Self::ShakeOff
            | Self::QuickDraw
            | Self::ButtonMash
            | Self::OddOneOut
            | Self::SimonReverse
            | Self::RhythmTap
            | Self::DontBlink
            | Self::PassTheBeat
            | Self::CopycatDance => GameCategory::ReflexTiming,

            Self::QuickMath
            | Self::HigherLower
            | Self::UniqueBid
            | Self::TrueOrFalse
            | Self::WordScramble
            | Self::CapitalQuiz
            | Self::MinorityRules
            | Self::AuctionHouse => GameCategory::BrainTrivia,

            Self::MostLikely
            | Self::DrawVote
            | Self::FakeNews
            | Self::MajorityRules
            | Self::AcronymBattle
            | Self::HotTakeCourt => GameCategory::SocialCreative,

            Self::BankEscape
            | Self::BossRaid
            | Self::MeteorShield
            | Self::LaserVaultCoop
            | Self::SafeCracker
            | Self::MuseumSwap
            | Self::BombDefusal => GameCategory::HeistCoop,

            Self::PirateBroadsides
            | Self::RaftRapids
            | Self::TowerStack
            | Self::KrakenAttack
            | Self::SinkingShip
            | Self::TreasureDig
            | Self::WindRegatta => GameCategory::PiratesBuilding,

            Self::PizzaAssembly
            | Self::ConveyorSort
            | Self::PotionBrewing
            | Self::ReactorMeltdown => GameCategory::KitchenFactory,

            Self::GiantKaiju
            | Self::GhostMansion
            | Self::SecretSaboteur
            | Self::PuppetMaster => GameCategory::OneVsAll,

            Self::ColorHunter
            | Self::LightHunter
            | Self::ScreamMeter
            | Self::TiltLabyrinth
            | Self::StatueFreeze
            | Self::PhotoScavenger
            | Self::WhisperStealth
            | Self::PitchHero
            | Self::CompassDuel
            | Self::MotionNinja => GameCategory::SensorRealWorld,

            Self::UndercoverSpy
            | Self::DefusalManual
            | Self::WavelengthSync
            | Self::MafiaNight
            | Self::SecretTarget
            | Self::BribeVault => GameCategory::AsymmetricDeduction,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::BumperArena => "BUMPER ARENA",
            Self::BombPass => "BOMB PASS",
            Self::LaserArena => "LASER ARENA",
            Self::TronArena => "SNAKE ARENA",
            Self::Dodgeball => "DODGEBALL",
            Self::SwordDuel => "SWORD DUEL",
            Self::MagnetBrawl => "MAGNET BRAWL",
            Self::TugOfWar => "PAYLOAD PUSH",
            Self::IceRink => "ICE RINK",
            Self::SniperAlley => "SNIPER ALLEY",
            Self::MeteorTag => "JUGGERNAUT",
            Self::WreckingChain => "WRECKING CHAIN",
            Self::MagneticPolarity => "MAGNETIC POLARITY",
            Self::BubbleBumper => "BUBBLE BUMPER",
            Self::TrampolineRoyale => "TRAMPOLINE ROYALE",
            Self::TetherTug => "TETHER TUG",
            Self::ArtilleryIsland => "ARTILLERY ISLAND",
            Self::LaserMirror => "LASER MIRROR",
            Self::MeteorDodge => "METEOR DODGE",
            Self::ZombieTag => "ZOMBIE TAG",
            Self::LaserSweep => "LASER SWEEP",
            Self::LavaTiles => "FLOOR IS LAVA",
            Self::SpotlightStealth => "VAULT HEIST",
            Self::BlackHole => "GRAVITY WELL",
            Self::SawbladeFactory => "SAWBLADE FACTORY",
            Self::PoisonFog => "POISON FOG",
            Self::Crossfire => "CROSSFIRE",
            Self::QuicksandPit => "QUICKSAND PIT",
            Self::ElectricFence => "ELECTRIC FENCE",
            Self::SpikeDrop => "SPIKE DROP",
            Self::SeesawCliff => "SEESAW CLIFF",
            Self::VortexWhirlpool => "VORTEX WHIRLPOOL",
            Self::PendulumGauntlet => "PENDULUM GAUNTLET",
            Self::WindTunnel => "WIND TUNNEL",
            Self::NewtonCradle => "NEWTON'S CRADLE",
            Self::KingHill => "KING OF THE HILL",
            Self::CoinRush => "COIN RUSH",
            Self::BrickBrawl => "BRICK BRAWL",
            Self::GoalRush => "GOAL RUSH",
            Self::PaintTurf => "PAINT TURF",
            Self::HotZones => "HOT ZONES",
            Self::AirHockey => "AIR HOCKEY",
            Self::GemDelivery => "GEM DELIVERY",
            Self::CheckpointRace => "CHECKPOINT RACE",
            Self::BountyHunter => "BOUNTY HUNTER",
            Self::BalloonPop => "BALLOON POP",
            Self::OrbitalSlingshot => "ORBITAL SLINGSHOT",
            Self::PinballPanic => "PINBALL PANIC",
            Self::DominoAvalanche => "DOMINO AVALANCHE",
            Self::BilliardBreak => "BILLIARD BREAK",
            Self::RedLight => "RED LIGHT, GREEN LIGHT",
            Self::ColorLiar => "COLOR LIAR",
            Self::MemoryFlash => "MEMORY FLASH",
            Self::BlindTimer => "BLIND TIMER",
            Self::ShakeOff => "SHAKE OFF",
            Self::QuickDraw => "QUICK DRAW",
            Self::ButtonMash => "BUTTON MASH",
            Self::OddOneOut => "ODD ONE OUT",
            Self::SimonReverse => "SIMON REVERSE",
            Self::RhythmTap => "RHYTHM TAP",
            Self::DontBlink => "DON'T BLINK",
            Self::QuickMath => "QUICK MATH",
            Self::HigherLower => "HIGHER OR LOWER",
            Self::UniqueBid => "MIND AUCTION",
            Self::TrueOrFalse => "TRUE OR FALSE",
            Self::WordScramble => "WORD SCRAMBLE",
            Self::CapitalQuiz => "CAPITAL QUIZ",
            Self::MinorityRules => "MINORITY RULES",
            Self::MostLikely => "WHO'S MOST LIKELY TO...",
            Self::DrawVote => "DRAW & VOTE",
            Self::FakeNews => "FAKE NEWS",
            Self::MajorityRules => "MAJORITY RULES",
            Self::AcronymBattle => "ACRONYM BATTLE",
            Self::BankEscape => "BANK ESCAPE",
            Self::BossRaid => "CO-OP: BOSS RAID",
            Self::MeteorShield => "CO-OP: METEOR SHIELD",
            Self::PirateBroadsides => "PIRATE BROADSIDES",
            Self::RaftRapids => "RAFT RAPIDS",
            Self::TowerStack => "TOWER STACK",
            Self::DemolitionDerby => "DEMOLITION DERBY",
            Self::DriftCircuit => "DRIFT CIRCUIT",
            Self::VolleyballGravity => "VOLLEYBALL GRAVITY",
            Self::CurlingStones => "CURLING STONES",
            Self::PassTheBeat => "PASS THE BEAT",
            Self::CopycatDance => "COPYCAT DANCE",
            Self::AuctionHouse => "AUCTION HOUSE",
            Self::HotTakeCourt => "HOT TAKE COURT",
            Self::LaserVaultCoop => "LASER VAULT CO-OP",
            Self::SafeCracker => "SAFE CRACKER",
            Self::MuseumSwap => "MUSEUM SWAP",
            Self::BombDefusal => "BOMB DEFUSAL",
            Self::KrakenAttack => "CO-OP: KRAKEN ATTACK",
            Self::SinkingShip => "CO-OP: SINKING SHIP",
            Self::TreasureDig => "TREASURE DIG",
            Self::WindRegatta => "WIND REGATTA",
            Self::PizzaAssembly => "PIZZA ASSEMBLY",
            Self::ConveyorSort => "CONVEYOR SORT",
            Self::PotionBrewing => "POTION BREWING",
            Self::ReactorMeltdown => "CO-OP: REACTOR MELTDOWN",
            Self::GiantKaiju => "1vALL: GIANT KAIJU",
            Self::GhostMansion => "1vALL: GHOST MANSION",
            Self::SecretSaboteur => "1vALL: SECRET SABOTEUR",
            Self::PuppetMaster => "1vALL: PUPPET MASTER",
            Self::ColorHunter => "COLOR HUNTER",
            Self::LightHunter => "LIGHT & SHADOW",
            Self::ScreamMeter => "SCREAM METER",
            Self::TiltLabyrinth => "TILT LABYRINTH",
            Self::StatueFreeze => "STATUE FREEZE",
            Self::PhotoScavenger => "PHOTO SCAVENGER",
            Self::WhisperStealth => "WHISPER STEALTH",
            Self::PitchHero => "HUM THE NOTE",
            Self::CompassDuel => "COMPASS DUEL",
            Self::MotionNinja => "MOTION NINJA",
            Self::UndercoverSpy => "UNDERCOVER SPY",
            Self::DefusalManual => "CO-OP: BOMB MANUAL",
            Self::WavelengthSync => "MIND MELD",
            Self::MafiaNight => "MIDNIGHT MAFIA",
            Self::SecretTarget => "ASSASSIN RING",
            Self::BribeVault => "BRIBE OR BETRAY",
        }
    }

    pub fn instructions(self) -> &'static str {
        match self {
            Self::BumperArena => "Steer with the stick & DASH to knock friends off the shrinking ring!",
            Self::BombPass => "Tag a friend to pass the ticking BOMB before it explodes!",
            Self::LaserArena => "Aim with the stick & FIRE! Duck behind pillars for cover!",
            Self::TronArena => "Leave a neon trail & cut off rivals — don't crash!",
            Self::Dodgeball => "Grab a gold ball, aim with the stick & tap THROW!",
            Self::SwordDuel => "Close in & tap SLASH! to strike rivals (+45 pts)!",
            Self::MagnetBrawl => "Fire PULSE! shockwaves to blast nearby rivals off the ring!",
            Self::TugOfWar => "Shove the giant golden CORE into the green DROP zone!",
            Self::IceRink => "Stay on the ultra-slippery shrinking ice — tap BRAKE! to stop!",
            Self::SniperAlley => "Aim carefully & tap SNIPE! for hyper-fast railgun shots!",
            Self::MeteorTag => "If you're the GIANT JUGGERNAUT, squash friends — otherwise RUN!",
            Self::WreckingChain => "Whip your Verlet wrecking ball around corners to smash rivals!",
            Self::MagneticPolarity => "FLIP! North/South polarity to launch charged steel orbs at rivals!",
            Self::BubbleBumper => "Tap INFLATE! for heavy knockback — dodge red popping needles!",
            Self::TrampolineRoyale => "Bounce on spring pads & SLAM! onto rivals from above (+45)!",
            Self::TetherTug => "GRAPPLE! rivals with Hooke's law spring tethers & yank them out!",
            Self::ArtilleryIsland => "Lob parabolic shells against shifting WIND to blast rivals (+45)!",
            Self::LaserMirror => "Bank reflecting lasers off mirrors & walls for +70 ricochet hits!",
            Self::MeteorDodge => "Steer & DASH to dodge red meteors and grab golden stars!",
            Self::ZombieTag => "Run from the green zombies — or hunt humans if infected!",
            Self::LaserSweep => "Slip through sweeping laser walls — or PHASE! through them!",
            Self::LavaTiles => "Stay off cracking yellow & red lava tiles — LEAP! over gaps!",
            Self::SpotlightStealth => "Steal cyan GEMs & hide on corner SAFE pads from searchlights!",
            Self::BlackHole => "Fight the growing black hole pull & grab cyan orbs!",
            Self::SawbladeFactory => "Dodge giant steel sawblades patrolling the factory rails!",
            Self::PoisonFog => "Stay inside the shrinking moving SAFE BOX as toxic fog closes in!",
            Self::Crossfire => "Weave between rhythmic bullet volleys from all 4 edges!",
            Self::QuicksandPit => "Escape pulling quicksand pools & escalating rolling boulders!",
            Self::ElectricFence => "Rush into the GREEN safe quadrant before the voltage strikes!",
            Self::SpikeDrop => "Spikes lock onto your feet — never stop moving!",
            Self::SeesawCliff => "Balance on the tilting beam above lava — STOMP! to tip rivals off!",
            Self::VortexWhirlpool => "Ride the swirling ocean whirlpool & grab gold treasure chests!",
            Self::PendulumGauntlet => "Dodge harmonic pendulums & conveyor belts — DIVE! under blades!",
            Self::WindTunnel => "Hide behind COVER or tap ANCHOR! to survive hurricane gusts!",
            Self::NewtonCradle => "Dodge elastic momentum-transfer rail spheres & grab cyan cells!",
            Self::KingHill => "Hold the moving golden Crown Zone & SHOVE rivals out!",
            Self::CoinRush => "Grab coins & ruby gems — dash into rivals to STEAL!",
            Self::BrickBrawl => "Deflect bouncing balls with your paddle to smash bricks!",
            Self::GoalRush => "Steer & KICK! the soccer ball into the moving golden GOAL!",
            Self::PaintTurf => "Paint the 6x6 board in your color — tap SPLASH! for a 3x3 burst!",
            Self::HotZones => "Fight for the +5 / +10 / +15 scoring zones as they relocate!",
            Self::AirHockey => "Slam the hyper puck into EITHER glowing goal (+75 pts)!",
            Self::GemDelivery => "Carry the cyan GEM to the green DROP pad before rivals steal it!",
            Self::CheckpointRace => "Race to touch each glowing golden checkpoint first (+45 pts)!",
            Self::BountyHunter => "Hold the GOLD BOUNTY for +10/sec — tag the holder to steal it!",
            Self::BalloonPop => "Pop cyan (+10) & gold (+25) balloons — avoid RED bombs (-10)!",
            Self::OrbitalSlingshot => "Slingshot around 3 gravity planets to collect gold stars (+25)!",
            Self::PinballPanic => "FLIP! golden pinballs into high-bounce bumpers (+15) & JACKPOT (+55)!",
            Self::DominoAvalanche => "RAM! into domino rows to trigger huge chain reactions (+10 each)!",
            Self::BilliardBreak => "Use 2D elastic pool shots to sink balls & the 8-ball (+60)!",
            Self::RedLight => "Hold on GREEN. Release on RED or you're out!",
            Self::ColorLiar => "Tap the INK COLOR of the word — ignore what it says!",
            Self::MemoryFlash => "Memorize the 5 flashing colors & tap them back in order!",
            Self::BlindTimer => "Hold & release at the exact target time with no clock!",
            Self::ShakeOff => "Shake your phone (or mash the button) as fast as you can!",
            Self::QuickDraw => "Wait for 'DRAW!' on the TV — fastest tap wins, early tap = FOUL!",
            Self::ButtonMash => "10-second sprint — mash your phone button as fast as possible!",
            Self::OddOneOut => "5 rounds — tap the 1 word that doesn't belong!",
            Self::SimonReverse => "Watch 4 flashing colors, then tap them back in REVERSE order!",
            Self::RhythmTap => "Tap right when the TV flashes gold on every 2.0s beat!",
            Self::DontBlink => "Tap ONLY when GOLD STAR appears — ignore decoys (-20)!",
            Self::QuickMath => "Solve 5 rapid math puzzles — fastest correct tap wins!",
            Self::HigherLower => "Bet whether the next 1-100 number is Higher or Lower!",
            Self::UniqueBid => "Pick 1-4: lowest UNIQUE number wins, duplicates cancel out!",
            Self::TrueOrFalse => "5 wild facts — use 2x buttons to double down if you're sure!",
            Self::WordScramble => "5 scrambled words — tap the unscrambled word fastest!",
            Self::CapitalQuiz => "5 countries — tap the right capital city as fast as you can!",
            Self::MinorityRules => "Pick A, B, C, or D — SMALLEST non-zero group wins +80 pts!",
            Self::MostLikely => "Vote for the friend who fits the prompt best!",
            Self::DrawVote => "Sketch the prompt on your phone, then vote for the best art!",
            Self::FakeNews => "Write a convincing lie, then spot the real truth!",
            Self::MajorityRules => "4 party dilemmas — vote with the MAJORITY to score +60 pts!",
            Self::AcronymBattle => "Write the funniest meaning for the acronym, then vote!",
            Self::BankEscape => "Grab GOLD from the central vault & haul it to the green VAN (+45)!",
            Self::BossRaid => "CO-OP! Blast the central boss together for +100 team victory bonus!",
            Self::MeteorShield => "CO-OP! Intercept incoming meteors to save the GOLD CORE (+100 ALL)!",
            Self::PirateBroadsides => "Sail alongside rivals & FIRE! perpendicular cannon broadsides (+50)!",
            Self::RaftRapids => "Weave your raft through river rocks & grab floating barrels (+25)!",
            Self::TowerStack => "Tap DROP! when the swinging crane aligns to build the tallest tower!",
            Self::DemolitionDerby => "Build speed & BOOST! head-on into rivals to wreck them (+45)!",
            Self::DriftCircuit => "Drift clockwise around the oval through G1->G2->G3->G4 (+30)!",
            Self::VolleyballGravity => "Jump & spike the floaty beach ball onto the rival side (+55)!",
            Self::CurlingStones => "Slide closest to the center bullseye — tap SWEEP! to cut ice friction!",
            Self::PassTheBeat => "Tap BEAT! right on each accelerating pulse as BPM climbs!",
            Self::CopycatDance => "Watch 5 directional dance moves on TV & repeat them in order!",
            Self::AuctionHouse => "Bid on mystery chests using range hints — profit = value minus bid!",
            Self::HotTakeCourt => "Vote AGREE or DISAGREE on spicy hot takes — majority wins (+60)!",
            Self::LaserVaultCoop => "Hold the BLUE SWITCH to drop lasers while teammates haul DIAMONDS!",
            Self::SafeCracker => "Tap LOCK! right when the gold dial needle overlaps the green pin!",
            Self::MuseumSwap => "Haul art to EXIT (+75) — freeze/creep when RED MOTION SENSORS flash!",
            Self::BombDefusal => "Read the logic clue on TV & cut the safe wire fastest!",
            Self::KrakenAttack => "CO-OP! Dodge sweeping Kraken tentacles & fire cannons together (+100)!",
            Self::SinkingShip => "CO-OP! Patch cyan hull leaks before flood hits 100% (+100 ALL)!",
            Self::TreasureDig => "Follow HOT/WARM/COLD sonar glow & tap DIG! on the buried chest (+60)!",
            Self::WindRegatta => "Sail with or across the shifting wind to tag golden buoys (+45)!",
            Self::PizzaAssembly => "Hit 1:DOUGH -> 2:SAUCE -> 3:CHEESE -> 4:OVEN in order (+55)!",
            Self::ConveyorSort => "Shove moving GOLD crates LEFT & CYAN crates RIGHT (+35)!",
            Self::PotionBrewing => "Tap the 6 cauldron herbs in exact TV order — 1 mistake = BOOM!",
            Self::ReactorMeltdown => "CO-OP! Vent overheating corner cores before any hits 100% (+100 ALL)!",
            Self::GiantKaiju => "1vALL! Kaiju stomps choppers (+40) — Choppers fire missiles (+25)!",
            Self::GhostMansion => "1vALL! Ghost vanishes in the dark — Explorers tap FLASH! to zap (+45)!",
            Self::SecretSaboteur => "Check your phone for your secret role! Crew repairs, Saboteur breaks!",
            Self::PuppetMaster => "1vALL! Master triggers sweeping laser TRAP! — Runners grab gold coins!",
            Self::ColorHunter => "CAMERA! Point your phone at something RED, GREEN, BLUE, YELLOW, or WHITE!",
            Self::LightHunter => "CAMERA! Aim at a bright lamp or cover your lens for PITCH BLACK!",
            Self::ScreamMeter => "MIC! Match your voice volume to WHISPER, TALK, ROAR, or SILENT!",
            Self::TiltLabyrinth => "GYRO! Tilt your phone to roll your marble around pits & grab gold stars!",
            Self::StatueFreeze => "MOTION! Strike the pose & FREEZE rock-solid — micro-shakes crack you!",
            Self::PhotoScavenger => "CAMERA! Snap a real-world photo for the prompt, then vote on the TV!",
            Self::WhisperStealth => "MIC! Loot dragon gold while it sleeps — STAY DEAD QUIET when it wakes!",
            Self::PitchHero => "MIC! Hum LOW, MID, or HIGH to fly through golden music notes (+30)!",
            Self::CompassDuel => "COMPASS! Spin in place to aim at the target bearing & tap LOCK!",
            Self::MotionNinja => "MOTION! Swing or swipe your phone at peak G-force on every STRIKE cue!",
            Self::UndercoverSpy => "Everyone gets a secret location except 1 SPY! Write clues & vote them out!",
            Self::DefusalManual => "CO-OP! Experts read secret manual rules on phones & shout the safe wire to Defuser!",
            Self::WavelengthSync => "1 Psychic writes a clue for a hidden spectrum zone — everyone guesses the band!",
            Self::MafiaNight => "Night & Day Mafia! Mafia steals, Detective checks a suspect, town votes to arrest!",
            Self::SecretTarget => "Check your phone for your SECRET CONTRACT target & tag them in the arena (+75)!",
            Self::BribeVault => "3 rounds of Split, Steal, or Shield — share gold, betray solo, or trap thieves!",
        }
    }

    pub fn build(self, prompt: Option<String>) -> Box<dyn Microgame> {
        match self {
            Self::BumperArena => Box::new(bumper_arena::BumperArena::new()),
            Self::BombPass => Box::new(bomb_pass::BombPass::new()),
            Self::LaserArena => Box::new(laser_arena::LaserArena::new()),
            Self::TronArena => Box::new(tron_arena::TronArena::new()),
            Self::Dodgeball => Box::new(dodgeball::Dodgeball::new()),
            Self::SwordDuel => Box::new(pack_action::SwordDuel::new()),
            Self::MagnetBrawl => Box::new(pack_action::MagnetBrawl::new()),
            Self::TugOfWar => Box::new(pack_action::TugOfWar::new()),
            Self::IceRink => Box::new(pack_action::IceRink::new()),
            Self::SniperAlley => Box::new(pack_action::SniperAlley::new()),
            Self::MeteorTag => Box::new(pack_action::MeteorTag::new()),
            Self::WreckingChain => Box::new(pack_physics::WreckingChain::new()),
            Self::MagneticPolarity => Box::new(pack_physics::MagneticPolarity::new()),
            Self::BubbleBumper => Box::new(pack_physics::BubbleBumper::new()),
            Self::TrampolineRoyale => Box::new(pack_physics2::TrampolineRoyale::new()),
            Self::TetherTug => Box::new(pack_physics2::TetherTug::new()),
            Self::ArtilleryIsland => Box::new(pack_physics2::ArtilleryIsland::new()),
            Self::LaserMirror => Box::new(pack_physics2::LaserMirror::new()),
            Self::MeteorDodge => Box::new(meteor_dodge::MeteorDodge::new()),
            Self::ZombieTag => Box::new(zombie_tag::ZombieTag::new()),
            Self::LaserSweep => Box::new(laser_sweep::LaserSweep::new()),
            Self::LavaTiles => Box::new(lava_tiles::LavaTiles::new()),
            Self::SpotlightStealth => Box::new(spotlight_stealth::SpotlightStealth::new()),
            Self::BlackHole => Box::new(black_hole::BlackHole::new()),
            Self::SawbladeFactory => Box::new(pack_survival::SawbladeFactory::new()),
            Self::PoisonFog => Box::new(pack_survival::PoisonFog::new()),
            Self::Crossfire => Box::new(pack_survival::Crossfire::new()),
            Self::QuicksandPit => Box::new(pack_survival::QuicksandPit::new()),
            Self::ElectricFence => Box::new(pack_survival::ElectricFence::new()),
            Self::SpikeDrop => Box::new(pack_survival::SpikeDrop::new()),
            Self::SeesawCliff => Box::new(pack_physics::SeesawCliff::new()),
            Self::VortexWhirlpool => Box::new(pack_physics::VortexWhirlpool::new()),
            Self::PendulumGauntlet => Box::new(pack_physics2::PendulumGauntlet::new()),
            Self::WindTunnel => Box::new(pack_physics2::WindTunnel::new()),
            Self::NewtonCradle => Box::new(pack_physics2::NewtonCradle::new()),
            Self::KingHill => Box::new(king_hill::KingHill::new()),
            Self::CoinRush => Box::new(coin_rush::CoinRush::new()),
            Self::BrickBrawl => Box::new(brick_brawl::BrickBrawl::new()),
            Self::GoalRush => Box::new(goal_rush::GoalRush::new()),
            Self::PaintTurf => Box::new(paint_turf::PaintTurf::new()),
            Self::HotZones => Box::new(pack_sports::HotZones::new()),
            Self::AirHockey => Box::new(pack_sports::AirHockey::new()),
            Self::GemDelivery => Box::new(pack_sports::GemDelivery::new()),
            Self::CheckpointRace => Box::new(pack_sports::CheckpointRace::new()),
            Self::BountyHunter => Box::new(pack_sports::BountyHunter::new()),
            Self::BalloonPop => Box::new(pack_sports::BalloonPop::new()),
            Self::OrbitalSlingshot => Box::new(pack_physics::OrbitalSlingshot::new()),
            Self::PinballPanic => Box::new(pack_physics2::PinballPanic::new()),
            Self::DominoAvalanche => Box::new(pack_physics2::DominoAvalanche::new()),
            Self::BilliardBreak => Box::new(pack_physics2::BilliardBreak::new()),
            Self::RedLight => Box::new(red_light::RedLight::new()),
            Self::ColorLiar => Box::new(color_liar::ColorLiar::new()),
            Self::MemoryFlash => Box::new(memory_flash::MemoryFlash::new()),
            Self::BlindTimer => Box::new(blind_timer::BlindTimer::new()),
            Self::ShakeOff => Box::new(shake_off::ShakeOff::new()),
            Self::QuickDraw => Box::new(pack_reflex::QuickDraw::new()),
            Self::ButtonMash => Box::new(pack_reflex::ButtonMash::new()),
            Self::OddOneOut => Box::new(pack_reflex::OddOneOut::new()),
            Self::SimonReverse => Box::new(pack_reflex::SimonReverse::new()),
            Self::RhythmTap => Box::new(pack_reflex::RhythmTap::new()),
            Self::DontBlink => Box::new(pack_reflex::DontBlink::new()),
            Self::QuickMath => Box::new(quick_math::QuickMath::new()),
            Self::HigherLower => Box::new(higher_lower::HigherLower::new()),
            Self::UniqueBid => Box::new(unique_bid::UniqueBid::new()),
            Self::TrueOrFalse => Box::new(pack_brain::TrueOrFalse::new()),
            Self::WordScramble => Box::new(pack_brain::WordScramble::new()),
            Self::CapitalQuiz => Box::new(pack_brain::CapitalQuiz::new()),
            Self::MinorityRules => Box::new(pack_brain::MinorityRules::new()),
            Self::MostLikely => Box::new(most_likely::MostLikely::new(prompt)),
            Self::DrawVote => Box::new(draw_vote::DrawVote::new()),
            Self::FakeNews => Box::new(fake_news::FakeNews::new()),
            Self::MajorityRules => Box::new(pack_brain::MajorityRules::new()),
            Self::AcronymBattle => Box::new(pack_brain::AcronymBattle::new()),
            Self::BankEscape => Box::new(pack_themes::BankEscape::new()),
            Self::BossRaid => Box::new(pack_themes::BossRaid::new()),
            Self::MeteorShield => Box::new(pack_themes::MeteorShield::new()),
            Self::PirateBroadsides => Box::new(pack_themes::PirateBroadsides::new()),
            Self::RaftRapids => Box::new(pack_themes::RaftRapids::new()),
            Self::TowerStack => Box::new(pack_themes::TowerStack::new()),
            Self::DemolitionDerby => Box::new(pack_vehicles_party::DemolitionDerby::new()),
            Self::DriftCircuit => Box::new(pack_vehicles_party::DriftCircuit::new()),
            Self::VolleyballGravity => Box::new(pack_vehicles_party::VolleyballGravity::new()),
            Self::CurlingStones => Box::new(pack_vehicles_party::CurlingStones::new()),
            Self::PassTheBeat => Box::new(pack_vehicles_party::PassTheBeat::new()),
            Self::CopycatDance => Box::new(pack_vehicles_party::CopycatDance::new()),
            Self::AuctionHouse => Box::new(pack_vehicles_party::AuctionHouse::new()),
            Self::HotTakeCourt => Box::new(pack_vehicles_party::HotTakeCourt::new()),
            Self::LaserVaultCoop => Box::new(pack_heist_pirate::LaserVaultCoop::new()),
            Self::SafeCracker => Box::new(pack_heist_pirate::SafeCracker::new()),
            Self::MuseumSwap => Box::new(pack_heist_pirate::MuseumSwap::new()),
            Self::BombDefusal => Box::new(pack_heist_pirate::BombDefusal::new()),
            Self::KrakenAttack => Box::new(pack_heist_pirate::KrakenAttack::new()),
            Self::SinkingShip => Box::new(pack_heist_pirate::SinkingShip::new()),
            Self::TreasureDig => Box::new(pack_heist_pirate::TreasureDig::new()),
            Self::WindRegatta => Box::new(pack_heist_pirate::WindRegatta::new()),
            Self::PizzaAssembly => Box::new(pack_kitchen_boss::PizzaAssembly::new()),
            Self::ConveyorSort => Box::new(pack_kitchen_boss::ConveyorSort::new()),
            Self::PotionBrewing => Box::new(pack_kitchen_boss::PotionBrewing::new()),
            Self::ReactorMeltdown => Box::new(pack_kitchen_boss::ReactorMeltdown::new()),
            Self::GiantKaiju => Box::new(pack_kitchen_boss::GiantKaiju::new()),
            Self::GhostMansion => Box::new(pack_kitchen_boss::GhostMansion::new()),
            Self::SecretSaboteur => Box::new(pack_kitchen_boss::SecretSaboteur::new()),
            Self::PuppetMaster => Box::new(pack_kitchen_boss::PuppetMaster::new()),
            Self::ColorHunter => Box::new(pack_sensors::ColorHunter::new()),
            Self::LightHunter => Box::new(pack_sensors::LightHunter::new()),
            Self::ScreamMeter => Box::new(pack_sensors::ScreamMeter::new()),
            Self::TiltLabyrinth => Box::new(pack_sensors::TiltLabyrinth::new()),
            Self::StatueFreeze => Box::new(pack_sensors::StatueFreeze::new()),
            Self::PhotoScavenger => Box::new(pack_sensors::PhotoScavenger::new()),
            Self::WhisperStealth => Box::new(pack_sensors::WhisperStealth::new()),
            Self::PitchHero => Box::new(pack_sensors::PitchHero::new()),
            Self::CompassDuel => Box::new(pack_sensors::CompassDuel::new()),
            Self::MotionNinja => Box::new(pack_sensors::MotionNinja::new()),
            Self::UndercoverSpy => Box::new(pack_asymmetric::UndercoverSpy::new()),
            Self::DefusalManual => Box::new(pack_asymmetric::DefusalManual::new()),
            Self::WavelengthSync => Box::new(pack_asymmetric::WavelengthSync::new()),
            Self::MafiaNight => Box::new(pack_asymmetric::MafiaNight::new()),
            Self::SecretTarget => Box::new(pack_asymmetric::SecretTarget::new()),
            Self::BribeVault => Box::new(pack_asymmetric::BribeVault::new()),
        }
    }
}

/// Typed GPU presentation signal. These values describe simulation state; shaders never own rules.
#[derive(Debug, Clone, Copy, Default)]
pub enum ArenaVisualCue {
    #[default]
    None,
    ShrinkingRing { radius: f32 },
    Heat {
        source: (f32, f32),
        warning_strength: f32,
        warning_mask: u32,
    },
    Ink { coverage: f32 },
    SecurityScan { source: (f32, f32), activity: f32 },
    BossEnergy { center: (f32, f32), health_ratio: f32 },
}

pub trait Microgame: Send + Sync {
    fn name(&self) -> &'static str;
    fn phone_mode(&self) -> &'static str;
    fn duration_secs(&self) -> f32;
    fn on_enter(&mut self, players: &[PlayerSnapshot], outbox: &mut Outbox);
    fn on_input(&mut self, id: &PlayerId, json: &serde_json::Value, outbox: &mut Outbox);
    fn on_player_leave(&mut self, _id: &PlayerId, _outbox: &mut Outbox) {}
    fn update(&mut self, dt: f32, outbox: &mut Outbox) -> bool;
    fn on_exit(&mut self, outbox: &mut Outbox);
    fn scores(&self) -> Vec<(PlayerId, i32)>;
    fn stats_deltas(&self) -> Vec<PlayerStatDelta> {
        Vec::new()
    }
    fn bot_hint(&self) -> BotHint {
        BotHint::None
    }
    fn arena_visual_cue(&self) -> ArenaVisualCue {
        ArenaVisualCue::None
    }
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
    fn all_119_games_survive_adversarial_inputs_and_edge_cases() {
        let all = MicrogameKind::all();
        assert_eq!(all.len(), 119);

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
            json!({"h": -9999.0, "s": 99.0, "v": -5.0}),
            json!({"luma": -50.0, "db": 999.0, "motion": -10.0}),
        ];

        for kind in all {
            for &player_count in &[0usize, 1, 12] {
                let players = make_players(player_count);
                let mut game = kind.build(Some("Test prompt?".into()));
                let mut outbox = Outbox::default();

                game.on_enter(&players, &mut outbox);
                assert_view_finite(kind, &game.tv_view(&players));

                for (i, payload) in adversarial.iter().enumerate() {
                    let id = if player_count > 0 {
                        format!("p{}", i % player_count)
                    } else {
                        "ghost".to_string()
                    };
                    game.on_input(&id, payload, &mut outbox);
                }

                if player_count > 1 {
                    game.on_player_leave(&"p0".to_string(), &mut outbox);
                }

                for _ in 0..20 {
                    let _ = game.update(0.05, &mut outbox);
                }
                assert_view_finite(kind, &game.tv_view(&players));

                let _ = game.scores();
                let _ = game.stats_deltas();
                game.on_exit(&mut outbox);
            }
        }
    }

    #[test]
    fn all_119_games_timing_and_score_balance_audit() {
        use crate::bots::BotController;
        use crate::config::BotSkill;
        use crate::state::{ChaosModifier, Players};

        let mut players = Players::default();
        players.sync_bots(4, BotSkill::Hard);
        let snaps = players.snapshots();

        let mut anomalies: Vec<String> = Vec::new();
        for kind in MicrogameKind::all() {
            let prompt = if kind == MicrogameKind::MostLikely {
                Some("Who is most likely to win?".into())
            } else {
                None
            };
            let mut game = kind.build(prompt);
            let dur = game.duration_secs();
            let mut outbox = Outbox::default();
            let mut ctrl = BotController::default();

            game.on_enter(&snaps, &mut outbox);
            ctrl.reset_for_round(&players.list);

            let dt = 0.05_f32;
            let mut elapsed = 0.0_f32;
            while elapsed < dur {
                ctrl.tick(
                    dt,
                    kind,
                    BotSkill::Hard,
                    ChaosModifier::None,
                    &players.list,
                    &snaps,
                    game.as_mut(),
                    &mut outbox,
                );
                outbox.queue.clear();
                elapsed += dt;
                if game.update(dt, &mut outbox) {
                    break;
                }
            }
            game.on_exit(&mut outbox);
            let sc = game.scores();
            assert_eq!(sc.len(), 4, "{kind:?} must return a score for all 4 players");
            let min_s = sc.iter().map(|(_, s)| *s).min().unwrap_or(0);
            let max_s = sc.iter().map(|(_, s)| *s).max().unwrap_or(0);

            assert!(min_s >= 0, "{kind:?} produced negative score: {min_s}");
            assert!(
                (8.0..=55.0).contains(&dur),
                "{kind:?} duration_secs={dur} outside 8..=55s"
            );

            if max_s > 265 || max_s == 0 || (elapsed < 2.0 && max_s < 80) {
                anomalies.push(format!(
                    "{:24} | dur={:4.1}s | ran={:4.1}s | min={:3} | max={:3}",
                    kind.name(),
                    dur,
                    elapsed,
                    min_s,
                    max_s
                ));
            }
        }

        if !anomalies.is_empty() {
            println!("=== BALANCE / TIMING ANOMALIES ({}) ===", anomalies.len());
            for line in &anomalies {
                println!("  {line}");
            }
        }
        assert!(
            anomalies.is_empty(),
            "Found {} balance/timing anomalies:\n{}",
            anomalies.len(),
            anomalies.join("\n")
        );
    }
}
