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
A gun's file names its muzzle, as today. A shape is a row in `blast.ron`: a film, the share of the gas that burns outside the barrel, and where the flash glows.

| Shape | Film | Burns | Guns today |
|---|---|---|---|
| Muzzle brake | brake | 1 | KwK 36 |
| Plain | plain | 1 | S-53, DT (#606: their two stand-ins go) |
| Flash hider | plain | 0.15, a taste | MG 34 |

A hider breaks up the gas so that it cools before it can catch fire; it does not make another cloud. So it needs no film of its own, and an unhidden machine gun flashes brighter than a hidden one without anybody saying so.

## 3. What a shot draws
- **Gas**: fire, then smoke, in the film's own box along the barrel. It lights the world and is lit by it like the burst.
- **Flash**: a glow at the muzzle, one more on each side of a brake, and one short light. The light casts shadows only where it reaches further than the gun's own tank. That replaces today's rule on cadence.
- **Dust off the ground**: a low ring, the film `ring`. How much: the ground's erodibility, times how near the muzzle is, measured in lengths of the shot: whole at the ground, nothing at about 4 m for size 1. A machine gun reaches 0.4 m, so it lifts nothing, again with no rule for it. Colour: `terrain_blend::dust_sources`, the soils under the muzzle mixed by share, **dry**, because a gun sweeps the surface where a shell digs.
  `tiger-model`'s `soil()` on `lane/tank-dirt` is READ. It answers what *sticks* to a tank; `dust_sources` beside it answers what *flies*. Same table, same weights by place. I use the second and add none.
- **Shade** under the cloud, as for the burst.

**Not in this landing:** shimmer of hot air (a pass of its own at the end of the picture), bent grass, ripples (no water on the map), wisps from the barrel. `landing-burst.md` had promised the first three for now. Each is a part of its own and none is needed to judge the shot. They are on #621, and that line changes with this landing.

## 4. The blinded sight
The cloud of a gun stands 6 s and thins from the second on (`gun.stands_s`, `gun.thins_from`). Nothing asks who looks. To shorten it is to shorten the smoke for everybody. MEASURED on the page, over four shots, as the time until half of a tank's outline at 100 m shows again:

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
The page's sight stands where I put it, the game's where the tank's data says. So I measure it again in the game and report the number, whatever it is.

## 5. Machine guns
In the family, because leaving them out keeps the old drawing alive for them: a second way to draw a shot.
- **Every round** flashes, by its own energy.
- **Smoke**: at 14 rounds a second a cloud each would put some 27 in front of the sight. So a mount throws one cloud every 0.3 s at most, as thick as all rounds since the last one. No smoke is lost, only the count. The 0.3 s is a `Resolution`: how finely a belt's smoke is told apart.
- The same share of a round's powder turns to smoke in every gun, so a small cloud is also a thin one.

**How many clouds at once.** Eight tanks that each fire every 7 s, with a burst at the other end, keep about 26 standing; two machine guns add 13 (DERIVED). The limit goes from 16 to 48, and what has faded most goes first, not what is oldest: a belt's small puffs then never push out a gun's smoke. What that costs is in section 7.

## 6. What goes out in the same change
- `src/vfx/muzzle.rs`, all of it. The soil palettes and the shadowed light in the warm-up move to where they are still used.
- In `src/guns/muzzle.rs`: `MuzzleEmission`, `MuzzleLook` and the law. `MuzzleShape` and `MuzzleEnergy` stay. `Round` and `FireShell` lose the field `muzzle`; `blast` says the shape instead of `brake: bool`. Neither crosses the wire (READ), so no pin moves.
- `assets/vfx/muzzle.ron`; 26 of the 27 rows of `presentation.ron`'s `muzzle` block (`soil_shade` serves hits); `flash_core_atlas`, `flash_flames_atlas`, `smoke_atlas`, `blast_core_a/b` and `scripts/vfx/blast_atlas.py`.
- The view-sweep record's "The muzzle law" gets one line that says where the law lives now.

**Stays:** `mg_core`, `impact_dust` and the billboards, for hits and rubble, until the third landing.

## 7. Weight
| | On the card | On disk |
|---|---|---|
| Today: earth | 55 MiB (MEASURED) | 13 MB (MEASURED) |
| Brake, plain, ring | about 38, 42 and 16 MiB (DERIVED from their voxels) | about 20 MB (estimated from the page's) |

Together about 151 MiB and 33 MB: what `design.md` reckoned with (150 MiB), and far from the 100 MB at which I come back to you.
**LOW holds all 151 MiB too** (READ): it looks through the half-size level, but the files are loaded whole. Its own level is an eighth, about 19 MiB. Loading only that is a small change in `film.rs`; I make it if the T4 shows that a 4 GB card runs short.

**What LOW pays, from inside one's own smoke.** The clouds' picture is 640 x 360 there, 230,000 points. Readings COUNTED on the page, in millions a picture at 1080p; a million is about 0.09 ms on a GTX 1650 (DERIVED from a quarter of its rated speed, ASSUMED). The game reads about a tenth more.

| Inside one's own smoke, and in view | All at their dearest moment | Spread over their lives |
|---|---|---|
| own gun, the smoke round the eye: some 20 readings a point | 4.4 | 4.4 |
| a burst at 20 m | 4.2 | 2.9 |
| three bursts at 50 m | 5.4 | 3.0 |
| seven guns at 50 m | 4.9 | 3.2 |
| 13 clouds of two machine guns | 0.3 | 0.3 |
| the other 23, at 200 m | 1.2 | 0.6 |
| **48 clouds** | **20.4: 2.0 ms** | **14.4: 1.4 ms** |

So the arithmetic just reaches the limit of 2 ms when everything is at its dearest in the same instant. It broke it before (2.4 ms), and the way out is found: **thin smoke is looked through in longer steps**, up to three times, because what a step gets wrong grows with how thick the smoke is. Late smoke round the eye, the dearest thing there is, goes from 7.8 to 4.4 on LOW and from 29 to 14 on High, a late burst to half, and the error against a picture without shortcuts stays the same (3.5 of 100 on LOW, 2.7 on High, with and without). The longer steps come with the wall's landing (`landing-wall.md`), for all clouds.
If the T4 still says no: the dust ring ends at 1 s and gun smoke at 2 s, as agreed.

## 8. Order of work
1. **Page**: plain muzzle and machine gun. Done.
2. **Films** by `scripts/vfx/cloud/`: `fluid.js` learns several streams and powder that burns in flight. That changes its stamp, so the earth film is made anew and compared with the old one picture by picture. If a player could see a difference, the shipped film's look stays and I say what moved.
3. **Bay**: films by name in the module, gas and ring as new kinds, then the removals. Compiled on hosted machines.
4. Pictures from the game beside the page's; one reviewer; Mac app; hand-back as last time.

`reloading` lands before this and works beside `Round`: main is taken in before the field `muzzle` goes.

**Tests, each for one invariant:** a shot's size follows its gas energy and nothing else; a belt loses no smoke and throws no more than one cloud in 0.3 s; paving under the muzzle gives no dust and the ring has the ground's own colour; the limit takes the most faded first; every film matches its stamp; a stale shot draws nothing.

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
| Length | 3.4 s | 3.4 s | 3 s |

What `fluid.js` lacks for them, in this order, each with the earth and the wall poured again and compared bit for bit:
1. **Several streams in one step.** `Now` holds one source; a brake has five, which share their pours and differ in place, way and width. A source becomes a list, and earth and wall list one.
2. **A stream.** A ball pushes out from its middle today. A stream pushes one way and spreads.
3. **Grains that carry soot, heat and fuel.** A clod sheds soil alone. A grain of powder sheds all three, more the faster it flies, from a moment on and dying out. This is the powder that burns in flight, and the clods of earth are its case with soil alone.
4. **No face at all**, for a muzzle in the open.

**The pressure** is brought to rest by the constant that is there now (100 weighted steps); the page used 100 plain ones for the first 60 ms and 40 after. The page's gun films did not pulse once their smoke was blended as smoke (`landing-size.md`, 1), so this cures nothing here, but it can move the look a little: page and film side by side before anything goes into the game. `make.py` refuses a film that pulses.

**A cloud's end.** Both clouds of a burst outlive their film by three tenths of their life, in which the last picture thins from half its strength. A gun's 6 s with a film of 3.4 s would hold the last picture for 2.6 s. The film becomes 4.2 s long instead, with the same 48 moments, or the sight's 2.3 s would hang on a picture that stands still.

**Jets** are the ground's alone, by the owner's choice of a page that showed earth. A gun's low blast lifts the ring and no jets.

**Pictures**: since captures build their pipelines within the frame, the first shot of a run is drawn whole. The sight's 2.3 s is measured from game pictures 0.1 s apart, at 100 m, on the software renderer. That needs no clock.

**Still to be written into section 7:** what a frame costs on LOW with three tanks firing at once, reckoned from the passes and pixels: own gun with its smoke round the eye, two more at 50 m, each with flash light, ring and shade, and the fixed cost of the clouds' picture and of laying it over the scene. Section 7 has the readings for the gas alone (4.4 million for the own gun, 4.9 for seven at 50 m); the ring, the shade and the fixed passes are not in it.

**The burst's `reference_j` in `blast.ron` goes from 1.75e6 to 1.60e6.** It is derived from the 8.8 cm shell, whose burst #616 brought from 1.47 to 1.33 MJ, because its casing is 7.5 kg and takes more. The filmed shells the size comes from had casings too, so the shell keeps its measured size and the number moves: 1.33 + 0.27 of flight. The label then reads "leaves 1.3 MJ for the air" and "drawn there at 0.94".

| DERIVED, size on earth / on a wall | Before #616 | After it | With 1.60e6 |
|---|---|---|---|
| 88 mm explosive | 1.00 / 0.94 | 0.97 / 0.91 | 1.00 / 0.94 |
| 85 mm explosive (0.78 kg, not 0.9) | 0.99 / 0.94 | 0.93 / 0.86 | 0.95 / 0.89 |

The guns do not hang on it: their size 1 is 5.8 MJ of gas (section 1). The two papers that quote 1.75 MJ (`landing-burst.md`, `landing-wall.md`) are records of their day and stay.
