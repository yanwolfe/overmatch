# The guns' own blast goes into the game: design of the landing

Subject: the game's visual effects only; nothing here changes game state (ADR-0014) or grows with distance (ADR-0023). By `effects`, 2026-12-29. Follows `landing-burst.md`, whose module, passes, settings and checks it uses. READ means read in the source, not run.

**Answer.**
1. One physical number sizes every shot: **the energy the powder's gas still holds once the shell has left**, `blast.energy_j`. Every shot carries it already, for its sound (READ, `src/guns/blast.rs`). Flash and bang then hang on one number.
2. Three shapes from two new films: *brake* (one stream ahead, two to each side), *plain* (all of it ahead), and *flash hider*, which is the plain film with most of its fire taken away. A third film blows dust off the ground under a low muzzle.
3. **The whole old muzzle drawing goes**, 1,934 lines in one file, and with it the law that sized it, about 1,300 more. No switch.
4. The 2.3 s of a blinded sight is not a rule. It is how long the gas cloud hides, seen from close behind it.
5. **Machine guns are in the same family**, by their own energy: a tenth of the length, a tenth of the time for the flame and a third for the smoke.

## 1. The number
`energy_j = powder x 3.8 MJ/kg - 1.2 x the shell's energy`. Length grows with its cube root and light with the square of the length, as for the burst. Time has two parts: while the gas drives itself it is as fast at every size, so the flame's time grows with the length; from 0.12 s of the film on its heat lifts it, and time grows with the root of the length. A cannon is near size 1 and shows no difference; a machine gun's flame is out before its next round, as on film. Size 1 is 5.8 MJ, the 2.5 kg of powder the film is poured for.

| Round | Gas energy (DERIVED) | Length | Flame's time | Smoke's time |
|---|---|---|---|---|
| 88 mm, explosive and armour-piercing | 5.7 to 5.8 MJ | 1.00 | 1.00 | 1.00 |
| 88 mm, tungsten core | 7.0 MJ | 1.07 | 1.07 | 1.03 |
| 85 mm | 5.9 to 6.0 MJ | 1.01 | 1.01 | 1.00 |
| MG 34 | 7.0 kJ | 0.106 | 0.11 | 0.33 |
| DT | 7.9 kJ | 0.111 | 0.11 | 0.33 |

Today's drawing takes the shell's energy instead. That is the part of the powder's work that did *not* come out as gas.

## 2. The shapes
A gun's file names its muzzle, as today. A shape is a `MuzzleShape`, and `gun::fired` says of each its film, the share of the gas that burns outside the barrel, and the sides it glows on; the numbers are in `blast.ron`.

| Shape | Film | Burns | Guns today |
|---|---|---|---|
| Muzzle brake | brake | 1 | KwK 36 |
| Plain | plain | 1 | S-53, DT (#606: their two stand-ins go) |
| Flash hider | plain | 0.15, a taste | MG 34 |

A hider breaks up the gas so that it cools before it can catch fire; it does not make another cloud. So it needs no film of its own, and an unhidden machine gun flashes brighter than a hidden one without anybody saying so.

## 3. What a shot draws
- **Gas**: fire, then smoke, in the film's own box along the barrel. It lights the world and is lit by it like the burst. A brake's jets lean with the tank.
- **Flash**: a glow at the muzzle, one more on each side of a brake, and one short light. The light casts shadows only where it reaches further than the gun's own tank, and only three do at once, guns and bursts together: those that light most of the view, so the nearest and the largest. That replaces today's rule on cadence. Neither the gas nor its light knows what stands ahead of the muzzle: the light of the burning gas stands 3.7 m ahead, so with a wall nearer than that it shines behind the wall.
- **Dust off the ground**: a low ring, the film `ring`. How much: the ground's erodibility, times how near the muzzle is, measured in lengths of the shot: whole at the ground, nothing at about 4 m for size 1. A machine gun reaches 0.4 m, so it lifts nothing, again with no rule for it. Colour: `terrain_blend::dust_sources`, the soils under the muzzle mixed by share, **dry**, because a gun sweeps the surface where a shell digs.
  `tiger-model`'s `soil()` on `lane/tank-dirt` is READ. It answers what *sticks* to a tank; `dust_sources` beside it answers what *flies*. Same table, same weights by place. I use the second and add none.
- **Shade** under the cloud, as for the burst. It is as deep as the cloud is thick, for bursts too now: one on bare armour, which throws the shell's own soot alone, casts 0.35 of the shade it cast before.

**Not in this landing:** shimmer of hot air (a pass of its own at the end of the picture), bent grass, ripples (no water on the map), wisps from the barrel. `landing-burst.md` had promised the first three for now. Each is a part of its own and none is needed to judge the shot. They are on #621, and that line changes with this landing.

## 4. The blinded sight
The cloud of a gun stands 6 s and thins from the second on (`gas_life.stands_s`, `gas_life.thins_from`). Nothing asks who looks. To shorten it is to shorten the smoke for everybody. MEASURED on the page, over four shots, as the time until half of a tank's outline at 100 m shows again:

| | Through the sight | From behind the tank | A tank that fires at you |
|---|---|---|---|
| Muzzle brake | 2.3 s | never: its smoke goes to both sides | 1.8 s |
| Plain muzzle | 2.2 s | from 0.5 to 1.4 s, when the cloud ahead is at its widest | 1.9 s |
| Coaxial machine gun, long burst | never: its cloud stands beside the line of sight | never | |

**Is that believable?** Trials of the time (READ, second hand):
- 76 mm **without** a brake, light head wind, no dust: a target hidden from the commander for 3.1 to 5.8 s ([US test, May 1944](https://wargaming.info/1998/us-army-1944-firing-test-no1/)).
- Until gunner or commander saw a mark at 1,000 yards again ([US trials of the 17-pounder](https://forums.spacebattles.com/threads/us-firefly-17-pounder-vs-90mm-vs-76mm.285284/)): 17-pounder 3.4 to 3.5 s, 90 mm 2.2 to 3.0 s, 76 mm 0.8 s or less. Which of them had a brake is not said.
- A Tiger's gunner could not see his own shot land under 1,600 yards ([British trials](https://www.tankarchives.com/2023/02/tiger-tiger-burning-bright.html)): about 2 s (DERIVED from the shell's flight).

So 2.2 to 2.3 s lies in the believable range, at its short end for the plain muzzle. The first pour of the plain muzzle did not: 1.2 s, because its film held a quarter of the brake's smoke for the same powder. It is poured again.
The page's sight stands where I put it, the game's where the tank's data says. So it is measured again in the game.

**In the game** (MEASURED: one shot each, a tank at 100 m, pictures 0.1 s apart; how much of the contrast of its outline is left):

| Through the sight | Nothing to see | A fifth shows | Half shows | Nine tenths |
|---|---|---|---|---|
| Muzzle brake | to 1.3 s | 2.1 s | **2.7 s** | 3.9 s |
| Plain muzzle | to 1.3 s | 2.3 s | **2.9 s** | 3.9 s |

That is 0.4 and 0.7 s longer than on the page. The plain film holds a fifth more smoke at 2 s than the page's; the picture's tone curve takes some contrast from what stands behind bright smoke, so the smoke itself is half gone about 0.1 s sooner (DERIVED from how light the picture is). Both times lie within the trials, the plain muzzle's nearer to theirs than the page's was, so nothing was tuned to bring 2.3 s back. From behind the tank, on ground that rises to the target, it stays in view over both clouds. A burst of 1.6 s from the hull and coaxial guns veils the T-34-85's sight and hides nothing; the Tiger's stays clear.

## 5. Machine guns
In the family, because leaving them out keeps the old drawing alive for them: a second way to draw a shot.
- **Every round** flashes, by its own energy.
- **Smoke**: at 14 rounds a second a cloud each would put some 27 in front of the sight. So a mount throws one cloud every 0.3 s at most, as thick as all rounds since the last one. No smoke is lost, only the count. The 0.3 s is a `Resolution`: how finely a belt's smoke is told apart.
- The same share of a round's powder turns to smoke in every gun, so a small cloud is also a thin one.

**How many clouds at once.** Eight tanks that each fire every 7 s, with a burst on earth at the other end, keep about 23 standing; a machine gun that does not stop adds 7, 6 of smoke and 1 of fire alone (DERIVED). The limit goes from 16 to 48, which three such guns all but fill. Past it goes the cloud that will fill least of the player's view from now on: the share of all they can see that it takes up, by how little is seen through it, the most of what its film still has to come. Its age alone does not count. By that a gun's fresh cloud a hundred metres off gives way before the old one in front of the sight, and a new cloud is let in although it starts as a wisp. MEASURED in the game, through the sight, beside 8, 16 and 30 machine guns and 8, 8 and 30 guns that fire all round: the own gun's cloud stands its 6 s, as alone; when the cloud nearest its end went first, it stood 3.5, 0.8 and under 0.1 s. What that costs is in section 7.

## 6. What goes out in the same change
- `src/vfx/muzzle.rs`, all of it. The soil palettes move to `src/vfx/ground.rs`, the warm-up's specimens to `impact.rs` and `blast.rs`, which draw with them.
- `src/guns/muzzle.rs`, all of it: `MuzzleEmission`, `MuzzleLook` and the law. `MuzzleShape` and `MuzzleEnergy` move to `src/guns/blast.rs`. `Round` and `FireShell` lose the field `muzzle`; `blast` says the shape instead of `brake: bool`. Neither crosses the wire (READ), so no pin moves.
- `assets/vfx/muzzle.ron`; 26 of the 27 rows of `presentation.ron`'s `muzzle` block (`soil_shade` serves hits); `flash_core_atlas`, `flash_flames_atlas`, `smoke_atlas`, `blast_core_a/b` and `scripts/vfx/blast_atlas.py`.
- The view-sweep record's "The muzzle law" gets one line that says where the law lives now.

**Stays:** `mg_core`, under the name of what it now is, `glow`, `impact_dust` and the billboards, for hits and rubble, until the third landing.

## 7. Weight
MEASURED, as `make.py` packs them:

| | On the card | On disk |
|---|---|---|
| Earth, wall | 32 and 48 MiB | 5.7 and 7.8 MB |
| Brake, plain, ring | 42, 47 and 14 MiB | 4.7, 7.4 and 2.6 MB |
| All, with the picture of heaps | 185 MiB | 29.1 MB (14.3 before) |

More than `design.md` reckoned with on both (150 MiB, 25 MB), and far from the 100 MB at which I come back to you.
**LOW holds all 185 MiB too** (READ): it looks through the half-size level, but the files are loaded whole. Its own level is an eighth, about 23 MiB. Loading only that is a small change in `film.rs`; I make it if the T4 shows that a 4 GB card runs short.

**What LOW pays, as reckoned before the films were poured.** The clouds' picture is 640 x 360 there, 230,000 points. Readings COUNTED on the page, in millions a picture at 1080p; a million is about 0.09 ms on a GTX 1650 (DERIVED from a quarter of its rated speed, ASSUMED). The game reads about a tenth more.

| Inside one's own smoke, and in view | All at their dearest moment | Spread over their lives |
|---|---|---|
| own gun, the smoke round the eye: some 20 readings a point | 4.4 | 4.4 |
| a burst at 20 m | 4.2 | 2.9 |
| three bursts at 50 m | 5.4 | 3.0 |
| seven guns at 50 m | 4.9 | 3.2 |
| 13 clouds of machine guns | 0.3 | 0.3 |
| the other 23, at 200 m | 1.2 | 0.6 |
| **48 clouds** | **20.4: 2.0 ms** | **14.4: 1.4 ms** |

So the arithmetic just reaches the limit of 2 ms when everything is at its dearest in the same instant. It broke it before (2.4 ms), and the way out is found: **thin smoke is looked through in longer steps**, up to three times, because what a step gets wrong grows with how thick the smoke is. Late smoke round the eye, the dearest thing there is, goes from 7.8 to 4.4 on LOW and from 29 to 14 on High, a late burst to half, and the error against a picture without shortcuts stays the same (3.5 of 100 on LOW, 2.7 on High, with and without). The longer steps come with the wall's landing (`landing-wall.md`), for all clouds.
If the T4 still says no: the dust ring ends at 1 s and gun smoke at 2 s, as agreed.

**Three tanks firing at once, on LOW, with the shipped films.** Readings in millions a picture, COUNTED by the shader's own loop run outside the game over the films as shipped, from the tanks' own sights (3.6 m behind a Tiger's muzzle, 3.1 m behind a T-34-85's) and from 15 m behind the muzzle. Times are DERIVED at 0.09 ms a million; nothing is timed.

| After the shot | 0.1 s | 0.2 s | 0.4 s | 0.7 s | 1 s | 2 s |
|---|---|---|---|---|---|---|
| own brake through the sight, gas | 16.5 | 13.3 | 6.6 | 8.1 | 10.8 | 6.9 |
| own plain muzzle through the sight, gas | 31.8 | 35.7 | 15.9 | 17.3 | 12.2 | 9.1 |
| own ring through the sight | 1.0 | 3.2 | 4.0 | 3.9 | 4.0 | 3.2 |
| own brake and ring from behind the tank | 4.0 | 5.6 | 4.3 | 4.9 | 4.9 | 2.8 |
| two brakes with their rings at 50 m | 0.7 | 1.0 | 0.7 | 0.8 | 0.8 | 0.4 |
| **clouds of all three, brakes, through the sight** | **1.6 ms** | **1.6** | **1.0** | **1.2** | **1.4** | **0.9** |
| **the same, own muzzle plain** | **3.0 ms** | **3.6** | **1.9** | **2.0** | **1.5** | **1.1** |
| **from behind the own tank, brakes** | **0.4 ms** | **0.6** | **0.5** | **0.5** | **0.5** | **0.3** |

To that comes, at every moment a cloud is in view:
- **Laying the picture over the scene**: 4 filtered readings of it and 4 of depth for each of the 2.07 million pixels, one more where there is cloud (LOW has no multisampling). 0.3 ms at the card's rated speed, 1.1 ms at a quarter of it (DERIVED); neighbouring pixels read neighbouring places, so nearer the first.
- **The shade**: a box a ball, three for a brake and one for a plain muzzle, one reading of depth a point. Under 0.05 ms.
- **The flashes' lights**: up to 0.4 s, each with six pictures of what stands within 45 m. About 1 ms a light: DERIVED from 0.9 ms MEASURED on an M4 with some 1.3 such lights alight at a time, by the two cards' rated arithmetic. Three at once are 3 ms, and more than three never cast (`limit.rs`). The old light cost the same a frame for a shorter time. A machine gun's reaches 5 m and casts none, where it used to.

**So the limit of 2 ms holds from 0.4 s on with a brake, from 1 s on with a plain muzzle, and not before**: in the first quarter second it is about 5 ms with brakes and 7 ms through a plain muzzle's sight, of the 8.3 ms a picture has. What is wrong is the line "own gun 4.4" above, which was counted in late smoke: right after the shot the sight looks along the whole of the fire, and fire is looked through in half steps because it was held to be small in the picture. Two things would bring it down, neither judged by eye yet: on LOW, **flash lights without shadows** (3 ms) and **fire in whole steps** (half of its readings, 1.6 ms for the plain muzzle).

## 8. Order of work
1. **Page**: plain muzzle and machine gun. Done.
2. **Films** by `scripts/vfx/cloud/`: `fluid.js` learns several streams and powder that burns in flight. That changes its stamp, so the earth film is made anew and compared with the old one picture by picture. If a player could see a difference, the shipped film's look stays and I say what moved.
3. **Bay**: films by name in the module, gas and ring as new kinds, then the removals. Compiled on hosted machines.
4. Pictures from the game beside the page's; one reviewer; Mac app; hand-back as last time.

`reloading` lands before this and works beside `Round`: main is taken in before the field `muzzle` goes.

**Tests, each for one invariant:** a shot's size follows its gas energy and nothing else; a belt loses no smoke and throws no more than one cloud in 0.3 s; paving under the muzzle gives no dust and the ring has the ground's own colour; past the limit those clouds stand that fill most of the view, and a battle all round leaves the own gun's smoke; the nearest flashes cast the shadows; every film matches its stamp; a stale shot draws nothing.

## Against this design
- **Nothing is timed on a player's card**, and this adds the dearest view there is: your own smoke, close to the eye.
- One film a shape: two shots of one gun differ only by a mirror. The page has the same.
- The plain muzzle and the machine gun have never been judged by eye.
- "Burns 0.15" for a hider and "4 m" for the dust are tastes. No measurement stands behind them.

## 9. What the wall and the true size changed (30 December)
**The guns keep the size the page shows.** The brake's smoke is near the one filmed shot there is (`craters.md`, 3b), so nothing shrinks and `scale.size` stays 1.

**The films** (READ: `fluid.js` as it landed, and the page's pours):

| | Brake | Plain | Ring |
|---|---|---|---|
| Box of the pour, cells of 7 cm | 240 x 104 x 200 | 120 x 120 x 208 | 208 x 40 x 208 |
| Film, voxels a moment | 112 x 48 x 96 | 72 x 72 x 112 | 96 x 24 x 96 |
| Its box at the largest, m | 16.6 x 7.2 x 13.8 | 8.2 x 8.2 x 14.2 | 14.4 x 2.7 x 14.4 |
| Length | 4.2 s | 4.2 s | 3 s |

What `fluid.js` lacks for them, in this order, each with the earth and the wall poured again and compared bit for bit:
1. **Several streams in one step.** `Now` holds one source; a brake has five, which share their pours and differ in place, way and width. A source becomes a list, and earth and wall list one.
2. **A stream.** A ball pushes out from its middle today. A stream pushes one way and spreads.
3. **Grains that carry soot, heat and fuel.** A clod sheds soil alone. A grain of powder sheds all three, more the faster it flies, from a moment on and dying out. This is the powder that burns in flight, and the clods of earth are its case with soil alone.
4. **No face at all**, for a muzzle in the open.

**Do earth and wall stay what they were?** MEASURED, the same card, each step alone on the old scripts, the film before it is packed: with grains that need air, and with clods that shed by numbers of their own, earth is the same **to the bit**. With the list of sources it is not: 0.5 % of its bytes differ, by one step of 255 for the first 0.15 s and more as the flow pulls them apart, and no look through it by more than 4 % of cover. That is what rounding does: nudging every cell by one unit in the last place, with the old scripts, moves 0.5 % too and grows alike.
What did move both films is the noise. A hash by a sine gave other numbers on each card, and with them half to twice the fire of the first tenth of a second; it is one in whole numbers now, and each film's seed is chosen anew, by its fire and smoke against the film that was approved. Earth has 1 to 9 % more smoke and 13 to 16 % more fire than that one, the wall from 4 % more smoke to 6 % less and 2 to 10 % more fire.

**The pressure** is brought to rest by the constant that is there now (100 weighted steps); the page used 100 plain ones for the first 60 ms and 40 after. That was not nothing: a pressure that has not come to rest makes smoke. Poured with the page's steps, the brake has 214 m2 of smoke at 0.6 s and the plain muzzle 188, with ours 182 and 118 (MEASURED). The brake lies 10 to 13 % under the page from 0.6 s on and stays; the plain muzzle's powder gives half as much smoke again (`smoke_per_fuel` 1.7 for 1.1), which puts it 14 % under the page at 0.6 s, within 7 % from 1 to 1.5 s, and a fifth over it at 2 s, when little is left.

**A cloud's end.** Both clouds of a burst outlive their film by three tenths of their life, in which the last picture thins from half its strength. A gun's 6 s with a film of 3.4 s would hold the last picture for 2.6 s. The film becomes 4.2 s long instead, with the same 48 moments, or the sight's 2.3 s would hang on a picture that stands still.

**Jets** are the ground's alone, by the owner's choice of a page that showed earth. A gun's low blast lifts the ring and no jets.

**Pictures**: since captures build their pipelines within the frame, the first shot of a run is drawn whole. The sight's 2.3 s is measured from game pictures 0.1 s apart, at 100 m, on the software renderer. That needs no clock.

**The burst's `reference_j` in `blast.ron` goes from 1.75e6 to 1.60e6.** It is derived from the 8.8 cm shell, whose burst #616 brought from 1.47 to 1.33 MJ, because its casing is 7.5 kg and takes more. The filmed shells the size comes from had casings too, so the shell keeps its measured size and the number moves: 1.33 + 0.27 of flight. The label then reads "leaves 1.3 MJ for the air" and "drawn there at 0.94".

| DERIVED, size on earth / on a wall | Before #616 | After it | With 1.60e6 |
|---|---|---|---|
| 88 mm explosive | 1.00 / 0.94 | 0.97 / 0.91 | 1.00 / 0.94 |
| 85 mm explosive (0.78 kg, not 0.9) | 0.99 / 0.94 | 0.93 / 0.86 | 0.95 / 0.89 |

The guns do not hang on it: their size 1 is 5.8 MJ of gas (section 1). The two papers that quote 1.75 MJ (`landing-burst.md`, `landing-wall.md`) are records of their day and stay.
