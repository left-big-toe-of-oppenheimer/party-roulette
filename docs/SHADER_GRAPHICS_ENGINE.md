# GPU Graphics Engine — implementation guideline

## Direction

Party Roulette's rendering should make the arena feel like a readable, reactive toy world. GPU effects are part of the mechanic: they show heat, territory, patrol scans, impact, or boss energy so players can interpret and respond to the scene. The CPU simulation remains authoritative for movement, collisions, scoring, and timers. A shader may visualize those facts, but must not silently decide them.

## Player-facing rules

1. Each effect communicates one gameplay fact and one possible response.
2. Keep players, hazards, and objectives readable at TV distance. Never let bloom, noise, distortion, or transparency conceal a hitbox or warning.
3. Use value and shape cues in addition to hue so states remain legible for color-vision differences.
4. Animate cues early enough to react. A warning needs a stable, recognizable shape before it becomes dangerous.
5. Use one dominant shader effect per arena. Secondary effects must stay quiet.
6. Preserve a graceful fallback: a dim static surface and existing UI geometry should still make the round playable if the custom material fails.

## Engine layers

- **Simulation:** Pure Rust microgame rules and `TvArena` snapshots remain the source of truth.
- **Presentation bridge:** each `Microgame` supplies an optional typed `ArenaVisualCue`; `src/graphics.rs` maps it to a compact uniform block. Lava reports warning position and density, turf reports coverage, Bank Escape reports drone position, and Boss Raid reports core health. Future games should add explicit cues where the shader clarifies a real rule.
- **GPU surface:** `assets/shaders/arena_surface.wesl` renders an animated UI material. Its first effects cover a thermal grid, flowing paint, a security scan, and a boss energy pulse.
- **Geometry layer:** Existing arena rectangles and entities remain above the surface. Later passes can replace selected UI shapes with meshes or instanced particles while keeping the same normalized positions.
- **Asset layer:** Keep shader source in `assets/shaders/`; store authored meshes, textures, and material inputs alongside them. Prefer reusable arena kits and small, high-contrast textures over one-off scenery.

## Effect contracts

| Effect | Shader signal | Mechanic it explains | Player response |
|---|---|---|---|
| Heat field | 5×5 thermal cells, brighter seams, slow pulse | Tiles nearing danger or hot zones | Move to stable/cool cells |
| Ink flow | Moving paint currents and territory edge | Turf ownership and active paint | Paint contested space or route around it |
| Security scan | Drone-centered expanding radar rings | Patrol position and scan reach | Hide, cross between sweeps, or bait a scan |
| Boss energy | Radial core and restrained shock ring | Boss charge/attack phase | Spread, dodge the telegraph, then regroup |
| Shrinking zone | Translucent dashed ring over the 3D boundary | Current safe radius and inward pressure | Stay inside the lit boundary |

The renderer selects effects from `ArenaVisualCue`, not display names. Supply normalized mechanic values such as warning strength, source position, or phase. Do not encode gameplay state solely in shader time or color.

## Performance and compatibility

- Start with fragment materials and a small uniform block. Use GPU particles or compute only when profiling shows a meaningful benefit.
- Avoid per-frame shader recompilation and per-entity material duplication; update uniforms on shared materials or use an explicit per-instance path.
- Keep effect math bounded and deterministic enough to replay visually from a snapshot.
- Add a low-cost path for integrated GPUs: reduce samples, disable expensive post-processing, and preserve flat color cues.
- Treat advanced mesh shaders as an optional later tier. Bevy 0.20 exposes them for advanced users, while standard UI materials already provide a practical route for current arenas.

## Art-to-3D workflow

For each game: create a grayscale layout, a color key frame, a shader-state sheet, and a low-poly blockout. Validate every state at thumbnail size before adding detailed assets. Use the existing concept art proposals as scene briefs, then record the actual uniform/cue contract beside each game implementation.

## First implementation slice

The `ArenaGraphicsPlugin` supplies a shared animated arena surface under the existing playfield geometry. Four games now send typed `ArenaVisualCue` data for heat, ink, scan, and boss energy; other arena games use a restrained default grid. This establishes the GPU material pipeline without replacing the current rules or minigame construction flow.

## Expansion plan

### Phase 1 — Typed mechanic signals *(implemented)*

Add a defaulted cue method to `Microgame`, then opt games into explicit normalized values. Existing games need no changes until their visuals benefit from a shader cue.

### Phase 2 — Shared procedural surface *(implemented)*

Use one shared UI material and WESL asset. Keep the floor, objectives, and player markers above it. Derive animation from gameplay signals and elapsed time, not from game-name guesses.

### Phase 3 — 3D arena vertical slice *(blockout started)*

The Bumper Arena now renders a low-poly circular platform, a ring scaled from the live game radius, corner cushions, directional lighting, and pooled 3D player tokens with facing dots through a Bevy `ViewportNode`. A transparent shader overlay adds dashed motion to the safe-zone boundary and tightens its warning accent as the radius shrinks. Token positions and the ring cue come from the same normalized game state; player names remain as small UI labels. Next, visually validate projection and marker alignment at TV scale before migrating another game.

### Phase 4 — Reusable scene kits

Build kits for the most distinct environments: basalt/lava tiles, rooftop paint court, bank vault, and pirate water. Share player markers, outlines, rim lights, warning projections, and impact effects across kits. Prefer authored meshes and material variants over one-off shaders per game.

### Phase 5 — GPU effects by measured need

Add instanced particles or compute-driven effects for high-count visuals such as paint splashes, meteor trails, and water foam only after profiling the 3D slice. Keep a reduced shader path and static cue fallback for integrated GPUs.

### Phase 6 — Migration gates

For each migrated game, require a parity sheet for objective positions, collision bounds, warning timing, player colors, and camera framing. Migrate one game at a time; the remaining games continue using the existing arena renderer until their 3D kit is ready.
