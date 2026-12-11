# Pinning slice 1 (#354), 2026-12-11

Subject: the game's track physics on the loose pieces a building breaks into, game state only.
DESIGN is `pinning-design-2026-12-11.md`, ATTACK `pinning-attack-2026-12-11.md`, EXP
`track-contact-experiments-2026-12-11.md`, BUILD-B `pinned-piece-build-2026-12-07.md`. MEASURED: a
run here. DERIVED: arithmetic here. READ: a cited file. The folder beside this report holds the
probes, their wiring patch, readers and tables.

## Absurd ends, written before the first run

Every fixture starts clear: the run is lowered or driven onto the piece, never spawned pressing
it. Each runs from three nudged starts (0, +0.5, -0.5 mm along world x and z). The kill lines are
DESIGN section 7's; each fixture reads them as below.

**Fixture 1, the parked piece.** The hull is held 0.30 m above its rest over flat ground with the
piece under its right run's middle station, then let down and parked, 4 s from first touch:
(a) house_1's lightest timber held by one end (EXP phase 1), (b) its half, quarter and eighth
(EXP phase 1b; the eighth, 3.7 kg, is the timber cut's lightest shipped piece,
`timber-fracture-design-2026-12-11.md` section 6), each in its own rows, (c) the board on two of
house_1's lightest brick chunks (EXP phase 2), (d) the board of (a) fixed in place of loose, for
the lift. Absurd:
- KL1: a piece judged pinned that, read after the solve, moves other than as its supports do: its
  speed past its supports' by more than its own rest rows' push-out of its sink (7.26/s × sink,
  DERIVED from Avian's 24 Hz, ζ 10 softness, READ `solver/plugin.rs:593, 640`).
- KL2: once the hull is parked, any verdict that changes, or a piece a station bears on judged free.
- KL3: the hull's parked height or pitch over the loose board other than over the fixed board,
  past the parked hull's own step-to-step jitter.
- KL4: any piece past the belt's speed plus 1.25 m/s, read for each material's lightest chunk
  (timber: the board and its half, quarter and eighth; masonry: the brick).
- KL5: at a verdict flip, the hull's vertical momentum stepping by more than one station's law
  over the step (12.4 kN × 31.25 ms = 388 N·s, DERIVED).

**Fixture 2, the chunk on end.** house_1's lightest masonry chunk stood on its smallest face ahead
of the right run, driven onto at the creep. Absurd: the chunk's verdict alternating while it is not
at rest; any speed past the belt's plus 1.25 m/s; the chunk never landing and pinning.

**Fixture 3, BUILD-B's heap probe** (commit `1a072368d`, `soft_run_probe.rs`, rerun on the
pinning tree). Absurd: a fastest piece past the hull's speed plus 1.25 m/s (it read 50.8 and
59.1 m/s, MEASURED there); a rise past the fixed heap's 0.94 m; the heap awake after the tank has
left. Counted beside them: piece-steps free under a footprint, the fast pieces that lie under a
stop, plate or belly, and the pin's stages timed. Cost kill line (DESIGN section 8, proposed):
the pin's mean past 1.6 ms a step for one tank on the house heap.
