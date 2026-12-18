//! GPU-authored, mechanic-aware arena surfaces for the TV presentation.
//!
//! The CPU game simulation remains authoritative. This module turns its active
//! arena snapshots into shader parameters; effects only communicate and decorate
//! the current mechanic.

use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::AsBindGroup;
use bevy::render::render_resource::TextureFormat;
use bevy::shader::ShaderRef;
use bevy::ui::widget::ViewportNode;
use bevy::ui_render::prelude::{MaterialNode, UiMaterial, UiMaterialPlugin};

use crate::games::{ArenaVisualCue, TvView};

const ARENA_SHADER: &str = "shaders/arena_surface.wesl";

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct ArenaSurfaceMaterial {
    /// x: elapsed seconds, y: effect id, z: intensity, w: event pulse.
    #[uniform(0)]
    pub params: Vec4,
    /// Scene base color in linear space.
    #[uniform(1)]
    pub base_color: Vec4,
    /// Accent color in linear space.
    #[uniform(2)]
    pub accent_color: Vec4,
    /// x/y: current gameplay signal position, z: signal amount, w: reserved.
    #[uniform(3)]
    pub effect_data: Vec4,
}

impl UiMaterial for ArenaSurfaceMaterial {
    fn fragment_shader() -> ShaderRef {
        ARENA_SHADER.into()
    }
}

#[derive(Resource, Default)]
pub struct ArenaSurface {
    pub material: Handle<ArenaSurfaceMaterial>,
}

#[derive(Component)]
pub struct BumperArenaCamera;

#[derive(Component)]
struct BumperToken(usize);

#[derive(Component)]
struct BumperFacingDot(usize);

#[derive(Resource, Default)]
pub struct BumperArenaViewport {
    pub camera: Option<Entity>,
    pub ring: Option<Entity>,
    tokens: Vec<Entity>,
    facing_dots: Vec<Entity>,
    token_materials: Vec<Handle<StandardMaterial>>,
    token_colors: Vec<Option<(f32, f32, f32)>>,
}

pub struct ArenaGraphicsPlugin;

impl Plugin for ArenaGraphicsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(UiMaterialPlugin::<ArenaSurfaceMaterial>::default())
            .init_resource::<ArenaSurface>()
            .init_resource::<BumperArenaViewport>()
            .add_systems(Startup, (create_arena_surface, create_bumper_arena_3d))
            .add_systems(Update, (toggle_bumper_camera, sync_bumper_tokens));
    }
}

fn create_bumper_arena_3d(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut viewport: ResMut<BumperArenaViewport>,
) {
    let target = images.add(Image::new_target_texture(
        1024,
        1024,
        TextureFormat::Bgra8UnormSrgb,
        None,
    ));
    let camera = commands
        .spawn((
            Camera3d::default(),
            Camera {
                order: -1,
                is_active: false,
                ..default()
            },
            Projection::Orthographic(OrthographicProjection {
                scale: 5.4,
                ..OrthographicProjection::default_3d()
            }),
            RenderTarget::Image(target.into()),
            Transform::from_xyz(0.0, 7.5, 0.0).looking_at(Vec3::ZERO, Vec3::NEG_Z),
            BumperArenaCamera,
        ))
        .id();
    viewport.camera = Some(camera);

    let base = materials.add(StandardMaterial {
        base_color: Color::srgb(0.055, 0.075, 0.13),
        metallic: 0.12,
        perceptual_roughness: 0.68,
        ..default()
    });
    let deck = materials.add(StandardMaterial {
        base_color: Color::srgb(0.14, 0.19, 0.30),
        metallic: 0.08,
        perceptual_roughness: 0.5,
        ..default()
    });
    let ring = materials.add(StandardMaterial {
        base_color: Color::srgb(0.98, 0.54, 0.12),
        emissive: LinearRgba::new(0.22, 0.075, 0.012, 1.0),
        metallic: 0.22,
        perceptual_roughness: 0.32,
        ..default()
    });
    let cushion = materials.add(StandardMaterial {
        base_color: Color::srgb(0.13, 0.72, 0.82),
        perceptual_roughness: 0.38,
        ..default()
    });

    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(2.52, 0.32))),
        MeshMaterial3d(base),
        Transform::from_xyz(0.0, -0.18, 0.0),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(2.44, 0.10))),
        MeshMaterial3d(deck),
        Transform::from_xyz(0.0, 0.035, 0.0),
    ));
    let ring_entity = commands
        .spawn((
            Mesh3d(meshes.add(Torus::new(0.08, 2.48))),
            MeshMaterial3d(ring),
            Transform::from_xyz(0.0, 0.105, 0.0),
        ))
        .id();
    viewport.ring = Some(ring_entity);

    let bumper_mesh = meshes.add(Cylinder::new(0.30, 0.42));
    for (x, z) in [(-1.35, -1.35), (1.35, -1.35), (-1.35, 1.35), (1.35, 1.35)] {
        commands.spawn((
            Mesh3d(bumper_mesh.clone()),
            MeshMaterial3d(cushion.clone()),
            Transform::from_xyz(x, 0.26, z),
        ));
    }

    let token_mesh = meshes.add(Sphere::new(0.23).mesh().ico(3).unwrap());
    let facing_mesh = meshes.add(Sphere::new(0.065));
    for slot in 0..12 {
        let token_material = materials.add(StandardMaterial {
            base_color: Color::srgb(0.45, 0.72, 0.95),
            metallic: 0.06,
            perceptual_roughness: 0.3,
            ..default()
        });
        viewport.token_materials.push(token_material.clone());
        viewport.token_colors.push(None);
        viewport.tokens.push(
            commands
                .spawn((
                    Mesh3d(token_mesh.clone()),
                    MeshMaterial3d(token_material),
                    Transform::from_xyz(0.0, 0.35, 0.0),
                    Visibility::Hidden,
                    BumperToken(slot),
                ))
                .id(),
        );
        viewport.facing_dots.push(
            commands
                .spawn((
                    Mesh3d(facing_mesh.clone()),
                    MeshMaterial3d(materials.add(StandardMaterial {
                        base_color: Color::WHITE,
                        emissive: LinearRgba::new(0.35, 0.35, 0.35, 1.0),
                        ..default()
                    })),
                    Transform::from_xyz(0.0, 0.55, 0.0),
                    Visibility::Hidden,
                    BumperFacingDot(slot),
                ))
                .id(),
        );
    }

    commands.spawn((
        DirectionalLight {
            illuminance: 18_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-3.5, 6.0, -2.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.58, 0.70, 1.0),
        brightness: 180.0,
        ..default()
    });
}

fn toggle_bumper_camera(
    active: Res<crate::state::ActiveGame>,
    viewport: Res<BumperArenaViewport>,
    mut cameras: Query<&mut Camera, With<BumperArenaCamera>>,
    mut ring_transforms: Query<&mut Transform>,
) {
    let game = active.game.as_ref();
    let ring_radius = game.and_then(|game| match game.arena_visual_cue() {
        ArenaVisualCue::ShrinkingRing { radius } => Some(radius),
        _ => None,
    });
    let is_bumper_round = ring_radius.is_some();
    let Some(camera) = viewport.camera else {
        return;
    };
    if let Ok(mut camera) = cameras.get_mut(camera) {
        camera.is_active = is_bumper_round;
    }
    if is_bumper_round
        && let (Some(ring), Some(radius)) = (viewport.ring, ring_radius)
        && let Ok(mut transform) = ring_transforms.get_mut(ring)
    {
        let scale = radius / 0.46;
        transform.scale = Vec3::new(scale, 1.0, scale);
    }
}

fn sync_bumper_tokens(
    active: Res<crate::state::ActiveGame>,
    players: Res<crate::state::Players>,
    mut viewport: ResMut<BumperArenaViewport>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut tokens: Query<(&BumperToken, &mut Transform, &mut Visibility), Without<BumperFacingDot>>,
    mut facing_dots: Query<
        (&BumperFacingDot, &mut Transform, &mut Visibility),
        Without<BumperToken>,
    >,
) {
    let Some(game) = active
        .game
        .as_ref()
        .filter(|game| matches!(game.arena_visual_cue(), ArenaVisualCue::ShrinkingRing { .. }))
    else {
        for (_, _, mut visibility) in &mut tokens {
            *visibility = Visibility::Hidden;
        }
        for (_, _, mut visibility) in &mut facing_dots {
            *visibility = Visibility::Hidden;
        }
        return;
    };

    let view = game.tv_view(&players.snapshots());
    let Some(arena) = view.arena.as_ref() else {
        return;
    };
    let player_entities: Vec<_> = arena
        .entities
        .iter()
        .filter(|entity| entity.label.is_some())
        .collect();

    for (marker, mut transform, mut visibility) in &mut tokens {
        let slot = marker.0;
        if let Some(entity) = player_entities.get(slot) {
            transform.translation.x = (entity.x - 0.5) * 5.4;
            let dash_lift = entity.border_rgb.is_some_and(|(_, _, blue)| blue < 0.5);
            transform.translation.y = 0.315 + if dash_lift { 0.08 } else { 0.0 };
            transform.translation.z = (0.5 - entity.y) * 5.4;
            *visibility = Visibility::Visible;

            if let Some(handle) = viewport.token_materials.get(slot)
                && let Some(mut material) = materials.get_mut(handle)
            {
                let color = Color::srgb(entity.rgb.0, entity.rgb.1, entity.rgb.2);
                if viewport.token_colors.get(slot).copied().flatten() != Some(entity.rgb) {
                    material.base_color = color;
                    if let Some(cached) = viewport.token_colors.get_mut(slot) {
                        *cached = Some(entity.rgb);
                    }
                }
            }
        } else {
            *visibility = Visibility::Hidden;
        }
    }

    for (marker, mut transform, mut visibility) in &mut facing_dots {
        let Some(player) = player_entities.get(marker.0) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let facing = arena
            .entities
            .iter()
            .filter(|entity| entity.label.is_none())
            .min_by(|a, b| {
                let da = (a.x - player.x).powi(2) + (a.y - player.y).powi(2);
                let db = (b.x - player.x).powi(2) + (b.y - player.y).powi(2);
                da.total_cmp(&db)
            });
        if let Some(facing) = facing {
            transform.translation.x = (facing.x - 0.5) * 5.4;
            transform.translation.y = 0.59;
            transform.translation.z = (0.5 - facing.y) * 5.4;
            *visibility = Visibility::Visible;
        } else {
            *visibility = Visibility::Hidden;
        }
    }
}

#[allow(dead_code)]
pub fn spawn_bumper_viewport(parent: &mut ChildSpawnerCommands, camera: Entity) {
    parent.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(0.0),
            top: Val::Percent(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        ViewportNode::new(camera),
    ));
}

fn create_arena_surface(
    mut surface: ResMut<ArenaSurface>,
    mut materials: ResMut<Assets<ArenaSurfaceMaterial>>,
) {
    surface.material = materials.add(ArenaSurfaceMaterial {
        params: Vec4::new(0.0, 0.0, 0.18, 0.0),
        base_color: Color::srgb(0.025, 0.035, 0.075).to_linear().to_vec4(),
        accent_color: Color::srgb(0.10, 0.55, 0.85).to_linear().to_vec4(),
        effect_data: Vec4::new(0.5, 0.5, 0.0, 0.0),
    });
}

pub fn update_surface_material(
    cue: ArenaVisualCue,
    view: &TvView,
    elapsed_secs: f32,
    surface: &ArenaSurface,
    materials: &mut Assets<ArenaSurfaceMaterial>,
) {
    let Some(arena) = view.arena.as_ref() else {
        return;
    };

    let (r, g, b) = arena.bg_rgb;
    let (effect, accent, intensity, signal, event) = match cue {
        ArenaVisualCue::None => (
            0.0,
            Color::srgb(0.13, 0.54, 0.92),
            0.2,
            Vec4::new(0.5, 0.5, 0.0, 0.0),
            0.0,
        ),
        ArenaVisualCue::ShrinkingRing { radius } => (
            5.0,
            Color::srgb(1.0, 0.43, 0.10),
            0.92,
            Vec4::new(0.5, 0.5, radius.clamp(0.0, 0.5), 0.0),
            1.0 - (radius / 0.46).clamp(0.0, 1.0),
        ),
        ArenaVisualCue::Heat {
            source,
            warning_strength,
        } => (
            1.0,
            Color::srgb(1.0, 0.27, 0.045),
            0.86,
            Vec4::new(source.0, source.1, 0.0, 0.0),
            warning_strength.clamp(0.0, 1.0),
        ),
        ArenaVisualCue::Ink { coverage } => (
            2.0,
            Color::srgb(0.08, 0.92, 0.95),
            0.72,
            Vec4::new(0.5, 0.5, 0.0, 0.0),
            coverage.clamp(0.0, 1.0),
        ),
        ArenaVisualCue::SecurityScan { source, activity } => (
            3.0,
            Color::srgb(0.97, 0.18, 0.22),
            0.62,
            Vec4::new(source.0, source.1, activity.clamp(0.0, 1.0), 0.0),
            0.0,
        ),
        ArenaVisualCue::BossEnergy {
            center,
            health_ratio,
        } => {
            let health_ratio = health_ratio.clamp(0.0, 1.0);
            (
                4.0,
                Color::srgb(0.18, 0.82, 1.0),
                0.8,
                Vec4::new(center.0, center.1, health_ratio, 0.0),
                1.0 - health_ratio,
            )
        }
    };
    if let Some(mut material) = materials.get_mut(&surface.material) {
        material.params = Vec4::new(elapsed_secs, effect, intensity, event);
        material.base_color = Color::srgb(r, g, b).to_linear().to_vec4();
        material.accent_color = accent.to_linear().to_vec4();
        material.effect_data = signal;
    }
}

/// Adds the GPU surface as the first child of the playfield, beneath arena geometry.
pub fn spawn_surface(parent: &mut ChildSpawnerCommands, material: &Handle<ArenaSurfaceMaterial>) {
    parent.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(0.0),
            top: Val::Percent(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        MaterialNode(material.clone()),
    ));
}
