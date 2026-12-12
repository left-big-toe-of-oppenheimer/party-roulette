# Party Roulette

A local multiplayer couch party game built in **Rust** with **Bevy 0.20.1** and an embedded **Axum** WebSocket server. One PC drives the TV (HDMI), and up to **12 friends** join instantly from their phone browsers over the same WiFi — **no phone app install required**.

## Highlights
- **27 Built-In Microgames** across 2D physics arenas, reflex challenges, drawing galleries, trivia bluffing, and social voting.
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
| `-r, --rounds <N>` | Rounds per match (`1..=27`) |
| `-w, --windowed` | Start in windowed mode instead of borderless fullscreen |
| `-m, --muted` | Start with sound effects muted |
| `-V, --version` | Print version and exit |
| `-h, --help` | Print CLI help and exit |

---

## Host Keyboard Controls (PC / TV)

| Context | Key | Action |
|---|---|---|
| **Lobby** | `Space` | Start match (requires ≥ 1 connected player) |
| **Lobby** | `Left` / `Right` (or `-` / `+`) | Adjust rounds per match (`1..=27`) |
| **Lobby** | `P` | Cycle Game Pack (`ALL 27` / `2D ARCADE ONLY` / `PARTY & BRAIN ONLY`) |
| **Lobby** | `X` | Toggle Chaos Modifiers (`ON` / `OFF`) |
| **Lobby** | `C` | Remove disconnected `(offline)` players |
| **Intro / Results** | `Space` | Skip countdown |
| **In Match** | `Esc` | Open / close **Pause** overlay (`Space`: Resume, `R`: Return to Lobby) |
| **Anywhere** | `F11` | Toggle Borderless Fullscreen / Windowed |
| **Anywhere** | `M` | Mute / unmute sound effects |

---

## All 27 Microgames

### 2D Graphical Arcade Pack (16 Games — Virtual Thumbstick + Action Button)
1. **Bumper Arena** — Shrinking sumo ring with dash knockback & KOs.
2. **Meteor Dodge** — Dodge escalating red meteors & grab golden stars.
3. **Bomb Pass** — Hot potato tag with a ticking fuse & speed boost.
4. **Laser Arena** — Top-down cover shooter with 4 solid pillars.
5. **King of the Hill** — Territory brawl over a relocating golden Crown Zone (2× solo).
6. **Snake Arena** — Neon lightcycles leaving solid trails.
7. **Coin Rush** — Grab coins & ruby gems, or dash into rivals to steal.
8. **Zombie Tag** — Asymmetric infection chase around cover blocks.
9. **Laser Sweep** — Sweeping full-span laser walls with gaps & ghost `PHASE!`.
10. **Brick Brawl** — Multiplayer Breakout/Pong with paddles & ricocheting balls.
11. **Floor Is Lava** — `5×5` collapsing tile grid with `LEAP!` jump.
12. **Goal Rush** — Arcade soccer with a sliding golden goal box.
13. **Vault Heist** — Sweeping searchlights, corner `SAFE` shadow pads, & cyan gems.
14. **Paint Turf** — Splatoon-style `6×6` turf war with `3×3` `SPLASH!` bursts.
15. **Gravity Well** — Growing black hole orbital survival + energy orbs.
16. **Dodgeball** — Pick up loose balls and launch wall-bouncing throws.

### Party, Reflex & Brain Pack (11 Games)
17. **Red Light, Green Light** (`hold`) — Hold on green, release on red (0.45s fair grace).
18. **Who's Most Likely To** (`vote`) — 40 friendly roast prompts (`assets/prompts.txt`) + animated bar reveal.
19. **Fake News** (`text` + `vote`) — Write convincing lies for bizarre real trivia, then spot the truth.
20. **Color Liar** (`buttons`) — 5-round Stroop ink-color speed test.
21. **Quick Math** (`buttons`) — 5 rapid arithmetic puzzles.
22. **Memory Flash** (`buttons`) — Simon Says 5-color sequence recall.
23. **Higher or Lower** (`buttons`) — 5-turn 1–100 risk & streak betting.
24. **Mind Auction** (`buttons`) — Lowest unique number wins; duplicates cancel out.
25. **Blind Timer** (`hold`) — Hold and release at the exact target time with no clock.
26. **Draw & Vote** (`draw` + `vote`) — Multi-color phone sketch canvas + live TV gallery voting.
27. **Shake Off** (`shake`) — Phone accelerometer frenzy (with tap fallback).

---

## Architecture

```text
src/
├── main.rs        # Bevy app setup, CLI/settings bootstrap, pause, & state lifecycle
├── config.rs      # Persistent settings, Game Packs, CLI parser, & Hall of Fame
├── net.rs         # Embedded Axum HTTP/WebSocket server, port fallback, rate limiting, /health
├── state.rs       # GameState enum, Players roster, scoring, Chaos Modifiers, & awards
├── ui.rs          # Couch-readable TV UI (Lobby QR, Intro, Playing, Gallery, 2D Arena, Pause, Final)
├── fx.rs          # Trauma screen shake, confetti particles, & floating reaction badges
├── sfx.rs         # Pure-Rust synthesized retro sound effects (Bevy Decodable)
└── games/         # 27 pure-Rust Microgame implementations + adversarial fuzz suite
assets/
├── phone.html     # Self-contained mobile web controller (embedded via include_str!)
└── prompts.txt    # 40 customizable "Who's Most Likely To" prompts
```

---

## LAN & Firewall Notes
- Ensure your host PC and phones are on the **same WiFi network**.
- Allow inbound TCP traffic on port `8080` (or whichever port you pass via `--port`) in your OS firewall.
- Check server health anytime at `http://localhost:8080/health`.
- On **iOS Safari** over plain HTTP LAN, `DeviceMotionEvent` may be restricted by Apple; **Shake Off** includes a large rapid-tap fallback button so every device can play seamlessly.
