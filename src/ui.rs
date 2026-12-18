//! TV UI for every top-level GameState.
//! Flat colors, big couch-readable text, QR code rendered as Bevy UI rects.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::SystemParam;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use qrcode::{Color as QrColor, QrCode};

use crate::bots::PreviewSim;
use crate::config::{AppSettings, BotSkill, GamePack, HallOfFame, MatchMode};
use crate::fx::{ParticleQueue, ScreenShake, ShakeRoot};
use crate::net::JoinUrl;
use crate::sfx::{SfxKind, SfxQueue};
use crate::state::{
    ActiveGame, GameState, LobbyMenuState, LobbyMenuTab, PauseState, Players, RoundManager,
    compute_awards, palette_color,
};

const BG_DARK: Color = Color::srgb(0.07, 0.07, 0.12);
const PANEL_BG: Color = Color::srgb(0.12, 0.13, 0.20);
const TEXT_PRIMARY: Color = Color::srgb(0.96, 0.96, 0.98);
const TEXT_MUTED: Color = Color::srgb(0.68, 0.70, 0.78);
const ACCENT_GOLD: Color = Color::srgb(0.95, 0.77, 0.06);

#[derive(Component)]
pub struct LobbyPlayerList;

#[derive(Component)]
pub struct LobbyHeaderCount;

#[derive(Component)]
pub struct LobbyStartHint;

#[derive(Component)]
pub struct LobbyConfigText;

#[derive(Component)]
pub struct LobbyMenuOverlay;

#[derive(Component)]
pub struct LobbyMenuBody;

#[derive(Component)]
pub struct LobbyPreviewViewport;

#[derive(Component)]
pub struct PauseOverlay;

#[derive(Component)]
pub struct IntroCountdownText;

#[derive(Component)]
pub struct PlayingBanner;

#[derive(Component)]
pub struct PlayingHeadlineText;

#[derive(Component)]
pub struct PlayingSubtextText;

#[derive(Component)]
pub struct PlayingTimerText;

#[derive(Component)]
pub struct PlayingSpotlightBox;

#[derive(Component)]
pub struct PlayingSpotlightText;

#[derive(Component)]
pub struct PlayingEntriesRoot;

#[derive(Component)]
pub struct PlayingGalleryRoot;

#[derive(Component)]
pub struct PlayingArenaRoot;

#[derive(Component)]
pub struct ResultsCountdownText;

#[derive(Resource, Default)]
pub struct LobbyUiState {
    pub rendered_version: Option<u64>,
    pub rendered_rounds: Option<usize>,
    pub rendered_muted: Option<bool>,
    pub rendered_pack: Option<GamePack>,
    pub rendered_chaos: Option<bool>,
    pub rendered_bots: Option<(usize, BotSkill)>,
    pub rendered_mode: Option<MatchMode>,
    pub rendered_menu_ver: Option<u64>,
}

/// Caches decoded PNG drawings as Bevy Image handles for the active Draw & Vote round.
#[derive(Resource, Default)]
pub struct DrawingImageCache {
    pub handles: HashMap<String, Handle<Image>>,
    pub last_banner_rgb: Option<(f32, f32, f32)>,
    pub last_gallery_sig: Vec<(String, String, bool)>,
}

fn font_vh(vh: f32) -> TextFont {
    TextFont::from_font_size(FontSize::Vh(vh))
}

fn full_screen_root(state: GameState) -> impl Bundle {
    (
        DespawnOnExit(state),
        ShakeRoot,
        UiTransform::IDENTITY,
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            padding: UiRect::all(Val::Vh(3.5)),
            row_gap: Val::Vh(2.4),
            ..default()
        },
        BackgroundColor(BG_DARK),
    )
}

// ---------------------------------------------------------------------------
// LOBBY
// ---------------------------------------------------------------------------

pub fn spawn_lobby_ui(
    mut commands: Commands,
    join_url: Res<JoinUrl>,
    hof: Res<HallOfFame>,
    mut lobby_ui: ResMut<LobbyUiState>,
) {
    lobby_ui.rendered_version = None;
    lobby_ui.rendered_rounds = None;
    lobby_ui.rendered_muted = None;
    lobby_ui.rendered_pack = None;
    lobby_ui.rendered_chaos = None;
    let qr_opt = QrCode::new(join_url.0.as_bytes()).ok();
    let top_champs = hof.top_champions(3);

    commands.spawn(full_screen_root(GameState::Lobby)).with_children(|root| {
        root.spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Vh(0.6),
            ..default()
        })
        .with_children(|hdr| {
            hdr.spawn((
                Text::new("PARTY ROULETTE"),
                font_vh(7.0),
                TextColor(ACCENT_GOLD),
                TextLayout::justify(Justify::Center),
            ));
            hdr.spawn((
                LobbyConfigText,
                Text::new("PACK: ALL 27 GAMES  |  CHAOS: ON"),
                font_vh(2.4),
                TextColor(Color::srgb(0.55, 0.85, 0.98)),
                TextLayout::justify(Justify::Center),
            ));
        });

        root.spawn(Node {
            width: Val::Percent(92.0),
            flex_grow: 1.0,
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceEvenly,
            align_items: AlignItems::Center,
            column_gap: Val::Vw(4.0),
            ..default()
        })
        .with_children(|mid| {
            // Left card: QR code + Join URL
            mid.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    padding: UiRect::all(Val::Vh(3.0)),
                    row_gap: Val::Vh(2.2),
                    border_radius: BorderRadius::all(Val::Px(20.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
            ))
            .with_children(|left| {
                left.spawn((
                    Text::new("SCAN TO JOIN"),
                    font_vh(3.2),
                    TextColor(TEXT_MUTED),
                ));

                if let Some(qr) = qr_opt {
                    spawn_qr_grid(left, &qr);
                } else {
                    left.spawn((
                        Text::new("(QR unavailable)"),
                        font_vh(2.5),
                        TextColor(TEXT_MUTED),
                    ));
                }

                left.spawn((
                    Text::new(join_url.0.clone()),
                    font_vh(3.8),
                    TextColor(TEXT_PRIMARY),
                    TextLayout::justify(Justify::Center),
                ));

                left.spawn((
                    Text::new("Same WiFi — open in your phone browser"),
                    font_vh(2.1),
                    TextColor(TEXT_MUTED),
                ));
            });

            // Right card: Joined Players
            mid.spawn((
                Node {
                    width: Val::Percent(48.0),
                    height: Val::Percent(88.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                    padding: UiRect::all(Val::Vh(3.0)),
                    row_gap: Val::Vh(2.0),
                    border_radius: BorderRadius::all(Val::Px(20.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
            ))
            .with_children(|right| {
                right.spawn((
                    LobbyHeaderCount,
                    Text::new("PLAYERS (0)"),
                    font_vh(3.6),
                    TextColor(TEXT_PRIMARY),
                ));

                right.spawn((
                    LobbyPlayerList,
                    Node {
                        width: Val::Percent(100.0),
                        flex_grow: 1.0,
                        flex_direction: FlexDirection::Row,
                        flex_wrap: FlexWrap::Wrap,
                        align_content: AlignContent::FlexStart,
                        row_gap: Val::Vh(1.6),
                        column_gap: Val::Vw(1.2),
                        ..default()
                    },
                ));

                if !top_champs.is_empty() {
                    let champ_line: Vec<String> = top_champs
                        .iter()
                        .map(|(name, rec)| format!("{name} ({}W / {}pt)", rec.wins, rec.best_score))
                        .collect();
                    right.spawn((
                        Text::new(format!("HALL OF FAME: {}", champ_line.join("  |  "))),
                        font_vh(2.1),
                        TextColor(ACCENT_GOLD),
                    ));
                }
            });
        });

        root.spawn((
            LobbyStartHint,
            Text::new("Waiting for players to join...   (F11: toggle fullscreen)"),
            font_vh(3.0),
            TextColor(TEXT_MUTED),
            TextLayout::justify(Justify::Center),
        ));

        // Interactive Minigame & Custom Playlist Picker Overlay (toggled via G in Lobby).
        root.spawn((
            LobbyMenuOverlay,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                display: Display::None,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                padding: UiRect::all(Val::Vh(3.5)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.04, 0.08, 0.94)),
            ZIndex(25),
        ))
        .with_children(|overlay| {
            overlay.spawn((
                LobbyMenuBody,
                Node {
                    width: Val::Percent(92.0),
                    max_width: Val::Px(1180.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Vh(1.1),
                    padding: UiRect::all(Val::Vh(2.8)),
                    border_radius: BorderRadius::all(Val::Px(18.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
            ));
        });
    });
}

fn spawn_qr_grid(parent: &mut ChildSpawnerCommands, qr: &QrCode) {
    let w = qr.width();
    let colors = qr.to_colors();
    let cell_px = (260.0 / (w as f32).max(1.0)).floor().max(4.0);
    let side_px = cell_px * (w as f32);

    parent
        .spawn((
            Node {
                padding: UiRect::all(Val::Px(cell_px * 2.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(Color::WHITE),
        ))
        .with_children(|frame| {
            frame
                .spawn(Node {
                    display: Display::Grid,
                    width: Val::Px(side_px),
                    height: Val::Px(side_px),
                    grid_template_columns: RepeatedGridTrack::px(w as u16, cell_px),
                    grid_template_rows: RepeatedGridTrack::px(w as u16, cell_px),
                    ..default()
                })
                .with_children(|grid| {
                    for c in colors {
                        let bg = match c {
                            QrColor::Dark => Color::BLACK,
                            QrColor::Light => Color::WHITE,
                        };
                        grid.spawn((
                            Node {
                                width: Val::Px(cell_px),
                                height: Val::Px(cell_px),
                                ..default()
                            },
                            BackgroundColor(bg),
                        ));
                    }
                });
        });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update_lobby_ui(
    mut commands: Commands,
    players: Res<Players>,
    rounds: Res<RoundManager>,
    settings: Res<AppSettings>,
    sfx: Res<SfxQueue>,
    mut lobby_ui: ResMut<LobbyUiState>,
    list_q: Query<(Entity, Option<&Children>), With<LobbyPlayerList>>,
    mut header_q: Query<
        &mut Text,
        (
            With<LobbyHeaderCount>,
            Without<LobbyStartHint>,
            Without<LobbyConfigText>,
        ),
    >,
    mut cfg_q: Query<
        &mut Text,
        (
            With<LobbyConfigText>,
            Without<LobbyHeaderCount>,
            Without<LobbyStartHint>,
        ),
    >,
    mut hint_q: Query<
        (&mut Text, &mut TextColor),
        (
            With<LobbyStartHint>,
            Without<LobbyHeaderCount>,
            Without<LobbyConfigText>,
        ),
    >,
) {
    let rounds_changed = lobby_ui.rendered_rounds != Some(rounds.total_rounds);
    let mute_changed = lobby_ui.rendered_muted != Some(sfx.muted);
    let pack_changed = lobby_ui.rendered_pack != Some(settings.game_pack);
    let chaos_changed = lobby_ui.rendered_chaos != Some(settings.chaos_enabled);
    let bots_changed = lobby_ui.rendered_bots != Some((settings.bot_count, settings.bot_skill));
    let mode_changed = lobby_ui.rendered_mode != Some(settings.match_mode);
    let players_changed = lobby_ui.rendered_version != Some(players.version);
    if !players_changed
        && !rounds_changed
        && !mute_changed
        && !pack_changed
        && !chaos_changed
        && !bots_changed
        && !mode_changed
    {
        return;
    }
    lobby_ui.rendered_version = Some(players.version);
    lobby_ui.rendered_rounds = Some(rounds.total_rounds);
    lobby_ui.rendered_muted = Some(sfx.muted);
    lobby_ui.rendered_pack = Some(settings.game_pack);
    lobby_ui.rendered_chaos = Some(settings.chaos_enabled);
    lobby_ui.rendered_bots = Some((settings.bot_count, settings.bot_skill));
    lobby_ui.rendered_mode = Some(settings.match_mode);

    let connected = players.connected_count();
    for mut text in &mut header_q {
        text.0 = format!("PLAYERS ({connected}/12)");
    }

    let chaos_label = if settings.chaos_enabled { "ON" } else { "OFF" };
    let mode_detail = match settings.match_mode {
        MatchMode::Traditional => format!("{}  ({} rounds)", settings.game_pack.label(), rounds.total_rounds),
        MatchMode::SingleGame => format!("SINGLE: {}", settings.selected_game.name()),
        MatchMode::CustomPlaylist => format!("PLAYLIST ({} games)", settings.custom_playlist.len()),
    };
    for mut text in &mut cfg_q {
        text.0 = format!(
            "{}  |  BOTS: {} ({})  |  CHAOS: {chaos_label}",
            mode_detail,
            settings.bot_count,
            settings.bot_skill.label(),
        );
    }

    let mute_tag = if sfx.muted { "M: unmute" } else { "M: mute" };
    for (mut text, mut color) in &mut hint_q {
        if connected > 0 {
            text.0 = format!(
                "SPACE: START MATCH   |   TAB: MATCH SETTINGS MENU   |   G: MINIGAMES & LIVE PREVIEW   |   {mute_tag}"
            );
            color.0 = ACCENT_GOLD;
        } else {
            text.0 = format!(
                "Scan QR or press TAB for Settings / Bots   |   G: MINIGAMES & LIVE PREVIEW   |   {mute_tag}"
            );
            color.0 = TEXT_MUTED;
        }
    }

    if !players_changed {
        return;
    }

    let Ok((list_entity, children)) = list_q.single() else {
        return;
    };
    if let Some(children) = children {
        for child in children.iter() {
            commands.entity(child).despawn();
        }
    }

    commands.entity(list_entity).with_children(|list| {
        if players.list.is_empty() {
            list.spawn((
                Text::new("No one here yet.\nScan the QR code with your phone!"),
                font_vh(2.8),
                TextColor(TEXT_MUTED),
            ));
            return;
        }

        for p in &players.list {
            let mut badge_color = palette_color(p.color_idx);
            let label = if p.connected {
                let sbadge = p.sensors.badge_str();
                if sbadge.is_empty() {
                    p.name.clone()
                } else {
                    format!("{} {sbadge}", p.name)
                }
            } else {
                badge_color = Color::srgb(0.28, 0.28, 0.34);
                format!("{} (offline)", p.name)
            };

            list.spawn((
                Node {
                    padding: UiRect::axes(Val::Vw(1.8), Val::Vh(1.4)),
                    border_radius: BorderRadius::all(Val::Px(14.0)),
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(badge_color),
            ))
            .with_children(|pill| {
                pill.spawn((Text::new(label), font_vh(3.2), TextColor(Color::WHITE)));
            });
        }
    });
}

/// Keeps the real Console Menu (Match Settings + Split-Pane Minigame Picker with Live Preview) in sync.
#[allow(clippy::too_many_arguments)]
pub fn sync_lobby_menu_overlay(
    mut commands: Commands,
    menu: Res<LobbyMenuState>,
    settings: Res<AppSettings>,
    rounds: Res<RoundManager>,
    sfx: Res<SfxQueue>,
    mut preview: ResMut<PreviewSim>,
    mut lobby_ui: ResMut<LobbyUiState>,
    mut overlay_q: Query<&mut Node, With<LobbyMenuOverlay>>,
    body_q: Query<(Entity, Option<&Children>), With<LobbyMenuBody>>,
) {
    for mut node in &mut overlay_q {
        node.display = if menu.open {
            Display::Flex
        } else {
            Display::None
        };
    }
    if !menu.open {
        return;
    }
    if lobby_ui.rendered_menu_ver == Some(menu.version) {
        return;
    }
    lobby_ui.rendered_menu_ver = Some(menu.version);

    let Ok((body_entity, children)) = body_q.single() else {
        return;
    };
    if let Some(children) = children {
        for child in children.iter() {
            commands.entity(child).despawn();
        }
    }

    let settings_active = menu.tab == LobbyMenuTab::Settings;

    commands.entity(body_entity).with_children(|body| {
        // Top Console Tab Bar
        body.spawn(Node {
            width: Val::Percent(100.0),
            column_gap: Val::Px(14.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            margin: UiRect::bottom(Val::Vh(0.8)),
            ..default()
        })
        .with_children(|bar| {
            bar.spawn(Node {
                column_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|tabs| {
                for (label, active) in [
                    ("[1] MATCH SETTINGS", settings_active),
                    ("[2] MINIGAMES & PLAYLIST", !settings_active),
                ] {
                    tabs.spawn((
                        Node {
                            padding: UiRect::axes(Val::Px(18.0), Val::Px(10.0)),
                            border_radius: BorderRadius::all(Val::Px(10.0)),
                            ..default()
                        },
                        BackgroundColor(if active {
                            ACCENT_GOLD
                        } else {
                            Color::srgb(0.16, 0.17, 0.26)
                        }),
                    ))
                    .with_children(|t| {
                        t.spawn((
                            Text::new(label),
                            font_vh(2.5),
                            TextColor(if active {
                                Color::srgb(0.06, 0.06, 0.10)
                            } else {
                                TEXT_PRIMARY
                            }),
                        ));
                    });
                }
            });
            bar.spawn((
                Text::new("TAB: switch tab   |   ESC: close"),
                font_vh(2.0),
                TextColor(TEXT_MUTED),
            ));
        });

        if settings_active {
            // --- TAB 1: REAL DEDICATED MATCH SETTINGS MENU ---
            let rows: [(&str, String, &str); 8] = [
                (
                    "MATCH MODE",
                    format!("<  {}  >", settings.match_mode.label()),
                    "Traditional Roulette favors never-played games; or pick Single / Custom Playlist",
                ),
                (
                    "CATEGORY PACK",
                    format!("<  {}  >", settings.game_pack.label()),
                    "Filter the Roulette pool or Minigame Picker by genre",
                ),
                (
                    "ROUNDS PER MATCH",
                    format!("<  {}  >", rounds.total_rounds),
                    "Hold Left/Right to rapidly adjust match length (1..103)",
                ),
                (
                    "AI BOTS",
                    format!("<  {}  >", settings.bot_count),
                    "Add up to 6 organic AI bots that play every minigame",
                ),
                (
                    "BOT SKILL",
                    format!("<  {}  >", settings.bot_skill.label()),
                    "Controls reaction speed, quiz accuracy, and arena precision",
                ),
                (
                    "CHAOS & MINI-VARIANTS",
                    format!("<  {}  >", if settings.chaos_enabled { "ON (10 VARIANTS)" } else { "OFF" }),
                    "Turbo, Slow-Mo, Mirror Controls, Blitz, Winner Takes All, Leader Bounty & more",
                ),
                (
                    "SOUND EFFECTS",
                    format!("<  {}  >", if sfx.muted { "MUTED" } else { "ON" }),
                    "Retro procedural SFX & menu audio feedback",
                ),
                (
                    "OPEN MINIGAME PICKER & LIVE PREVIEW",
                    "PRESS ENTER  -->".to_string(),
                    "Browse all 103 games with live animated gameplay previews & build playlists",
                ),
            ];

            for (i, (label, value, desc)) in rows.iter().enumerate() {
                let selected = i == menu.settings_cursor;
                body.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::axes(Val::Px(18.0), Val::Px(10.0)),
                        border_radius: BorderRadius::all(Val::Px(10.0)),
                        row_gap: Val::Px(3.0),
                        ..default()
                    },
                    BackgroundColor(if selected {
                        Color::srgb(0.22, 0.26, 0.42)
                    } else {
                        Color::srgb(0.10, 0.11, 0.17)
                    }),
                ))
                .with_children(|row| {
                    row.spawn(Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|top| {
                        let prefix = if selected { "> " } else { "  " };
                        top.spawn((
                            Text::new(format!("{prefix}{label}")),
                            font_vh(2.7),
                            TextColor(if selected { ACCENT_GOLD } else { TEXT_PRIMARY }),
                        ));
                        top.spawn((
                            Text::new(value.clone()),
                            font_vh(2.7),
                            TextColor(if selected {
                                Color::WHITE
                            } else {
                                Color::srgb(0.75, 0.82, 0.96)
                            }),
                        ));
                    });
                    if selected {
                        row.spawn((Text::new(*desc), font_vh(1.85), TextColor(TEXT_MUTED)));
                    }
                });
            }

            body.spawn((
                Text::new("Up/Down: select row   |   Left/Right or ENTER: change value   |   TAB: Minigames   |   ESC: back to Lobby"),
                font_vh(1.9),
                TextColor(TEXT_MUTED),
                TextLayout::justify(Justify::Center),
            ));
        } else {
            // --- TAB 2: SPLIT-PANE MINIGAME PICKER + LIVE ANIMATED PREVIEW ---
            let catalog = settings.game_pack.kinds();
            let total = catalog.len();
            let cursor = menu.game_cursor.min(total.saturating_sub(1));
            let window_size = 10usize;
            let start = cursor.saturating_sub(window_size / 2);
            let end = (start + window_size).min(total);
            let start = end.saturating_sub(window_size);
            let highlighted = catalog.get(cursor).copied().unwrap_or(settings.selected_game);
            preview.ensure_kind(highlighted);

            body.spawn(Node {
                width: Val::Percent(100.0),
                column_gap: Val::Px(20.0),
                align_items: AlignItems::Stretch,
                ..default()
            })
            .with_children(|split| {
                // LEFT PANE: Scrollable Game List
                split
                    .spawn(Node {
                        width: Val::Percent(54.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|left| {
                        left.spawn((
                            Text::new(format!(
                                "PACK: {} (Left/Right)   |   {}/{}",
                                settings.game_pack.label(),
                                cursor + 1,
                                total.max(1)
                            )),
                            font_vh(2.0),
                            TextColor(TEXT_MUTED),
                        ));

                        for (idx, &kind) in catalog.iter().enumerate().take(end).skip(start) {
                            let selected = idx == cursor;
                            let played =
                                settings.play_history.get(kind.name()).copied().unwrap_or(0);
                            let badge = if played == 0 {
                                "NEW!".to_string()
                            } else {
                                format!("{played}x")
                            };
                            let prefix = if selected { "> " } else { "  " };
                            left.spawn((
                                Node {
                                    width: Val::Percent(100.0),
                                    justify_content: JustifyContent::SpaceBetween,
                                    padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                                    border_radius: BorderRadius::all(Val::Px(8.0)),
                                    ..default()
                                },
                                BackgroundColor(if selected {
                                    Color::srgb(0.24, 0.28, 0.44)
                                } else {
                                    Color::srgb(0.10, 0.11, 0.17)
                                }),
                            ))
                            .with_children(|row| {
                                row.spawn((
                                    Text::new(format!("{prefix}{}. {}", idx + 1, kind.name())),
                                    font_vh(2.2),
                                    TextColor(if selected { ACCENT_GOLD } else { TEXT_PRIMARY }),
                                ));
                                row.spawn((
                                    Text::new(badge),
                                    font_vh(1.9),
                                    TextColor(if played == 0 {
                                        Color::srgb(0.25, 0.90, 0.52)
                                    } else {
                                        TEXT_MUTED
                                    }),
                                ));
                            });
                        }
                    });

                // RIGHT PANE: LIVE ANIMATED VIDEO PREVIEW CARD
                split
                    .spawn((
                        Node {
                            width: Val::Percent(46.0),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(8.0),
                            padding: UiRect::all(Val::Px(14.0)),
                            border_radius: BorderRadius::all(Val::Px(14.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.08, 0.09, 0.15)),
                    ))
                    .with_children(|right| {
                        right
                            .spawn(Node {
                                width: Val::Percent(100.0),
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|hdr| {
                                hdr.spawn((
                                    Text::new(highlighted.name()),
                                    font_vh(2.6),
                                    TextColor(ACCENT_GOLD),
                                ));
                                hdr.spawn((
                                    Text::new(format!(
                                        "LIVE PREVIEW  [{}]",
                                        preview.phone_mode.to_uppercase()
                                    )),
                                    font_vh(1.75),
                                    TextColor(Color::srgb(0.32, 0.92, 0.55)),
                                ));
                            });

                        // Live animated viewport container (updated ~20 FPS by `update_lobby_preview_viewport`)
                        right.spawn((
                            LobbyPreviewViewport,
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Vh(34.0),
                                position_type: PositionType::Relative,
                                overflow: Overflow::clip(),
                                border_radius: BorderRadius::all(Val::Px(10.0)),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                padding: UiRect::all(Val::Px(10.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.05, 0.06, 0.10)),
                        ));

                        right.spawn((
                            Text::new(format!(
                                "[{}]  {}",
                                highlighted.category().label(),
                                highlighted.instructions()
                            )),
                            font_vh(1.85),
                            TextColor(TEXT_PRIMARY),
                        ));
                    });
            });

            // Playlist summary & controls footer
            let playlist_preview = if settings.custom_playlist.is_empty() {
                format!(
                    "MODE: {} (O)   |   PLAYLIST: (empty — press A to build a custom match!)",
                    settings.match_mode.label()
                )
            } else {
                let names: Vec<String> = settings
                    .custom_playlist
                    .iter()
                    .enumerate()
                    .take(5)
                    .map(|(i, k)| format!("{}. {}", i + 1, k.name()))
                    .collect();
                let extra = if settings.custom_playlist.len() > 5 {
                    format!(" (+{} more)", settings.custom_playlist.len() - 5)
                } else {
                    String::new()
                };
                format!(
                    "MODE: {} (O)   |   PLAYLIST ({}): {}{extra}",
                    settings.match_mode.label(),
                    settings.custom_playlist.len(),
                    names.join(" -> ")
                )
            };
            body.spawn((Text::new(playlist_preview), font_vh(1.95), TextColor(ACCENT_GOLD)));
            body.spawn((
                Text::new(
                    "Hold Up/Down: rapid scroll  |  Left/Right: pack  |  ENTER: pick/add  |  A: add to playlist  |  D/Bksp: undo  |  C: clear  |  ESC: close",
                ),
                font_vh(1.75),
                TextColor(TEXT_MUTED),
                TextLayout::justify(Justify::Center),
            ));
        }
    });
}

/// Steps the live demo bot simulation and redraws the mini-TV preview viewport (~20 FPS).
pub fn update_lobby_preview_viewport(
    mut commands: Commands,
    time: Res<Time>,
    menu: Res<LobbyMenuState>,
    settings: Res<AppSettings>,
    mut preview: ResMut<PreviewSim>,
    mut vp_q: Query<(Entity, &mut BackgroundColor, Option<&Children>), With<LobbyPreviewViewport>>,
) {
    if !menu.open || menu.tab != LobbyMenuTab::Games {
        return;
    }
    let catalog = settings.game_pack.kinds();
    let cursor = menu.game_cursor.min(catalog.len().saturating_sub(1));
    let Some(&kind) = catalog.get(cursor) else {
        return;
    };
    let switched = preview.active_kind != Some(kind);
    preview.ensure_kind(kind);
    let should_draw = preview.step(time.delta_secs()) || switched;
    if !should_draw {
        return;
    }
    let Some(view) = preview.latest_view.as_ref() else {
        return;
    };
    let Ok((vp_entity, mut vp_bg, children)) = vp_q.single_mut() else {
        return;
    };
    if let Some(children) = children {
        for child in children.iter() {
            commands.entity(child).despawn();
        }
    }

    if let Some(arena) = &view.arena {
        let (r, g, b) = arena.bg_rgb;
        vp_bg.0 = Color::srgb(r, g, b);
        commands.entity(vp_entity).with_children(|parent| {
            // Optional shrinking ring
            if let Some(ring_r) = arena.ring_radius {
                let d_pct = (ring_r * 2.0 * 100.0).clamp(6.0, 100.0);
                let (rr, rg, rb) = arena.ring_rgb;
                parent.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent(50.0 - d_pct * 0.5),
                        top: Val::Percent(50.0 - d_pct * 0.5),
                        width: Val::Percent(d_pct),
                        height: Val::Percent(d_pct),
                        border: UiRect::all(Val::Px(3.0)),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BorderColor::all(Color::srgb(rr, rg, rb)),
                    BackgroundColor(Color::NONE),
                ));
            }
            for rect in &arena.rects {
                let w = (rect.w * 100.0).clamp(1.0, 100.0);
                let h = (rect.h * 100.0).clamp(1.0, 100.0);
                let (rr, rg, rb) = rect.rgb;
                parent.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent((rect.x * 100.0 - w * 0.5).clamp(0.0, 100.0)),
                        top: Val::Percent((rect.y * 100.0 - h * 0.5).clamp(0.0, 100.0)),
                        width: Val::Percent(w),
                        height: Val::Percent(h),
                        border_radius: BorderRadius::all(Val::Px(3.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(rr, rg, rb)),
                ));
            }
            for ent in &arena.entities {
                let d = (ent.radius * 2.0 * 100.0).clamp(2.2, 40.0);
                let (er, eg, eb) = ent.rgb;
                let border_col = ent
                    .border_rgb
                    .map(|(br, bg, bb)| Color::srgb(br, bg, bb))
                    .unwrap_or(Color::NONE);
                parent.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent((ent.x * 100.0 - d * 0.5).clamp(0.0, 100.0)),
                        top: Val::Percent((ent.y * 100.0 - d * 0.5).clamp(0.0, 100.0)),
                        width: Val::Percent(d),
                        height: Val::Percent(d),
                        border: UiRect::all(Val::Px(if ent.border_rgb.is_some() { 1.5 } else { 0.0 })),
                        border_radius: if ent.is_circle {
                            BorderRadius::MAX
                        } else {
                            BorderRadius::all(Val::Px(3.0))
                        },
                        ..default()
                    },
                    BorderColor::all(border_col),
                    BackgroundColor(Color::srgb(er, eg, eb)),
                ));
            }
        });
    } else {
        // Non-arena preview: live animated spotlight + demo bot score/progress bars!
        let (br, bg, bb) = view.banner_rgb;
        vp_bg.0 = Color::srgb(br * 0.45, bg * 0.45, bb * 0.45);
        commands.entity(vp_entity).with_children(|parent| {
            if let Some(spot) = &view.spotlight {
                let (sr, sg, sb) = spot.bg_rgb;
                let (tr, tg, tb) = spot.text_rgb;
                parent
                    .spawn((
                        Node {
                            width: Val::Percent(94.0),
                            padding: UiRect::axes(Val::Px(12.0), Val::Px(10.0)),
                            margin: UiRect::bottom(Val::Px(8.0)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(sr, sg, sb)),
                    ))
                    .with_children(|s| {
                        s.spawn((
                            Text::new(spot.text.clone()),
                            font_vh(2.4),
                            TextColor(Color::srgb(tr, tg, tb)),
                            TextLayout::justify(Justify::Center),
                        ));
                    });
            } else {
                parent.spawn((
                    Text::new(view.headline.clone()),
                    font_vh(2.5),
                    TextColor(ACCENT_GOLD),
                    TextLayout::justify(Justify::Center),
                ));
            }
            for e in view.entries.iter().take(3) {
                let (cr, cg, cb) = e.color_rgb;
                parent
                    .spawn((
                        Node {
                            width: Val::Percent(92.0),
                            justify_content: JustifyContent::SpaceBetween,
                            padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
                            margin: UiRect::vertical(Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(6.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(cr, cg, cb, 0.35)),
                    ))
                    .with_children(|row| {
                        row.spawn((Text::new(e.name.clone()), font_vh(1.8), TextColor(Color::WHITE)));
                        row.spawn((
                            Text::new(e.status.clone()),
                            font_vh(1.7),
                            TextColor(TEXT_PRIMARY),
                        ));
                    });
            }
        });
    }
}

// ---------------------------------------------------------------------------
// INTRO
// ---------------------------------------------------------------------------

pub fn spawn_intro_ui(
    mut commands: Commands,
    rounds: Res<RoundManager>,
    mut shake: ResMut<ScreenShake>,
    mut particles: ResMut<ParticleQueue>,
    mut sfx: ResMut<SfxQueue>,
) {
    let title = rounds
        .current_kind
        .map(|k| k.name())
        .unwrap_or("NEXT GAME");
    let category = rounds
        .current_kind
        .map(|k| k.category().label())
        .unwrap_or("PARTY ROULETTE");
    let instructions = rounds
        .current_kind
        .map(|k| k.instructions())
        .unwrap_or("Get ready!");
    let round_label = format!(
        "ROUND {} OF {}   |   CATEGORY: {}",
        rounds.round_index, rounds.total_rounds, category
    );
    let chaos = rounds.current_modifier.banner();

    if chaos.is_some() {
        shake.kick(0.55);
        particles.burst();
        sfx.play(SfxKind::Boom);
    } else {
        sfx.play(SfxKind::Countdown);
    }

    commands.spawn(full_screen_root(GameState::Intro)).with_children(|root| {
        root.spawn((
            Text::new(round_label),
            font_vh(3.6),
            TextColor(TEXT_MUTED),
        ));

        root.spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Vh(2.6),
            ..default()
        })
        .with_children(|center| {
            center.spawn((
                Text::new(title),
                font_vh(9.0),
                TextColor(ACCENT_GOLD),
                TextLayout::justify(Justify::Center),
            ));
            center.spawn((
                Text::new(instructions),
                font_vh(3.6),
                TextColor(TEXT_PRIMARY),
                TextLayout::justify(Justify::Center),
            ));

            if let Some((chaos_title, chaos_desc)) = chaos {
                center
                    .spawn((
                        Node {
                            margin: UiRect::top(Val::Vh(1.5)),
                            padding: UiRect::axes(Val::Vw(3.0), Val::Vh(1.8)),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Vh(0.6),
                            border_radius: BorderRadius::all(Val::Px(18.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.58, 0.14, 0.44)),
                    ))
                    .with_children(|badge| {
                        badge.spawn((
                            Text::new(chaos_title),
                            font_vh(3.8),
                            TextColor(ACCENT_GOLD),
                            TextLayout::justify(Justify::Center),
                        ));
                        badge.spawn((
                            Text::new(chaos_desc),
                            font_vh(2.6),
                            TextColor(Color::WHITE),
                            TextLayout::justify(Justify::Center),
                        ));
                    });
            }
        });

        root.spawn((
            IntroCountdownText,
            Text::new("7"),
            font_vh(9.0),
            TextColor(Color::WHITE),
        ));
    });
}

pub fn update_intro_ui(
    rounds: Res<RoundManager>,
    mut q: Query<&mut Text, With<IntroCountdownText>>,
) {
    let secs = rounds.phase_timer.ceil().max(1.0) as i32;
    for mut text in &mut q {
        text.0 = format!("{secs}");
    }
}

// ---------------------------------------------------------------------------
// PLAYING
// ---------------------------------------------------------------------------

pub fn spawn_playing_ui(mut commands: Commands, mut img_cache: ResMut<DrawingImageCache>) {
    img_cache.handles.clear();
    img_cache.last_banner_rgb = None;
    img_cache.last_gallery_sig.clear();

    commands.spawn(full_screen_root(GameState::Playing)).with_children(|root| {
        // Top banner
        root.spawn((
            PlayingBanner,
            Node {
                width: Val::Percent(94.0),
                padding: UiRect::axes(Val::Vw(2.6), Val::Vh(1.8)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                border_radius: BorderRadius::all(Val::Px(18.0)),
                ..default()
            },
            BackgroundColor(PANEL_BG),
        ))
        .with_children(|banner| {
            banner
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Vh(0.5),
                    ..default()
                })
                .with_children(|left| {
                    left.spawn((
                        PlayingHeadlineText,
                        Text::new(""),
                        font_vh(4.8),
                        TextColor(Color::WHITE),
                    ));
                    left.spawn((
                        PlayingSubtextText,
                        Text::new(""),
                        font_vh(2.4),
                        TextColor(TEXT_PRIMARY),
                    ));
                });

            banner.spawn((
                PlayingTimerText,
                Text::new("10.0s"),
                font_vh(5.4),
                TextColor(ACCENT_GOLD),
            ));
        });

        // Focal spotlight box (GREEN/RED light, Color Liar Stroop word, or Voting prompt)
        root.spawn((
            PlayingSpotlightBox,
            Node {
                width: Val::Percent(90.0),
                min_height: Val::Vh(22.0),
                padding: UiRect::axes(Val::Vw(3.5), Val::Vh(3.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(Val::Px(24.0)),
                ..default()
            },
            BackgroundColor(PANEL_BG),
        ))
        .with_children(|spot| {
            spot.spawn((
                PlayingSpotlightText,
                Text::new(""),
                font_vh(8.0),
                TextColor(Color::WHITE),
                TextLayout::justify(Justify::Center),
            ));
        });

        // Drawing gallery container (used by Draw & Vote)
        root.spawn((
            PlayingGalleryRoot,
            Node {
                display: Display::None,
                width: Val::Percent(94.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                column_gap: Val::Vw(2.5),
                row_gap: Val::Vh(2.5),
                ..default()
            },
        ));

        // 2D graphical arena container (used by Bumper Arena & Meteor Dodge)
        root.spawn((
            PlayingArenaRoot,
            Node {
                display: Display::None,
                width: Val::Vh(72.0),
                height: Val::Vh(72.0),
                border: UiRect::all(Val::Px(4.0)),
                border_radius: BorderRadius::all(Val::Px(22.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            BorderColor::all(Color::srgb(0.28, 0.34, 0.56)),
            BackgroundColor(Color::NONE),
        ));

        // Player bars container
        root.spawn((
            PlayingEntriesRoot,
            Node {
                width: Val::Percent(90.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                row_gap: Val::Vh(1.5),
                ..default()
            },
        ));
    });
}

#[derive(SystemParam)]
pub struct PlayingFx<'w> {
    images: ResMut<'w, Assets<Image>>,
    img_cache: ResMut<'w, DrawingImageCache>,
    shake: ResMut<'w, ScreenShake>,
    sfx: ResMut<'w, SfxQueue>,
    time: Res<'w, Time>,
    arena_surface: Res<'w, crate::graphics::ArenaSurface>,
    arena_materials: ResMut<'w, Assets<crate::graphics::ArenaSurfaceMaterial>>,
    bumper_viewport: Res<'w, crate::graphics::BumperArenaViewport>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update_playing_ui(
    mut commands: Commands,
    active: Res<ActiveGame>,
    players: Res<Players>,
    rounds: Res<RoundManager>,
    mut fx: PlayingFx,
    mut banner_q: Query<
        &mut BackgroundColor,
        (
            With<PlayingBanner>,
            Without<PlayingSpotlightBox>,
            Without<PlayingArenaRoot>,
        ),
    >,
    mut headline_q: Query<
        &mut Text,
        (
            With<PlayingHeadlineText>,
            Without<PlayingSubtextText>,
            Without<PlayingTimerText>,
            Without<PlayingSpotlightText>,
        ),
    >,
    mut subtext_q: Query<
        &mut Text,
        (
            With<PlayingSubtextText>,
            Without<PlayingHeadlineText>,
            Without<PlayingTimerText>,
            Without<PlayingSpotlightText>,
        ),
    >,
    mut timer_q: Query<
        &mut Text,
        (
            With<PlayingTimerText>,
            Without<PlayingHeadlineText>,
            Without<PlayingSubtextText>,
            Without<PlayingSpotlightText>,
        ),
    >,
    mut spot_box_q: Query<
        (&mut Node, &mut BackgroundColor),
        (
            With<PlayingSpotlightBox>,
            Without<PlayingBanner>,
            Without<PlayingGalleryRoot>,
            Without<PlayingEntriesRoot>,
            Without<PlayingArenaRoot>,
        ),
    >,
    mut spot_text_q: Query<
        (&mut Text, &mut TextColor, &mut TextFont),
        (
            With<PlayingSpotlightText>,
            Without<PlayingHeadlineText>,
            Without<PlayingSubtextText>,
            Without<PlayingTimerText>,
        ),
    >,
    mut gallery_q: Query<
        (Entity, &mut Node, Option<&Children>),
        (
            With<PlayingGalleryRoot>,
            Without<PlayingSpotlightBox>,
            Without<PlayingEntriesRoot>,
            Without<PlayingArenaRoot>,
        ),
    >,
    mut arena_q: Query<
        (Entity, &mut Node, &mut BackgroundColor, Option<&Children>),
        (
            With<PlayingArenaRoot>,
            Without<PlayingBanner>,
            Without<PlayingSpotlightBox>,
            Without<PlayingGalleryRoot>,
            Without<PlayingEntriesRoot>,
        ),
    >,
    mut entries_q: Query<
        (Entity, &mut Node, Option<&Children>),
        (
            With<PlayingEntriesRoot>,
            Without<PlayingSpotlightBox>,
            Without<PlayingGalleryRoot>,
            Without<PlayingArenaRoot>,
        ),
    >,
) {
    let Some(game) = active.game.as_ref() else {
        return;
    };
    let view = game.tv_view(&players.snapshots());
    crate::graphics::update_surface_material(
        game.arena_visual_cue(),
        &view,
        fx.time.elapsed_secs(),
        &fx.arena_surface,
        &mut fx.arena_materials,
    );

    // Kick screen shake + alert SFX on dramatic banner color changes (e.g. GREEN -> RED, BOMB BLAST).
    if let Some(prev) = fx.img_cache.last_banner_rgb
        && ((prev.0 - view.banner_rgb.0).abs() > 0.1
            || (prev.1 - view.banner_rgb.1).abs() > 0.1
            || (prev.2 - view.banner_rgb.2).abs() > 0.1)
    {
        fx.shake.kick(0.5);
        fx.sfx.play(SfxKind::Alert);
    }
    fx.img_cache.last_banner_rgb = Some(view.banner_rgb);

    for mut bg in &mut banner_q {
        let (r, g, b) = view.banner_rgb;
        bg.0 = Color::srgb(r, g, b);
    }
    for mut t in &mut headline_q {
        t.0 = view.headline.clone();
    }
    for mut t in &mut subtext_q {
        t.0 = view.subtext.clone();
    }
    for mut t in &mut timer_q {
        if let Some(tag) = rounds.current_modifier.short_tag() {
            t.0 = format!("[{tag}]  {:.1}s", rounds.phase_timer.max(0.0));
        } else {
            t.0 = format!("{:.1}s", rounds.phase_timer.max(0.0));
        }
    }

    if let Some(spot) = &view.spotlight {
        for (mut node, mut bg) in &mut spot_box_q {
            node.display = Display::Flex;
            let (r, g, b) = spot.bg_rgb;
            bg.0 = Color::srgb(r, g, b);
        }
        let vh = if spot.text.len() <= 10 {
            11.0
        } else if spot.text.len() <= 24 {
            7.4
        } else {
            4.5
        };
        for (mut text, mut color, mut font) in &mut spot_text_q {
            text.0 = spot.text.clone();
            let (r, g, b) = spot.text_rgb;
            color.0 = Color::srgb(r, g, b);
            font.font_size = FontSize::Vh(vh);
        }
    } else {
        for (mut node, _) in &mut spot_box_q {
            node.display = Display::None;
        }
    }

    // Render drawing gallery (Draw & Vote) only when its cards/labels actually change.
    if let Ok((gallery_entity, mut gallery_node, children)) = gallery_q.single_mut() {
        let sig: Vec<(String, String, bool)> = view
            .gallery
            .iter()
            .map(|d| (d.key.clone(), d.label.clone(), d.highlight))
            .collect();
        if sig != fx.img_cache.last_gallery_sig {
            fx.img_cache.last_gallery_sig = sig;
            if let Some(children) = children {
                for child in children.iter() {
                    commands.entity(child).despawn();
                }
            }
            if view.gallery.is_empty() {
                gallery_node.display = Display::None;
            } else {
                gallery_node.display = Display::Flex;
                let mut cards: Vec<(String, Option<Handle<Image>>, bool)> =
                    Vec::with_capacity(view.gallery.len());
                for d in &view.gallery {
                    let handle = if let Some(h) = fx.img_cache.handles.get(&d.key) {
                        Some(h.clone())
                    } else {
                        match Image::from_buffer(
                            &d.png_bytes,
                            ImageType::Extension("png"),
                            CompressedImageFormats::NONE,
                            true,
                            ImageSampler::nearest(),
                            RenderAssetUsages::RENDER_WORLD,
                        ) {
                            Ok(img) => {
                                let h = fx.images.add(img);
                                fx.img_cache.handles.insert(d.key.clone(), h.clone());
                                Some(h)
                            }
                            Err(e) => {
                                eprintln!("[ui] failed to decode submitted PNG: {e}");
                                None
                            }
                        }
                    };
                    cards.push((d.label.clone(), handle, d.highlight));
                }

                commands.entity(gallery_entity).with_children(|gal| {
                    for (label, handle, highlight) in cards {
                        let frame_bg = if highlight { ACCENT_GOLD } else { PANEL_BG };
                        let label_color = if highlight { Color::BLACK } else { TEXT_PRIMARY };
                        gal.spawn((
                            Node {
                                padding: UiRect::all(Val::Vh(1.4)),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: Val::Vh(1.0),
                                border_radius: BorderRadius::all(Val::Px(16.0)),
                                ..default()
                            },
                            BackgroundColor(frame_bg),
                        ))
                        .with_children(|card| {
                            if let Some(h) = handle {
                                card.spawn((
                                    Node {
                                        width: Val::Vh(26.0),
                                        height: Val::Vh(26.0),
                                        border_radius: BorderRadius::all(Val::Px(10.0)),
                                        overflow: Overflow::clip(),
                                        ..default()
                                    },
                                    BackgroundColor(Color::WHITE),
                                ))
                                .with_children(|img_wrap| {
                                    img_wrap.spawn((
                                        ImageNode::new(h),
                                        Node {
                                            width: Val::Percent(100.0),
                                            height: Val::Percent(100.0),
                                            ..default()
                                        },
                                    ));
                                });
                            }
                            card.spawn((
                                Text::new(label),
                                font_vh(2.6),
                                TextColor(label_color),
                                TextLayout::justify(Justify::Center),
                            ));
                        });
                    }
                });
            }
        }
    }

    // Render the Bumper Arena viewport or 2D arena playfield, with entities layered above.
    if let Ok((arena_entity, mut arena_node, mut arena_bg, children)) = arena_q.single_mut() {
        if let Some(children) = children {
            for child in children.iter() {
                commands.entity(child).despawn();
            }
        }
        if let Some(arena) = &view.arena {
            arena_node.display = Display::Flex;
            let (r, g, b) = arena.bg_rgb;
            arena_bg.0 = Color::srgb(r, g, b);

            let surface_material = fx.arena_surface.material.clone();
            let is_bumper_3d = game.name() == "BUMPER ARENA";
            let bumper_camera = fx.bumper_viewport.camera;
            commands.entity(arena_entity).with_children(|canvas| {
                if is_bumper_3d {
                    if let Some(camera) = bumper_camera {
                        crate::graphics::spawn_bumper_viewport(canvas, camera);
                    }
                    // Transparent shader overlay marks the live safe-zone radius.
                    crate::graphics::spawn_surface(canvas, &surface_material);
                } else {
                    // GPU-authored mechanic surface. Arena shapes remain layered above it.
                    crate::graphics::spawn_surface(canvas, &surface_material);
                }

                // Optional shrinking sumo ring
                if !is_bumper_3d && let Some(ring_r) = arena.ring_radius {
                    let (rr, rg, rb) = arena.ring_rgb;
                    let diam = (ring_r * 200.0).clamp(0.0, 100.0);
                    let offset = (50.0 - ring_r * 100.0).clamp(0.0, 50.0);
                    canvas.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Percent(offset),
                            top: Val::Percent(offset),
                            width: Val::Percent(diam),
                            height: Val::Percent(diam),
                            border: UiRect::all(Val::Px(4.0)),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BorderColor::all(Color::srgb(0.95, 0.35, 0.45)),
                        BackgroundColor(Color::srgb(rr, rg, rb)),
                    ));
                }

                // 2D rectangular geometry layer (tiles, bricks, laser walls, paddles)
                if !is_bumper_3d {
                    for r in &arena.rects {
                    let left = (r.x - r.w * 0.5) * 100.0;
                    let top = (r.y - r.h * 0.5) * 100.0;
                    let border_px = if r.border_rgb.is_some() { 2.0 } else { 0.0 };
                    let border_col = r
                        .border_rgb
                        .map(|(br, bg, bb)| Color::srgb(br, bg, bb))
                        .unwrap_or(Color::NONE);

                    canvas
                        .spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Percent(left),
                                top: Val::Percent(top),
                                width: Val::Percent(r.w * 100.0),
                                height: Val::Percent(r.h * 100.0),
                                border: UiRect::all(Val::Px(border_px)),
                                border_radius: BorderRadius::all(Val::Px(5.0)),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                ..default()
                            },
                            BorderColor::all(border_col),
                            BackgroundColor(Color::srgb(r.rgb.0, r.rgb.1, r.rgb.2)),
                        ))
                        .with_children(|rect_node| {
                            if let Some(label) = &r.label {
                                rect_node.spawn((
                                    Text::new(label.clone()),
                                    font_vh(1.8),
                                    TextColor(Color::WHITE),
                                ));
                            }
                        });
                    }
                }

                // Entities (avatars, stars, meteors, warning markers)
                for e in &arena.entities {
                    if is_bumper_3d {
                        if let Some(label) = &e.label {
                            canvas.spawn((
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Percent(e.x * 100.0),
                                    top: Val::Percent(((e.y - 0.075).max(0.0)) * 100.0),
                                    padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                                    border_radius: BorderRadius::all(Val::Px(6.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.03, 0.04, 0.08, 0.86)),
                            ))
                            .with_children(|tag| {
                                tag.spawn((
                                    Text::new(label.clone()),
                                    font_vh(1.8),
                                    TextColor(Color::WHITE),
                                ));
                            });
                        }
                        continue;
                    }

                    let diam = e.radius * 200.0;
                    let left = (e.x - e.radius) * 100.0;
                    let top = (e.y - e.radius) * 100.0;
                    let border_px = if e.border_rgb.is_some() { 3.0 } else { 0.0 };
                    let border_col = e
                        .border_rgb
                        .map(|(br, bg, bb)| Color::srgb(br, bg, bb))
                        .unwrap_or(Color::NONE);
                    let radius = if e.is_circle {
                        BorderRadius::MAX
                    } else {
                        BorderRadius::all(Val::Px(6.0))
                    };

                    canvas
                        .spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Percent(left),
                                top: Val::Percent(top),
                                width: Val::Percent(diam),
                                height: Val::Percent(diam),
                                border: UiRect::all(Val::Px(border_px)),
                                border_radius: radius,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                ..default()
                            },
                            BorderColor::all(border_col),
                            BackgroundColor(Color::srgb(e.rgb.0, e.rgb.1, e.rgb.2)),
                        ))
                        .with_children(|obj| {
                            if let Some(label) = &e.label {
                                if matches!(label.as_str(), "*" | "!" | "BOOM!" | "$" | "GEM") {
                                    obj.spawn((
                                        Text::new(label.clone()),
                                        font_vh(2.2),
                                        TextColor(Color::BLACK),
                                    ));
                                } else {
                                    obj.spawn((
                                        Node {
                                            position_type: PositionType::Absolute,
                                            top: Val::Percent(-46.0),
                                            padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                                            border_radius: BorderRadius::all(Val::Px(6.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.05, 0.05, 0.10, 0.85)),
                                    ))
                                    .with_children(|tag| {
                                        tag.spawn((
                                            Text::new(label.clone()),
                                            font_vh(1.8),
                                            TextColor(Color::WHITE),
                                        ));
                                    });
                                }
                            }
                        });
                }
            });
        } else {
            arena_node.display = Display::None;
        }
    }

    let Ok((root_entity, mut entries_node, children)) = entries_q.single_mut() else {
        return;
    };
    if let Some(children) = children {
        for child in children.iter() {
            commands.entity(child).despawn();
        }
    }
    if view.entries.is_empty() {
        entries_node.display = Display::None;
        return;
    }
    entries_node.display = Display::Flex;

    commands.entity(root_entity).with_children(|list| {
        for entry in view.entries {
            let (r, g, b) = entry.color_rgb;
            let bar_color = Color::srgb(r, g, b);
            let row_bg = if entry.eliminated {
                Color::srgb(0.22, 0.10, 0.12)
            } else if entry.active {
                Color::srgb(0.20, 0.22, 0.34)
            } else {
                PANEL_BG
            };

            list.spawn((
                Node {
                    width: Val::Percent(100.0),
                    padding: UiRect::axes(Val::Vw(2.0), Val::Vh(1.2)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Vh(0.8),
                    border_radius: BorderRadius::all(Val::Px(14.0)),
                    ..default()
                },
                BackgroundColor(row_bg),
            ))
            .with_children(|row| {
                row.spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|top| {
                    top.spawn((Text::new(entry.name), font_vh(3.0), TextColor(TEXT_PRIMARY)));
                    let status_color = if entry.eliminated {
                        Color::srgb(0.95, 0.42, 0.42)
                    } else if entry.active {
                        ACCENT_GOLD
                    } else {
                        TEXT_MUTED
                    };
                    top.spawn((Text::new(entry.status), font_vh(2.7), TextColor(status_color)));
                });

                row.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Vh(2.2),
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.06, 0.06, 0.10)),
                ))
                .with_children(|track| {
                    track.spawn((
                        Node {
                            width: Val::Percent((entry.progress * 100.0).clamp(0.0, 100.0)),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(bar_color),
                    ));
                });
            });
        }
    });
}

// ---------------------------------------------------------------------------
// RESULTS
// ---------------------------------------------------------------------------

pub fn spawn_results_ui(
    mut commands: Commands,
    players: Res<Players>,
    rounds: Res<RoundManager>,
    mut particles: ResMut<ParticleQueue>,
    mut sfx: ResMut<SfxQueue>,
) {
    particles.burst();
    sfx.play(SfxKind::Fanfare);
    let subtitle = match rounds.current_modifier.banner() {
        Some((chaos_title, _)) => format!(
            "Round {} — {}   [{}]",
            rounds.round_index, rounds.last_game_name, chaos_title
        ),
        None => format!("Round {} — {}", rounds.round_index, rounds.last_game_name),
    };

    commands.spawn(full_screen_root(GameState::Results)).with_children(|root| {
        root.spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Vh(1.0),
            ..default()
        })
        .with_children(|hdr| {
            hdr.spawn((
                Text::new("SCOREBOARD"),
                font_vh(7.0),
                TextColor(ACCENT_GOLD),
            ));
            hdr.spawn((Text::new(subtitle), font_vh(3.0), TextColor(TEXT_MUTED)));
        });

        root.spawn(Node {
            width: Val::Percent(76.0),
            flex_grow: 1.0,
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            row_gap: Val::Vh(1.8),
            ..default()
        })
        .with_children(|board| {
            for (rank, p) in players.sorted_by_score().into_iter().enumerate() {
                spawn_score_row(board, rank + 1, p, true);
            }
        });

        root.spawn((
            ResultsCountdownText,
            Text::new("Next round soon...  (SPACE to continue)"),
            font_vh(2.8),
            TextColor(TEXT_MUTED),
        ));
    });
}

pub fn update_results_ui(
    rounds: Res<RoundManager>,
    mut q: Query<&mut Text, With<ResultsCountdownText>>,
) {
    let secs = rounds.phase_timer.ceil().max(0.0) as i32;
    let next_label = if rounds.has_more_rounds() {
        format!("Next round in {secs}s...   (SPACE to skip)")
    } else {
        format!("Final awards in {secs}s...   (SPACE to skip)")
    };
    for mut text in &mut q {
        text.0 = next_label.clone();
    }
}

// ---------------------------------------------------------------------------
// FINAL + END-OF-NIGHT AWARDS
// ---------------------------------------------------------------------------

pub fn spawn_final_ui(
    mut commands: Commands,
    players: Res<Players>,
    mut shake: ResMut<ScreenShake>,
    mut particles: ResMut<ParticleQueue>,
    mut sfx: ResMut<SfxQueue>,
) {
    shake.kick(0.7);
    particles.burst();
    particles.burst();
    sfx.play(SfxKind::Fanfare);
    let sorted = players.sorted_by_score();
    let awards = compute_awards(&players.list);
    let winner_line = match sorted.first() {
        Some(p) => format!("CHAMPION: {} ({} pts)!", p.name, p.total_score),
        None => "GAME OVER!".to_string(),
    };

    commands.spawn(full_screen_root(GameState::Final)).with_children(|root| {
        root.spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Vh(1.0),
            ..default()
        })
        .with_children(|hdr| {
            hdr.spawn((
                Text::new("FINAL STANDINGS"),
                font_vh(6.8),
                TextColor(ACCENT_GOLD),
            ));
            hdr.spawn((
                Text::new(winner_line),
                font_vh(4.0),
                TextColor(TEXT_PRIMARY),
            ));
        });

        // Two-column layout: Standings on left, Awards on right
        root.spawn(Node {
            width: Val::Percent(92.0),
            flex_grow: 1.0,
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: Val::Vw(3.0),
            ..default()
        })
        .with_children(|body| {
            // Left: Scoreboard
            body.spawn(Node {
                width: Val::Percent(52.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Vh(1.6),
                ..default()
            })
            .with_children(|board| {
                for (rank, p) in sorted.into_iter().enumerate() {
                    spawn_score_row(board, rank + 1, p, false);
                }
            });

            // Right: End-of-night awards
            body.spawn((
                Node {
                    width: Val::Percent(44.0),
                    padding: UiRect::all(Val::Vh(2.6)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Vh(1.8),
                    border_radius: BorderRadius::all(Val::Px(20.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
            ))
            .with_children(|col| {
                col.spawn((
                    Text::new("END-OF-NIGHT AWARDS"),
                    font_vh(3.2),
                    TextColor(ACCENT_GOLD),
                ));

                if awards.is_empty() {
                    col.spawn((
                        Text::new("Play a full match to unlock awards!"),
                        font_vh(2.4),
                        TextColor(TEXT_MUTED),
                    ));
                } else {
                    for award in awards {
                        col.spawn((
                            Node {
                                padding: UiRect::axes(Val::Vw(1.5), Val::Vh(1.4)),
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Vh(0.4),
                                border_radius: BorderRadius::all(Val::Px(12.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.16, 0.17, 0.27)),
                        ))
                        .with_children(|card| {
                            card.spawn((
                                Text::new(award.title),
                                font_vh(2.2),
                                TextColor(ACCENT_GOLD),
                            ));
                            card.spawn(Node {
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                column_gap: Val::Vw(1.0),
                                ..default()
                            })
                            .with_children(|row| {
                                row.spawn((
                                    Node {
                                        width: Val::Vh(2.2),
                                        height: Val::Vh(2.2),
                                        border_radius: BorderRadius::MAX,
                                        ..default()
                                    },
                                    BackgroundColor(palette_color(award.color_idx)),
                                ));
                                row.spawn((
                                    Text::new(award.winner_name),
                                    font_vh(3.0),
                                    TextColor(TEXT_PRIMARY),
                                ));
                            });
                            card.spawn((
                                Text::new(award.detail),
                                font_vh(2.1),
                                TextColor(TEXT_MUTED),
                            ));
                        });
                    }
                }
            });
        });

        root.spawn((
            Text::new("Press SPACE to return to the Lobby"),
            font_vh(3.0),
            TextColor(ACCENT_GOLD),
        ));
    });
}

fn spawn_score_row(
    parent: &mut ChildSpawnerCommands,
    rank: usize,
    p: &crate::state::Player,
    show_delta: bool,
) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::axes(Val::Vw(2.4), Val::Vh(1.8)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                border_radius: BorderRadius::all(Val::Px(14.0)),
                ..default()
            },
            BackgroundColor(PANEL_BG),
        ))
        .with_children(|row| {
            row.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Vw(1.5),
                ..default()
            })
            .with_children(|left| {
                left.spawn((
                    Text::new(format!("#{rank}")),
                    font_vh(3.6),
                    TextColor(if rank == 1 { ACCENT_GOLD } else { TEXT_MUTED }),
                ));
                left.spawn((
                    Node {
                        width: Val::Vh(3.2),
                        height: Val::Vh(3.2),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(palette_color(p.color_idx)),
                ));
                left.spawn((
                    Text::new(p.name.clone()),
                    font_vh(3.8),
                    TextColor(TEXT_PRIMARY),
                ));
            });

            row.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Vw(2.0),
                ..default()
            })
            .with_children(|right| {
                if show_delta && p.last_round_score != 0 {
                    let sign = if p.last_round_score > 0 { "+" } else { "" };
                    right.spawn((
                        Text::new(format!("{sign}{}", p.last_round_score)),
                        font_vh(3.2),
                        TextColor(Color::srgb(0.18, 0.80, 0.44)),
                    ));
                }
                right.spawn((
                    Text::new(format!("{} pts", p.total_score)),
                    font_vh(3.8),
                    TextColor(ACCENT_GOLD),
                ));
            });
        });
}

// ---------------------------------------------------------------------------
// PAUSE OVERLAY
// ---------------------------------------------------------------------------

pub fn sync_pause_overlay(
    mut commands: Commands,
    pause: Res<PauseState>,
    existing: Query<Entity, With<PauseOverlay>>,
) {
    if !pause.is_changed() {
        return;
    }
    for e in &existing {
        commands.entity(e).despawn();
    }
    if !pause.paused {
        return;
    }

    commands
        .spawn((
            PauseOverlay,
            GlobalZIndex(200),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.03, 0.07, 0.82)),
        ))
        .with_children(|backdrop| {
            backdrop
                .spawn((
                    Node {
                        padding: UiRect::axes(Val::Vw(6.0), Val::Vh(5.0)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Vh(2.2),
                        border: UiRect::all(Val::Px(3.0)),
                        border_radius: BorderRadius::all(Val::Px(24.0)),
                        ..default()
                    },
                    BorderColor::all(ACCENT_GOLD),
                    BackgroundColor(PANEL_BG),
                ))
                .with_children(|card| {
                    card.spawn((Text::new("PAUSED"), font_vh(8.0), TextColor(ACCENT_GOLD)));
                    card.spawn((
                        Text::new("SPACE / ESC  —  Resume Match"),
                        font_vh(3.4),
                        TextColor(TEXT_PRIMARY),
                    ));
                    card.spawn((
                        Text::new("R  —  Return to Lobby"),
                        font_vh(3.2),
                        TextColor(Color::srgb(0.95, 0.45, 0.45)),
                    ));
                    card.spawn((
                        Text::new("M  —  Toggle Mute   |   F11  —  Toggle Fullscreen"),
                        font_vh(2.4),
                        TextColor(TEXT_MUTED),
                    ));
                });
        });
}
