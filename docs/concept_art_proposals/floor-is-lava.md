# Floor Is Lava — Floating Tile Gauntlet

**Key frame:** A few players leap between a grid of safe stone tiles while one tile tips into the molten pool below. A warning tile is visibly cracked and glowing to make the next collapse obvious.

**Palette:** Charcoal basalt, hot orange and gold lava, cool turquoise safe tiles, and contrasting player colors. Use the orange glow as the main under-light, not as a full-screen haze.

**3D scene:** A compact 5×5 suspended tile platform, with beveled slab edges and visible gaps. Below it, a slow animated lava surface and occasional bubbles create depth. Cracks, a brief upward dust puff, and a downward tile fall communicate state changes.

**Readability:** Keep tile tops broad and flat so the grid remains easy to parse from the elevated camera. A tile's warning state should be distinct from the lava color; use a bright outline plus a simple icon-like crack pattern. Avoid smoke over the playable surface.

**Shader mechanic:** Treat the floor as a thermal map. Safe seams stay cool; warning tiles build a warm edge glow and a slow pulse before collapsing. The signal should follow the tile warning state and leave enough time to jump. The lava underneath can ripple, but must never hide the tile grid.

**Art studies:** tile states (safe, warning, collapsing, gone); jump arc silhouette; full arena camera test.
