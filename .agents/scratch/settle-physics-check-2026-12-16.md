# Settle physics check (#445): the premise note's cheap check, 2026-12-16

Subject: the game's building-destruction model, game state only: whether bricks the structure
releases to the physics engine fall. PREMISE is `settle-premise-2026-12-16.md`; its §7 is the check
run here, on main, with no law change, in a throwaway harness that is not kept.

## 1. Lines (PREMISE §6, copied before any run)

**Refuting lines.**
1. A released brick whose rests all stand ends off its bed. Release is then no answer at the chunk
   level, and the hand-off (the gap, the grouping, what a standing cell returns) is read first.
2. Fewer than the 3 bricks over the opening come down: a released group spans it as one rigid
   body. The one-body face is then live, and dividing a departing group at its seams comes first.
3. A piece released in place is still awake 10 s after the wall last moved (the check's window, no
   law number), or the event's tick, bodies included, passes 62.5 ms: cost refutes.
4. Reading 2 counts no pressed dead face in shipped content: the one-body rule is not built. It
   counts some: the rule is built at that level only, against the cost above.

**Absurd ends.** A brick resting whole on two standing bricks ends on the ground. A pier beside the
opening moves. The three bricks over the opening stay up. A piece gains speed from nothing. A wall
no hull touched comes down. A stall. A shipped construction that does not hold at rest. A pressed
face inside one body carries nothing two settles running.

One input moved: the fixture wall placed as a construction carries baked face patches, not the
parts fixture's circular ones, so the law alone releases 39 bricks there, not 41 (MEASURED; the
parts fixture still releases 41 in reading 2). A tick is 31.25 ms, so 62.5 ms is two ticks.

## 2. Verdict

**§5 ("an opening is a departure") is refuted as main hands off, by reading 1, through line 1's
clause.** The release does what §5 says. The static law releases 39 bricks. One tick later, every
released brick on standing rests sits on them 0.9 to 1.0 mm lower, which is its gap. The 3 bricks
over the opening fall to the ground. Then the hand-off fails at what a standing cell returns. The
bound law prices the no-tension cells under the released bricks at 209 to 459 N and 0.14 to
0.72 J a block. The released bricks' resting press spends that price within one to three ticks of
coming to rest, and the frees unzip the wall: 81 cells, 128 bricks released, 78 off their beds,
both piers moved. The price is low because the `κ = 1` StandIn reads the whole press as sideways,
while a no-tension joint holds only friction times a small preload (DERIVED from the account rows
and `holding`). So release is not yet an answer at the chunk level, and the standing cell is read
first: the StandIn's named replacement is the statics of the pressed block on its backing
(`fracture/bound.rs`). In the ram, mortared cells take the debris and the counts are main's.

**The one-body rule:** line 4 builds it at the part level only. Shipped content presses dead faces
between parts and nowhere else, and hall_1 carries 4 to 6 of them from rest through every changed
tick of a ram.

## 3. Reading 1: fall, not release (stepped world)

The `parts::tests::wall` layout (12 courses of 12, running bond) is placed as a construction,
with every seam set to the reading's mortar. It runs in a headless app with the shipped
construction, debris, crumble and contact-transfer sim plugins, offline physics, gravity and a
heightfield bed. It rests 1 s, its 11 hole bricks are worn away, and it steps until every piece
sleeps. Edit profile, one run per seam, plus a second no-tension run for the timing and the bound
law's account.

**Shipped brick seam:** nothing is released, 139 bricks stand and there are 0 pieces. The event
tick is 3.3 ms, 2.2 ms of it structure.

**No-tension seam (#445's case):** 11 stand, 50 are released on their beds and 78 are off their
beds. Off its bed means the centre moved more than 40 mm. Final picture, top course first:
`o` stands, `-` released on its bed, `x` off its bed, blank is the hole.

```
11  x-xxxxxxxx---      5  xx--xxxxxxx--
10  x-xxxxxxxx--       4  ---xxxxxx---
 9  xx-xxxxxxx---      3  o---xxxxx----
 8  xxxxxxxxxx--       2  o---    ---o
 7  xxxxxxxxxx--x      1  oo---   ---oo
 6  xx-xxxxxxx-x       0  oo--    --oo
```

- **Released groups:**
  - The event releases 39 bricks in 26 groups: 19 alone, 4 pairs, and one each of 3, 4 and 5.
  - 23 later departures carry 89 more: 11 alone, 2 pairs, one each of 3, 6 and 10, two of 5,
    three of 7 and two of 12.
  - Splits of released groups make 49 child pieces. The run ends with 81 pieces.
- **Cells the bound law freed after the event:** 81, at ticks 3 to 16 (14, 22, 12, 2, 10, 12, 8
  and 1).
  - The first frees, at tick 3, are 3-cell blocks under released bricks 103 and 108. These are
    shear-out blocks at F 292 N and W 0.43 and 0.54 J. The press closed at 0.027 to 0.030 m/s and
    took 0.69 to 0.77 J.
  - At tick 4 three blocks were freed at F 209 to 459 N and W 0.14 to 0.72 J. They took 0.49 to
    1.10 J, and by the step's end nothing was closing on them (0.000 m/s).
  - The pier cells went at ticks 7 to 10. Falling bricks struck them at up to 0.99 m/s, against
    W of 2.0 to 18.7 J.
- **Timeline:**
  - Tick 2: the 4 released bricks whose rests all stood are 0.9 to 1.0 mm lower. The other 35 are
    1.0 to 5.6 mm lower; free fall over one tick is 4.8 mm (DERIVED).
  - Tick 3: their rests are freed.
  - Tick 8: all 39 bricks of the event are off their beds (38 at the end).
  - Tick 16: the wall's last change.
- **Bodies awake at the end:** 0, at tick 35. That is 1.1 s after the event and 0.6 s after the
  wall's last change.
- **Worst tick:** the event tick, 17.7 and 18.6 ms in two runs (structure 16.1 and 17.0 ms).
- **Energy:** kinetic energy peaks at 179 J at tick 9, against 375 J of work gravity had done by
  then. It never exceeds the work gravity has done.

**Against the lines.**
1. Read at release, the line fires. Bricks 103, 108 and 139 rested on standing rests and ended 42
   to 60 mm from where they were built, and brick 147 ended 39 mm away. Each sat on its rests at
   its gap at tick 2, and the bound law freed those rests at tick 3 under its press. Read at the
   end, the line does not fire: no brick ends off its bed on rests that still stand.
   - Either way the clause applies. The gap held and the event's grouping held. What a standing
     cell returns did not.
2. Not refuted: all 3 bricks over the opening reach the ground.
3. Not refuted: nothing is awake, and the event tick is 18.6 ms.

**Absurd ends:**
- **Reached:** "A pier beside the opening moves." 14 of the 24 pier bricks moved 2 to 33 mm. These
  are the two or three nearest the opening in each course of each pier.
- **Reached in substance:** "A wall no hull touched comes down." 128 of 139 bricks are released.
  Course 4 over the opening dropped about 22 cm, and courses 8 to 11 sank 4 to 8 cm and stand on
  each other as loose bodies. Only the 3 over the opening reached the ground.
- **Not reached:** a brick whole on two standing bricks ends on the ground (none); speed from
  nothing; a stall.

## 4. Reading 2: dead faces (law only, at each cascade's rest)

A dead face is a joint separated with both chunks standing. It counts as pressed if, rebuilt as a
bearing face and read on the resting field it did not carry, it presses past `IDLE` with its
pressure centre inside its hull. The level is between parts, inside one part (chunk-scale sets)
or at the ground. Compression is given as a share of the owner's weight.

- **Fixture (circular patches).** With the shipped seam, nothing is released and there are no dead
  faces. With no tension, 41 bricks are released, as §6 says. That leaves 60 dead joints, all
  inside one part, 8 of them pressed, in 2 sets that settle in 2 passes each.
- **house_1.**
  - At rest it has 2 dead joints, `east/pier_1`–`east/sill_1` and `east/sill_1`–`east/pier_2`,
    both pulling: 0 pressed.
  - Of its 71 removals, 63 rest in 1 tick and 8 cascade over 3 or 4 ticks, as main's 8 do. The
    three that were printed release 18, 18 and 24 chunks.
  - The north gable removals 54 and 58 each leave 2 pressed faces: joints 156 and 213, at 1.7 %
    each. Removal 64 leaves one pulling face. An at-rest face ends pressed in 3 removals.
- **hall_1.**
  - At rest it has 16 dead joints in 12 faces, all between parts, and 6 are pressed. Four carry
    2.4e-5 to 6.6e-4. Two carry 0.74 % and 1.1 %; these lie inside `south/pier_1` and
    `inner_south/pier_0`, between two parts of one pier.
  - Of its 377 removals, 365 rest in 1 tick and 12 in 2.
  - 11 removals each add one dead joint, 8 distinct in all. Two of them are pressed, at 4.4e-6
    and 4.5e-5. §6's "hall_1 presses no opened face again" holds within one settle, not at rest.
  - Every removal keeps the at-rest set pressed: 3 to 7 faces, 6 in 293 removals.

**Line 4:** some faces are pressed, all of them between parts, so the rule is built at that level
only. There are none inside one part and none at the ground. **Absurd end reached on main:** "A
pressed face inside one body carries nothing two settles running." It holds in shipped hall_1, from
rest.

## 5. Reading 3: one ram on main

`ram-hall-gable.json`, held at 20 km/h, lateral 0, dev build, with bay-1 clear. A throwaway print
ran reading 2 after the hall's laws, at a cost of 8 to 22 µs a tick.

| | this run | #442, three starts (SLICE) |
|---|---|---|
| contact speed | 5.41 m/s | |
| cracked joints | 209 | 197 to 250 |
| departed chunks | 74 | 70 to 72 |
| north opening | 8.38 m² | 8.25 to 8.38 m² |
| least forward speed, stall | 0.29 m/s, none | |
| worst tick (structure) | 18.9 ms (10.1 ms) at contact | 14.7 to 16.2 ms (8.6 to 11.5 ms) |
| p99 tick, mean tick | 10.9 ms, 4.7 ms | |
| ticks over budget | 0 | |

The worst tick is above #442's three and its structure within theirs; this is one start.

- **Where the hall's laws ran:** on 33 of the 321 ticks.
- **Dead faces at each of those ticks:**
  - 8 to 15 dead joints, in 5 to 12 faces, all between parts.
  - 4 or 5 of the faces are pressed at every one of those ticks. The most pressed carries 0.97 to
    1.1 %. By its share it is likely the at-rest `inner_south/pier_0` face; the print named no
    joints.
  - None lie inside a part or at the ground.
- **Passes:** 1 at 32 ticks, and 2 at the one tick with a failure.
- **Sizing the rule:**
  - A rule that bears every dead face again at a rebuild would reopen the 1 to 8 that pull. That
    costs one more pass at each of the 33 ticks (DERIVED).
  - A rule that bears only the faces the resting field presses needs no extra pass for them
    (DERIVED).
  - One more pass costs at most what the tick's first pass did. The worst tick would then be at most
    18.9 + 10.1 = 29.0 ms (DERIVED), inside the 31.25 ms tick.

## 6. Clip

There is none. The capture tooling (`dev_capture`, `scripts/debris-lab`) renders map instances
through the offline route, the sandboxes and the networked client. Reading 1's wall is a kind built
in a test, with overridden seams that no map holds, and nothing in the tooling tints chunks by a
test's class. A clip needs that path built first.

## 7. Method

The harnesses lived in the bay's working tree, on main at `d148a88ec`, and were reverted unkept:
`breakage/tests.rs` (reading 1), `fracture/parts` readers and tests (reading 2), and a print in
`evaluate_owner` (reading 3). Numbers are MEASURED unless labelled, and each comes from one run.
Edit-profile times run about 20 % over dev (`Cargo.toml`).
