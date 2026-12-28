# Grass: the design to build (2026-12-27)

Rendering only. Where straw grows, how far off it stands and what it costs are in `grass-regions-2026-12-27.md`; `src/grass.rs` draws it. LOW draws 1920×1080 on the test Mac (M4) and 1440×810 on a GTX 1650.

**Decision.** The ground shader draws dead grass at every distance. Thin straw tufts stand to 200 m of the outside camera where the straw is tall and to 42 m where it is short, never in the gun sight. No setting touches grass. What decides is the typical view on LOW: at most 0.15 ms.

## The picture

LOW, eye 4.5 m up, 25 cm tuft (DERIVED). "Closed" is the share of gaps hidden by standing straw.

| View | What you see |
|---|---|
| 10 m | Bunches of bent straw 24 px tall, strips 2 px wide, over matted straw; none in ruts |
| 30 m | Sparse bunches, 8 px tall |
| 42 m on | Only tall straw stands, to 200 m; between it pale ground, 74 % closed, 96 % at 100 m |
| Gun sight | Painted ground, 88 % closed at 30 m |

## How it is drawn

- **Ground.** Dead grass is one mask layer of `terrain_blend.wesl`, mixed toward the tufts' mean tone by closed = 1 − e^(−density × width × height × cot(view angle to the surface)); 2 × 0.30 × 0.25 = 0.15. The layer's picture must itself average to matted straw: a bank facing you at 20° closes only 34 %.
- **The mat.** Between the tufts lie lumps of dead grass, a hand to a metre wide, with dark holes; they make the field, and the tufts only finish it. The ground's scan has none: it is evened over 1.5 cm, since its marks would repeat every 2 m, and the map's straw picture starts at 1.46 m a spot. So the scan's own crevices are read once more, 15 times as large, and one noise 0.9 m wide opens the mat more in some places. Both work inside the tone's gain, which keeps its mean, and fade to it by the scan's mips. The cost: one sample and one noise a pixel of grass, about 90 scalar operations (DERIVED, counted in the source), no picture and no binding more.
- **Tufts.** Opaque strips, placed by a table record in the vertex shader, as small rubble is (`crumbs/draw.rs`), under the existing `terrain_shadowed.wesl`. They take the ground's normal, receive shadows and muzzle light, and cast nothing. Dark roots fade by (1 − closed).
- **Thinning, one law.** The share that stands is min(1, 20/distance), ramped to zero from 140 to 200 m for tall straw and from 28 to 42 m for short. Each tuft has a rank, shrinks as density falls to it, and goes below two LOW pixels tall. Ends are scattered, so no ring.
- **Strips.** 2 cm wide, never under 2.06 mm per metre of distance (two LOW pixels), turned to the eye. Eight bent strips (three triangles each) to 16 m, six straight ones (one each) beyond. The bend and spare strips fade out from 12 to 16 m. One edge of a strip is paler than its middle and the other darker, or it reads as folded paper; a second joint would add two vertices to every strip near by.
- **Tiles.** About 100 tiles of 8 m follow the eye, 29 in view. Two shared meshes make two batches. `MeshTag` packs first record and count, so moving uploads no table.
- **View.** A new channel in `render_policy.rs`, drawn by the outside and kill cameras, not the optic.

## The data

| What | When |
|---|---|
| Grass block in `ground_types.ron`, absent where none grows: density, height range, tuft width, tones (`Taste`) | Authored |
| Where: the map's mask, 1.46 m a texel, so strips at least 3 m wide | With the map |
| Tuft table: place, ground height and normal, height, tone, rank; 16 bytes, sorted by rank in each tile; 1.9 M tufts, 30 MB (DERIVED from 1.79 M, MEASURED on the played map with 1.19 short ones a square metre of grass, for the 1.29 it has) | At load, see below |

One pure function builds the table from `HeightGrid::height_at` and the map's picture of its straw, while the game starts. MEASURED on the M4 in three starts: the picture is read in 12 to 14 ms and the tufts are placed in 36, 25 and 32 ms. That is over the 20 ms under which work stays at startup, and it stays there all the same: shipped, the table would be a 30 MB file whose own reading and check take about as long as making it, and which can go stale.

Reach, strip counts and pixel widths are `Resolution` constants. Both meshes get warm-up specimens. `track_prints::reconstruct` replaces the print images, so the grass material must take the new handle.

## Tracks and blast

- **Tracks.** The vertex shader reads the prints' world layer (0.37 m a texel). Each tuft vanishes at its own coverage threshold between 0.1 and 0.5. For 0.50 and 0.725 m tracks none stands inside the rut, and 30 % go in the 37 cm beside it (DERIVED). The ground's closing is multiplied by (1 − footprint), so ruts stay dark. Nothing springs back.
- **Blast, after the trial.** The last four shots bend tufts for about a second, within the existing `ground_blast` reach.

## Settings and fairness

Tufts are the same on every setting, and stand round a tank up to 200 m off for everyone alike. In a sight, 40 cm grass on your own crest could hide a whole tank at 560 m (DERIVED). War Thunder's makers describe the same fault and offer a switch [1].

## Cost on LOW

- **Pixels: 0.5 to 0.8 ms per million**, full lighting, no MSAA. DERIVED from bevy_grass on a T1200 [2]: 2.94 ms with MSAA, 1.81 without. Drawing blades is 78 %: 2.94 × 0.78 − 1.13 = 1.16 ms, over 1.5 to 2.4 M pixels. A GTX 1650 is about 11 % faster (READ [3]). The same rate on the M4 is ASSUMED.
- **Triangles, M4: 1.1 ms per million** (MEASURED on our trees). On the GTX they are inside the pixel rate.

The ground term adds about 0.01 (ASSUMED); more tanks add nothing. Grass may take 0.15 of the shared 0.3 ms; wet ground, puddles and haze keep the rest.

## First trial

1. **A still picture** at LOW pixels, 2 and 3 tufts per m², for the owner, before any Rust.
2. **The ground term**, on a copied map folder with straw strips and one all-grass slope.
3. **Tufts and footprints**, timed on the M4 at LOW, in the typical view and at the foot of the steep bank, grass on against off, in mirrored pairs of equal length. Repeat with four times the tufts: twin runs differ by up to 0.08 ms (MEASURED).
4. **The owner drives** through a strip, back along the ruts, then into the sight.

**Kill number: more than 0.15 ms on LOW in the typical view.** Still over after the regions note's one retry, the tufts go and the painted ground stays.

**Kill by eye:** a ring, paddles or shimmer after one round of fixing.

LOW's promise cannot include grass until a GTX 1650 is timed.

## Review faults, settled

| Fault | Outcome |
|---|---|
| Strips 19 cm wide | Accepted: 2 cm |
| Tents in the sight | Accepted: no tufts there |
| Kill number too loose | Accepted: 0.15. Refused: splitting the other 0.15, which belongs to those designs |
| Special lighting | Accepted: the shared shader |
| Tufts standing in ruts | Accepted: thresholds 0.1 to 0.5 |
| Closing ring; dark banks | Accepted, more simply: no height cut; a straw-coloured layer, not a second coverage number |
| Outer shimmer | Accepted: the thinning law |
| Table computed late | Accepted: made while the game starts; a shipped file costs as much |

## Rejected

- **Single true blades:** thinner than a pixel beyond 4 m on LOW.
- **Cut-out cards:** shimmer without MSAA, and weaken hidden-surface removal on Apple GPUs [4].
- **Blades by compute:** a second pipeline; vertices are about 4 % of grass cost [2].
- **Sliced far grass:** no published cost found.
- **Places hashed in the shader:** repeats the height law.
- **A grass setting:** players would see different things.
- **A picture of flattened tufts for the mat** (8.8 m, as the page's): nearer the page's look, but one more picture and binding for what the scan's crevices give.

## Sources

1. [War Thunder devblog](https://warthunder.com/en/devblog/current/836)
2. [bevy_grass performance log](https://github.com/GEMI/bevy-grass/blob/b0215ad/docs/performance.md), MEASURED by its author
3. [GTX 1650 against T1200](https://technical.city/en/gpu/GeForce-GTX-1650-vs-Quadro-T1200-mobile)
4. [Apple, WWDC 2020](https://developer.apple.com/videos/play/wwdc2020/10632/)
