# Can sleeping rubble be left to the physics engine alone? (#569)

Subject: loose rubble at rest in the game and its server cost; game state only. A price, not a change:
nothing is merged. Arms on `park/rests-once` (`c102d3312`; the last round's probe on top, `5da495819`), base
`d96d6c204`. Three rounds of hosted runs. Every number is MEASURED unless marked DERIVED.

**Verdict: yes, it can go.** None of the three lines is crossed. With enough starts, the scene left open
before (a support shot away) came out level: 48.8 pieces awake against main's 48.6. A contact met one step
late is rare and did no harm in the drive or the ram, so the three failing tests hold a mechanism.

## What was compared
- **Main**: sleep, then our freeze. **E**: the engine's own rule back in the fork, the freeze deleted.
  **EC**: E without the fork's cache of non-touching pairs. E and EC move every piece alike (12
  scenes and 16 parkings bit for bit), so a difference between them in awake pieces is noise.

## Server cost
`perf` profile, the arms in turn on one machine in rotating order, nudged starts. Brackets: lowest and
highest start. ±: one standard error of the paired difference.

| Scene (starts per arm) | Arm | Awake pieces | Mean tick, ms | p99 tick, ms |
|---|---|---|---|---|
| Rams, 100 s (3) | Main | 5.3 [3.9..6.8] | 3.86 [3.71..3.94] | 16.4 [14.0..20.1] |
| | E | 5.5 [5.1..6.1] | 3.78 [3.71..3.89] | 15.8 [13.9..18.4] |
| | EC | 5.0 [5.0..5.1] | 3.86 [3.71..4.13] | 17.5 [12.4..24.6] |
| Parked on rubble, 150 s (3) | Main | 5.7 [2.0..11.5] | 2.65 [1.82..3.21] | 10.5 [6.8..14.9] |
| | E | 5.5 [2.5..11.4] | 2.53 [1.80..3.31] | 10.4 [8.3..13.5] |
| | EC | 5.5 [2.5..11.4] | 2.42 [1.75..3.16] | 10.0 [7.6..12.7] |
| Shuttle over a junction, 150 s (12) | Main | 35.2 [24.9..49.5] | 8.94 [6.12..12.34] | 23.6 [14.6..36.8] |
| | E | 31.6 [13.3..53.5] | 8.33 [5.40..12.19] | 22.9 [14.5..35.3] |
| | EC | 28.5 [13.3..43.3] | 7.28 [5.34..9.28] | 19.3 [14.1..27.9] |

- Shuttle against main: E −3.6 ± 3.7 awake, −0.61 ± 0.53 ms; EC −6.7 ± 4.6 awake, −1.66 ± 0.64 ms. EC's
  larger gain is mostly luck of the drive: on the six drives where E and EC stayed alike to the end, the
  cache's removal alone gave −0.15 ms [−0.37..+0.01].
- With no piece awake the tick is 0.1 to 0.2 ms lower in E and 0.1 to 0.4 ms lower in EC (all starts pooled).

## Heaps under a parked tank (#436, #431): 48 parkings per arm, 25 s each
Never asleep: main 4, E 3. Awake at the end: main 5, E 3. Awake pieces, mean: main 16.6, E 13.7. The
engine's way neither cures nor worsens these heaps. Main itself now shows 4 of 48, not the issues' 5 of 16.
The sandbox yard's blocks were left out.

## A support shot away under a sleeping heap
Half a house's supports go, the rubble settles (13 or 14 pieces on the standing half), then the rest is shot
away. The number of starts and the rule were written down before the run: 96 an arm for a standard error of
about 3.6 (DERIVED; 64 would give 4.5), fresh starts only, three machines, arms in turn.

| Scene (starts per arm) | Awake after, main | Awake after, EC | Difference (± standard error, or chance of such a gap) |
|---|---|---|---|
| Support shot away (96) | 48.6 [6.7..87.2] | 48.8 [6.8..92.6] | +0.2 ± 4.0 |
| Drive (24) | 7.4 [3.6..44.1] | 6.9 [2.5..34.3] | −0.5 (chance 0.81) |
| Burst (8, arm E) | 2.2 [0.9..7.3] | 2.9 [1.3..6.1] | +0.7 (chance 0.50) |
| Loose pieces shot (8, arm E) | 15.7 [7.1..40.1] | 12.4 [3.4..22.7] | −3.3 (chance 0.53) |

- Some of the heap still awake 50 s after the shot: main 37 of 96, EC 38 of 96.
- The earlier 28 against 39 came from 16 starts in which main was unusually quiet. The longer probe changed
  nothing: 8 drives run in both rounds match in every reading, in both arms.
- What kept those 75 heaps awake: the piece most often too fast to rest weighed 34 kg or less in 47 of them,
  touched about three others and twitched at 0.3 to 0.5 m/s (medians). Some 78 pieces stay awake with it.

## What "one step late" costs
Loose pieces at rest, then struck by the tank: the drive (6.2 m/s) and a ram in top gear (12.3 m/s), 24 starts
each. Struck: 1 m/s or more within one step. Pairs that touched (within the 2 cm tolerance) before the blow:

| Scene | Arm | Pairs | Deepest overlap, mm: median, worst | Top speed after, m/s: median, worst |
|---|---|---|---|---|
| Drive | Main | 68 | 0, 84 | 3.2, 7.3 |
| | EC | 235 | 0, 105 | 2.8, 9.6 |
| Ram | Main | 82 | 6, 68 | 4.2, 10.1 |
| | EC | 114 | 4, 85 | 3.5, 10.6 |

- **Met late:** EC 3 of 349 pairs, main 1 of 150, all at the tolerance's edge. None overlapped (19 mm or more
  still between them in EC) and none left faster than what struck it. Before the act, EC's engine missed 3 of
  3,429 touching pairs.
- **Pieces left faster than what struck them** in both arms, none of them in a late pair. In the blow's first
  step, each piece once: drive main 3 of 42, EC 8 of 106 (at most 1.1 and 3.4 m/s faster); ram none.
- Deep overlaps without a contact come from gaps over 2 cm, which neither arm meets in the blow's step.
- **Limit:** main's heap seems to thaw earlier than my rule for "at rest" assumed (all but 4 of its pairs fall in
  a blow's first step), so its sample is cut short and the worst values do not compare evenly. EC's is whole.

## The three lines
1. **A piece asleep over nothing: not seen.** Resting pieces with no chain of touching pieces to fixed matter:
   E and EC 0 ticks, main 1. The tests that take a bare support away pass in E and EC. Woken at the end of the
   last round, 6 of 8,779 pieces sank more than 5 cm in EC (worst 21 cm) and 6 of 9,084 on main (15 cm). Two
   limits: the control, with our support wakes off, showed no hanging piece either, so the unit tests carry
   this line; and one piece in E, in round two, sank 80 cm, though its supports held. Its cause is unknown.
2. **More awake pieces than today: no.** Support scene +0.2 ± 4.0, so a true gap above about 8 pieces is
   unlikely (DERIVED). Elsewhere the differences go both ways, within the noise.
3. **Mean tick worse by more than the spread: no.** E is lower in all three scenes (−0.08, −0.11, −0.61 ms);
   EC is level in one and lower in two (0.00, −0.23, −1.66 ms).

## What would go, what would stay
Counted from the diff, main to EC: +116 −3,329, net −3,213 lines.
- `src/debris/freeze.rs`: 2,087 (723 of code, about 1,100 of tests, the rest comments and blanks). Other
  game code: net −65. Other tests: net −831. Scripts and docs: net −11.
- **The fork, apart:** net −150 lines of code and −69 of notes; its size against the published crate falls
  from 1,247 to 1,085. Stopping at E gives only 12 of those 162.
- Closes #449 and the frozen pieces' exception to ADR-0014. ADR-0041 lines 43-44 need rewording. It also
  closes the way to #379's redesign, which builds on the freeze.
- **Stays:** the support wakes in `src/debris.rs`, and `link_resting_contacts` in `src/avian_ext/island_wake.rs`
  with two lines changed. The engine's way needed no new patch.
- **Three tests fail in E and EC**, #384's witnesses in `src/tests/avian_island_sleep.rs`, left as they
  are: `an_impact_wakes_an_island_that_merges_again_before_the_solver`,
  `a_miss_closed_by_the_last_awake_step_links_the_resting_islands` and
  `an_impulse_on_a_sleeper_meets_its_neighbour_struck_in_the_same_step`. A contact between two resting
  bodies is met one step (31 ms) late. They hold the present mechanism, not a rule of the game: see above, and
  the third needs `SpeculativeCcd`, which no game code uses. A fourth,
  `stationary_miss_retests_when_a_woken_body_moves`, tests the cache itself and goes with it.

**Not measured:** how it feels in play; many tanks at once; late contacts under a burst or a shell hit.
