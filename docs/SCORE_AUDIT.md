# Party Roulette — Complete 57-Game Score Audit & Balance Report

## Target Scoring Standard
To keep multi-round matches competitive and ensure Chaos Modifiers (such as `ComebackBonus = +75` pts, `LeaderBounty = +70` pts, `WinnerTakesAll = +80` jackpot, and `DoublePoints = 2x`) feel impactful without a single round deciding the entire night:

- **Target Round Winner Band:** `160 – 240 pts` (hard soft-ceiling `~260 pts` on a near-perfect run)
- **Active Runner-Up Band:** `60 – 150 pts`
- **Eliminated Early / Non-Participant:** `0 – 40 pts` (strictly non-negative: `>= 0`)
- **Lobby-Size Invariance:** Social & bluffing games must not explode to `500+ pts` in 10–12 player lobbies or starve in 2–3 player lobbies.
- **Role Fairness:** Asymmetric games (e.g. Juggernaut, Zombie Tag) must reward both roles and rotate fairly.

---

## Summary of Fixes Applied (19 Games Rebalanced)

| Game | Category | Issue Found | Before | After |
|---|---|---|---|---|
| **Color Liar** | Reflex & Timing | 5 questions × `30..=100` = up to `500 pts` (2.5× inflated) | `30..=100` / Q (max 500) | `15..=45` / Q (max 225) |
| **Quick Math** | Brain & Trivia | 5 questions × `30..=100` = up to `500 pts` | `30..=100` / Q (max 500) | `15..=45` / Q (max 225) |
| **Odd One Out** | Reflex & Timing | 5 rounds × `30..=100` = up to `500 pts` | `30..=100` / Q (max 500) | `15..=45` / Q (max 225) |
| **Word Scramble** | Brain & Trivia | 5 words × `30..=100` = up to `500 pts` | `30..=100` / Q (max 500) | `15..=45` / Q (max 225) |
| **Capital Quiz** | Brain & Trivia | 5 capitals × `30..=100` = up to `500 pts` | `30..=100` / Q (max 500) | `15..=45` / Q (max 225) |
| **True or False** | Brain & Trivia | 5 facts × `+70` (2x bet) = up to `350 pts` | `+35` / `+70` / `-20` (max 350) | `+25` / `+50` / `-15` (max 250) |
| **Higher or Lower** | Brain & Trivia | 5 turns × `+65` = up to `325 pts` | `+30` / `+65` (max 325) | `+25` / `+50` (max 250) |
| **Mind Auction** | Brain & Trivia | 4 turns × `+80` = up to `320 pts` | `+80` / `+30` (max 320) | `+60` / `+25` (max 240) |
| **Minority Rules** | Social & Creative | 4 turns × `+80` = up to `320 pts` | `+80` / turn (max 320) | `+60` / turn (max 240) |
| **King of the Hill** | Sports & Territory | `26 pts/s` solo × 22s = up to `572 pts` | `26/13 pts/s` (max 572) | `11/6 pts/s` (max 242) |
| **Hot Zones** | Sports & Territory | Gold zone `40 pts/s` × 18s = up to `720 pts` | `+10/+20/+40 pts/s` (max 720) | `+5/+10/+15 pts/s` (max 270) |
| **Bounty Hunter** | Sports & Territory | `22 pts/s` × 20s + `50`/steal = `500+ pts` | `22 pts/s` + `50` steal | `10 pts/s` + `35` steal (~180–240) |
| **Balloon Pop** | Sports & Territory | 8 respawning balloons at `+20/+50` = `450+ pts` | `+20 / +50 / -20` | `+10 / +25 / -10` (~150–230) |
| **Paint Turf** | Sports & Territory | 36 tiles × `10` + `50` = up to `410 pts` | `10`/tile + `50` winner | `6`/tile + `40` winner (max 256) |
| **Juggernaut** (`MeteorTag`) | Action Arena | Runners earned `0 pts` & 4+ players never got a boss turn! | Boss-only `+45`/squash, fixed 6s swap | Dynamic swap (`3–6s`), runners `+8 pts/s` evasion, boss `+35`/squash |
| **Most Likely To** | Social & Creative | Ceiling too low (`110 pts` max) vs arena games | `+60` winner / `+50` majority | `+100` winner / `+65` majority (max 165) |
| **Draw & Vote** | Social & Creative | Ceiling slightly low (`140 pts` max) | `+20` submit / `+80` win / `+40` vote | `+30` submit / `+120` win / `+50` vote (max 200) |
| **Fake News** | Social & Creative | Uncapped `+50 × N` fooled exploded in big lobbies | `+80` truth + `50*N` fooled | `+100` truth + `(40*N).min(120)` (max 220) |
| **Acronym Battle** | Social & Creative | Uncapped `20 + 50*N` starved in 2p, exploded in 12p | `20 + 50*votes` | `30` submit + `80` winner + `(30*votes).min(90)` (max 200) |
| **Quick Draw** | Reflex & Timing | Low ceiling (`140 pts`) with no fastest-draw bonus | `35..=140` | `40..=160` + `+40` fastest bonus (max 200) |

---

## Full 57-Game Audit Matrix

### 1. Action Arena (11 Games)
| # | Game | Scoring Formula | Typical Winner Range | Status |
|---|---|---|---|---|
| 1 | **Bumper Arena** | `4*survived + 45*KOs + 100*(alive)` | `170 – 250` | Balanced |
| 2 | **Laser Arena** | `40 * hits` | `120 – 240` | Balanced |
| 3 | **Bomb Pass** | `4*survived + 20*passes + 100*(alive)` | `170 – 230` | Balanced |
| 4 | **Dodgeball** | `50 * hits` | `150 – 250` | Balanced |
| 5 | **Brick Brawl** | `20/25/50` per brick smashed by owned ball | `120 – 240` | Balanced |
| 6 | **Sword Duel** | `45 * hits` | `135 – 225` | Balanced |
| 7 | **Magnet Brawl** | `5*survived + 100*(alive)` | `180 – 200` | Balanced |
| 8 | **Payload Push** | `75 * deliveries` | `150 – 225` | Balanced |
| 9 | **Ice Rink** | `5*survived + 100*(alive)` | `180 – 200` | Balanced |
| 10 | **Sniper Alley** | `60 * hits` | `120 – 240` | Balanced |
| 11 | **Juggernaut** | `8*evade_secs + 35*squashes` (fair boss rotation) | `140 – 230` | **Fixed & Rebalanced** |

### 2. Survival & Dodge (12 Games)
| # | Game | Scoring Formula | Typical Winner Range | Status |
|---|---|---|---|---|
| 12 | **Meteor Dodge** | `3*survived + 25*stars + 80*(alive)` | `160 – 240` | Balanced |
| 13 | **Snake Arena** | `5*survived + 100*(alive)` | `180 – 200` | Balanced |
| 14 | **Zombie Tag** | `6*human_secs + 45*infections + 80*(human)` | `170 – 230` | Balanced |
| 15 | **Laser Sweep** | `5*survived + 100*(alive)` | `180 – 200` | Balanced |
| 16 | **Floor Is Lava** | `5*survived + 100*(alive)` | `180 – 200` | Balanced |
| 17 | **Gravity Well** | `4*survived + 20*orbs + 100*(alive)` | `180 – 250` | Balanced |
| 18 | **Sawblade Factory** | `5*survived + 100*(alive)` | `180 – 200` | Balanced |
| 19 | **Poison Fog** | `5*survived + 100*(alive)` | `180 – 200` | Balanced |
| 20 | **Crossfire** | `5*survived + 100*(alive)` | `180 – 200` | Balanced |
| 21 | **Quicksand Pit** | `5*survived + 100*(alive)` | `180 – 200` | Balanced |
| 22 | **Electric Fence** | `5*survived + 100*(alive)` | `180 – 200` | Balanced |
| 23 | **Spike Drop** | `5*survived + 100*(alive)` | `180 – 200` | Balanced |

### 3. Sports & Territory (11 Games)
| # | Game | Scoring Formula | Typical Winner Range | Status |
|---|---|---|---|---|
| 24 | **King of the Hill** | `11 pts/s` solo / `6 pts/s` contested (22s) | `150 – 242` | **Rebalanced** |
| 25 | **Coin Rush** | `15`/coin, `50`/gem, `±15` dash steal | `150 – 240` | Balanced |
| 26 | **Goal Rush** | `80 * goals` | `160 – 240` | Balanced |
| 27 | **Vault Heist** | `3*survived + 40*gems + 60*(alive)` | `160 – 240` | Balanced |
| 28 | **Paint Turf** | `6 * tiles + 40*(most_tiles)` | `140 – 220` | **Rebalanced** |
| 29 | **Hot Zones** | `5 / 10 / 15 pts/s` zones (18s) | `160 – 240` | **Rebalanced** |
| 30 | **Air Hockey** | `75 * goals` | `150 – 225` | Balanced |
| 31 | **Gem Delivery** | `80 * deliveries` | `160 – 240` | Balanced |
| 32 | **Checkpoint Race** | `45 * gates` | `135 – 225` | Balanced |
| 33 | **Bounty Hunter** | `10 pts/s` as target + `35` per steal | `160 – 240` | **Rebalanced** |
| 34 | **Balloon Pop** | `+10` cyan / `+25` gold / `-10` red | `150 – 230` | **Rebalanced** |

### 4. Reflex & Timing (11 Games)
| # | Game | Scoring Formula | Typical Winner Range | Status |
|---|---|---|---|---|
| 35 | **Red Light, Green Light** | `100 + 12*held + 50*(best)` alive; `6*held` out | `170 – 240` | Balanced |
| 36 | **Color Liar** | 5× `(45 - 9*t).clamp(15, 45)` | `160 – 225` | **Rebalanced** |
| 37 | **Memory Flash** | `20/step` (5) + `50` finish + `0..=30` speed | `150 – 180` | Balanced |
| 38 | **Blind Timer** | `(120 - 45*err).clamp(10, 120) + 50*(closest)` | `140 – 170` | Balanced |
| 39 | **Shake Off** | `(4*energy).min(150) + 50*(most)` | `160 – 200` | Balanced |
| 40 | **Quick Draw** | `(160 - 90*t).clamp(40, 160) + 40*(fastest)` | `150 – 200` | **Rebalanced** |
| 41 | **Button Mash** | `(3*taps).min(150) + 50*(most)` | `160 – 200` | Balanced |
| 42 | **Odd One Out** | 5× `(45 - 8*t).clamp(15, 45)` | `160 – 225` | **Rebalanced** |
| 43 | **Simon Reverse** | `25/step` (4) + `15..=50` speed | `130 – 150` | Balanced |
| 44 | **Rhythm Tap** | 6 beats × `35` Perfect / `18` Good | `150 – 210` | Balanced |
| 45 | **Don't Blink** | `+40` on gold star / `-20` on decoy (floor 0) | `160 – 240` | Balanced |

### 5. Brain & Trivia (7 Games)
| # | Game | Scoring Formula | Typical Winner Range | Status |
|---|---|---|---|---|
| 46 | **Quick Math** | 5× `(45 - 8*t).clamp(15, 45)` | `160 – 225` | **Rebalanced** |
| 47 | **Higher or Lower** | 5 turns × `+25` safe / `+50` bold | `125 – 225` | **Rebalanced** |
| 48 | **Mind Auction** | 4 turns × `+60` lowest unique / `+25` unique | `120 – 240` | **Rebalanced** |
| 49 | **True or False** | 5 facts × `+25` / `+50` (2x, `-15` miss) | `150 – 250` | **Rebalanced** |
| 50 | **Word Scramble** | 5× `(45 - 8*t).clamp(15, 45)` | `160 – 225` | **Rebalanced** |
| 51 | **Capital Quiz** | 5× `(45 - 8*t).clamp(15, 45)` | `160 – 225` | **Rebalanced** |
| 52 | **Majority Rules** | 4 turns × `+60` majority / `+30` tie | `150 – 240` | Balanced |

### 6. Social & Creative (5 Games)
| # | Game | Scoring Formula | Typical Winner Range | Status |
|---|---|---|---|---|
| 53 | **Who's Most Likely To** | `+100` title winner + `+65` majority voter | `100 – 165` | **Rebalanced** |
| 54 | **Fake News** | `+100` spot truth + `(40*fooled).min(120)` | `140 – 220` | **Rebalanced** |
| 55 | **Draw & Vote** | `+30` submit + `+120` winner + `+50` voter | `150 – 200` | **Rebalanced** |
| 56 | **Minority Rules** | 4 turns × `+60` rarest non-empty choice | `120 – 240` | **Rebalanced** |
| 57 | **Acronym Battle** | `+30` submit + `+80` winner + `(30*votes).min(90)` | `140 – 200` | **Rebalanced** |


---

## 103-Game Automated Timing & Score Balance Audit

Added `games::tests::all_103_games_timing_and_score_balance_audit` in `src/games/mod.rs` to empirically simulate **all 103 microgames** for their full `duration_secs()` with 4 active bots (`BotSkill::Pro`), asserting for every game:
- All 4 players receive non-negative scores (`>= 0`).
- Winner score stays within the unified `~160–240` round-winner band (hard cap `<= 265`) and `> 0`.
- Round duration is within `8.0s..=55.0s` with no instant-wipe (`< 2.0s` early exit with `< 80` pts).

### Key Fixes Applied from the 103-Game Audit
1. **Runaway Score Caps & Normalization (`<= 240–250`)**:
   - `SwordDuel` (`slash_cd = 0.72s`, `hits*35 + parries*10`, cap `240`), `SniperAlley` (`hits*45`, cap `240`), `MeteorTag` / `Juggernaut` (`5.0/s` evasion + `25` squash, cap `240`), `BrickBrawl` (cap `240`), `BombPass` (`(passes*15).min(80)`, cap `240`), `SpotlightStealth` (`gems*35`, cap `240`), `RedLight` (`80 + 10*held + 40 best`, cap `240`), `BumperArena` (cap `240`), `HotZones` (`+4/+7/+11`, cap `240`), and all 6 `pack_sports.rs` games (cap `240`).
2. **Real Gameplay & Timing Bugs Fixed**:
   - **`MagneticPolarity`**: Fixed orb ownership bug where incoming orbs transferred ownership to the victim at `r < 0.24` before impact (making hits impossible); ownership now transfers only on active repel or slow pickup.
   - **`NewtonCradle`**: Added `1.0s` spawn grace shield and placed spawns in safe horizontal gaps between rails to eliminate `< 2.0s` instant-wipes.
   - **`PotionBrewing`**: Added a `2.8s` recipe study phase before unlocking buttons so rounds don't end in `1.5s`.
   - **`ConveyorSort`**: Tuned crate shove impulse (`0.68`) and drag (`1.1`) so a single decisive shove slides crates cleanly into the matching chute.
   - **`AirHockey` & `GoalRush`**: Widened Air Hockey goal mouths (`0.40`) and added a `+20` last-touch possession bonus to eliminate 0-0 deadlocks.
   - **`ReactorMeltdown` / `MeteorShield` / `SinkingShip` / `VortexWhirlpool` / `BilliardBreak` / `TugOfWar` / `TreasureDig`**: Tuned escalation curves, core HP/flood rates, initial suction, and active-play credit so every round has crisp pacing and fair score spread.
   - **`KingHill`**: Labeled the golden crown zone `"HILL"` for TV readability and accurate AI targeting.
3. **Bot AI Coverage (`src/bots.rs`)**:
   - Fixed input schemas for `ShakeOff` (`"shake"`), `DrawVote` (`"drawing"`), `QuickDraw`, and `ButtonMash`.
   - Distinguished player labels from labeled objectives (`HILL`, `BUOY`, `LEAK`, `KRAKEN`, `BOSS`, `GEM`, `CORE`, `NEXT`, `GATE`, `BALL`, `PUCK`, etc.), prevented gold collectibles and `MagneticPolarity` orbs from matching hazard heuristics, added single-target station selection (`PizzaAssembly`, `BankEscape`), and added clockwise track steering for `DriftCircuit`.

Verified with `cargo clippy --all-targets -- -D warnings` (0 warnings) and **6 consecutive full passes** (61/61 tests + 5x 103-game audit stress runs = 618 simulated full rounds, 0 anomalies).
