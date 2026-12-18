# Party Roulette

A local multiplayer couch party game built in **Rust** with **Bevy 0.20.1** and an embedded **Axum** WebSocket server. One PC drives the TV (HDMI), and up to **12 friends** join instantly from their phone browsers over the same WiFi — **no phone app install required**.

## Highlights
- **103 Built-In Microgames across 10 Categories** — Action Arena (19), Survival & Dodge (17), Sports & Territory (18), Reflex & Timing (13), Brain & Trivia (8), Social & Creative (6), **Heist & Co-op (7)**, **Pirates & Building (7)**, **Kitchen & Factory (4)**, and **1-vs-All Bosses (4)** — all score-balanced to a unified `160–240 pt` winner scale ([Score Audit](docs/SCORE_AUDIT.md), [New Category Blueprint](docs/NEW_CATEGORIES_AND_GAMES.md)).
- **Real Console Match Menu & Live Gameplay Previews** — Press `TAB` for the dedicated Match Settings menu or `G` for the split-pane Minigame & Custom Playlist Picker with rapid hold-to-scroll, menu SFX, and a **live real-time animated preview** of every minigame.
- **Organic 4-Tier AI Bots** (`EASY` / `MEDIUM` / `HARD` / `PRO`) — Smoothly curved steering, tangential obstacle sidestepping, and per-genre intelligence across all 63 games.
- **10 Chaos & Mini-Variants** — Classic stakes (`Double Points`, `Opposite Day`, `Underdog Boost`), high-drama twists (`Winner Takes All`, `Leader Bounty`, `Robin Hood`), and live gameplay/physics/input variants (`Turbo 1.45x`, `Matrix Slow-Mo`, `Mirror World`, `Blitz Round`).
- **Zero-Install Mobile Web Controller** (`assets/phone.html`) embedded directly into the binary with 7 adaptive modes: `hold`, `vote`, `buttons`, `draw` (multi-color touch canvas), `shake` (accelerometer + tap fallback), `pad` (multi-touch virtual thumbstick + action button), and `text` input — plus live floating reaction emotes.
- **Commercial-Grade Reliability:**
  - Automatic port fallback (`8080..=8095`) so an occupied port never breaks the lobby QR code.
  - Bounded queues, 96 KB WebSocket frame cap, per-socket rate limiting (80 msg/s), 12-player cap, and `GET /health` diagnostics endpoint.
  - Auto-reconnect with persistent `localStorage` identity and instant mid-round screen resync.
  - Persistent settings & all-time **Hall of Fame** saved to `~/.config/party-roulette/`.
  - Procedural retro sound effects (`src/sfx.rs`) — zero external audio or art asset dependencies.

---

## Quick Start

```bash
# Run the test suite & strict clippy lints
cargo clippy --all-targets -- -D warnings
cargo test

# Launch on your TV (borderless fullscreen by default)
cargo run

# Or build an optimized distributable binary
cargo build --release
./target/release/party-roulette --help
```

### CLI Options
| Flag | Description |
|---|---|
| `-p, --port <PORT>` | Preferred HTTP/WebSocket port (default: `8080`, also reads `PARTY_ROULETTE_PORT`) |
| `-r, --rounds <N>` | Rounds per match (`1..=57`) |
| `-w, --windowed` | Start in windowed mode instead of borderless fullscreen |
| `-m, --muted` | Start with sound effects muted |
| `-V, --version` | Print version and exit |
| `-h, --help` | Print CLI help and exit |

---

## Host Keyboard Controls (PC / TV)

| Context | Key | Action |
|---|---|---|
| **Lobby** | `Space` | Start match (requires ≥ 1 connected player or AI bot) |
| **Lobby** | `TAB` | Open **Match Settings Menu** (Mode, Category Pack, Rounds, AI Bots, Bot Skill, Chaos, SFX) |
| **Lobby** | `G` | Open **Minigame & Custom Playlist Picker** with **Live Animated Preview** (hold `Up/Down` for rapid scroll, `Enter`, `A` add, `D/Bksp` undo, `C` clear) |
| **Lobby** | `C` | Remove disconnected `(offline)` players |
| **Intro / Results** | `Space` | Skip countdown |
| **In Match** | `Esc` | Open / close **Pause** overlay (`Space`: Resume, `R`: Return to Lobby) |
| **Anywhere** | `F11` | Toggle Borderless Fullscreen / Windowed |
| **Anywhere** | `M` | Mute / unmute sound effects |

---

## All 57 Microgames (6 Categories)

### 1. Action Arena (11 Games — Virtual Thumbstick + Action Button)
1. **Bumper Arena** — Shrinking sumo ring with dash knockback & KOs.
2. **Laser Arena** — Top-down cover shooter with 4 solid pillars.
3. **Bomb Pass** — Hot potato tag with a ticking fuse & speed boost.
4. **Dodgeball** — Pick up loose balls and launch wall-bouncing throws.
5. **Brick Brawl** — Multiplayer Breakout/Pong with paddles & ricocheting balls.
6. **Sword Duel** — Close-quarters arena swordplay with forward lunges & slash arcs.
7. **Magnet Brawl** — Pulse magnetic push/pull waves to launch rivals out of the ring.
8. **Payload Push** — Tug-of-war arena: push the heavy payload toward the enemy edge.
9. **Ice Rink** — Low-friction skating rink with slippery momentum & knockouts.
10. **Sniper Alley** — Charge a piercing sniper beam with a laser sightline for long-range hits.
11. **Juggernaut** — One giant juggernaut hunts the arena while rivals dodge and try to topple them.

### 2. Survival & Dodge (12 Games — Virtual Thumbstick + Action Button)
12. **Meteor Dodge** — Dodge escalating red meteors & grab golden stars.
13. **Snake Arena** — Neon lightcycles leaving solid trails.
14. **Zombie Tag** — Asymmetric infection chase around cover blocks.
15. **Laser Sweep** — Sweeping full-span laser walls with gaps & ghost `PHASE!`.
16. **Floor Is Lava** — `5×5` collapsing tile grid with `LEAP!` jump.
17. **Gravity Well** — Growing black hole orbital survival + energy orbs.
18. **Sawblade Factory** — Bouncing steel sawblades across an industrial arena.
19. **Poison Fog** — Shrinking toxic cloud forces everyone into a tighter safe zone.
20. **Crossfire** — Turrets along all four walls fire telegraphed volleys across the arena.
21. **Quicksand Pit** — Shifting sand pits slow movement and pull players inward unless they dash free.
22. **Electric Fence** — Live perimeter wires and interior shock pylons pulse on a rhythm.
23. **Spike Drop** — Overhead shadow warnings telegraph falling ceiling spikes.

### 3. Sports & Territory (11 Games — Virtual Thumbstick + Action Button)
24. **King of the Hill** — Territory brawl over a relocating golden Crown Zone (2× solo).
25. **Coin Rush** — Grab coins & ruby gems, or dash into rivals to steal.
26. **Goal Rush** — Arcade soccer with a sliding golden goal box.
27. **Vault Heist** — Sweeping searchlights, corner `SAFE` shadow pads, & cyan gems.
28. **Paint Turf** — Splatoon-style `6×6` turf war with `3×3` `SPLASH!` bursts.
29. **Hot Zones** — Multiple glowing capture pads activate and rotate across the map.
30. **Air Hockey** — High-speed puck ricochets; strike with your paddle to score goals.
31. **Gem Delivery** — Pick up heavy crystals and escort them back to the drop-off vault.
32. **Checkpoint Race** — Sprint through numbered arena gates in sequence before rivals.
33. **Bounty Hunter** — A rotating high-value target carries a bounty; tag them to claim the reward.
34. **Balloon Pop** — Pop floating colored balloons for combos while bumping rivals away.

### 4. Reflex & Timing (11 Games)
35. **Red Light, Green Light** (`hold`) — Hold on green, release on red (0.45s fair grace).
36. **Color Liar** (`buttons`) — 5-round Stroop ink-color speed test.
37. **Memory Flash** (`buttons`) — Simon Says 5-color sequence recall.
38. **Blind Timer** (`hold`) — Hold and release at the exact target time with no clock.
39. **Shake Off** (`shake`) — Phone accelerometer frenzy (with tap fallback).
40. **Quick Draw** (`buttons`) — Wild-west standoff: wait for `FIRE!` and react first without false-starting.
41. **Button Mash** (`buttons`) — Pure frantic tapping sprint to fill your meter fastest.
42. **Odd One Out** (`buttons`) — Spot the single mismatched symbol/color among the four choices.
43. **Simon Reverse** (`buttons`) — Tap the opposite / mirrored color from the TV prompt.
44. **Rhythm Tap** (`hold`) — Tap in sync with the pulsing beat bar for streak multipliers.
45. **Don't Blink** (`buttons`) — A brief flash reveals the target; lock in the answer before time runs out.

### 5. Brain & Trivia (7 Games)
46. **Quick Math** (`buttons`) — 5 rapid arithmetic puzzles.
47. **Higher or Lower** (`buttons`) — 5-turn 1–100 risk & streak betting.
48. **Mind Auction** (`buttons`) — Lowest unique number wins; duplicates cancel out.
49. **True or False** (`buttons`) — Rapid-fire surprising facts and myths.
50. **Word Scramble** (`buttons`) — Unscramble jumbled party words from 4 options.
51. **Capital Quiz** (`buttons`) — Match world countries to their capitals under time pressure.
52. **Majority Rules** (`buttons`) — Pick the option you think most players will choose.

### 6. Social & Creative (5 Games)
53. **Who's Most Likely To** (`vote`) — 40 friendly roast prompts (`assets/prompts.txt`) + animated bar reveal.
54. **Fake News** (`text` + `vote`) — Write convincing lies for bizarre real trivia, then spot the truth.
55. **Draw & Vote** (`draw` + `vote`) — Multi-color phone sketch canvas + live TV gallery voting.
56. **Minority Rules** (`buttons`) — Pick the rarest choice — the smallest non-empty group scores.
57. **Acronym Battle** (`text` + `vote`) — Invent the funniest backronym for a random 3-letter prompt, then vote.

---

## Architecture

The arena renderer now combines mechanic-aware GPU surfaces with a first 3D Bumper Arena blockout shown through a UI viewport. The Rust simulations remain authoritative; typed cues drive heat, paint flow, security scans, boss energy, and the shrinking safe-zone ring. See [the shader graphics engine guideline](docs/SHADER_GRAPHICS_ENGINE.md) and [concept art proposals](docs/concept_art_proposals/README.md).

```text
src/
├── main.rs        # Bevy app setup, CLI/settings bootstrap, pause, & state lifecycle
├── config.rs      # Persistent settings, Game Packs, CLI parser, & Hall of Fame
├── net.rs         # Embedded Axum HTTP/WebSocket server, port fallback, rate limiting, /health
├── state.rs       # GameState enum, Players roster, scoring, Chaos Modifiers, & awards
├── ui.rs          # Couch-readable TV UI (Lobby QR, Intro, Playing, Gallery, 2D Arena, Pause, Final)
├── fx.rs          # Trauma screen shake, confetti particles, & floating reaction badges
├── sfx.rs         # Pure-Rust synthesized retro sound effects (Bevy Decodable)
├── graphics.rs    # Mechanic-aware GPU arena materials and visual-state bridge
└── games/         # 57 pure-Rust Microgame implementations (6 categories) + adversarial fuzz suite
assets/
├── phone.html     # Self-contained mobile web controller (embedded via include_str!)
├── prompts.txt    # 40 customizable "Who's Most Likely To" prompts
└── shaders/       # WESL assets for procedural arena rendering
```

---

## LAN & Firewall Notes
- Ensure your host PC and phones are on the **same WiFi network**.
- Allow inbound TCP traffic on port `8080` (or whichever port you pass via `--port`) in your OS firewall.
- Check server health anytime at `http://localhost:8080/health`.
- On **iOS Safari** over plain HTTP LAN, `DeviceMotionEvent` may be restricted by Apple; **Shake Off** includes a large rapid-tap fallback button so every device can play seamlessly.
