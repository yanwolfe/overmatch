# Coarse chunks look (#354), 2026-12-07

Subject: the game's building-destruction model and track physics, game state only. A look-and-feel
prototype for Yan to drive; nothing merges. a local lane branch (bay-1): `fff770f69`,
then `b5c49693e` (bakes, switch), `4d1e39f3d` (heap probe), `30357862b` (probe removed); no law or
strength changed. MEASURED: a run or bake named here; DERIVED: inputs named; READ: another lane's
file or authored data. Files: `coarse-chunks-look-2026-12-07/`.

The switch below lived only on the prototype lane and never reached main; no build reads it. The 0.8 m cut ships as the one bake since 2026-12-10 (`coarse-bake-landing-2026-12-10.md`), so the commands here run the shipped bake whatever bake they name.

## The switch and the bakes
The game reads a bake at run time, so the switch is an env var and one binary pair runs all three:
`OVERMATCH_CONSTRUCTION_BAKE=house_1.pitch-0.5` (or `.pitch-0.8`) loads `house_1.<variant>.construction.ron`
beside house_1's bake (`src/construction.rs`); unset, today's. Server and client must name the same
bake (the map digest folds the bytes read). It covers all 74 village houses (house_1,
`assets/maps/kalinovo/prototypes.ron`, READ), not the hall, trees or proving walls. Walls' `pitch_m`
0.21 → 0.5 / 0.8 m and timber `size_m` 0.15 → 0.357 / 0.571 m (×2.38 / ×3.81, DERIVED; 0.21, 0.15
READ); `keep_share`, `stretch` kept; the committed spec unchanged (`bakes.txt`). Masses are means of
the baked `mass_kg` (`chunk-census.txt`); the roof stops coarsening at 0.5 m: a board is one chunk.

| house_1 | today (0.21 m) | 0.5 m | 0.8 m |
|---|---|---|---|
| chunks / joints (bond area) / anchors, MEASURED | 1077 / 3240 (129.8 m²) / 76 | 201 / 530 (58.8 m²) / 32 | 100 / 245 (41.5 m²) / 24 |
| bytes, MEASURED (the tool's limit 1,000,000, READ) | 920,284 | 162,970 | 83,328 |
| mean chunk mass, DERIVED (chunks, MEASURED): walls / plates / roof | 26.1 (949) / 8.7 (30) / 7.9 (98) kg | 145.5 (170) / 65.1 (4) / 28.7 (27) kg | 343.4 (72) / 130.2 (2) / 29.8 (26) kg |

## The commands
Release build (`--features dev_ui,bitprobe`), no recompile, any directory, while bay-1 keeps this
lane's build and checkout; server first. Pairs: today, 0.5 m, 0.8 m. Every 10 s the server prints
`server_stats`, whose `construction` counts cracked and separated joints and departed chunks.

```
OVERMATCH_SERVER_BIND=127.0.0.1 OVERMATCH_SERVER_STATS_S=10 OVERMATCH_HARNESS=<bay>/.agents/scratch/coarse-chunks-look-2026-12-07/village-spawn.ron <bay>/target/release/overmatch-server
OVERMATCH_SERVER=127.0.0.1:5888 <bay>/target/release/overmatch
OVERMATCH_CONSTRUCTION_BAKE=house_1.pitch-0.5 OVERMATCH_SERVER_BIND=127.0.0.1 OVERMATCH_SERVER_STATS_S=10 OVERMATCH_HARNESS=<bay>/.agents/scratch/coarse-chunks-look-2026-12-07/village-spawn.ron <bay>/target/release/overmatch-server
OVERMATCH_CONSTRUCTION_BAKE=house_1.pitch-0.5 OVERMATCH_SERVER=127.0.0.1:5888 <bay>/target/release/overmatch
OVERMATCH_CONSTRUCTION_BAKE=house_1.pitch-0.8 OVERMATCH_SERVER_BIND=127.0.0.1 OVERMATCH_SERVER_STATS_S=10 OVERMATCH_HARNESS=<bay>/.agents/scratch/coarse-chunks-look-2026-12-07/village-spawn.ron <bay>/target/release/overmatch-server
OVERMATCH_CONSTRUCTION_BAKE=house_1.pitch-0.8 OVERMATCH_SERVER=127.0.0.1:5888 <bay>/target/release/overmatch
```
## Ramming a house down
Every life, the script spawns the tank on the map's spawn point (-440, 120; READ, `level.json`),
facing house_0026 27 m dead ahead (DERIVED; traced at (-440.0, 27.5, 120.0), MEASURED). Bearings
(DERIVED): house_0030 41 m 80° left, house_0028 42 m 96° left, house_0031 74 m 13° left, the hall
(hall_1, today's bake always) 59 m 32° left; house_0027 62 m 14° right, house_0024 59 m 26° right,
house_0023 58 m 32° right, house_0021 77 m 43° right. Hold W (held past the tap window it is full
throttle; a tap sets a cruise notch): the tank meets the wall 20.5 m out at 23.1 km/h, slows to
1.2–1.9 m/s, pushes through and fells the house in every bake (MEASURED, one run each, `run_ram.sh`:
the same pair with the server driving the tank by `village-ram.ron`).

| one ram from the spawn, MEASURED (`ram-table.txt`) | today | 0.5 m | 0.8 m |
|---|---|---|---|
| house_0026 chunks fallen | 920 of 1077 | 154 of 201 | 74 of 100 |
| its loose pieces awake / asleep / frozen, 7 s; 32 s after impact | 789/70/21; 638/94/150 | 106/33/13; 24/0/128 | 18/13/43; 0/0/74 |
| server tick over the 6.3 s after impact: mean, p95 (local, indicative) | 15.6, 20.0 ms | 5.5, 8.4 ms | 3.3, 4.2 ms |

## The smoke
All three pairs passed (MEASURED, `run_smoke.sh`, `smoke.txt`): the client joined, its tank spawned,
and every stats line to 74, 68 and 66 s after the spawn read 0 cracked or separated joints, 0 departed
chunks, 0 loose pieces: every house stood. Every run, today's too, logs a server ERROR at start
(`bevy_extract`, `ClearColor`) and a client `view_clock` WARN at connect. The 0.5 m server listened
at 13.4 s in the smoke (bake loads 6.3 s apart), at 1.3 s in the ram check (MEASURED; not traced).

## The heap check
`c5b10112a`'s probe on rubble_climb's settled house heap, each start nudging the tank. Pivot: drive to
the middle, park, pivot 8 s on neutral steer, brake, wait up to 30 s (READ, the probe). Seeds 0–11,
MEASURED; today READ from the mass-scaling lane's `phase-1.jsonl` (`c0938976d`), equal in every
reading here to this lane's rerun, `heap-today.jsonl` (MEASURED).

| pivot, 12 starts | today | 0.5 m | 0.8 m |
|---|---|---|---|
| heap: loose pieces, mean mass | 454, 27.7 kg | 95, 132.7 kg | 63, 202.8 kg |
| fastest piece, whole start: median, max (m/s); starts over 2 m/s | 10.2, 13.5; 12 | 5.90, 7.77; 12 | 2.74, 10.4; 10 |
| the same in the drive alone; its median mass | 7.50, 12.1; 11; 5.6 kg | 1.67, 2.24; 5; 29.6 kg | 2.06, 7.36; 6; 32.3 kg |
| hull rise in the drive | 0.132 m | 0.200 m | 0.139 m |
| weight in the drive: runs, bump stops, underside on pieces; ground (%) | 73.8, 2.2, 1.6; 22.9 | 80.0, 5.1, 0.1; 15.3 | 83.2, 2.3, 0.2; 18.2 |
| heap asleep after its fall; within 30 s of the stop | 13.1 s; 1 of 12 | 3.3 s; 2 of 12 | 7.4 s; 0 of 12 |
| wall time of the 24-start run (no step time recorded; local, indicative) | 370 s | 149 s | 111 s |

The coarse heaps' fastest pieces are the roof's whole boards (MEASURED): a 29.6 or 32.3 kg board is
the drive's fastest in 10 of 12 starts at 0.5 m and 9 of 12 at 0.8 m (one at 7.36 m/s); at 0.5 m the
whole start's fastest comes in the approach in 11 of 12. The straight case is in `heap-table.txt`.
