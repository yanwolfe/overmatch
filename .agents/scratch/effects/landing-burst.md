# The shell burst on earth goes into the game: design of the landing

Subject: the game's visual effects only; nothing here changes game state (ADR-0014) or grows with distance (ADR-0023). By `effects`, 2026-12-28. The look is settled (`tmp/art/effects/index.html`); this says how it gets in. READ means read in a source, not run. Brought up to what was built on 2026-12-29.

**Since then:** size, the lumps, the shade and the earth's film are as `landing-size.md` says; what is said of them here is how they landed first.

**Answer.**
1. One module, `src/vfx/blast.rs`, with one door: *this contact, here, this much energy, this ground, now*. Everything drawn follows from the time since. Guns and hits later add a kind of blast and a film, no second way in.
2. It takes with it every layer of today's earth splash except the scar: 30 data rows and about 230 lines. The solid shot's strike on earth comes along, as the same earth without fire (decided by `overmatch`, 2026-12-28).
3. One volume, two sizes in one file set, block-compressed. wgpu offers that on Windows, Linux and Mac (READ), and this Mac's card made one of the burst's size (TRIED, through a browser). The burst's film takes 55 MiB on the card and 13 MB on disk with both sizes (MEASURED on the files made).
4. The clouds are drawn after the solid scene into a half-size picture and laid back at their own place among the see-through things, so your own muzzle smoke stays in front of a far burst.
5. LOW is a third of the cost and hides the same: never more than 4 points apart in a hundred (MEASURED on the page).
6. A burst hides a tank behind it for about 5 s, not "about a second" as I wrote before. That is what the page draws and Yan approved. It is one number.

## 1. What goes out in the same change
In `src/vfx/impact.rs`: `spawn_burst_flash`; in `spawn_big_splash` the ejecta, the plume, the shock ring and the lingering cloud, with their three materials. In `presentation.ron` and `look.rs`: the 9 `ejecta_`, 15 `splash_`, 3 `burst_flash_` and 2 `plume_` rows and `cloud_lift_m`. Their tests go or move to the new module.

**Stays:** the ground scar (until the marks, #125), and every small or hard-surface read (until the third landing).

**The solid shot** draws the same splash today, so it moves too: one path for thrown earth. Its size follows from its own energy. It is on the page first, because nobody has seen it.

**Which way the earth goes.** The ground's normal is not enough. In the game the ground stops every round dead, so none skips; but nearly every shot at a field arrives flat, so the flat hit is the usual one. One law for both kinds of shell: *the filler pushes along the ground's normal; the round's own energy pushes along the normal and, by the cosine of its angle to the ground, onward.* A flat solid shot throws its earth at about 45 degrees forward; an explosive shell leans by about 8 (DERIVED: 0.27 MJ of its own beside the 1.5 MJ its filler leaves for the air). The cloud leans with its foot flat on the ground, the clods by the same rule.

**Two new facts in the event.** `ImpactSurface::Terrain` carries `arriving`, the round's velocity at the contact, and `blast_j`, the energy of the burst this contact sets off on the spot, 0 for none. Only the ground has them, because only the ground stops every round dead and sets off every armed fuze at once. The authority knows both at the strike; a player's copy reads the velocity from the path it is drawing and the burst from its own round. `Impact` is raised on each machine and never sent, so neither the wire pin nor `PROTOCOL_REV` moves. Then nothing is drawn twice and nothing is guessed from two events at one place: `Impact` on terrain throws the earth and its fire, `ShellBurst` lights the flash, wherever it goes off. In the air, on a wall and on armour the flash is the new one; the rest there stays as today.

## 2. The module
- `Blaster::throw(&Contact, dice)`: place, normal, arriving velocity and energy, blast energy, the ground's colour, damp share and share lifted. A `ShellBurst` throws its flash by itself.
- `throw` draws the event's own dice, works out where each clod lands, and notes the time. After that nothing is written: each picture asks the data and the age. No entity per puff, no ageing system.
- 16 live at once (`Resolution`), the oldest goes first. A new world empties the ring, as `reconstruct_world` does.
- Hidden inside: the film, the clods, the flash's glow, its splinters and one short light, the shade under the cloud, both passes. **Not in this landing:** ripples on water, bent grass and the shimmer of hot air (#621).

## 3. The volume as a shipped file
- Made once by `scripts/vfx/cloud/` (the page's own simulation in a browser, then a packer in Python). A graphics card's arithmetic differs from card to card, so the committed file is the truth, not the run. The stamp names the browser's version, its flags and the card.
- `assets/vfx/clouds/earth.ron` holds times, box sizes and the sha256 of the pour (`earth.js`) and of every picture beside it. A shipped picture that differs is refused at load; a test holds the pour to the stamp. This is the Garage's pattern (`garage/room.rs:367`).
- Six 3D pictures: thickness now and next (BC5), the same with glow for the first 7 of 48 moments (BC5), light from six sides, earth and heat (two BC3), which blocks of 8 hold anything (so that empty ones are stepped over), and one pattern of heaps for all clouds. BC3 rather than BC7, because its fourth channel is packed apart from the other three.
- **Compressed 3D pictures work on all three systems (READ):** wgpu 30 names the feature for DirectX 12 always, for Vulkan and for Metal on a Mac wherever BC works at all; Bevy asks for every feature the card has (`lib.rs:425`) and its KTX2 loader makes a 3D picture from a file with depth. Tried on this Mac: the feature is offered, and a 768 x 480 x 96 picture with two sizes was made and written. The note in `scripts/visuals/volume_ktx2.py` that block codecs have no third dimension is true of its encoder, not of the cards: each layer is packed as a flat picture.
- Uncompressed it would be twice as large for thickness and four times for light. Packing moves thickness by 0.5 of 255 on average (1 in 100 points by 6) and light by 3 (1 in 100 by 20). What that looks like against the unpacked film was not compared on the page; the hosted pictures show it.
- `assets/vfx/` is not under LFS: one line for `assets/vfx/clouds/*.ktx2`. Committed once, at the end.

## 4. Where it draws
1. **The look through the clouds**: a pass of our own after the depth copy (`scene_depth.rs`) and before the see-through things, only when a cloud is in view. Size: half of what the main pass draws, so the render scale counts too.
2. **Laying it back**: one item in Bevy's sorted see-through phase, at the nearest cloud's distance. Clods just before it, glow just after. With MSAA each pixel compares the depth of all its samples, so a hull's edge against smoke stays smooth.

| Where | What happens |
|---|---|
| Tracers | solid in our game, in the depth copy: smoke hides them correctly |
| Old cards (muzzle, dust) | nearer than the nearest cloud: in front of it. Between two clouds that overlap: wrong, until the guns are volumes too |
| Gunner's sight | same camera, so it shows; the near blur runs after it |
| X view, kill cam | show it: same camera. The small corner picture has a layer of its own and does not |
| Haze | the game has none today. When `map` brings it, one call at the cloud's distance |
| Exposure, sun, sky | the same data as the world: `sky.rs` gives sun and sky from six sides, worked out once at start; exposure from the view |
| Hill's shadow | asked once, when the event is thrown, at three heights. Shadows of houses on a cloud: left out |
| Warm-up | no specimen: one drawn by a pass of our own is never counted and would stop the game after 60 s. The pipelines are asked for every frame, as `near_blur.rs:265` does; the rig waits for them, for each MSAA setting |

**Contour lines: closed.** They came from reading the light anew only where the cover had grown enough, and taking the place of the last step for it. Now the cloud is taken to run straight from one reading to the next, and the light is read at the mean place of what is seen between two readings (`look` in `blast_cloud.wesl`, after Engel 2001). MEASURED on the page, the mean difference in lightness from a picture without any shortcut, in points of 100: the approved page 3.4, High 1.8, Low 2.9. By eye no lines on either; at double zoom with the contrast raised, faint upright ribs remain. In the game a second kind showed, a dark seam along a lobe that stands before a gap: one reading served 30 % of cover, and its mean place lay in the gap. At 5 % none is left. MEASURED in the Mac app against a reading at every step, over 16 pictures, the largest thousandth of the error in lightness: 8.4 levels of 255 before, 1.8 now, for a tenth more readings of pictures. A burst with lines in it does not land.

## 5. Settings
One new row, "Smoke": Low or High. The LOW preset takes Low; MEDIUM, HIGH and ULTRA take High.

| | High | Low |
|---|---|---|
| Film | full size | half size |
| Picture of the clouds | half | a third |
| Step | two voxels of its film | two voxels of its film |
| Clods | all, about 750 | those over 3 cm |

Readings of a film for one picture at 1920 x 1080, in millions (MEASURED on the page): High 6 to 18, Low 2 to 5. The dearest is a burst that fills the sight. **Not timed on any card.**

Both sizes are loaded on every setting: the row changes three numbers and reloads nothing.

**What "hides" means.** The share of a tank's outline, 3.7 x 2.8 m at 100 m, that is lost behind cloud. Over half: hidden. Under a quarter: haze. Low must stay within 5 points of High at every moment.

MEASURED on the page, High. Low is within 4 points at every moment.

| Share lost, in % | 0.1 s | 0.3 s | 0.6 s | 1 s | 1.5 s | 2 s | 3 s | 4 s | 6 s |
|---|---|---|---|---|---|---|---|---|---|
| A burst halfway to the tank | 95 | 99 | 100 | 100 | 100 | 100 | 96 | 76 | 25 |
| Own shot, through the sight | 100 | 100 | 100 | 100 | 95 | 75 | 16 | 2 | 1 |
| A tank fires at you | 61 | 92 | 94 | 83 | 66 | 46 | 11 | 1 | 1 |
| The same, from its side | 4 | 14 | 11 | 9 | 5 | 3 | 1 | 0 | 0 |
| Own shot, from behind the tank | 0 | 0 | 0 | 0 | 2 | 2 | 1 | 0 | 0 |

So an explosive shell in front of an enemy is a smoke screen of 5 s, and whoever aims through the sight is blind for 2.3 s after firing. The first comes with this landing. I would let Yan feel both in play rather than ask.

## 6. Data: `assets/vfx/blast.ron`

The file is the list; these are the numbers that decide the look.

| Number | Value | Label |
|---|---|---|
| Energy of the simulated burst | 1.75 MJ | Derived: 1.5 MJ of blast (the filler's energy less what drives the splinters) and own_share of 3.1 MJ of flight |
| Size of earth clouds | 1.0 | Taste, the family's one scale |
| Share of a striking round's energy that throws earth | 0.086 | StandIn: the law of craters is missing. ASSUMED, so that a solid shot throws its earth about half as high as an explosive shell of its bore |
| Clods: fingers, speed, sizes | from the page | Taste; gravity is `presentation.ron`'s |
| Soil's colour, share lifted | `ground_types.ron` | already there |
| Damp soil against its dry dust | 0.42 | `ground_types.ron`, Derived: a fine sandy loam, wet against dry, in visible light (Matthias et al. 2000); paving and mud 1 |
| Lumps that shade each other | 0.6 | Taste |
| Flash: brightness, 3.5 ms, 30 ms | from the page, one of its units of light being 2,980 lux (DERIVED from the two suns) | Taste |
| Time a cloud stands | 12 s for size 1 | Taste |
| Wind | constant | StandIn, until the match's wind (#544) |
| Steps, picture size, 16 at once | | Resolution, in code |

## 7. What `sound` hangs on
Every clod already holds its start, speed, size and the moment it lands, the largest first (`Bit` in `blast.rs`; one formula, `Bit::at`, for the drawing and for the landing). Nobody reads the landings yet, so there is no function for them: `sound` adds its reader, and the earth's density as a row of `ground_types.ron` with its source, in its own landing. The 120 heaviest are 89 % of the thrown mass (DERIVED from the page's sizes); each is over 10 cm.

## 8. Order of work
1. On the page: the solid shot on earth; the page draws from the compressed file, so that what packing costs in looks is seen before the game has it.
2. Volume set, script, shader; the shader through `shader_check.py`. No bay needed.
3. In the bay, the riskiest first: one plain cloud as an item of our own in the see-through phase. Then module, passes, data, removal of the old layers. Compiled on hosted machines.
4. Pictures from the game beside the page's: 20, 150, 600 ms and 2 s at 20 m, 50 m and 500 m through the sight, and one walk round it. To you first.
5. A build for Yan to fire at the ground, with a note that names the two numbers to feel for: 5 s behind a burst, 2.3 s blind in the sight.

**Tests, each for one invariant:** the earth is thrown once for a round that bursts where it lands; size follows energy, never the viewer; a ground that lifts nothing throws nothing; the listed landing lies on the ground and on the drawn flight; a new world is empty; the file set matches its stamp.

## Against this design
- **Not timed on any graphics card.** The rented T4 decides whether the two cuts apply.
- The first custom item in the sorted phase in this repo. If it fails, the clouds are laid over all see-through things, and a far burst covers your own old muzzle smoke until the guns land.
- One volume for every burst: turned and mirrored. Two bursts side by side may look related. A second volume would double the weight.
- A burst at a wall's foot reaches through the wall: the look stops at the wall seen from in front, but the cloud also stands behind it.
