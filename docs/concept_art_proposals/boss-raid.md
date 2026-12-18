# Boss Raid — Dreadnought Showdown

**Key frame:** The whole team surrounds a hovering armored dreadnought as it turns to line up a sweeping laser. A damaged armor plate reveals a bright core; players converge on it from separate lanes.

**Palette:** Dark navy metal, electric cyan core light, red-orange attack telegraphs, and bright player colors. Reserve the strongest glow for the boss core and active danger cues.

**3D scene:** A circular hangar floor with segmented armor panels, a few low cover pylons, and a large central boss with a readable front and back. The dreadnought uses broad rotating fins and a central eye so its aim direction is legible even without text.

**Readability:** Scale the boss large without hiding players behind it. Attack warnings should appear on the floor before damage, and the laser should be a crisp beam with a narrow bloom. Keep the core visible during movement.

**Shader mechanic:** The boss core's charge drives a radial energy pulse across the floor. A distinct, stable ring marks the attack radius during the warning window, then fades on release. The shader receives phase and intensity from gameplay state; it does not calculate the attack or hit players.

**Art studies:** boss silhouette rotation; floor telegraph language; damage-state armor panels.
