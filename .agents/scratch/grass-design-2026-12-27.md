# Grass: the design to build (2026-12-27)

Rendering only; nothing is built or timed. LOW draws 1920×1080 on the test Mac (M4) and 1440×810 on a GTX 1650.

**Decision.** The ground shader draws dead grass at every distance. Thin straw tufts stand only within 40 m of the outside camera, never in the gun sight. No setting touches grass. A view of nothing but grass should cost 0.10 to 0.18 ms on the M4, 0.06 to 0.09 on a GTX 1650 (DERIVED).

## The picture

LOW, eye 4.5 m up, 25 cm tuft (DERIVED). "Closed" is the share of gaps hidden by standing straw.

| View | What you see |
|---|---|
| 10 m | Bunches of bent straw 24 px tall, strips 2 px wide, over matted straw; none in ruts |
| 30 m | Sparse bunches, 8 px tall |
| 40 m on | Nothing stands, skylines included; pale ground, 74 % closed, 96 % at 100 m |
| Gun sight | Painted ground, 88 % closed at 30 m |

## How it is drawn

- **Ground.** Dead grass is one mask layer of `terrain_blend.wesl`, mixed toward the tufts' mean tone by closed = 1 − e^(−density × width × height × cot(view angle to the surface)); 2 × 0.30 × 0.25 = 0.15. The layer's picture must itself average to matted straw: a bank facing you at 20° closes only 34 %.
- **Tufts.** Opaque strips, placed by a table record in the vertex shader, as small rubble is (`crumbs/draw.rs`), under the existing `terrain_shadowed.wesl`. They take the ground's normal, receive shadows and muzzle light, and cast nothing. Dark roots fade by (1 − closed).
- **Thinning, one law.** Density is min(2, 18/distance) per m², ramped to zero from 24 to 40 m. Each tuft has a rank, shrinks as density falls to it, and goes below two LOW pixels tall. Ends are scattered, so no ring.
- **Strips.** 2 cm wide, never under 2.06 mm per metre of distance (two LOW pixels), turned to the eye. Eight bent strips (three triangles each) to 16 m, six straight ones (one each) beyond. The bend and spare strips fade out from 12 to 16 m.
- **Tiles.** About 100 tiles of 8 m follow the eye, 29 in view. Two shared meshes make two batches. `MeshTag` packs first record and count, so moving uploads no table.
- **View.** A new channel in `render_policy.rs`, drawn by the outside and kill cameras, not the optic.

## The data

| What | When |
|---|---|
| Grass block in `ground_types.ron`, absent where none grows: density, height range, tuft width, tones (`Taste`) | Authored |
| Where: the map's mask, 1.46 m a texel, so strips at least 3 m wide | With the map |
| Tuft table: place, ground height and normal, height, tone, rank; 16 bytes, sorted by rank in each tile; about 1.7 M tufts, 25 MiB (DERIVED, grass on 37 % of the map) | See below |

One pure function builds the table from `HeightGrid::height_at`, the mask and the types. The trial times it: up to 20 ms on the M4, it stays at map load; over that (expected), the map's build step writes it and loading refuses a stale one.

Reach, strip counts and pixel widths are `Resolution` constants. Both meshes get warm-up specimens. `track_prints::reconstruct` replaces the print images, so the grass material must take the new handle.

## Tracks and blast

- **Tracks.** The vertex shader reads the prints' world layer (0.37 m a texel). Each tuft vanishes at its own coverage threshold between 0.1 and 0.5. For 0.50 and 0.725 m tracks none stands inside the rut, and 30 % go in the 37 cm beside it (DERIVED). The ground's closing is multiplied by (1 − footprint), so ruts stay dark. Nothing springs back.
- **Blast, after the trial.** The last four shots bend tufts for about a second, within the existing `ground_blast` reach.

## Settings and fairness

Tufts are the same on every setting, and none stands round an enemy over 40 m away. In a sight, 40 cm grass on your own crest could hide a whole tank at 560 m (DERIVED). War Thunder's makers describe the same fault and offer a switch [1].

## Cost on LOW

- **Pixels: 0.5 to 0.8 ms per million**, full lighting, no MSAA. DERIVED from bevy_grass on a T1200 [2]: 2.94 ms with MSAA, 1.81 without. Drawing blades is 78 %: 2.94 × 0.78 − 1.13 = 1.16 ms, over 1.5 to 2.4 M pixels. A GTX 1650 is about 11 % faster (READ [3]). The same rate on the M4 is ASSUMED.
- **Triangles, M4: 1.1 ms per million** (MEASURED on our trees). On the GTX they are inside the pixel rate.

| View | Triangles | Pixels shaded, 2×2 waste included | ms |
|---|---|---|---|
| M4, all grass | 34,000 | 0.18 M | 0.09–0.14 + 0.04 = **0.13–0.18** |
| Same, hidden ground not shaded (ASSUMED) | 34,000 | 0.12 M extra | 0.06–0.10 + 0.04 = **0.10–0.13** |
| M4, all grass, camera 30° down | 34,000 | 0.23 M | 0.15–0.22 |
| M4, half grass | 10,000–17,000 | 0.06–0.11 M | 0.05–0.11 |
| GTX 1650, all grass | 34,000 | 0.12 M | **0.06–0.09** |

Counts are DERIVED by rasterizing this layout on flat ground. The ground term adds about 0.01 (ASSUMED); more tanks add nothing. Grass may take 0.15 of the shared 0.3 ms; wet ground, puddles and haze keep the rest.

## First trial

1. **A still picture** at LOW pixels, 2 and 3 tufts per m², for the owner, before any Rust.
2. **The ground term**, on a copied map folder with straw strips and one all-grass slope.
3. **Tufts and footprints**, timed on the M4 at LOW, camera 8° down, grass on against off, in mirrored pairs of equal length. Repeat with four times the tufts (0.4 to 0.8 ms expected): twin runs differ by up to 0.08 ms (MEASURED).
4. **The owner drives** through a strip, back along the ruts, then into the sight.

**Kill number: more than 0.15 ms in the all-grass view.** One retry: 1.5 per m², ending at 32 m (22,000 triangles, 0.07 to 0.13 ms, DERIVED). Still over, the tufts go and the painted ground stays.

**Kill by eye:** a ring, paddles or shimmer after one round of fixing.

LOW's promise cannot include grass until a GTX 1650 is timed.

## Review faults, settled

| Fault | Outcome |
|---|---|
| Strips 19 cm wide | Accepted: 2 cm, 40 m. Eight near strips, not twelve: full lighting costs more than the review priced |
| Tents in the sight | Accepted: no tufts there |
| Kill number too loose | Accepted: 0.15. Refused: splitting the other 0.15, which belongs to those designs |
| Special lighting | Accepted: the shared shader |
| Tufts standing in ruts | Accepted: thresholds 0.1 to 0.5 |
| Closing ring; dark banks | Accepted, more simply: no height cut; a straw-coloured layer, not a second coverage number |
| Outer shimmer | Accepted: the thinning law |
| Table computed late | Accepted: the 20 ms rule |

## Rejected

- **Single true blades:** thinner than a pixel beyond 4 m on LOW.
- **Cut-out cards:** shimmer without MSAA, and weaken hidden-surface removal on Apple GPUs [4].
- **Blades by compute:** a second pipeline; vertices are about 4 % of grass cost [2].
- **Sliced far grass:** no published cost found.
- **Places hashed in the shader:** repeats the height law.
- **A grass setting:** players would see different things.

## Sources

1. [War Thunder devblog](https://warthunder.com/en/devblog/current/836)
2. [bevy_grass performance log](https://github.com/GEMI/bevy-grass/blob/b0215ad/docs/performance.md), MEASURED by its author
3. [GTX 1650 against T1200](https://technical.city/en/gpu/GeForce-GTX-1650-vs-Quadro-T1200-mobile)
4. [Apple, WWDC 2020](https://developer.apple.com/videos/play/wwdc2020/10632/)
