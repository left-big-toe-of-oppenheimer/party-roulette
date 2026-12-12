//! Party Roulette — Stage 3 entry point and Bevy systems.

mod fx;
mod games;
mod net;
mod sfx;
mod state;
mod ui;

use bevy::prelude::*;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode};

use games::MicrogameKind;
use net::{JoinUrl, NetChannels, NetEvent, ServerMsg};
use state::{
    ActiveGame, GameState, INTRO_SECS, Outbox, Players, PromptBank, RESULTS_SECS, RoundManager,
};

fn main() {
    let channels = net::start_server();
    let url = net::join_url();
    let prompts = PromptBank::load();
    println!("[game] Loaded {} prompts from assets/prompts.txt", prompts.len());
    println!("[game] Players can join at: {url}");

    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Party Roulette".into(),
                mode: WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
                ..default()
            }),
            ..default()
        }));
    sfx::register_sfx(&mut app);
    app.insert_resource(ClearColor(Color::srgb(0.07, 0.07, 0.12)))
        .insert_resource(channels)
        .insert_resource(JoinUrl(url))
        .insert_resource(prompts)
        .init_resource::<Players>()
        .init_resource::<Outbox>()
        .init_resource::<RoundManager>()
        .init_resource::<ActiveGame>()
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
        // Global hotkeys + FX
        .add_systems(
            Update,
            (
                global_hotkeys,
                fx::spawn_queued_particles,
                fx::update_particles,
                fx::spawn_queued_emotes,
                fx::update_emotes,
                fx::update_screen_shake,
            ),
        )
        // Lobby
        .add_systems(OnEnter(GameState::Lobby), (on_enter_lobby, ui::spawn_lobby_ui))
        .add_systems(
            Update,
            (lobby_input, ui::update_lobby_ui).run_if(in_state(GameState::Lobby)),
        )
        // Intro
        .add_systems(OnEnter(GameState::Intro), (on_enter_intro, ui::spawn_intro_ui))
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
        .add_systems(OnEnter(GameState::Final), (on_enter_final, ui::spawn_final_ui))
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
    mut sfx: ResMut<sfx::SfxQueue>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if keys.just_pressed(KeyCode::F11)
        && let Ok(mut win) = windows.single_mut()
    {
        win.mode = match win.mode {
            WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
            _ => WindowMode::Windowed,
        };
    }

    if keys.just_pressed(KeyCode::KeyM) {
        let muted = sfx.toggle_mute();
        println!("[sfx] {}", if muted { "muted" } else { "unmuted" });
    }

    if keys.just_pressed(KeyCode::Escape) && *state.get() != GameState::Lobby {
        println!("[game] host returned to Lobby");
        next_state.set(GameState::Lobby);
    }
}

// ---------------------------------------------------------------------------
// Network bridge systems
// ---------------------------------------------------------------------------

fn drain_net_events(
    channels: Res<NetChannels>,
    state: Res<State<GameState>>,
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
                if *state.get() == GameState::Playing
                    && let Some(game) = active.game.as_mut()
                {
                    game.on_input(&id, &json, &mut outbox);
                }
            }
        }
    }
}

fn flush_outbox(channels: Res<NetChannels>, mut outbox: ResMut<Outbox>) {
    for msg in outbox.queue.drain(..) {
        if let Err(e) = channels.outgoing.send(msg) {
            eprintln!("[game] failed to send outgoing message: {e}");
        }
    }
}

// ---------------------------------------------------------------------------
// State lifecycle systems
// ---------------------------------------------------------------------------

fn on_enter_lobby(mut outbox: ResMut<Outbox>) {
    outbox.broadcast(ServerMsg::wait("You're in! Waiting for host to start..."));
}

fn lobby_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut players: ResMut<Players>,
    mut rounds: ResMut<RoundManager>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::Minus) {
        rounds.total_rounds = rounds.total_rounds.saturating_sub(1).max(1);
    }
    if keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::Equal) {
        rounds.total_rounds = (rounds.total_rounds + 1).min(27);
    }
    if keys.just_pressed(KeyCode::KeyC) {
        players.remove_offline();
    }

    if !keys.just_pressed(KeyCode::Space) {
        return;
    }
    if players.connected_count() == 0 {
        return;
    }
    let count = rounds.total_rounds.max(1);
    players.reset_scores();
    rounds.start_new_match(count);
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
    mut rounds: ResMut<RoundManager>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    rounds.phase_timer -= time.delta_secs();
    if rounds.phase_timer <= 0.0 || keys.just_pressed(KeyCode::Space) {
        next_state.set(GameState::Playing);
    }
}

fn on_enter_playing(
    players: Res<Players>,
    mut prompts: ResMut<PromptBank>,
    mut rounds: ResMut<RoundManager>,
    mut active: ResMut<ActiveGame>,
    mut outbox: ResMut<Outbox>,
    mut sfx: ResMut<sfx::SfxQueue>,
) {
    let Some(kind) = rounds.current_kind else {
        return;
    };
    sfx.play(sfx::SfxKind::Start);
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
    rounds.phase_timer = game.duration_secs();
    let snapshots = players.snapshots();
    game.on_enter(&snapshots, &mut outbox);
    active.game = Some(game);
}

fn tick_playing(
    time: Res<Time>,
    mut rounds: ResMut<RoundManager>,
    mut active: ResMut<ActiveGame>,
    mut outbox: ResMut<Outbox>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let dt = time.delta_secs();
    rounds.phase_timer -= dt;
    let finished_early = active
        .game
        .as_mut()
        .map(|g| g.update(dt, &mut outbox))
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

fn on_enter_results(mut rounds: ResMut<RoundManager>, mut outbox: ResMut<Outbox>) {
    rounds.phase_timer = RESULTS_SECS;
    outbox.broadcast(ServerMsg::wait("Check the scoreboard on the TV!"));
}

fn tick_results(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut rounds: ResMut<RoundManager>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    rounds.phase_timer -= time.delta_secs();
    if rounds.phase_timer <= 0.0 || keys.just_pressed(KeyCode::Space) {
        if rounds.advance_round().is_some() {
            next_state.set(GameState::Intro);
        } else {
            next_state.set(GameState::Final);
        }
    }
}

fn on_enter_final(mut outbox: ResMut<Outbox>) {
    outbox.broadcast(ServerMsg::wait("Game over! Look at the TV."));
}

fn final_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if keys.just_pressed(KeyCode::Space) {
        next_state.set(GameState::Lobby);
    }
}
