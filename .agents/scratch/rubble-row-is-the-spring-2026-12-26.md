# Rubble under a track: the ground must remember what it holds (2026-12-26)

Subject: the game's tank driving physics on loose rubble; game state only. The form judged is
`394a5e54c`, unmerged; pinning goes either way. MEASURED: game runs. READ: source. DERIVED: arithmetic, or a small solver model
of parked scenes.

## The owner's decision (2026-12-26)

Run the experiment. And "1-3 cm is practically unnoticable": the hull's height and the returned load explain a result, they do
not pass or fail it. What judges is what a player sees or the server pays: a board lying still under a parked track, how fast
heap pieces fly in a pivot, the heap asleep after stopping, the tick.

## What is wrong

Drive onto a collapsed house and stop. The tank should stand on the rubble at the height its springs give. It settles 1 to 3 cm
lower than on bare ground (MEASURED). Park one track on the end of a roof board: the board shivers at 0.2 m/s and the tank never
comes to rest (MEASURED).

The track presses correctly; the ground under long pieces pushes back wrongly. Each physics step normally starts from the force
the last one found. The engine skips that for a piece touching more than four of the ground's triangles, and a 6.6 m board lies
on about ten (MEASURED). So 32 times a second the ground under it starts from nothing (DERIVED as the cause), and the board
returns about 2 kN, the weight of 200 kg, however hard the track presses (MEASURED). The rest of the belt sinks to carry the
difference.

On the heap, three to five pieces a start lose nine tenths of the missing load (MEASURED). No run recorded what they are. Boards
are likely: in the model they return 0.03 to 0.17 of their load, masonry over 0.9 (DERIVED).

## The truth to state

A contact at rest keeps the force it carried, however many triangles of ground lie under it.

## Recommendation: keep the present form, repair the ground contact

- The engine copy loses its four-triangle condition, which upstream calls "pretty arbitrary" (READ).
- A ground contact point's name includes its triangle (`src/avian_ext/solid_ground.rs`). Today triangles share point names
  (READ), so a new point could take another's force.

**Deletes** a threshold, its documented exception and the planned fourth part. It adds no tuned number. The three added parts
stay: that is the price.

**The player should see** a tank at its sprung height on a collapsed house, and a board lying still under a parked track. Masonry
feels the same: it already returns 0.94 to 0.98 (MEASURED).

**Not cured:** a board on bricks still jumps, at up to 4.9 m/s (MEASURED), until timber breaks (#436). A board lying along a
track still returns 0.2 to 0.3 (DERIVED).

## Where the advisers disagree

- **The cause: forgotten force, or a gap between where the law and the contact measure depth?** Forgotten force. As the hull is
  let down onto the board, the return is already 0.83 with the belt clear of the ground, where that gap is zero, and falls to
  0.28 (MEASURED). The model follows within 0.07 at nine heights, and returns 1.00 once the ground remembers (DERIVED). The gap
  matters only for a board along a track.
- **"Just delete the condition; its cost is unmeasured."** It was measured on 2026-12-02, and rubble got worse: 507 pieces awake
  around the tanks against 194, a 32.0 ms tick against 11.6 (MEASURED). The suspect named then, shared point names, was never
  tested; hence the repair's second half.
- **Should the contact be the spring itself, as the planner proposes?** Not first. While the ground forgets, it returns 0.5 to
  0.8 on boards (DERIVED), under the planner's own 0.9. An earlier spring contact, with an older feed, ran in the game
  (MEASURED):

  | | Spring contact | Today |
  |---|---|---|
  | Fastest heap piece in a pivot, m/s | median 2.06, most 7.36 | 0.65 to 1.16 |
  | Heap asleep after stopping | 0 of 12 starts | 3 of 3 |
  | Board under a parked track, m/s | 0.85 to 0.98 (condition deleted, twice the load) | 0.20 |

  The model shows that last board still. Where they differ, the run wins.
- **Does a low hull prove lost load?** Here it stands lowest where least returns (MEASURED), but sinking pieces lower it too
  (DERIVED). So judge the return.

## What could go wrong

- Driving over rubble gets worse, as on 2026-12-02: that rubble was finer, but the cause was never proved.
- The board keeps bouncing, so its contact points change every step: with only the condition deleted, 29 to 35 % kept a force
  (MEASURED 2026-12-11).
- The heap's losing pieces are not boards.

## The smallest experiment

Today's form against the repair in the existing probe: three starts a scene, six for the shuttle. New readings: each piece's
mass, what it rests on, and its *kept share*, the part of its rests' force held from the step before.

| Scene | Today (MEASURED) | Expected | Kills it |
|---|---|---|---|
| Board by its end: rest | never | within 10 s | never |
| Board by its end: return | 0.21 | 0.9 or more | a reading |
| Heap pivot: return | 0.11 to 0.48 | 0.9 or more | a reading |
| Heap pivot: fastest piece; sleep | 0.65 to 1.16 m/s; 1 to 14 s | the same | over 2 m/s; none in 30 s |
| Box layer: hull height | 0.479 m | 0.47 to 0.49 | a reading |
| Two tanks shuttling: mean tick; most pieces awake | 7.2 to 9.7 ms; 65 to 83 | inside both | median above either |

If the board does not rest with a kept share over two thirds, the spring contact runs next, against this table. If the kept share is
low, the ground still forgets: trace why. If only the shuttle fails, nothing lands until its cause is traced. Main keeps the pin
until then.

Sources, beside this file: `pin-need-verdict-2026-12-25.md`, `contact-continuity-experiment-2026-12-02.md`,
`track-contact-experiments-2026-12-11.md`, `coarse-chunks-look-2026-12-07.md`.
