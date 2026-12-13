# Party Roulette — Next-Generation Physics Minigame Design Blueprint

A curated catalog of **12 new minigame concepts** engineered around deeper, emergent **2D physics** while preserving Party Roulette's core strengths: **couch-readable flat-color visuals**, **zero-install phone controls**, and **balanced `160–240 pt` scoring**.

---

## Architecture Note: Pure-Rust Physics vs `rapier2d`
Party Roulette currently renders arenas via normalized `0.0..=1.0` `TvArena` primitives (`ArenaEntity`, `ArenaRect`). Almost all 12 games below can be built in **pure Rust with zero new heavy dependencies** using a small reusable `src/physics.rs` module (~250 lines) providing:
1. **Circle–Circle & Circle–OBB Impulse Solver** (mass, restitution, angular spin, friction)
2. **Verlet Rope / Spring-Constraint Solver** (3–5 relaxation iterations per fixed `1/60s` step)
3. **2D Force Fields** (gravity wells, vortex curl fields, directional wind cones, shockwave impulses)
4. **Rigid-Body 2D Polygon/Beam Rotation** (moment of inertia, torque `τ = r × F`, angular damping)

*(Optionally, if we later want complex stacked boxes or ragdolls, `rapier2d` can be added behind a single adapter that still outputs `TvArena` entities/rects.)*

---

## 12 New Physics Minigame Concepts

### 1. **Wrecking Chain** *(Verlet Rope + Momentum Transfer)*
- **Concept:** Every player drags a heavy spiked wrecking ball attached to their ship by a 5-segment Verlet chain. Whip around corners to sling your ball into rivals!
- **Phone Controls:** `pad` (thumbstick to steer; `WHIP!` button triggers a short lateral burst that cracks the chain like a whip).
- **Physics Model:** 5-node Verlet rope per player (`pos`, `prev_pos`, distance constraint relaxation ×4). Final node has 3× mass and transfers elastic impulse `(1 + e) * (v_rel · n)` on rival hit.
- **Scoring (`160–240`):** `+40` per ball strike + `+5/s` survival + `+80` survivor bonus.
- **Chaos Synergy:** `SlowMoMode` makes chain-whipping surgical; `TurboMode` turns it into pure slapstick mayhem.

### 2. **Seesaw Cliff** *(Rigid-Body Torque & Center-of-Mass Balance)*
- **Concept:** All players stand on a giant suspended plank balanced on a central fulcrum above lava. Moving shifts the torque `τ = Σ m_i · (x_i - x_pivot)`; tilting too far slides everyone toward the abyss!
- **Phone Controls:** `pad` (left/right movement + `STOMP!` button that temporarily triples your mass for 0.6s to catapult rivals off the far end!).
- **Physics Model:** 1D/2D rotational rigid body (`θ`, `ω`, `I`), static/kinetic Coulomb friction on the tilted surface (`a_slide = g·sin(θ) - μ·g·cos(θ)`), plus falling boulders dropping onto random sides.
- **Scoring (`160–240`):** `5 pts/s` survived + `+100` last-standing / survivor bonus.
- **Chaos Synergy:** `MirrorControls` on a tilting plank is instant couch laughter.

### 3. **Orbital Slingshot** *(N-Body Gravity & Elastic Billiards)*
- **Concept:** Three drifting planets with different masses bend player trajectories. Use slingshot gravity assists to collect orbiting star rings and launch high-speed body-checks into opponents.
- **Phone Controls:** `pad` (thrust vector + `BOOST!` burn with fuel recharge).
- **Physics Model:** Softened inverse-square gravity `F = G·M / (r² + ε²)` summed over 3 moving planets, velocity Verlet integration, and elastic bounce off planetary cores.
- **Scoring (`160–240`):** `+25` per star ring + `+35` per high-speed rival bump.

### 4. **Pinball Panic** *(Multi-Flipper Elastic Kinematics)*
- **Concept:** Players are giant bumper-pucks inside a live neon pinball table with automated spinning bumpers, slingshot rubbers, and player-controlled corner flippers!
- **Phone Controls:** `buttons` or `hold` — left/right flipper triggers (`LEFT FLIP` / `RIGHT FLIP`) to bat incoming golden pinballs into your color goal while knocking rivals into the drain.
- **Physics Model:** Swept circle–capsule collision against rotating flipper arms (adding angular tip velocity `v_tip = ω × r` to ball impulse), high-restitution bumper springs (`e = 1.35`).
- **Scoring (`160–240`):** `+30` per bumper chain + `+60` per goal scored.

### 5. **Tether Tug (Grapple Hook Arena)** *(Spring-Damper Hooke's Law)*
- **Concept:** Shoot grappling tethers at floating crates, arena pillars, or other players! Swing around pillars to build tangential speed, or yank a rival straight into a hazard pit.
- **Phone Controls:** `pad` (aim & move; hold `GRAPPLE` to latch nearest target/pillar and reel in).
- **Physics Model:** Hooke's Law spring-damper `F = -k(|d| - L_0) - c·v_rel` with break-force threshold so tethers snap dramatically under extreme tension.
- **Scoring (`160–240`):** `+50` per pit KO + `+4/s` survival + `+80` alive bonus.

### 6. **Vortex Whirlpool** *(Fluid Drag, Curl Fields & Debris)*
- **Concept:** A swirling ocean whirlpool pulls players and floating wooden planks in a spiral toward the drain. Ride the outer current to gather floating treasure chests, and push rivals into the inner eye.
- **Phone Controls:** `pad` (swim thrust + `SURGE!` burst).
- **Physics Model:** Analytical 2D Rankine vortex velocity field (tangential swirl `v_θ ∝ 1/r` + radial suction `v_r`), quadratic fluid drag `F_d = -c_d |v - v_fluid|(v - v_fluid)`, and buoyant plank collisions.
- **Scoring (`160–240`):** `+25` per chest + `+4/s` survival + `+80` alive bonus.

### 7. **Artillery Island** *(Ballistic Trajectories, Wind & Destructible Crater Grid)*
- **Concept:** Classic Scorched-Earth / Worms micro-brawl! Aim your turret angle and charge shot power to lob explosive shells across a destructible 2D heightmap while wind shifts every 4 seconds.
- **Phone Controls:** `pad` (stick aims turret elevation/direction; hold & release `FIRE!` to charge muzzle velocity).
- **Physics Model:** Projectile kinematics with gravity + dynamic horizontal wind acceleration, 1D/2D heightmap crater carving (`h[x] -= crater_depth(dx)`), and radial blast knockback impulse.
- **Scoring (`160–240`):** `+55` per direct hit / splash damage scaled `15..=55`.

### 8. **Trampoline Royale** *(Spring-Loaded Floors & Air-Juggling)*
- **Concept:** Side-view 2D arena with 4 color-coded spring pads and an overhead ceiling spike strip. Bouncing on a pad compresses the spring and launches you higher — stomp on rivals mid-air to spike them!
- **Phone Controls:** `pad` (air-drift left/right + `SLAM!` downward dive to compress springs harder or meteor-stomp rivals).
- **Physics Model:** Gravity + damped harmonic oscillator springs per pad (`F_spring = -k·Δy - c·v_y`), air-control impulse, and momentum-preserving mid-air elastic stomps.
- **Scoring (`160–240`):** `+45` per mid-air stomp + `+4/s` survival + `+80` alive bonus.

### 9. **Domino Avalanche** *(Chain-Reaction Rigid-Body Knockdown)*
- **Concept:** A giant arena packed with 40 physics-driven standing domino pillars and rolling boulders. Smash into pillars to trigger massive directional chain reactions that topple onto rivals!
- **Phone Controls:** `pad` (move + `RAM!` shoulder-charge).
- **Physics Model:** Oriented 2D domino slabs with tip-over state (`tilt_angle`, `fall_dir`), sweeping impact cones that propagate momentum to neighboring slabs within reach.
- **Scoring (`160–240`):** `+10` per domino toppled in your chain + `+45` per rival crushed.

### 10. **Magnetic Polarity** *(Electromagnetic Dipole Attraction & Repulsion)*
- **Concept:** Every player carries a magnetic charge (`NORTH` red or `SOUTH` blue) that flips on command. Like poles violently repel; opposite poles violently attract — use polarity flips to launch metal puck-bombs into rivals!
- **Phone Controls:** `pad` (steer + `FLIP POLE!` button).
- **Physics Model:** Pairwise dipole force `F_ij = q_i·q_j · k / (r² + ε²)` between all players and 6 charged steel orbs, with velocity clamping for stability.
- **Scoring (`160–240`):** `+50` per steel-orb hit scored via your polarity launch.

### 11. **Pendulum Gauntlet** *(Swinging Harmonic Pendulums & Conveyor Belts)*
- **Concept:** Sprint across a factory floor with opposing conveyor belts while giant overhead pendulums swing back and forth with realistic harmonic speed (slow at peaks, lethal at bottom center).
- **Phone Controls:** `pad` (move + `DIVE!` dash with brief low-profile slide).
- **Physics Model:** Nonlinear pendulum ODE `θ'' = -(g/L)·sin(θ)`, 3D-projected shadow height check (only hits when bob is near bottom of arc!), plus surface velocity addition from conveyor zones.
- **Scoring (`160–240`):** `+40` per checkpoint lap + `+80` survival bonus.

### 12. **Bubble Bumper** *(Soft-Body Inflation & Buoyant Collisions)*
- **Concept:** Holding your action button inflates your elastic bubble (increasing mass, bounce radius, and knockback power — but making you slower and a bigger target for floating needles!).
- **Phone Controls:** `pad` (move + hold `INFLATE!` to grow radius/mass dynamically).
- **Physics Model:** Variable-mass elastic circle physics (`m ∝ r²`), momentum transfer proportional to `m_a / (m_a + m_b)`, and needle puncture check that pops over-inflated players!
- **Scoring (`160–240`):** `+45` per ring-out KO + `+4/s` survival + `+80` alive bonus.

---

## Recommended Implementation Roadmap
1. **Phase A — Shared Physics Core (`src/physics.rs`)**: Implement pure-Rust `RigidCircle`, `VerletChain`, `Spring`, and `ForceField` primitives with deterministic unit tests.
2. **Phase B — First Physics Pack (4 Games)**: Build **Wrecking Chain**, **Seesaw Cliff**, **Orbital Slingshot**, and **Magnetic Polarity** as a new `PhysicsChaos` category (or integrated into `ActionArena` & `SurvivalDodge`).
3. **Phase C — Enhanced `TvArena` Rendering**: Add optional `ArenaLine` (for chains/tethers/lasers) and rotated `ArenaRect` (`angle_rad`) to `TvArena` in `src/ui.rs` so pendulums, seesaws, flippers, and chains render crisply on the TV!
