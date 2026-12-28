# Gun blast, shell burst, hits: how the game would draw them

Subject: the game's visual effects only. Nothing here changes game state (ADR-0014) or grows with distance (ADR-0023).
Draft, 2026-12-28, by `effects`. The page to judge by: `tmp/art/effects/index.html` (not in git). Yan has seen it and said yes (2026-12-28); how the first part gets into the game: `landing-burst.md`.

## What draws all of it
1. **Volumes.** A gas, smoke or earth cloud is simulated once, offline, and stored as 48 moments of a small 3D picture: thickness, glow, share of earth, heat, and light arriving from six sides. The game draws one box per cloud and looks through it, pixel by pixel, until it meets the ground or a hull (the depth the game already copies, `src/scene_depth.rs`). So it is the same cloud from every side and from above, and no edge of it can show where it meets something. A finer noise breaks up its rim. A volume is a shape (braked muzzle, plain muzzle, flash hider, burst on ground, ring along the ground), never a gun. Turned about the upright and mirrored, one serves for many shots.
   The box of each moment is as wide as the cloud was measured to reach (`work/reach.py`); where a cloud outgrows the simulated space it thins out before the edge.
2. **Puffs.** A few small cards, for barrel smoke and what drifts late.
3. **Bits.** Clods, drops, splinters, chips: each flight is one formula from its start, so nothing is stepped or stored per frame. They land; what stays on the ground is the marks' business (#125).
4. **Flash.** A core for a few ms and up to four short lights, which light tank, ground, water and the clouds.
5. **Ground answer.** Ripples, spray, bent grass.
6. **Shimmer** of hot air, in the last pass.

Everything is a function of the time since the event. The machine-gun is the same six at its own energy.

## How others do it, and what we take
Sources and links: `tmp/art/effects/ref/methods.md` (24 pages read, 2026-12-28).

| Trick | Who | Cost they give | We |
|---|---|---|---|
| Baked moving volumes, looked through in the pixel shader, stopped at the scene's depth | 007 First Light, 450+ volumes (SIGGRAPH 2026) | 1.08 to 3.46 ms at 1080p on an RTX 3060; half-size volumes save 80 to 85 % | **take**: true from every side, and the ground ends it where the ground is |
| Coarse volume, finer noise eating into its rim | Guerrilla's clouds (SIGGRAPH 2023) | 2.2 to 4.0 ms at 960x540, card not named | **take** |
| Light baked from six sides | Unity, "multiple AAA games" | about that of a lit card | **take**, kept per voxel instead of per card |
| Half-size picture, laid back by depth | common; Destiny adds a second, farthest layer | 4.59 to 1.71 ms on a GTX 970 (one developer's test) | **take** the first, the second only if edges show |
| Many cards on paths in space | Unity, Unreal, most games | none found | no: a streak seen end-on collapses, and each needs its own book |
| Several baked views, blended | Fortnite's trees | none found | no: no shipped use for moving smoke found; the one artist who built it calls the cost prohibitive |

The one warning: the only figure found for our slowest card, a GTX 1650, is 7.2 ms at 480x270, by a university paper's unoptimised code.

## One law of size
Length grows with the cube root of the energy (the gun's powder, or `ShellBurst.blast_j`), time with it. One taste number per family. The 85 and the 88 differ because their data do.
Fire of a 120 mm gun, filmed: broad for 40 to 160 ms, last scraps at 320 to 360 ms (MEASURED, `ref/sheet-muzzle-behind-dust.jpg`). For the 8.8's powder that is about 110 and 230 ms (DERIVED, taking 8 kg for the 120 mm, not sourced). The page has about 80 and 170 ms, because the brake splits the gas into smaller streams.

## Against a wall or a hull
Today's flash card is cut in a straight line at the shell's axis, on brick, armour and open ground (`tmp/art/bursts/bursts-2026-12-28.png`, by `aiming`); its place is right. Ours starts from the struck face and its normal: flash, fire and cloud stand wholly in front of it, and the look through a volume ends at the face, so no straight cut can show. To be judged on brick and on a hull, in the brightest light.

## What the game hands over
- `ShellBurst { position, blast_j }`. The surface (earth, water, brick, steel), its colour and wetness are read on the client from what lies there, not from the wire.
- The muzzle's place, direction, shape and energy, as the shot carries today.
- **Three muzzle shapes in the data from the start:** brake, plain, flash hider. Today there is no plain one, so the T-34-85's unbraked gun and the DT both fire with a flash hider's small flash (#606, #251). A plain muzzle is one ball straight ahead, no side jets.
- **One wind of the match**, shared with flag and antenna (#594) and weather. It belongs to the match's weather, in `map`'s lane (#544). If step 1 lands first, it brings one constant wind, labelled `StandIn`, in the one place where the match's wind will stand; nothing in the effects knows a wind of its own.

## Cost on LOW (GTX 1650, 1080p, 120 pictures a second = 8.3 ms)
The limit for all effects together: about 1 ms in an ordinary fight, 2 ms in the worst second.
**Not timed on any player's card.** The timing is written and rides along on the next visit to a rented T4 (`tmp/art/effects/work/card/`); then memory and load time in the game.

**Texture reads** (COUNTED on the page at 1080p, in millions a picture; the first version is what the page drew before it was made cheaper):

| What is seen | First version | Now | LOW |
|---|---|---|---|
| own shot from behind the tank: fire, then smoke | 3.2, 7.6 | 1.6, 3.1 | 0.6, 1.1 |
| a gun at 50 m | 4.1 | 1.7 | 0.6 |
| a burst at 50 m, at its largest | 9.3 | 3.4 | 1.2 |
| a burst at 20 m, its smoke filling the picture | 23.8 | 8.2 | 2.8 |
| own gun from the side, close | 26.3 | 10.1 | 3.4 |

If the card reaches a quarter of its rated texture speed (ASSUMED; 93 billion reads a second, half that for volumes), a million reads take about 0.09 ms (DERIVED). An ordinary fight, one's own shot, two guns at 50 m and a burst there, is then about 0.9 ms, on LOW 0.3; the worst line above also about 0.9. The T4 decides.

What made it cheap: thickness and glow in one read; half as many steps, except in fire, which is brief and small; light read again only once enough cloud has gone by; stopping at 92 % cover; fine lumps placed once instead of at every step. A map of empty space was tried and dropped: a step is as long as its cells, so every jump cost the read it saved.
**What costs most is late, thin smoke close to the eye**, not fire and not the burst itself. If the T4 says it is still too much, the second-best is to end the ring of dust at 1 s and gun smoke at 2 s for everybody.

**Memory and disk** (MEASURED for the three volumes on the page, BC5 blocks, Zstandard; light counted at the same rate): 102 MiB on the card, 18 MB on disk; the whole set about 150 MiB and 25 MB (DERIVED). Several shots share one volume. At half size a side: 13 MiB and 3 MB, the set about 19 MiB and 5 MB.

**LOW** draws volumes at half size, the clouds' picture at a third instead of a half, and ten steps instead of fourteen. From behind the tank it can hardly be told apart; close up the fire is softer (`work/out/c4/trade.jpg`).
**What gives way after that, in this order**, each a named setting: `shimmer`; `landing_puffs`; `bits_min_px` (smaller than that is not drawn); `stream_count` round a shot. Never the flash, the fire or how much a cloud hides: a player on LOW must not see through smoke that hides a tank for others.

## Smoke with eight tanks firing
Smoke that hangs is lovely once; in a fight it is what everybody looks through. So a gun's cloud has two parts of its life, the same on every setting: it hides, then it is haze that no longer hides a tank. MEASURED on the page: a burst hides a tank behind it for about 5 s, your own shot blinds the sight for about 2.3 s, a tank that fires at you is hidden for about 1.9 s (what "hides" means, and the table: `landing-burst.md`, section 5). How long each lasts is one taste number each, in seconds for one kilogram of powder. What moves and thins it is the match's wind. The page is longer today: haze until 6 s. To be judged with several guns firing, before step 2.

## Order of landing, and what leaves with it
1. **The burst on earth.** Most gain: today it is a smudge gone by 1.2 s (hosted film, before #596). Brings the volume pass, the bits and the wind. Leaves: the burst flash and the ground part of `impact.rs`.
2. **All guns at once**: brake, plain, flash hider. One law draws every gun today, so moving only the large ones would leave two ways to draw a shot. Leaves: every layer of `muzzle.rs`, `blast_core_a/b`, `flash_core_atlas`, `flash_flames_atlas`, `smoke_atlas`.
3. **Hits by material**: steel, brick, wood, water, snow, for shells and bullets. Leaves: the rest of `impact.rs`, `spark_atlas`, `mg_core`.
4. **Rubble dust** (#431) on the same puffs. Leaves: `rubble_dust.rs`, `impact_dust.png`, and `billboard.rs` with its shader once nothing else uses them.
Tracers, trails and hull marks stay. Each step's warm-up draws its specimen first.

## Not settled
- Where the half-size volume pass sits in Bevy 0.20's renderer: to be read in its source before step 1.
- Not looked at yet: the volumes after the game's own compression, a slope and a hull from very close, and through the gunner's sight just after firing, where the smoke is closest to the eye.
- Border with the marks (#125): agree with `aiming` at step 1.
