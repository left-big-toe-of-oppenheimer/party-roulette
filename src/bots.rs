//! Autonomous AI Bot controller capable of playing all 57 microgames
//! across 4 configurable skill tiers (`Easy`, `Medium`, `Hard`, `Pro`).
//!
//! Bots participate as regular players (`is_bot: true`) and feed standard JSON
//! payloads into `Microgame::on_input`, respecting Chaos modifiers (such as
//! `MirrorControls`) and zero-panic safety guarantees.

use std::collections::HashMap;

use bevy::prelude::Resource;
use rand::RngExt;
use serde_json::{Value, json};

use crate::config::BotSkill;
use crate::games::{BotHint, GameCategory, Microgame, MicrogameKind, TvArena, TvView};
use crate::net::{PlayerId, ServerMsg};
use crate::state::{ChaosModifier, Outbox, Player, PlayerSnapshot, Players};

const FAKE_LIES: &[&str] = &[
    "A Victorian law about cheese",
    "Secret penguin migration tax",
    "Ancient Roman karaoke trophy",
    "World record potato sculpture",
    "Accidental microwave invention",
    "Banned 1920s roller-skating move",
    "Royal corgi etiquette manual",
    "Underwater chess championship",
];

const ACRONYM_WORDS: &[&str] = &[
    "Awesome", "Bizarre", "Cosmic", "Dancing", "Electric", "Fluffy", "Giant", "Hyper",
    "Invisible", "Jazzy", "Kung-Fu", "Laser", "Mega", "Ninja", "Orbital", "Pirate",
    "Quantum", "Rocket", "Spicy", "Turbo", "Ultra", "Velvet", "Wobbly", "Xtreme",
    "Yodeling", "Zesty",
];

#[derive(Debug, Clone, Default)]
struct BotBrain {
    decision_cd: f32,
    send_cd: f32,
    dx: f32,
    dy: f32,
    target_dx: f32,
    target_dy: f32,
    wander_phase: f32,
    wander_freq: f32,
    strafe_sign: f32,
    dash_cd: f32,
    pending_dash: bool,
    // Choice / quiz state
    last_token: Option<usize>,
    pending_choice: Option<(f32, usize)>,
    // Sequence recall state
    seq_step: usize,
    seq_cd: f32,
    seq_failed: bool,
    // Hold / timing state
    holding: bool,
    hold_cd: f32,
    hold_elapsed: f32,
    blind_target: Option<f32>,
    blind_done: bool,
    // QuickDraw state
    qd_done: bool,
    qd_delay: Option<f32>,
    // Mash / shake accumulator
    mash_accum: f32,
    // Social / creative state
    submitted_text: bool,
    submitted_draw: bool,
    last_vote_sig: String,
    vote_delay: f32,
}

#[derive(Resource, Default)]
pub struct BotController {
    brains: HashMap<PlayerId, BotBrain>,
}

/// Runs a real-time mini-simulation of the currently highlighted minigame in the
/// Lobby picker menu so players see a live animated gameplay preview next to each game!
#[derive(Resource, Default)]
pub struct PreviewSim {
    pub active_kind: Option<MicrogameKind>,
    pub game: Option<Box<dyn Microgame>>,
    pub latest_view: Option<TvView>,
    pub phone_mode: &'static str,
    players: Players,
    snapshots: Vec<PlayerSnapshot>,
    outbox: Outbox,
    bots: BotController,
    elapsed: f32,
    render_accum: f32,
}

impl PreviewSim {
    pub fn ensure_kind(&mut self, kind: MicrogameKind) {
        if self.active_kind == Some(kind) && self.game.is_some() {
            return;
        }
        self.restart(kind);
    }

    fn restart(&mut self, kind: MicrogameKind) {
        self.players = Players::default();
        self.players.sync_bots(3, BotSkill::Hard);
        // Short clean tags for the mini preview viewport
        let short_names = ["RED", "BLU", "GLD"];
        for (i, p) in self.players.list.iter_mut().enumerate() {
            if let Some(n) = short_names.get(i) {
                p.name = (*n).to_string();
            }
        }
        self.snapshots = self.players.snapshots();
        self.outbox = Outbox::default();
        let prompt = if kind == MicrogameKind::MostLikely {
            Some("Who is most likely to win tonight?".to_string())
        } else {
            None
        };
        let mut game = kind.build(prompt);
        self.phone_mode = game.phone_mode();
        game.on_enter(&self.snapshots, &mut self.outbox);
        self.bots.reset_for_round(&self.players.list);
        self.latest_view = Some(game.tv_view(&self.snapshots));
        self.game = Some(game);
        self.active_kind = Some(kind);
        self.elapsed = 0.0;
        self.render_accum = 0.0;
    }

    /// Advances the live preview simulation and returns `true` when the viewport should redraw (~20 FPS).
    pub fn step(&mut self, dt: f32) -> bool {
        let Some(kind) = self.active_kind else {
            return false;
        };
        let Some(game) = self.game.as_mut() else {
            return false;
        };
        let step_dt = dt.min(0.05);
        self.elapsed += step_dt;
        self.bots.tick(
            step_dt,
            kind,
            BotSkill::Hard,
            ChaosModifier::None,
            &self.players.list,
            &self.snapshots,
            game.as_mut(),
            &mut self.outbox,
        );
        self.outbox.queue.clear();
        let done = game.update(step_dt, &mut self.outbox);
        if done || self.elapsed >= 11.0 {
            self.restart(kind);
            return true;
        }
        self.render_accum += step_dt;
        if self.render_accum >= 0.05 {
            self.render_accum = 0.0;
            self.latest_view = Some(game.tv_view(&self.snapshots));
            return true;
        }
        false
    }
}

impl BotController {
    pub fn reset_for_round(&mut self, players: &[Player]) {
        self.brains.clear();
        let mut rng = rand::rng();
        for p in players.iter().filter(|p| p.is_bot) {
            self.brains.insert(
                p.id.clone(),
                BotBrain {
                    decision_cd: rng.random_range(0.01..=0.08),
                    send_cd: rng.random_range(0.0..=0.04),
                    wander_phase: rng.random_range(0.0..std::f32::consts::TAU),
                    wander_freq: rng.random_range(1.1..=2.2),
                    strafe_sign: if rng.random_bool(0.5) { 1.0 } else { -1.0 },
                    dash_cd: rng.random_range(0.2..=0.7),
                    vote_delay: rng.random_range(0.6..=1.8),
                    ..Default::default()
                },
            );
        }
    }

    /// Drives all AI bots for one simulation frame during `GameState::Playing`.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        dt: f32,
        kind: MicrogameKind,
        skill: BotSkill,
        modifier: ChaosModifier,
        players: &[Player],
        snapshots: &[PlayerSnapshot],
        game: &mut dyn Microgame,
        outbox: &mut Outbox,
    ) {
        let bots: Vec<(PlayerId, String, (f32, f32, f32))> = players
            .iter()
            .filter(|p| p.is_bot)
            .map(|p| {
                let rgb = snapshots
                    .iter()
                    .find(|s| s.id == p.id)
                    .map(|s| s.color_rgb)
                    .unwrap_or((0.3, 0.7, 0.9));
                (p.id.clone(), p.name.clone(), rgb)
            })
            .collect();
        if bots.is_empty() {
            return;
        }

        let hint = game.bot_hint();
        let view = game.tv_view(snapshots);
        let default_mode = game.phone_mode().to_string();

        for (bot_id, bot_name, bot_rgb) in bots {
            let brain = self.brains.entry(bot_id.clone()).or_default();

            // Determine the phone mode currently active for this specific bot.
            let active_msg: Option<ServerMsg> = outbox
                .per_player
                .get(&bot_id)
                .cloned()
                .or_else(|| outbox.broadcast_state.clone());
            let mode = active_msg
                .as_ref()
                .map(|m| m.mode.as_str())
                .unwrap_or(default_mode.as_str());

            let maybe_input: Option<Value> = match mode {
                "pad" | "gyro_tilt" => {
                    if let Some(arena) = &view.arena {
                        step_arena_bot(brain, dt, kind, skill, &bot_name, snapshots, arena)
                    } else {
                        None
                    }
                }
                "buttons" => step_buttons_bot(brain, dt, kind, skill, &hint),
                "hold" => step_hold_bot(brain, dt, kind, skill, &hint),
                "shake" => step_shake_bot(brain, dt, skill),
                "vote" => step_vote_bot(brain, dt, skill, &bot_id, active_msg.as_ref()),
                "text" => step_text_bot(brain, dt, kind, &view.headline, &view.subtext),
                "draw" | "camera_snap" => step_draw_bot(brain, dt, bot_rgb),
                "camera_color"
                | "camera_luma"
                | "mic_meter"
                | "stillness"
                | "mic_stealth"
                | "mic_pitch"
                | "compass"
                | "motion_slash" => {
                    step_sensor_bot(brain, dt, mode, skill, active_msg.as_ref(), view.arena.as_ref())
                }
                _ => None,
            };

            if let Some(raw_json) = maybe_input {
                // Bots also experience MirrorControls (Pro bots partially compensate!).
                let final_json = if modifier == ChaosModifier::MirrorControls {
                    let mut v = modifier.transform_input(&raw_json);
                    if skill == BotSkill::Pro
                        && let Some(obj) = v.as_object_mut()
                    {
                        if let Some(dx) = obj.get("dx").and_then(|x| x.as_f64()) {
                            obj.insert("dx".into(), Value::from(-dx));
                        }
                        if let Some(dy) = obj.get("dy").and_then(|y| y.as_f64()) {
                            obj.insert("dy".into(), Value::from(-dy));
                        }
                    }
                    v
                } else {
                    raw_json
                };
                game.on_input(&bot_id, &final_json, outbox);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 2D Arena Potential-Field AI (Covers all 34 Action / Survival / Sports games)
// ---------------------------------------------------------------------------

fn step_arena_bot(
    brain: &mut BotBrain,
    dt: f32,
    kind: MicrogameKind,
    skill: BotSkill,
    bot_name: &str,
    snapshots: &[PlayerSnapshot],
    arena: &TvArena,
) -> Option<Value> {
    brain.decision_cd -= dt;
    brain.send_cd -= dt;
    brain.dash_cd = (brain.dash_cd - dt).max(0.0);
    brain.wander_phase += dt * brain.wander_freq.max(1.2);

    // 1. Re-evaluate high-level desired steering target at skill-scaled cadence.
    if brain.decision_cd <= 0.0 {
        brain.decision_cd = skill.decision_interval();

        if let Some(me) = arena.entities.iter().find(|e| {
            e.label
                .as_deref()
                .is_some_and(|l| l == bot_name || l.starts_with(bot_name))
        }) {
            let mut fx = 0.0_f32;
            let mut fy = 0.0_f32;
            let mut want_dash = false;
            let mut urgency = 0.55_f32;

            // Smooth wall / ring avoidance
            if let Some(ring_r) = arena.ring_radius {
                let dx = 0.5 - me.x;
                let dy = 0.5 - me.y;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist > ring_r * 0.68 && dist > 0.001 {
                    let push = ((dist - ring_r * 0.68) / (ring_r * 0.32).max(0.05)).clamp(0.15, 2.5);
                    fx += (dx / dist) * push * 2.4;
                    fy += (dy / dist) * push * 2.4;
                    urgency = urgency.max(0.95);
                    if dist > ring_r * 0.86 {
                        want_dash = true;
                    }
                }
            } else {
                if me.x < 0.14 {
                    fx += (0.14 - me.x) * 9.0;
                } else if me.x > 0.86 {
                    fx -= (me.x - 0.86) * 9.0;
                }
                if me.y < 0.14 {
                    fy += (0.14 - me.y) * 9.0;
                } else if me.y > 0.86 {
                    fy -= (me.y - 0.86) * 9.0;
                }
            }

            let is_combat = (matches!(
                kind.category(),
                GameCategory::ActionArena | GameCategory::OneVsAll
            ) && kind != MicrogameKind::TugOfWar)
                || matches!(
                    kind,
                    MicrogameKind::PirateBroadsides
                        | MicrogameKind::BossRaid
                        | MicrogameKind::KrakenAttack
                        | MicrogameKind::SecretTarget
                );
            let is_survival = matches!(kind.category(), GameCategory::SurvivalDodge);

            // Arena rectangles (zones, goals, lava, laser walls, heist/kitchen stations)
            // Track single best good rect so symmetric 4-corner stations (Pizza/Drift) don't cancel to (0,0)!
            let mut best_good_rect: Option<(f32, f32, f32)> = None;
            let carrying = me
                .label
                .as_deref()
                .is_some_and(|l| l.contains("[GOLD]") || l.contains("[GEM]"));
            let wanted_stage: Option<&str> = if carrying {
                Some("__CARRY_DROP__")
            } else if matches!(
                kind,
                MicrogameKind::BankEscape | MicrogameKind::LaserVaultCoop
            ) {
                Some("__CARRY_PICKUP__")
            } else {
                me.label.as_deref().and_then(|l| {
                    if l.contains("[S1:") {
                        Some("1:DOUGH")
                    } else if l.contains("[S2:") {
                        Some("2:SAUCE")
                    } else if l.contains("[S3:") {
                        Some("3:CHEESE")
                    } else if l.contains("[S4:") {
                        Some("4:OVEN")
                    } else {
                        None
                    }
                })
            };

            for r in &arena.rects {
                let dx = r.x - me.x;
                let dy = r.y - me.y;
                let dist = (dx * dx + dy * dy).sqrt().max(0.01);
                let is_danger_rect = (r.rgb.0 > 0.72 && r.rgb.1 < 0.35 && r.rgb.2 < 0.35)
                    || r.label.as_deref().is_some_and(|l| {
                        l.contains("LAVA") || l.contains("ZAP") || l.contains("LASER")
                    });
                let is_stage_match = wanted_stage.is_some_and(|st| {
                    if st == "__CARRY_DROP__" {
                        r.label
                            .as_deref()
                            .is_some_and(|l| l.contains("VAN") || l.contains("EXIT") || l.contains("DROP"))
                    } else if st == "__CARRY_PICKUP__" {
                        r.label
                            .as_deref()
                            .is_some_and(|l| l.contains("VAULT") || l.contains("DIAMOND") || l.contains("SWITCH"))
                    } else {
                        r.label.as_deref() == Some(st)
                    }
                });
                let is_good_rect = is_stage_match
                    || (wanted_stage.is_none()
                        && kind != MicrogameKind::TugOfWar
                        && (r.label.as_deref().is_some_and(|l| {
                            l.contains("SAFE")
                                || l.contains("GOAL")
                                || l.contains("VAULT")
                                || l.contains("DROP")
                                || l.contains("EXIT")
                                || l.contains("VAN")
                                || l.contains("SWITCH")
                                || l.contains("DIAMOND")
                                || l.contains("CORE")
                                || l.contains("NODE")
                                || l.contains('+')
                                || l.starts_with('G')
                        }) || (r.rgb.1 > 0.50 && r.rgb.0 < 0.45)));

                if is_danger_rect && dist < 0.30 {
                    let w = (0.30 - dist) * 5.8;
                    fx -= (dx / dist) * w;
                    fy -= (dy / dist) * w;
                    urgency = 1.0;
                    if dist < 0.12 {
                        want_dash = true;
                    }
                } else if is_good_rect {
                    // For DriftCircuit, pick the gate clockwise ahead; otherwise pick nearest good rect!
                    let score = if is_stage_match { 0.0 } else { dist };
                    if best_good_rect.is_none_or(|(_, _, bd)| score < bd) {
                        best_good_rect = Some((dx / dist, dy / dist, score));
                    }
                    if dist < 0.12 {
                        want_dash = true;
                    }
                }
            }
            if let Some((gx, gy, _)) = best_good_rect {
                let w = if is_survival { 2.6 } else { 2.2 };
                fx += gx * w;
                fy += gy * w;
                urgency = urgency.max(0.90);
            }

            // Entities (other players, hazards, projectiles, collectibles, bosses, leaks, balls)
            let mut nearest_rival_dist = f32::MAX;
            for e in &arena.entities {
                if (e.x - me.x).abs() < 1e-4 && (e.y - me.y).abs() < 1e-4 {
                    continue;
                }
                let dx = e.x - me.x;
                let dy = e.y - me.y;
                let dist = (dx * dx + dy * dy).sqrt().max(0.01);
                let nx = dx / dist;
                let ny = dy / dist;
                let is_player = e.label.as_deref().is_some_and(|lbl| {
                    snapshots
                        .iter()
                        .any(|s| lbl == s.name || lbl.starts_with(&s.name))
                });

                if is_player {
                    let is_boss_or_bomb = e.label.as_deref().is_some_and(|l| {
                        l.contains("BOSS") || l.contains("BOMB") || l.contains("ZOMBIE")
                    });
                    let i_am_boss = me.label.as_deref().is_some_and(|l| {
                        l.contains("BOSS") || l.contains("BOMB") || l.contains("ZOMBIE")
                    });

                    if is_boss_or_bomb && !i_am_boss {
                        if dist < 0.48 {
                            let w = (0.48 - dist) * 5.5;
                            fx += (-nx + (-ny) * brain.strafe_sign * 0.35) * w;
                            fy += (-ny + nx * brain.strafe_sign * 0.35) * w;
                            urgency = 1.0;
                            if dist < 0.18 {
                                want_dash = true;
                            }
                        }
                    } else if i_am_boss || is_combat {
                        if dist < nearest_rival_dist {
                            nearest_rival_dist = dist;
                            let curve = if dist > 0.18 { 0.25 * brain.strafe_sign } else { 0.0 };
                            fx += (nx - ny * curve) * 2.2;
                            fy += (ny + nx * curve) * 2.2;
                            urgency = urgency.max(0.92);
                        }
                        if dist < 0.28 {
                            want_dash = true;
                        }
                    } else if dist < 0.11 {
                        fx -= nx * 0.6;
                        fy -= ny * 0.6;
                    }
                } else {
                    // Non-player entity: labeled objectives (BUOY, LEAK!, KRAKEN, BOSS, GEM, BALL, NEXT, CORE) vs hazards!
                    let is_labeled_target = e.label.as_deref().is_some_and(|l| {
                        l.contains("BUOY")
                            || l.contains("LEAK")
                            || l.contains("KRAKEN")
                            || l.contains("BOSS")
                            || l.contains("GEM")
                            || l.contains("CORE")
                            || l.contains("NEXT")
                            || l.contains("GATE")
                            || l.contains("BALL")
                            || l.contains("PUCK")
                            || l.contains("TARGET")
                            || l.contains("CROWN")
                            || l.contains("HILL")
                            || l == "*"
                            || l.contains('+')
                    });
                    let is_collectible_or_ball = is_labeled_target
                        || kind == MicrogameKind::MagneticPolarity
                        || (e.rgb.0 > 0.78 && e.rgb.1 > 0.62 && e.rgb.2 < 0.40) // gold coins/stars/balls
                        || (e.rgb.2 > 0.72 && e.rgb.1 > 0.55) // cyan gems/cells/leaks
                        || (e.rgb.0 > 0.85 && e.rgb.1 > 0.85 && e.rgb.2 > 0.85 && e.radius >= 0.02); // soccer/hockey/volleyball
                    let is_hazard = !is_collectible_or_ball
                        && ((e.rgb.0 > 0.65 && e.rgb.1 < 0.42 && e.rgb.2 < 0.38)
                            || (e.rgb.0 > 0.40 && e.rgb.1 > 0.25 && e.rgb.1 < 0.55 && e.rgb.2 < 0.28 && e.radius >= 0.04)
                            || (e.rgb.0 < 0.25 && e.rgb.1 < 0.25 && e.rgb.2 < 0.25 && e.radius >= 0.04)
                            || (kind == MicrogameKind::VortexWhirlpool && e.rgb.2 > 0.35 && e.radius >= 0.06));

                    if is_hazard && dist < (e.radius + 0.24) {
                        let w = ((e.radius + 0.24 - dist) / 0.24).clamp(0.2, 3.5) * 3.4;
                        fx += (-nx - ny * brain.strafe_sign * 0.42) * w;
                        fy += (-ny + nx * brain.strafe_sign * 0.42) * w;
                        urgency = 1.0;
                        if dist < e.radius + 0.095 {
                            want_dash = true;
                        }
                    } else if is_collectible_or_ball {
                        let w = (2.4 / (dist + 0.14)).clamp(0.9, 4.2);
                        fx += nx * w;
                        fy += ny * w;
                        urgency = urgency.max(0.92);
                        if dist < 0.16 || is_labeled_target {
                            want_dash = true;
                        }
                    }
                }
            }

            // For TreasureDig / MeteorShield / Co-op boss / MagneticPolarity / sports-kick games, fire action periodically
            if matches!(
                kind,
                MicrogameKind::TreasureDig
                    | MicrogameKind::BossRaid
                    | MicrogameKind::KrakenAttack
                    | MicrogameKind::MeteorShield
                    | MicrogameKind::PirateBroadsides
                    | MicrogameKind::VolleyballGravity
                    | MicrogameKind::GhostMansion
                    | MicrogameKind::MagneticPolarity
                    | MicrogameKind::GoalRush
                    | MicrogameKind::AirHockey
                    | MicrogameKind::TugOfWar
            ) {
                want_dash = true;
            }
            // For DriftCircuit, orbit clockwise around the infield center!
            if kind == MicrogameKind::DriftCircuit {
                let cx = me.x - 0.5;
                let cy = me.y - 0.5;
                let r = (cx * cx + cy * cy).sqrt().max(0.05);
                // Clockwise tangent (-cy, cx) + radial pull toward r = 0.34
                let radial_err = 0.34 - r;
                fx = (-cy / r) * 3.0 + (cx / r) * radial_err * 6.0;
                fy = (cx / r) * 3.0 + (cy / r) * radial_err * 6.0;
                urgency = 1.0;
            }

            // Smooth organic wander when cruising with no urgent target
            if fx.abs() + fy.abs() < 0.22 {
                let orbit_a = brain.wander_phase * 0.55;
                fx += (0.5 + orbit_a.cos() * 0.22 - me.x) * 1.4;
                fy += (0.5 + orbit_a.sin() * 0.22 - me.y) * 1.4;
                urgency = 0.58;
            }

            // Apply smooth sinusoidal human-like steering drift instead of white-noise jitter!
            let smooth_drift =
                (brain.wander_phase.sin() * 0.65 + (brain.wander_phase * 1.73).cos() * 0.35)
                    * skill.aim_noise_rad();
            let desired_angle = fy.atan2(fx) + smooth_drift;
            let mag = urgency.clamp(0.45, 1.0);
            brain.target_dx = desired_angle.cos() * mag;
            brain.target_dy = desired_angle.sin() * mag;

            let mut rng = rand::rng();
            // Occasionally flip strafe direction naturally so bots don't circle one way forever.
            if rng.random_bool(0.04) {
                brain.strafe_sign = -brain.strafe_sign;
            }
            if want_dash && brain.dash_cd <= 0.0 && rng.random_bool(skill.accuracy()) {
                brain.pending_dash = true;
                brain.dash_cd = match skill {
                    BotSkill::Easy => 1.4,
                    BotSkill::Medium => 0.9,
                    BotSkill::Hard => 0.55,
                    BotSkill::Pro => 0.32,
                };
            }
        }
    }

    // 2. Smoothly interpolate actual stick vector every frame (organic turning curves!).
    let turn_rate = match skill {
        BotSkill::Easy => 4.2,
        BotSkill::Medium => 6.8,
        BotSkill::Hard => 10.5,
        BotSkill::Pro => 15.0,
    };
    let alpha = (1.0 - (-turn_rate * dt).exp()).clamp(0.0, 1.0);
    brain.dx += (brain.target_dx - brain.dx) * alpha;
    brain.dy += (brain.target_dy - brain.dy) * alpha;

    // 3. Emit smooth stick updates at ~25Hz (or immediately when firing a dash).
    if brain.send_cd > 0.0 && !brain.pending_dash {
        return None;
    }
    brain.send_cd = 0.04;
    let fire_dash = brain.pending_dash;
    brain.pending_dash = false;

    Some(json!({
        "dx": brain.dx,
        "dy": brain.dy,
        "dash": fire_dash
    }))
}

// ---------------------------------------------------------------------------
// Buttons / Quiz / Reflex / Sequence / Auction AI
// ---------------------------------------------------------------------------

fn step_buttons_bot(
    brain: &mut BotBrain,
    dt: f32,
    kind: MicrogameKind,
    skill: BotSkill,
    hint: &BotHint,
) -> Option<Value> {
    let mut rng = rand::rng();

    // 1. Button Mash: frantic tapping scaled by skill.
    if kind == MicrogameKind::ButtonMash {
        brain.mash_accum += dt * skill.mash_hz();
        if brain.mash_accum >= 1.0 {
            brain.mash_accum -= 1.0;
            return Some(json!({ "choice": 0 }));
        }
        return None;
    }

    // 2. Quick Draw: wait for FIRE! then react after skill delay.
    if let BotHint::QuickDraw { ready } = hint {
        if brain.qd_done {
            return None;
        }
        if !*ready {
            // Easy/Medium bots occasionally false-start!
            let foul_rate = match skill {
                BotSkill::Easy => 0.14,
                BotSkill::Medium => 0.05,
                BotSkill::Hard => 0.01,
                BotSkill::Pro => 0.0,
            };
            if rng.random_bool((foul_rate * dt as f64).clamp(0.0, 0.5)) {
                brain.qd_done = true;
                return Some(json!({ "choice": 0 }));
            }
            return None;
        }
        let delay = brain.qd_delay.get_or_insert_with(|| {
            let (lo, hi) = skill.reaction_range();
            rng.random_range(lo..=hi)
        });
        *delay -= dt;
        if *delay <= 0.0 {
            brain.qd_done = true;
            return Some(json!({ "choice": 0 }));
        }
        return None;
    }

    // 3. Sequence Recall (MemoryFlash / SimonReverse).
    if let BotHint::Sequence { active, steps } = hint {
        if !*active || brain.seq_failed || brain.seq_step >= steps.len() {
            return None;
        }
        brain.seq_cd -= dt;
        if brain.seq_cd > 0.0 {
            return None;
        }
        let (lo, hi) = skill.reaction_range();
        brain.seq_cd = rng.random_range(lo..=hi);
        let correct = steps[brain.seq_step];
        let pick = if rng.random_bool(skill.accuracy().powf(0.45)) {
            brain.seq_step += 1;
            correct
        } else {
            brain.seq_failed = true;
            (correct + rng.random_range(1..4)) % 4
        };
        return Some(json!({ "choice": pick }));
    }

    // 4. Standard Choice Hint (ColorLiar, QuickMath, OddOneOut, WordScramble, CapitalQuiz, TrueOrFalse, HigherLower).
    if let BotHint::Choice {
        correct,
        num_options,
        round_token,
    } = *hint
    {
        if brain.last_token != Some(round_token) {
            brain.last_token = Some(round_token);
            let (lo, hi) = skill.reaction_range();
            let delay = rng.random_range(lo..=hi);
            let n = num_options.max(2);
            let chosen = if rng.random_bool(skill.accuracy()) {
                // On TrueOrFalse, Easy/Medium bots sometimes take the safe +25 instead of 2x!
                if kind == MicrogameKind::TrueOrFalse
                    && matches!(skill, BotSkill::Easy | BotSkill::Medium)
                    && correct >= 2
                    && rng.random_bool(0.45)
                {
                    correct - 2
                } else {
                    correct
                }
            } else {
                (correct + rng.random_range(1..n)) % n
            };
            brain.pending_choice = Some((delay, chosen));
        }

        if let Some((delay, chosen)) = &mut brain.pending_choice {
            *delay -= dt;
            if *delay <= 0.0 {
                let c = *chosen;
                brain.pending_choice = None;
                return Some(json!({ "choice": c }));
            }
        }
        return None;
    }

    // 5. Strategic game-theory button games (UniqueBid, MinorityRules): pick once per ~1.5s interval.
    brain.decision_cd -= dt;
    if brain.decision_cd <= 0.0 {
        brain.decision_cd = rng.random_range(0.9..=1.8);
        let pick = match kind {
            MicrogameKind::UniqueBid => {
                // Higher skill favors 0 or 1 strategically without always colliding on 0.
                let r: f64 = rng.random_range(0.0..1.0);
                if r < 0.35 {
                    0
                } else if r < 0.72 {
                    1
                } else if r < 0.92 {
                    2
                } else {
                    3
                }
            }
            _ => rng.random_range(0..4),
        };
        return Some(json!({ "choice": pick }));
    }
    None
}

// ---------------------------------------------------------------------------
// Hold / Timing AI (RedLight, BlindTimer, RhythmTap, DontBlink)
// ---------------------------------------------------------------------------

fn step_hold_bot(
    brain: &mut BotBrain,
    dt: f32,
    kind: MicrogameKind,
    skill: BotSkill,
    hint: &BotHint,
) -> Option<Value> {
    let mut rng = rand::rng();

    // Button Mash (hold mode): rapid down taps scaled by skill!
    if kind == MicrogameKind::ButtonMash {
        brain.mash_accum += dt * skill.mash_hz();
        if brain.mash_accum >= 1.0 {
            brain.mash_accum -= 1.0;
            return Some(json!({ "down": true }));
        }
        return None;
    }

    // Quick Draw (hold mode): wait for FIRE! then tap down after skill reaction delay.
    if let BotHint::QuickDraw { ready } = hint {
        if brain.qd_done {
            return None;
        }
        if !*ready {
            let foul_rate = match skill {
                BotSkill::Easy => 0.14,
                BotSkill::Medium => 0.05,
                BotSkill::Hard => 0.01,
                BotSkill::Pro => 0.0,
            };
            if rng.random_bool((foul_rate * dt as f64).clamp(0.0, 0.5)) {
                brain.qd_done = true;
                return Some(json!({ "down": true }));
            }
            return None;
        }
        let delay = brain.qd_delay.get_or_insert_with(|| {
            let (lo, hi) = skill.reaction_range();
            rng.random_range(lo..=hi)
        });
        *delay -= dt;
        if *delay <= 0.0 {
            brain.qd_done = true;
            return Some(json!({ "down": true }));
        }
        return None;
    }

    // Blind Timer: hold from start and release at `target ± jitter`.
    if kind == MicrogameKind::BlindTimer {
        if let BotHint::Hold {
            should_hold: true,
            target_secs: Some(target),
        } = *hint
        {
            if brain.blind_done {
                return None;
            }
            if !brain.holding {
                brain.holding = true;
                let j = skill.timing_jitter();
                brain.blind_target = Some((target + rng.random_range(-j..=j)).max(0.5));
                brain.hold_elapsed = 0.0;
                return Some(json!({ "down": true }));
            }
            brain.hold_elapsed += dt;
            if let Some(t) = brain.blind_target
                && brain.hold_elapsed >= t
            {
                brain.holding = false;
                brain.blind_done = true;
                return Some(json!({ "down": false }));
            }
        }
        return None;
    }

    if let BotHint::Hold { should_hold, .. } = *hint {
        // RhythmTap / DontBlink / TowerStack / SafeCracker / PassTheBeat: pulse taps when `should_hold` becomes true.
        if matches!(
            kind,
            MicrogameKind::RhythmTap
                | MicrogameKind::DontBlink
                | MicrogameKind::TowerStack
                | MicrogameKind::SafeCracker
                | MicrogameKind::PassTheBeat
        ) {
            if should_hold && !brain.holding {
                brain.holding = true;
                if rng.random_bool(skill.accuracy()) {
                    return Some(json!({ "down": true }));
                }
            } else if !should_hold && brain.holding {
                brain.holding = false;
                return Some(json!({ "down": false }));
            }
            return None;
        }

        // Red Light, Green Light: react with skill-based delay to transitions!
        if should_hold != brain.holding {
            if brain.hold_cd <= 0.0 {
                let (lo, hi) = skill.reaction_range();
                // Easy bots can occasionally exceed the 0.45s red-light grace window!
                let scale = if should_hold { 0.8 } else { 0.62 };
                brain.hold_cd = rng.random_range(lo..=hi) * scale;
            } else {
                brain.hold_cd -= dt;
                if brain.hold_cd <= 0.0 {
                    brain.holding = should_hold;
                    return Some(json!({ "down": should_hold }));
                }
            }
        } else {
            brain.hold_cd = 0.0;
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Shake / Vote / Text / Draw AI
// ---------------------------------------------------------------------------

fn step_shake_bot(brain: &mut BotBrain, dt: f32, skill: BotSkill) -> Option<Value> {
    brain.mash_accum += dt * skill.mash_hz();
    if brain.mash_accum >= 1.0 {
        brain.mash_accum -= 1.0;
        let energy = match skill {
            BotSkill::Easy => 0.45,
            BotSkill::Medium => 0.72,
            BotSkill::Hard => 0.96,
            BotSkill::Pro => 1.18,
        };
        return Some(json!({ "shake": energy }));
    }
    None
}

fn step_vote_bot(
    brain: &mut BotBrain,
    dt: f32,
    skill: BotSkill,
    bot_id: &str,
    msg: Option<&ServerMsg>,
) -> Option<Value> {
    let msg = msg?;
    if msg.options.is_empty() {
        return None;
    }
    let sig = format!("{}:{}", msg.text, msg.options.len());
    if brain.last_vote_sig != sig {
        brain.last_vote_sig = sig;
        let mut rng = rand::rng();
        brain.vote_delay = rng.random_range(0.55..=1.65);
    }
    if brain.vote_delay < 0.0 {
        return None;
    }
    brain.vote_delay -= dt;
    if brain.vote_delay > 0.0 {
        return None;
    }
    brain.vote_delay = -1.0;

    let valid: Vec<&str> = msg
        .options
        .iter()
        .map(|c| c.id.as_str())
        .filter(|&id| id != bot_id)
        .collect();
    if valid.is_empty() {
        return None;
    }
    let mut rng = rand::rng();
    // In FakeNews, TRUTH has id "__truth__" — higher skill bots spot it more often!
    if valid.contains(&"__truth__") && rng.random_bool(skill.accuracy() * 0.75) {
        return Some(json!({ "choice": "__truth__" }));
    }
    let pick = valid[rng.random_range(0..valid.len())];
    Some(json!({ "choice": pick }))
}

fn step_text_bot(
    brain: &mut BotBrain,
    dt: f32,
    kind: MicrogameKind,
    headline: &str,
    subtext: &str,
) -> Option<Value> {
    if brain.submitted_text {
        return None;
    }
    brain.vote_delay -= dt;
    if brain.vote_delay > 0.0 {
        return None;
    }
    brain.submitted_text = true;
    let mut rng = rand::rng();
    let text = if kind == MicrogameKind::AcronymBattle {
        // Extract 3-letter acronym from headline/subtext if present, or make a fun 3-word phrase.
        let letters: Vec<char> = format!("{headline} {subtext}")
            .split_whitespace()
            .find(|w| w.len() == 3 && w.chars().all(|c| c.is_ascii_uppercase()))
            .map(|w| w.chars().collect())
            .unwrap_or_else(|| vec!['B', 'O', 'T']);
        letters
            .iter()
            .map(|&ch| {
                ACRONYM_WORDS
                    .iter()
                    .find(|w| w.starts_with(ch))
                    .copied()
                    .unwrap_or(ACRONYM_WORDS[rng.random_range(0..ACRONYM_WORDS.len())])
            })
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        FAKE_LIES[rng.random_range(0..FAKE_LIES.len())].to_string()
    };
    Some(json!({ "text": text }))
}

fn step_draw_bot(brain: &mut BotBrain, dt: f32, rgb: (f32, f32, f32)) -> Option<Value> {
    if brain.submitted_draw {
        return None;
    }
    brain.vote_delay -= dt;
    if brain.vote_delay > 0.0 {
        return None;
    }
    brain.submitted_draw = true;
    let data_url = make_tiny_bot_png_data_url(rgb);
    Some(json!({ "drawing": data_url }))
}

fn step_sensor_bot(
    brain: &mut BotBrain,
    dt: f32,
    mode: &str,
    skill: BotSkill,
    msg: Option<&ServerMsg>,
    arena: Option<&TvArena>,
) -> Option<Value> {
    brain.send_cd -= dt;
    if brain.send_cd > 0.0 {
        return None;
    }
    brain.send_cd = 0.10;
    let target = msg.and_then(|m| m.target.as_deref()).unwrap_or("");
    let mut rng = rand::rng();
    let acc = skill.accuracy();

    match mode {
        "camera_color" => {
            if rng.random_bool(acc * 0.65) {
                let (h, s, v) = match target {
                    "RED" => (4.0, 0.78, 0.68),
                    "GREEN" => (122.0, 0.72, 0.64),
                    "BLUE" => (220.0, 0.76, 0.66),
                    "YELLOW" => (54.0, 0.80, 0.82),
                    "WHITE" => (0.0, 0.06, 0.92),
                    _ => (120.0, 0.70, 0.65),
                };
                Some(json!({ "h": h, "s": s, "v": v }))
            } else {
                Some(json!({ "h": rng.random_range(0.0..360.0), "s": 0.45, "v": 0.45 }))
            }
        }
        "camera_luma" => {
            let luma = if rng.random_bool(acc * 0.75) {
                if target == "BRIGHT" { 0.86 } else { 0.10 }
            } else {
                0.48
            };
            Some(json!({ "luma": luma }))
        }
        "mic_meter" => {
            let tgt: f32 = target.parse().unwrap_or(0.50);
            let jitter = (1.0 - acc as f32) * 0.28;
            let db = (tgt + rng.random_range(-jitter..=jitter)).clamp(0.0, 1.0);
            Some(json!({ "db": db }))
        }
        "stillness" => {
            let motion = if target == "FREEZE" {
                let slip_chance = (1.0 - acc) * 0.08;
                if rng.random_bool(slip_chance) {
                    0.38
                } else {
                    rng.random_range(0.01..=0.09)
                }
            } else {
                rng.random_range(0.15..=0.45)
            };
            Some(json!({ "motion": motion }))
        }
        "mic_stealth" => {
            if target == "AWAKE" {
                let slip = rng.random_bool((1.0 - acc) * 0.06);
                Some(json!({ "db": if slip { 0.45 } else { 0.04 } }))
            } else {
                let do_loot = rng.random_bool(0.45 + acc * 0.35);
                Some(json!({ "db": 0.06, "loot": do_loot }))
            }
        }
        "mic_pitch" => {
            // Find nearest upcoming golden NOTE in arena and hum its matching pitch lane!
            let note_y = arena
                .and_then(|a| {
                    a.entities
                        .iter()
                        .filter(|e| e.label.as_deref() == Some("NOTE") && e.x >= 0.18)
                        .min_by(|a, b| a.x.total_cmp(&b.x))
                        .map(|e| e.y)
                })
                .unwrap_or(0.50);
            let ideal_pitch = ((0.84 - note_y) / 0.68).clamp(0.0, 1.0);
            let err = (1.0 - acc as f32) * 0.22;
            let pitch = (ideal_pitch + rng.random_range(-err..=err)).clamp(0.0, 1.0);
            Some(json!({ "pitch": pitch }))
        }
        "compass" => {
            let tgt: f32 = target.parse().unwrap_or(0.0);
            let err = (1.0 - acc as f32) * 35.0;
            let heading = (tgt + rng.random_range(-err..=err)).rem_euclid(360.0);
            let lock = rng.random_bool(0.30 + acc * 0.35);
            Some(json!({ "heading": heading, "lock": lock }))
        }
        "motion_slash" => {
            if target == "STRIKE" {
                if rng.random_bool(0.35 + acc * 0.45) {
                    let g = rng.random_range(0.85..=1.85);
                    Some(json!({ "slash": true, "g": g }))
                } else {
                    None
                }
            } else if rng.random_bool((1.0 - acc) * 0.04) {
                Some(json!({ "slash": true, "g": 0.9 }))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Builds a tiny valid 8x8 colored geometric doodle PNG (pure Rust, zero extra crates)
/// encoded as a `data:image/png;base64,...` string so bots appear in the Draw & Vote gallery!
fn make_tiny_bot_png_data_url(rgb: (f32, f32, f32)) -> String {
    let w: u32 = 8;
    let h: u32 = 8;
    let r = (rgb.0 * 255.0).clamp(0.0, 255.0) as u8;
    let g = (rgb.1 * 255.0).clamp(0.0, 255.0) as u8;
    let b = (rgb.2 * 255.0).clamp(0.0, 255.0) as u8;

    // Raw scanlines: filter byte (0) + 8 * RGB pixels per row.
    let mut raw = Vec::with_capacity((h * (1 + w * 3)) as usize);
    for y in 0..h {
        raw.push(0);
        for x in 0..w {
            let is_face = (x == 2 || x == 5) && y == 2
                || (y == 5 && (2..=5).contains(&x))
                || (y == 4 && (x == 1 || x == 6));
            if is_face {
                raw.extend_from_slice(&[255, 255, 255]);
            } else {
                raw.extend_from_slice(&[r, g, b]);
            }
        }
    }

    // Wrap raw bytes in an uncompressed zlib stream (CMF=0x78, FLG=0x01, BFINAL=1 stored block).
    let mut zlib = Vec::with_capacity(raw.len() + 11);
    zlib.push(0x78);
    zlib.push(0x01);
    zlib.push(0x01); // final stored block
    let len = raw.len() as u16;
    zlib.extend_from_slice(&len.to_le_bytes());
    zlib.extend_from_slice(&(!len).to_le_bytes());
    zlib.extend_from_slice(&raw);
    let adler = adler32(&raw);
    zlib.extend_from_slice(&adler.to_be_bytes());

    let mut png = Vec::new();
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8-bit RGB
    push_png_chunk(&mut png, *b"IHDR", &ihdr);
    push_png_chunk(&mut png, *b"IDAT", &zlib);
    push_png_chunk(&mut png, *b"IEND", &[]);

    format!("data:image/png;base64,{}", base64_encode(&png))
}

fn push_png_chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&kind);
    out.extend_from_slice(data);
    let mut crc_buf = Vec::with_capacity(4 + data.len());
    crc_buf.extend_from_slice(&kind);
    crc_buf.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_buf).to_be_bytes());
}

fn adler32(data: &[u8]) -> u32 {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Players;

    #[test]
    fn bots_play_quiz_and_arena_games_and_score_points() {
        let mut players = Players::default();
        players.sync_bots(3, BotSkill::Pro);
        let snaps = players.snapshots();

        // Test Pro bots on ColorLiar
        let mut game = MicrogameKind::ColorLiar.build(None);
        let mut outbox = Outbox::default();
        let mut ctrl = BotController::default();
        game.on_enter(&snaps, &mut outbox);
        ctrl.reset_for_round(&players.list);
        for _ in 0..160 {
            ctrl.tick(
                0.05,
                MicrogameKind::ColorLiar,
                BotSkill::Pro,
                ChaosModifier::None,
                &players.list,
                &snaps,
                game.as_mut(),
                &mut outbox,
            );
            if game.update(0.05, &mut outbox) {
                break;
            }
        }
        let total: i32 = game.scores().iter().map(|(_, s)| *s).sum();
        assert!(total > 0, "Pro bots should score points in ColorLiar");

        // Test bots on SwordDuel
        let mut sword = MicrogameKind::SwordDuel.build(None);
        let mut out2 = Outbox::default();
        sword.on_enter(&snaps, &mut out2);
        ctrl.reset_for_round(&players.list);
        for _ in 0..200 {
            ctrl.tick(
                0.05,
                MicrogameKind::SwordDuel,
                BotSkill::Hard,
                ChaosModifier::None,
                &players.list,
                &snaps,
                sword.as_mut(),
                &mut out2,
            );
            sword.update(0.05, &mut out2);
        }
        assert_eq!(sword.scores().len(), 3);
    }

    #[test]
    fn tiny_bot_png_has_valid_png_signature() {
        let url = make_tiny_bot_png_data_url((0.9, 0.2, 0.3));
        assert!(url.starts_with("data:image/png;base64,iVBORw0KGgo"));
    }
}
