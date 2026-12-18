//! Party Roulette — Commercial entry point, CLI, settings, pause, and Bevy systems.

mod bots;
mod config;
mod fx;
mod graphics;
mod games;
mod net;
mod sfx;
mod state;
mod ui;

use bevy::prelude::*;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode};

use config::{AppSettings, CliAction, HallOfFame, MatchMode};
use games::MicrogameKind;
use net::{JoinUrl, NetChannels, NetEvent, ServerMsg};
use state::{
    ActiveGame, GameState, INTRO_SECS, LobbyMenuState, LobbyMenuTab, Outbox, PauseState, Players,
    PromptBank, RESULTS_SECS, RoundManager,
};

fn main() {
    let mut settings = AppSettings::load();
    let args: Vec<String> = std::env::args().collect();
    if let CliAction::ExitOk(msg) = config::apply_cli_and_env(&mut settings, &args) {
        println!("{msg}");
        return;
    }

    let (channels, bound_port, https_active) =
        net::start_server_with_tls(settings.port, settings.https);
    let url = match bound_port {
        Some(port) => net::join_url_scheme(port, https_active),
        None => "NETWORK ERROR: Could not bind any port (8080-8095)".to_string(),
    };
    let prompts = PromptBank::load();
    let hall_of_fame = HallOfFame::load();

    println!(
        "[game] Party Roulette v{} — {} microgames, {} prompts loaded",
        env!("CARGO_PKG_VERSION"),
        MicrogameKind::all().len(),
        prompts.len()
    );
    println!("[game] Players can join at: {url}");

    let window_mode = if settings.windowed {
        WindowMode::Windowed
    } else {
        WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
    };
    let initial_rounds = settings.rounds;
    let initial_muted = settings.muted;
    let initial_chaos = settings.chaos_enabled;

    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Party Roulette".into(),
            mode: window_mode,
            ..default()
        }),
        ..default()
    }));
    app.add_plugins(graphics::ArenaGraphicsPlugin);
    sfx::register_sfx(&mut app);
    app.insert_resource(ClearColor(Color::srgb(0.07, 0.07, 0.12)))
        .insert_resource(channels)
        .insert_resource(JoinUrl(url))
        .insert_resource(prompts)
        .insert_resource(settings)
        .insert_resource(hall_of_fame)
        .insert_resource(RoundManager {
            total_rounds: initial_rounds,
            chaos_enabled: initial_chaos,
            ..default()
        })
        .insert_resource(sfx::SfxQueue {
            pending: Vec::new(),
            muted: initial_muted,
        })
        .init_resource::<Players>()
        .init_resource::<Outbox>()
        .init_resource::<ActiveGame>()
        .init_resource::<PauseState>()
        .init_resource::<LobbyMenuState>()
        .init_resource::<bots::BotController>()
        .init_resource::<bots::PreviewSim>()
        .init_resource::<ui::LobbyUiState>()
        .init_resource::<ui::DrawingImageCache>()
        .init_resource::<fx::ScreenShake>()
        .init_resource::<fx::ParticleQueue>()
        .init_resource::<fx::EmoteQueue>()
        .init_state::<GameState>()
        .add_systems(Startup, setup_camera)
        // Network receive runs first every frame; network send runs in PostUpdate.
        .add_systems(First, drain_net_events)
        .add_systems(PostUpdate, flush_outbox)
        // Global hotkeys + FX + Pause Overlay
        .add_systems(
            Update,
            (
                global_hotkeys,
                ui::sync_pause_overlay,
                fx::spawn_queued_particles,
                fx::update_particles,
                fx::spawn_queued_emotes,
                fx::update_emotes,
                fx::update_screen_shake,
            ),
        )
        // Lobby
        .add_systems(
            OnEnter(GameState::Lobby),
            (on_enter_lobby, ui::spawn_lobby_ui),
        )
        .add_systems(
            Update,
            (
                lobby_input,
                ui::update_lobby_ui,
                ui::sync_lobby_menu_overlay,
                ui::update_lobby_preview_viewport,
            )
                .run_if(in_state(GameState::Lobby)),
        )
        // Intro
        .add_systems(
            OnEnter(GameState::Intro),
            (on_enter_intro, ui::spawn_intro_ui),
        )
        .add_systems(
            Update,
            (tick_intro, ui::update_intro_ui).run_if(in_state(GameState::Intro)),
        )
        // Playing
        .add_systems(
            OnEnter(GameState::Playing),
            (on_enter_playing, ui::spawn_playing_ui),
        )
        .add_systems(
            Update,
            (tick_playing, ui::update_playing_ui).run_if(in_state(GameState::Playing)),
        )
        .add_systems(OnExit(GameState::Playing), on_exit_playing)
        // Results
        .add_systems(
            OnEnter(GameState::Results),
            (on_enter_results, ui::spawn_results_ui),
        )
        .add_systems(
            Update,
            (tick_results, ui::update_results_ui).run_if(in_state(GameState::Results)),
        )
        // Final
        .add_systems(
            OnEnter(GameState::Final),
            (on_enter_final, ui::spawn_final_ui),
        )
        .add_systems(Update, final_input.run_if(in_state(GameState::Final)))
        .run();
}

fn setup_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}

fn global_hotkeys(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<GameState>>,
    mut next_state: ResMut<NextState<GameState>>,
    mut pause: ResMut<PauseState>,
    mut sfx: ResMut<sfx::SfxQueue>,
    mut settings: ResMut<AppSettings>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if keys.just_pressed(KeyCode::F11)
        && let Ok(mut win) = windows.single_mut()
    {
        win.mode = match win.mode {
            WindowMode::Windowed => {
                settings.windowed = false;
                WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
            }
            _ => {
                settings.windowed = true;
                WindowMode::Windowed
            }
        };
        settings.save();
    }

    if keys.just_pressed(KeyCode::KeyM) {
        let muted = sfx.toggle_mute();
        settings.muted = muted;
        settings.save();
        println!("[sfx] {}", if muted { "muted" } else { "unmuted" });
    }

    let in_match = matches!(
        state.get(),
        GameState::Intro | GameState::Playing | GameState::Results
    );
    if keys.just_pressed(KeyCode::Escape) {
        if in_match {
            pause.paused = !pause.paused;
        } else if *state.get() == GameState::Final {
            pause.paused = false;
            next_state.set(GameState::Lobby);
        }
    }

    if pause.paused && in_match {
        if keys.just_pressed(KeyCode::Space) {
            pause.paused = false;
        } else if keys.just_pressed(KeyCode::KeyR) {
            pause.paused = false;
            println!("[game] host returned to Lobby from Pause");
            next_state.set(GameState::Lobby);
        }
    }
}

// ---------------------------------------------------------------------------
// Network bridge systems
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn drain_net_events(
    channels: Res<NetChannels>,
    state: Res<State<GameState>>,
    pause: Res<PauseState>,
    rounds: Res<RoundManager>,
    mut players: ResMut<Players>,
    mut outbox: ResMut<Outbox>,
    mut active: ResMut<ActiveGame>,
    mut sfx: ResMut<sfx::SfxQueue>,
    mut emotes: ResMut<fx::EmoteQueue>,
) {
    for ev in channels.incoming.try_iter() {
        match ev {
            NetEvent::Join { id, name } => {
                let player = players.upsert_join(id, name).clone();
                println!("[game] joined: {} ({})", player.name, player.id);
                outbox.sync_player(&player);
                sfx.play(sfx::SfxKind::Join);
            }
            NetEvent::Leave { id } => {
                println!("[game] left: {id}");
                players.mark_left(&id);
                if *state.get() == GameState::Playing
                    && let Some(game) = active.game.as_mut()
                {
                    game.on_player_leave(&id, &mut outbox);
                }
            }
            NetEvent::SensorCaps { id, caps } => {
                players.update_sensors(&id, caps);
            }
            NetEvent::Input { id, json } => {
                if let Some(em) = json.get("emote").and_then(|v| v.as_str()) {
                    if let Some(p) = players.list.iter().find(|p| p.id == id) {
                        let safe: String = em.chars().take(4).collect();
                        if !safe.is_empty() {
                            emotes.push(p.name.clone(), safe, p.color_idx);
                        }
                    }
                    continue;
                }
                if !pause.paused
                    && *state.get() == GameState::Playing
                    && let Some(game) = active.game.as_mut()
                {
                    let transformed = rounds.current_modifier.transform_input(&json);
                    game.on_input(&id, &transformed, &mut outbox);
                }
            }
        }
    }
}

fn flush_outbox(channels: Res<NetChannels>, mut outbox: ResMut<Outbox>) {
    for msg in outbox.queue.drain(..) {
        if let Err(e) = channels.outgoing.try_send(msg) {
            eprintln!("[game] failed to send outgoing message: {e}");
        }
    }
}

// ---------------------------------------------------------------------------
// State lifecycle systems
// ---------------------------------------------------------------------------

fn on_enter_lobby(
    settings: Res<AppSettings>,
    mut players: ResMut<Players>,
    mut pause: ResMut<PauseState>,
    mut menu: ResMut<LobbyMenuState>,
    mut outbox: ResMut<Outbox>,
) {
    pause.paused = false;
    menu.open = false;
    players.sync_bots(settings.bot_count, settings.bot_skill);
    outbox.broadcast(ServerMsg::wait("You're in! Waiting for host to start..."));
}

/// Returns true on initial press, then rapidly repeats while the key is held down.
fn key_repeat(
    keys: &ButtonInput<KeyCode>,
    key: KeyCode,
    timer: &mut f32,
    dt: f32,
) -> bool {
    if keys.just_pressed(key) {
        *timer = 0.28; // initial hold delay before rapid scroll
        return true;
    }
    if keys.pressed(key) {
        *timer -= dt;
        if *timer <= 0.0 {
            *timer = 0.055; // ~18 rows/sec rapid scroll
            return true;
        }
    } else {
        *timer = 0.0;
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn lobby_input(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut players: ResMut<Players>,
    mut rounds: ResMut<RoundManager>,
    mut settings: ResMut<AppSettings>,
    mut menu: ResMut<LobbyMenuState>,
    mut sfx: ResMut<sfx::SfxQueue>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let dt = time.delta_secs();
    let max_rounds = MicrogameKind::all().len();
    let mut changed = false;

    // Open/close the real Console Menu: TAB opens Match Settings, G opens Minigame Picker.
    if keys.just_pressed(KeyCode::Tab) {
        if menu.open {
            menu.tab = match menu.tab {
                LobbyMenuTab::Settings => LobbyMenuTab::Games,
                LobbyMenuTab::Games => LobbyMenuTab::Settings,
            };
        } else {
            menu.open = true;
            menu.tab = LobbyMenuTab::Settings;
        }
        menu.version = menu.version.wrapping_add(1);
        sfx.play(sfx::SfxKind::MenuConfirm);
        return;
    }
    if keys.just_pressed(KeyCode::KeyG) {
        if menu.open && menu.tab == LobbyMenuTab::Games {
            menu.open = false;
        } else {
            menu.open = true;
            menu.tab = LobbyMenuTab::Games;
        }
        menu.version = menu.version.wrapping_add(1);
        sfx.play(sfx::SfxKind::MenuConfirm);
        return;
    }

    if menu.open {
        if keys.just_pressed(KeyCode::Escape) {
            menu.open = false;
            menu.version = menu.version.wrapping_add(1);
            sfx.play(sfx::SfxKind::MenuTick);
            return;
        }
        if keys.just_pressed(KeyCode::Digit1) {
            menu.tab = LobbyMenuTab::Settings;
            menu.version = menu.version.wrapping_add(1);
            sfx.play(sfx::SfxKind::MenuTick);
            return;
        }
        if keys.just_pressed(KeyCode::Digit2) {
            menu.tab = LobbyMenuTab::Games;
            menu.version = menu.version.wrapping_add(1);
            sfx.play(sfx::SfxKind::MenuTick);
            return;
        }

        let up = key_repeat(&keys, KeyCode::ArrowUp, &mut menu.hold_up, dt);
        let down = key_repeat(&keys, KeyCode::ArrowDown, &mut menu.hold_down, dt);
        let left = key_repeat(&keys, KeyCode::ArrowLeft, &mut menu.hold_left, dt);
        let right = key_repeat(&keys, KeyCode::ArrowRight, &mut menu.hold_right, dt);

        match menu.tab {
            LobbyMenuTab::Settings => {
                const SETTINGS_ROWS: usize = 8;
                if up {
                    menu.settings_cursor = if menu.settings_cursor == 0 {
                        SETTINGS_ROWS - 1
                    } else {
                        menu.settings_cursor - 1
                    };
                    menu.version = menu.version.wrapping_add(1);
                    sfx.play(sfx::SfxKind::MenuTick);
                }
                if down {
                    menu.settings_cursor = (menu.settings_cursor + 1) % SETTINGS_ROWS;
                    menu.version = menu.version.wrapping_add(1);
                    sfx.play(sfx::SfxKind::MenuTick);
                }
                let enter = keys.just_pressed(KeyCode::Enter);
                if left || right || enter {
                    let dir_right = right || enter;
                    match menu.settings_cursor {
                        0 => {
                            settings.match_mode = if dir_right {
                                settings.match_mode.next()
                            } else {
                                settings.match_mode.next().next()
                            };
                            changed = true;
                        }
                        1 => {
                            settings.game_pack = if dir_right {
                                settings.game_pack.next()
                            } else {
                                // Cycle backwards through 11 packs
                                let mut p = settings.game_pack;
                                for _ in 0..10 {
                                    p = p.next();
                                }
                                p
                            };
                            menu.game_cursor = 0;
                            changed = true;
                        }
                        2 => {
                            if dir_right {
                                rounds.total_rounds = (rounds.total_rounds + 1).min(max_rounds);
                            } else {
                                rounds.total_rounds = rounds.total_rounds.saturating_sub(1).max(1);
                            }
                            settings.rounds = rounds.total_rounds;
                            changed = true;
                        }
                        3 => {
                            settings.bot_count = if dir_right {
                                (settings.bot_count + 1) % 7
                            } else if settings.bot_count == 0 {
                                6
                            } else {
                                settings.bot_count - 1
                            };
                            players.sync_bots(settings.bot_count, settings.bot_skill);
                            changed = true;
                        }
                        4 => {
                            settings.bot_skill = if dir_right {
                                settings.bot_skill.next()
                            } else {
                                settings.bot_skill.next().next().next()
                            };
                            players.sync_bots(settings.bot_count, settings.bot_skill);
                            changed = true;
                        }
                        5 => {
                            settings.chaos_enabled = !settings.chaos_enabled;
                            rounds.chaos_enabled = settings.chaos_enabled;
                            changed = true;
                        }
                        6 => {
                            let muted = sfx.toggle_mute();
                            settings.muted = muted;
                            changed = true;
                        }
                        7 if enter || right => {
                            menu.tab = LobbyMenuTab::Games;
                        }
                        _ => {}
                    }
                    menu.version = menu.version.wrapping_add(1);
                    sfx.play(sfx::SfxKind::MenuConfirm);
                }
            }
            LobbyMenuTab::Games => {
                let catalog = settings.game_pack.kinds();
                let len = catalog.len().max(1);
                menu.game_cursor = menu.game_cursor.min(len - 1);

                if up {
                    menu.game_cursor = if menu.game_cursor == 0 {
                        len - 1
                    } else {
                        menu.game_cursor - 1
                    };
                    menu.version = menu.version.wrapping_add(1);
                    sfx.play(sfx::SfxKind::MenuTick);
                }
                if down {
                    menu.game_cursor = (menu.game_cursor + 1) % len;
                    menu.version = menu.version.wrapping_add(1);
                    sfx.play(sfx::SfxKind::MenuTick);
                }
                if keys.just_pressed(KeyCode::KeyP) || left || right {
                    settings.game_pack = if left {
                        let mut p = settings.game_pack;
                        for _ in 0..10 {
                            p = p.next();
                        }
                        p
                    } else {
                        settings.game_pack.next()
                    };
                    menu.game_cursor = 0;
                    menu.version = menu.version.wrapping_add(1);
                    sfx.play(sfx::SfxKind::MenuTick);
                    changed = true;
                }
                if keys.just_pressed(KeyCode::KeyO) {
                    settings.match_mode = settings.match_mode.next();
                    menu.version = menu.version.wrapping_add(1);
                    sfx.play(sfx::SfxKind::MenuConfirm);
                    changed = true;
                }
                if keys.just_pressed(KeyCode::KeyA)
                    && let Some(&kind) = catalog.get(menu.game_cursor)
                {
                    settings.custom_playlist.push(kind);
                    settings.match_mode = MatchMode::CustomPlaylist;
                    menu.version = menu.version.wrapping_add(1);
                    sfx.play(sfx::SfxKind::MenuConfirm);
                    changed = true;
                }
                if (keys.just_pressed(KeyCode::Backspace) || keys.just_pressed(KeyCode::KeyD))
                    && settings.custom_playlist.pop().is_some()
                {
                    menu.version = menu.version.wrapping_add(1);
                    sfx.play(sfx::SfxKind::MenuTick);
                    changed = true;
                }
                if keys.just_pressed(KeyCode::KeyC) && !settings.custom_playlist.is_empty() {
                    settings.custom_playlist.clear();
                    menu.version = menu.version.wrapping_add(1);
                    sfx.play(sfx::SfxKind::MenuTick);
                    changed = true;
                }
                if keys.just_pressed(KeyCode::Enter)
                    && let Some(&kind) = catalog.get(menu.game_cursor)
                {
                    match settings.match_mode {
                        MatchMode::CustomPlaylist => {
                            settings.custom_playlist.push(kind);
                        }
                        MatchMode::SingleGame | MatchMode::Traditional => {
                            settings.selected_game = kind;
                            settings.match_mode = MatchMode::SingleGame;
                            menu.open = false;
                        }
                    }
                    menu.version = menu.version.wrapping_add(1);
                    sfx.play(sfx::SfxKind::MenuConfirm);
                    changed = true;
                }
            }
        }
        if changed {
            settings.save();
        }
        return;
    }

    // Quick shortcuts when menu is closed
    if keys.just_pressed(KeyCode::KeyB) {
        settings.bot_count = (settings.bot_count + 1) % 7;
        players.sync_bots(settings.bot_count, settings.bot_skill);
        sfx.play(sfx::SfxKind::MenuTick);
        changed = true;
    }
    if keys.just_pressed(KeyCode::KeyC) {
        players.remove_offline();
    }
    if changed {
        settings.save();
    }

    if !keys.just_pressed(KeyCode::Space) {
        return;
    }
    if players.connected_count() == 0 {
        return;
    }
    let count = rounds.total_rounds.max(1);
    players.reset_scores();
    match settings.match_mode {
        MatchMode::Traditional => {
            rounds.start_new_match_weighted(
                count,
                settings.game_pack.kinds(),
                &settings.play_history,
                settings.chaos_enabled,
            );
        }
        MatchMode::SingleGame => {
            rounds.start_custom_queue(vec![settings.selected_game], settings.chaos_enabled);
        }
        MatchMode::CustomPlaylist => {
            if settings.custom_playlist.is_empty() {
                rounds.start_new_match_weighted(
                    count,
                    settings.game_pack.kinds(),
                    &settings.play_history,
                    settings.chaos_enabled,
                );
            } else {
                rounds.start_custom_queue(
                    settings.custom_playlist.clone(),
                    settings.chaos_enabled,
                );
            }
        }
    }
    if rounds.advance_round().is_some() {
        next_state.set(GameState::Intro);
    }
}

fn on_enter_intro(mut rounds: ResMut<RoundManager>, mut outbox: ResMut<Outbox>) {
    rounds.phase_timer = INTRO_SECS;
    let title = rounds
        .current_kind
        .map(|k| k.name())
        .unwrap_or("NEXT GAME");
    outbox.broadcast(ServerMsg::wait(format!("Up next: {title}\nLook at the TV!")));
}

fn tick_intro(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    pause: Res<PauseState>,
    mut rounds: ResMut<RoundManager>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if pause.paused {
        return;
    }
    rounds.phase_timer -= time.delta_secs();
    if rounds.phase_timer <= 0.0 || keys.just_pressed(KeyCode::Space) {
        next_state.set(GameState::Playing);
    }
}

#[allow(clippy::too_many_arguments)]
fn on_enter_playing(
    players: Res<Players>,
    mut prompts: ResMut<PromptBank>,
    mut rounds: ResMut<RoundManager>,
    mut settings: ResMut<AppSettings>,
    mut active: ResMut<ActiveGame>,
    mut bot_ctrl: ResMut<bots::BotController>,
    mut outbox: ResMut<Outbox>,
    mut sfx: ResMut<sfx::SfxQueue>,
) {
    let Some(kind) = rounds.current_kind else {
        return;
    };
    sfx.play(sfx::SfxKind::Start);
    settings.record_game_played(kind);
    settings.save();
    let prompt = match kind {
        MicrogameKind::MostLikely => prompts.next_prompt(),
        _ => None,
    };
    let mut game = kind.build(prompt);
    println!(
        "[game] starting {} (phone mode: {})",
        game.name(),
        game.phone_mode()
    );
    rounds.phase_timer = (game.duration_secs() * rounds.current_modifier.duration_scale()).max(6.0);
    let snapshots = players.snapshots();
    game.on_enter(&snapshots, &mut outbox);
    bot_ctrl.reset_for_round(&players.list);
    active.game = Some(game);
}

#[allow(clippy::too_many_arguments)]
fn tick_playing(
    time: Res<Time>,
    pause: Res<PauseState>,
    players: Res<Players>,
    settings: Res<AppSettings>,
    mut rounds: ResMut<RoundManager>,
    mut active: ResMut<ActiveGame>,
    mut bot_ctrl: ResMut<bots::BotController>,
    mut outbox: ResMut<Outbox>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if pause.paused {
        return;
    }
    let dt = time.delta_secs();
    let sim_dt = dt * rounds.current_modifier.time_scale();
    rounds.phase_timer -= dt;
    let snapshots = players.snapshots();
    let kind = rounds.current_kind;
    let modifier = rounds.current_modifier;
    let finished_early = active
        .game
        .as_mut()
        .map(|g| {
            if let Some(k) = kind {
                bot_ctrl.tick(
                    sim_dt,
                    k,
                    settings.bot_skill,
                    modifier,
                    &players.list,
                    &snapshots,
                    g.as_mut(),
                    &mut outbox,
                );
            }
            g.update(sim_dt, &mut outbox)
        })
        .unwrap_or(true);

    if finished_early || rounds.phase_timer <= 0.0 {
        next_state.set(GameState::Results);
    }
}

fn on_exit_playing(
    mut players: ResMut<Players>,
    mut rounds: ResMut<RoundManager>,
    mut active: ResMut<ActiveGame>,
    mut outbox: ResMut<Outbox>,
) {
    if let Some(mut game) = active.game.take() {
        game.on_exit(&mut outbox);
        let raw_scores = game.scores();
        let final_scores =
            state::apply_chaos_modifier(rounds.current_modifier, &raw_scores, &players.list);
        let deltas = game.stats_deltas();
        rounds.last_game_name = game.name().to_string();
        rounds.last_round_scores = final_scores.clone();
        players.apply_round_scores(&final_scores);
        players.apply_stat_deltas(&deltas);
    }
}

fn on_enter_results(
    players: Res<Players>,
    mut rounds: ResMut<RoundManager>,
    mut outbox: ResMut<Outbox>,
) {
    rounds.phase_timer = RESULTS_SECS;
    let sorted = players.sorted_by_score();
    let total_players = sorted.len().max(1);
    for (idx, p) in sorted.into_iter().enumerate() {
        let sign = if p.last_round_score >= 0 { "+" } else { "" };
        outbox.send_to(
            p.id.clone(),
            ServerMsg::wait(format!(
                "Rank #{} of {}  ({}{} pts)\nTotal: {} pts — Look at the TV!",
                idx + 1,
                total_players,
                sign,
                p.last_round_score,
                p.total_score
            )),
        );
    }
}

fn tick_results(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    pause: Res<PauseState>,
    mut rounds: ResMut<RoundManager>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if pause.paused {
        return;
    }
    rounds.phase_timer -= time.delta_secs();
    if rounds.phase_timer <= 0.0 || keys.just_pressed(KeyCode::Space) {
        if rounds.advance_round().is_some() {
            next_state.set(GameState::Intro);
        } else {
            next_state.set(GameState::Final);
        }
    }
}

fn on_enter_final(
    players: Res<Players>,
    mut hof: ResMut<HallOfFame>,
    mut outbox: ResMut<Outbox>,
) {
    hof.record_match(&players.list);
    hof.save();

    let sorted = players.sorted_by_score();
    let total_players = sorted.len().max(1);
    for (idx, p) in sorted.into_iter().enumerate() {
        let banner = if idx == 0 {
            "YOU ARE THE CHAMPION!"
        } else {
            "GG! Great match!"
        };
        outbox.send_to(
            p.id.clone(),
            ServerMsg::wait(format!(
                "{banner}\nFinished #{} of {} with {} pts!",
                idx + 1,
                total_players,
                p.total_score
            )),
        );
    }
}

fn final_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if keys.just_pressed(KeyCode::Space) {
        next_state.set(GameState::Lobby);
    }
}
