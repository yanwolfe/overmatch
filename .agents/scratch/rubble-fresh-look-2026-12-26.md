# Loose rubble under a track: a fresh look (2026-12-26)

Subject: how loose pieces behave under a tank in the game; game state only.

**Since proven:** the held pieces were what trapped the tanks. With every piece let go at 90 s, all four stuck tanks drove off within a second (#504). The branch is on `main`.

## For the owner

**Land the branch as it is, and stop redesigning the contact.**

The stuck tank weighs most. In all four the hull sits dead still at full throttle, six to twelve pieces pressing on it, lifted 20 to 30 cm in two. All four ran main's rule that holds a piece fixed under the tracks. A held piece is a wall to the hull too, and never breaks. The branch's eighteen hosted drives never stood over 1.2 seconds. So it is a second cause, likely that rule's. The repeat should record what the belly presses on, and whether each piece is held.

The plank: the engine's contact gives more the lighter a piece is, and a 30 kg plank is pressed with up to fifty times its weight. Every version that delivers more load moves it more, so ground memory was not the cause: delete both versions. What stays: a parked track's plank slides 20 cm in half a minute.

The throw happens on main too: the tank's rigid nose levers a plank that never snaps. Loose wood has no strength of its own. Build that next.

I am wrong if nine starts on the branch leave a tank standing.

## Evidence

`G` = `tmp/orchestrator/out/rubble-ground-10d0cfdbf`, `T` = `G/rubble-fixtures-today/overmatch/overmatch/tmp/pin-need`, `S` = `tmp/orchestrator/out/shuttle-two-a586a30b6-1537`, `B` = `b877b66da` (the branch), `A` = `a586a30b6`. A label covers every number in its sentence.

### 1. What happens

**Parked plank** (`T/board-end+0-group.jsonl`, steps 440–1360).
- MEASURED: the law asks 11.1–16.0 kN of a 29.6 kg board and 12–18 % arrives (`G/lines.txt:381-385`); the ground's contact starts every step from zero; the far end alternates 3.4 mm every two steps; the pressed end slides 6.6 mm/s toward the hull, 19 cm in 29 s; never rests.
- MEASURED: with ground memory 83–96 % arrives and the ends move 32–136 mm in the last 5 s, against 34 (`G/lines.txt:1-15,181-195,380-394`). On one fixed block (all forms alike) 55–83 % arrives, the pressed end sinks 4–14 mm, the far end floats 7–87 mm, the ends move 70–114 mm, never rests (`G/lines.txt:401-419`).
- DERIVED: contact stiffness is effective mass × ω² at 48 Hz (`vendor/avian3d-0.8.0-overmatch/src/dynamics/solver/plugin.rs:638-646`): 7.4 kg at the board's end gives 672 kN/m a point, so 7.7 kN on two points sinks 5.7 mm, tilts 0.19° and lifts the far end 16 mm. The measured sink follows.

**Throw** (`T/heap-pivot-1.5-group.jsonl`, steps 157–167).
- MEASURED: the same board (29.6 kg, 6.6 m) in all nine starts, 2 mm apart at most (`a2ca4fafa:src/headless_test/track_scorecard/pin_need_probe.rs:32`). Its end, raised 0.74 m, is met at 4 m/s. The tank's rigid faces, which have no bound (`B:src/track/contact/run_face.rs:18,220`), put 34.3 then 30.1 kN on it while the law asked 3 then 36 N; its centre goes from −0.74 to +4.63 m/s upward in three steps and rises 1.7–4.1 m.
- DERIVED: 34 kN on a 0.8 m arm is 330 MPa in a 5 × 20 cm section, against about 40 (`B:.agents/scratch/pin-need-verdict-2026-12-25.md:50`).
- MEASURED: main with the pin throws alike, 3.8–6.5 m/s (`tmp/orchestrator/out/pin-need-b00028bc7/pin-fixtures/overmatch/overmatch/tmp/pin-need/heap-pivot*-shipped.jsonl`). The memory forms' heaps settled otherwise; their missing throw proves nothing.

**Stuck tank** (`S`; a tank row holds place, forward speed and ticks since the pose moved 10 mm, `A:src/net/loadtest.rs:135`).
- MEASURED: four stalls of 119–137 s at full throttle; median forward speed 4e-7 to 2e-4 m/s; pose unmoved for 4178, 3791 and 3707 ticks; the fourth crept 0.28 m.
- MEASURED, against the same tank's other free passes within 0.25 m: main start 6 stands 0.07–0.28 m above 16 of 17; new start 2, 0.19–0.41 m above 18 of 18; new start 4, 0.03–0.09 m above 11 of 13; main start 8 is level (−0.04 to +0.08 m). Tilt is not recorded.
- MEASURED, least over each stall: 6–12 hull-to-piece collider pairs carry load; the belts take at least 55–69 kN from pieces in three (`A:src/net/contact_census.rs:233`).
- READ: both arms run the pin (stage `pin`: `S/shuttle-2/before-6.txt`, `S/shuttle-0/after-2.txt`). A pinned piece has every axis locked and meets the hull as ground; the hull's press is left out of its test (`A:src/track/contact/pin.rs:20-24,50`). A pinned piece, or one it presses, is never asked for strength (`A:src/debris/press.rs:16`).
- MEASURED: the branch forms' 18 hosted drives of this workload (`G/rubble-shuttle-{a,b,c}`, no pin stage): longest stall at throttle 0.4–1.2 s over 36 tank drives; with the pin 4 of 36 stood 119 s or more. DERIVED: chance 0.05 if alike. Confound, MEASURED: that base is 112 commits older; main's hall tank reaches speed 1.1 s sooner.
- So: a second cause, neither the load law nor contact softness; likely the pin locking a piece the hull pushes. **The one reading to take in the traced repeat: what the belly rests on**: per piece the hull presses, the hull's force and the pin's verdict that step. Pinned: the pin's fault, gone with the branch. Free pieces carrying the hull: the throw's cause, which stays. Hull carries nothing: the drive; read belt speed next.

### 2. Truth, law or resolution
- Parked: resolution only. DERIVED: flat on flat ground the plank bears 0.13–0.22 MPa, under spruce's 5.6 (`B:assets/materials/materials.ron:417`); real wood would lie whole and still. No law is wrong.
- Throw, and any hull carried by free pieces: a missing truth. READ: loose timber "carries any press"; a joined piece breaks only on a landing (`B:src/debris/press.rs:13`, `B:src/debris/crumble.rs:4`). #436 waits on this contact decision; the contact's leftovers wait on #436.

### 3. One path
Land `B` as it is; then loose timber's strength (#436, #453).
- Left for the player: the plank's creep; a whole plank flipped. MEASURED: one heap start of nine never rests; one piece reaches 3.0 m/s in a pivot (`G/lines.txt:448,511`).
- Server, MEASURED: shuttle mean tick 6.1–12.4 ms (`G/lines.txt:591`); contact pass 31–57 % under the pin's (that verdict, `:134`); a tank on a plank stays awake, 4.4 against 2.9 ms a tick.
- Deletes, MEASURED: 2502 lines against 1621 added, the pin's 1466 among them; the memory forms (`811093aaa`, `10d0cfdbf`) never land.
- Keep the pin: flickers (#463), 4 of 18 drives stuck. Ground memory: the plank moves more. Spring contact: READ 0.85–0.98 m/s board, heap asleep 0 of 12 (`.agents/scratch/rubble-row-is-the-spring-2026-12-26.md:63-64`). Rows returning no load: a brick would nudge a plank from under a tank.
- Wrong within one hosted run: that shuttle, nine starts, on `B`: a tank standing at throttle past 4 s, or a mean tick over 18.75 ms.

### Not settled
The plank's creep channel, and why it never settles on the block: the recordings hold steps, not substeps. One cheap measurement: both plank scenes with the plank's middle under the track. Rests: a lever on a soft contact. Still moves: the load's dealing is unsteady on a light piece.
