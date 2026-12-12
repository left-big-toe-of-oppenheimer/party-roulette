//! Screen shake and lightweight confetti/spark particle effects rendered as UI overlays.

use bevy::prelude::*;
use rand::RngExt;

use crate::state::{PALETTE, palette_color};

/// Marker on the active full-screen UI root so screen shake offsets the TV canvas.
#[derive(Component)]
pub struct ShakeRoot;

#[derive(Resource, Default)]
pub struct ScreenShake {
    pub trauma: f32,
}

impl ScreenShake {
    pub fn kick(&mut self, amount: f32) {
        self.trauma = (self.trauma + amount).clamp(0.0, 1.0);
    }
}

/// Queue for spawning celebratory particle bursts from any system.
#[derive(Resource, Default)]
pub struct ParticleQueue {
    pub confetti_bursts: usize,
}

impl ParticleQueue {
    pub fn burst(&mut self) {
        self.confetti_bursts += 1;
    }
}

#[derive(Component)]
pub struct ConfettiParticle {
    pub x_pct: f32,
    pub y_pct: f32,
    pub vx_pct: f32,
    pub vy_pct: f32,
    pub life: f32,
    pub max_life: f32,
    pub rgb: (f32, f32, f32),
}

pub fn spawn_queued_particles(mut commands: Commands, mut queue: ResMut<ParticleQueue>) {
    if queue.confetti_bursts == 0 {
        return;
    }
    let bursts = queue.confetti_bursts.min(3);
    queue.confetti_bursts = 0;

    let mut rng = rand::rng();
    for _ in 0..bursts {
        let origin_x = rng.random_range(25.0..75.0);
        let origin_y = rng.random_range(20.0..45.0);
        for _ in 0..26 {
            let (rgb, _) = PALETTE[rng.random_range(0..PALETTE.len())];
            let angle = rng.random_range(0.0..std::f32::consts::TAU);
            let speed = rng.random_range(18.0..58.0);
            let size = rng.random_range(10.0..20.0);
            let max_life = rng.random_range(0.9..1.8);

            commands.spawn((
                ConfettiParticle {
                    x_pct: origin_x,
                    y_pct: origin_y,
                    vx_pct: angle.cos() * speed,
                    vy_pct: angle.sin() * speed - 22.0,
                    life: max_life,
                    max_life,
                    rgb,
                },
                GlobalZIndex(100),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(origin_x),
                    top: Val::Percent(origin_y),
                    width: Val::Px(size),
                    height: Val::Px(size * 0.65),
                    border_radius: BorderRadius::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(rgb.0, rgb.1, rgb.2)),
            ));
        }
    }
}

pub fn update_particles(
    mut commands: Commands,
    time: Res<Time>,
    mut q: Query<(Entity, &mut ConfettiParticle, &mut Node, &mut BackgroundColor)>,
) {
    let dt = time.delta_secs();
    for (entity, mut p, mut node, mut bg) in &mut q {
        p.life -= dt;
        if p.life <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        p.vy_pct += 65.0 * dt; // gravity
        p.x_pct += p.vx_pct * dt;
        p.y_pct += p.vy_pct * dt;
        node.left = Val::Percent(p.x_pct);
        node.top = Val::Percent(p.y_pct);
        let alpha = (p.life / p.max_life).clamp(0.0, 1.0);
        bg.0 = Color::srgba(p.rgb.0, p.rgb.1, p.rgb.2, alpha);
    }
}

pub fn update_screen_shake(
    time: Res<Time>,
    mut shake: ResMut<ScreenShake>,
    mut roots: Query<&mut UiTransform, With<ShakeRoot>>,
) {
    let dt = time.delta_secs();
    if shake.trauma <= 0.001 {
        shake.trauma = 0.0;
        for mut tf in &mut roots {
            tf.translation = Val2::ZERO;
        }
        return;
    }

    let mut rng = rand::rng();
    let mag = shake.trauma * shake.trauma * 20.0;
    let dx = rng.random_range(-mag..=mag);
    let dy = rng.random_range(-mag..=mag);

    for mut tf in &mut roots {
        tf.translation = Val2::px(dx, dy);
    }

    shake.trauma = (shake.trauma - dt * 2.4).max(0.0);
}

// ---------------------------------------------------------------------------
// Floating phone reaction emotes
// ---------------------------------------------------------------------------

#[derive(Resource, Default)]
pub struct EmoteQueue {
    pub pending: Vec<(String, String, usize)>, // (player_name, emote, color_idx)
}

impl EmoteQueue {
    pub fn push(&mut self, name: String, emote: String, color_idx: usize) {
        if self.pending.len() < 12 {
            self.pending.push((name, emote, color_idx));
        }
    }
}

#[derive(Component)]
pub struct FloatingEmote {
    pub y_pct: f32,
    pub life: f32,
    pub max_life: f32,
    pub color: Color,
}

pub fn emote_badge(raw: &str) -> (&'static str, Color) {
    match raw {
        "🔥" | "fire" => ("FIRE!", Color::srgb(0.95, 0.36, 0.12)),
        "😂" | "haha" => ("HAHA!", Color::srgb(0.95, 0.77, 0.06)),
        "👏" | "gg" => ("GG!", Color::srgb(0.18, 0.80, 0.44)),
        "😱" | "whoa" => ("WHOA!", Color::srgb(0.61, 0.35, 0.71)),
        "💀" | "rip" => ("RIP!", Color::srgb(0.80, 0.20, 0.26)),
        _ => ("NICE!", Color::srgb(0.20, 0.60, 0.86)),
    }
}

pub fn spawn_queued_emotes(mut commands: Commands, mut queue: ResMut<EmoteQueue>) {
    if queue.pending.is_empty() {
        return;
    }
    let mut rng = rand::rng();
    for (name, emote, color_idx) in queue.pending.drain(..) {
        let x_pct = rng.random_range(10.0..72.0);
        let y_pct = 86.0;
        let player_col = palette_color(color_idx);
        let (tag, accent_col) = emote_badge(&emote);
        let max_life = 2.2;

        commands
            .spawn((
                FloatingEmote {
                    y_pct,
                    life: max_life,
                    max_life,
                    color: accent_col,
                },
                GlobalZIndex(110),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(x_pct),
                    top: Val::Percent(y_pct),
                    padding: UiRect::axes(Val::Px(16.0), Val::Px(8.0)),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(10.0),
                    border: UiRect::all(Val::Px(3.0)),
                    border_radius: BorderRadius::all(Val::Px(22.0)),
                    ..default()
                },
                BorderColor::all(player_col),
                BackgroundColor(accent_col),
            ))
            .with_children(|pill| {
                pill.spawn((
                    Node {
                        width: Val::Vh(2.2),
                        height: Val::Vh(2.2),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(player_col),
                ));
                pill.spawn((
                    Text::new(format!("{name}: {tag}")),
                    TextFont::from_font_size(FontSize::Vh(3.0)),
                    TextColor(Color::WHITE),
                ));
            });
    }
}

pub fn update_emotes(
    mut commands: Commands,
    time: Res<Time>,
    mut q: Query<(Entity, &mut FloatingEmote, &mut Node, &mut BackgroundColor)>,
) {
    let dt = time.delta_secs();
    for (entity, mut e, mut node, mut bg) in &mut q {
        e.life -= dt;
        if e.life <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        e.y_pct -= 22.0 * dt;
        node.top = Val::Percent(e.y_pct);
        let alpha = (e.life / e.max_life).clamp(0.0, 1.0);
        bg.0 = e.color.with_alpha(alpha);
    }
}
