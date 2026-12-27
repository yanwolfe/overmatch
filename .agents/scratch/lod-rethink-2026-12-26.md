# Tank models at a distance: the decision, 2026-12-26

## For the owner

**What goes wrong.** To save work, the game swaps each part of a tank for a simpler copy as it gets farther away. The copies keep the shape to a few millimetres, but nothing checks how light falls on them, and the tool that makes them leaves each small face leaning its own way. That is the crumple. Swaps start at 8 metres, so your own tank wears it.

**What will look different.** Hull, turret, gun and fittings are always drawn as built. Only road wheels and track shoes change, farther out (the distances are below), into plainer shapes built from the same measurements: fewer holes and grooves, never crumpled.

**What it costs.** Measured on the M4 on the lowest setting: fourteen T-34s drawn as built add 0.7 milliseconds a frame when they stand near, and nothing that shows at 600 metres.

**Decided by the owner, 2026-12-26,** after comparing both sides on `tmp/art/lod/index.html`: the tank's own model is never reduced; only wheels and track shoes get a plainer far form. The cost is measured before the build. (`detail.html` beside the page keeps every trial and control, for the builder.)

**Still open, and only if the cost passes one millisecond on the lowest setting:** may tanks beyond 100 metres wear one simpler body? It goes to the owner with the measured numbers.

## For the builder

**Decision.** Hull, turret, gun and fittings draw their built mesh at every distance. Road wheels and track shoes get one far form each, built by the tank's own script. Nothing is cut from triangles. The certificate keeps its four fields; no Rust changes.

**Why** (MEASURED on the T-34-85 at 1440 lines, 45°, unless marked)

- Levels appear from 8 m. At the 18 m orbit 141k triangles are drawn as 52k, with 15.2 % of the surface lit over 5° wrong. Only position is certified.
- Near normals on today's triangles remove the false creases (turret level 1: 54 % to 0 %) but leave 4.0 % over 5°. A reducer that weighs normals reaches 0.2 % but moves the surface further and mangles shoe teeth. At coarse counts the built wheel looks best.
- No law at hand prices lighting: the one proposed scored the crumpled turret and the repaired one alike (47.6 and 48.6 mm).
- So a far form is a simpler object, correct in itself, switched when what it omits is under the pixel budget. The body is 68k of the tank's 271k triangles (DERIVED from the glb): it gets none unless step 0 shows one pays.

**Measure first: the one open decision**

0. Frame cost of full bodies. In a copy of the assets, delete every chain from `t_34_85.lod.json` except the road wheels' and `Link#0`: an absent chain draws the source (`src/geometry_lod/certificate.rs:19`), and nothing hashes the certificate. Run thirty T-34s (`OVERMATCH_PROBE_TANKS=30`) on an existing binary, LOW and HIGH, near and `OVERMATCH_PROBE_FAR`, A/B/B/A, and film a slow pan at 100-300 m: a night run.
   - Result (MEASURED 2026-12-27, M4, visible window, 60 s a run, two runs an arm, p50; 28 tanks in view, of which 14 T-34s changed). Near is about 60 to 100 m from the eye. No GTX 1650 figure exists.

     | | Reduced bodies | As built | Difference | Two runs of one arm differ by |
     |---|---|---|---|---|
     | LOW, near | 10.72 ms | 11.45 ms | +0.73 | 0.25 |
     | LOW, 600 m | 8.10 ms | 8.07 ms | -0.03 | 0.12 |
     | HIGH, near | 21.69 ms | 23.18 ms | +1.48 | 0.54 |
     | HIGH, 600 m | 17.12 ms | 17.25 ms | +0.13 | 0.11 |

     Were all thirty T-34s, LOW near would pay 1.0 to 2.1 ms (DERIVED, if the cost is linear).
   - Line: over 1 ms at p50 on LOW, or hulls sparkling more than today, means step 6; otherwise bodies never reduce. Fourteen T-34s stay under it; thirty near ones would pass it. Step 6 starts at about 100 m, so it would not reach most of the near crowd, and at 600 m it has nothing to save.

**Steps, each with its proof**

1. **Far wheel and far shoe for the T-34**, in `tools/tank-modelling/t34_85`: holes closed with the cavity behind them; grooves, bevels and loose pieces omitted; round outlines kept round; normals from the shape; the near mesh's material split. Proof: a column on `tmp/art/lod/index.html` at its real switch size, the normal-weighing reducer at equal triangles as rival, judged by the owner. Report triangles per shoe: with 144 shoes it is the tank's budget (120 assumed; today's chain ends at 270, READ: 0.6 M triangles apart over thirty tanks).
2. **Build.** A `.blend` that declares far forms, in data and not by name, gets one-level chains from them. `scripts/tank/build.py` embeds each, measures two-way deviation on the shipped bytes with the existing proof (`measure.certified_deviation`), writes it as `deviation_mm`, and cuts nothing for that tank. The part-count gate does not apply: a built form omits parts on purpose, and deviation prices their stand-off. Proof: `scripts/tank/test_build.py` refuses a far form with another material split or an unprovable deviation; the T-34's certificate names running-gear chains only.
3. **In play, once.** A labelled clip of the T-34 passing its switch distances, far forms on and off, judged by the owner. Hard swaps stay unless it pops.
4. **The new Tiger** brings its own far wheel and shoe; the old one stays as it is until replaced.
5. **Delete**, in the change that lands the new Tiger.
6. **Only if step 0 crosses its line:** one far body level past about 100 m, cut once per primitive by meshoptimizer 1.3 weighing normals (the trial's column B), no search, certified by the same proof. First proof: identical bytes from the pinned WASM build on two machines.

**Reopened**

- ADR-0033: the headline ("every renderable mesh gets a chain", "no manual LOD steps"), §2 octave grid, §5 search, §7 part-count gate and normals as a diagnostic, "Simplifier choice".
- ADR-0036: §1-2 go with the search. §3: the owner's report meets the re-arm; steps 1 and 3 answer it, once. §4: "an undeviating one is invisible by definition" is false for lighting. §5: Blender collapse retires; meshoptimizer returns only under step 6. §6 stands.

One ADR replaces 0036 once step 3 is judged.

**Deletes**

- From the 3,786 lines of `scripts/lod/` and `scripts/tank/chains.py` (MEASURED): Blender collapse, bisection, directed search, floor probe, chain cache, octave grid, normal diagnostic, their tests.
- The reduced meshes: 520 in the T-34's glb, 167 in the old Tiger's (MEASURED).
- About 15 of the Tiger's 17.9 build minutes (READ).
- Stays: the deviation proof, rung embedding in `scripts/tank/trio.py`, `src/geometry_lod/certificate.rs`.

**Lost, and why**

- *One error in millimetres covering light:* misses the complaint and gives `deviation_mm` three jobs.
- *Every builder takes an allowed error:* pays only on running gear; its laws build the two far forms.
- *Near normals on today's triangles:* castings stay 4-9 % wrong.
- *The normal-weighing reducer everywhere:* best on castings, but nothing says where a differently lit level may appear.
- *Gating normals when cutting:* nothing is cut.
- *Vanishing fittings:* a bare-steel cable takes its colour with it. *Shadows cut at 40 m:* pays by losing shadows. *Triangle gate, tree levels, crossfade:* no measured need.
- *LOW at 1 px:* a taste, judged in step 3.

**Where each far shape takes over**

The gap between the two surfaces is MEASURED by the build; the distances are DERIVED from it at 45°, the part's own radius added. LOW draws three quarters of the screen's lines and allows two pixels where the other presets allow one.

| Part | Gap | 1440 lines | 1080 lines | LOW, 1440 | LOW, 1080 |
|---|---|---|---|---|---|
| T-34-85, road wheel | 46.3 mm | 81 m | 61 m | 31 m | 23 m |
| T-34-85, track | 26.4 mm | 46 m | 35 m | 18 m | 13 m |
| Tiger I, road wheel | 13.1 mm | 23 m | 18 m | 9 m | 6.9 m |
| Tiger I, track | 31.2 mm | 55 m | 41 m | 21 m | 16 m |

At the 18 m orbit (READ, above) the player's own tank would by distance wear far parts on LOW: the track of both tanks at 1080 lines, the T-34-85's at 1440, and the Tiger's wheels at either; the Tiger's wheels at 1080 lines on the other presets as well. The owner decided on 27 December that it does not: the tank a client drives draws its near parts at every distance (#545, ADR-0035).

**What the far shapes save, and what a finer LOW would pay**

MEASURED 2026-12-27: M4, LOW, hidden window, 60 s a run, mean of the runs' p50. The last two rows of the first table and all of the second are one build with both tanks' far shapes; the first two rows are an earlier build.

| Crowd: 28 tanks, the nearest about 61 m from the eye | p50 |
|---|---|
| No far shape of either tank | 16.97 ms |
| The T-34-85's far wheels and shoes | 15.44 ms |
| Both tanks' (LOW as it is) | 14.01 ms |
| Both, but the T-34-85's near track at every distance | 15.40 ms |

| `lod_pixel_budget` on LOW | 2.0, as it is | 1.0 | Difference |
|---|---|---|---|
| The crowd | 14.01 ms | 14.08 ms | +0.07, inside the spread (0.17) |
| Close: six tanks 30 to 36 m from the eye, two at 39 to 42 m | 10.99 ms | 11.80 ms | +0.81 (spreads 0.45 and 0.26) |

At 1.0 LOW's switches move to twice the distance: at 1440 lines the T-34-85's track to 35 m and its wheel to 61 m, the Tiger's to 41 m and 18 m (DERIVED). The price is about 0.1 ms for each tank within some 35 m (DERIVED, 0.81 over eight). A T-34-85 between 35 and 61 m pays for its wheels alone, about 0.07 ms (DERIVED from their triangles; neither scene has one there). Farther out nothing changes.
