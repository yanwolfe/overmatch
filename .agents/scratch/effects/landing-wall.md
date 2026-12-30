# The burst at a wall: design of the landing

Subject: the game's visual effects only; nothing here changes game state (ADR-0014) or grows with distance (ADR-0023). By `effects`, 2026-12-29. Lands after the burst on earth (`landing-burst.md`) and before the guns (`landing-guns.md`). READ means read in the source, not run; MEASURED means on the page (`wall.html`), not in the game.

**Since then:** size, the lumps, the shade are as `landing-size.md` says; what is said of them here is how they landed first.

**Answer.**
1. **Why nobody saw an explosion at a house:** a shell with an instant fuze bursts on the face it meets, and the player's machine is told only *where*. No face, no material. So it draws the flash and nothing else (READ, `path.rs`, `publish_path_state(.., None, .., true)`). There is no old drawing to replace.
2. **A film of its own**, poured against an upright wall. One film for every hard face.
3. From the material it takes its **dust colour**, which every substance has already, and two new numbers: how much dust it gives, and what its chips are like.
4. How the wall breaks is neither touched nor guessed. The effect ends at the face; pieces, holes and rubble dust come from the breaking, today's or the next one.

## 1. What it should look like
The best pictures found are Warsaw, 28 August 1944, a heavy shell on a brick-clad tower, frame by frame ([frame 2](https://commons.wikimedia.org/wiki/File:Warsaw_Uprising_-_Prudential_Hit_-_frame_2.jpg), public domain). The shell is far larger than ours; the shape is what counts:
- **Two colours at once.** A black ball of soot, and pale dust that is the wall's own.
- The dust leaves in **arms** that arch out from the wall, droop and trail. The soot stays in the middle and rises.
- Then a curtain of dust slides down the face, and haze hangs before it.

An [analysis of Company of Heroes](http://valdism.blogspot.com/2014/02/vfx-showcase-company-of-heroes.html) says the same of games: the weight comes from dust streamers that gravity bends.

## 2. Which film, and why not the earth's
The earth's film turned to the face would be wrong from about 0.3 s on: its clods would rain sideways into the wall and its smoke would rise along the ground. Gravity has to run *along* the face.
So gravity in the simulation's box points along the wall. The film's y still means "away from the face", as for earth, and the game's shader needs no change for it.

**The simulated wall ends.** Poured against an endless wall, the cloud looked right from the front and had a flat back like a slab above the eaves from the side. So the wall stands 4 m inside the box, 3.5 m to each side of the hit and 2 m above it, with open air beyond and behind; smoke that climbs past its top rolls over. Near that top the film also thins the smoke toward the wall, unevenly, or a flat patch still showed from behind a roof.

**What gives it two colours.** Soot and dust must not be mixed at the start: the shell pours soot alone, and the clods begin to shed dust 0.015 s later. With both at once the whole cloud was one flat brown.

| The face | Film |
|---|---|
| Steeper than 20°: walls, gables, roofs, trunks | `wall`, its up kept upright |
| Flatter: floors, decks | `earth`, laid into the slope, with the material's colour and dust |

It asks the slope of the face, never what the thing is. The 20° is a `Resolution`: two films stand for every slope. The wall's film was tried on faces from 5 to 50°, from the front, the side and behind. From the front it looks right on all of them. From behind, its flat back shows on a floor and on 8°, and is gone on real roofs. So every roof of ours (30 to 50°) takes one film (`tmp/art/effects/wall-roofs.jpg`), and two neighbours never differ. **A floor or a flat deck still looks like a burst on soil.** No third film for it.

**The simulation learns three things:** which way is down (one vector), a wall within the box that nothing passes, and clods that begin to shed late. That changes its stamp, so the earth film is made anew. It is not the same bit for bit: the untouched scripts remake the shipped film exactly, the new ones differ from it by the last digit from about 0.1 s on, because the compiler rounds a changed shader differently; the arithmetic for earth is the same. MEASURED on the unpacked films: the cloud's mass within 0.1 %, voxels correlated 0.997 or better, a look through it 0.002 off on average and 0.04 at worst.

**A film thins to nothing at the sides of its box.** The first pictures from the game showed a faint straight edge in the sky at 1 s: clods that leave the box shed dust up to its very side, up to 3.5 of 14 a metre at the side away from the wall, and there the film ended. Now the outermost 6 to 16 % of the box thin out, unevenly. At most 0.02 a metre is left at a side, and the films lose at most 2.5 % (wall) and 0.9 % (earth) of their smoke (MEASURED off the packed films). Nothing is added to the game's shader.

## 3. What it takes from the material
| | Brick | Wood | Steel | From |
|---|---|---|---|---|
| Dust colour | pale red-brown | pale brown | none | `powder_linear_rgb`, there today |
| **Dust given**, 0 to 1 | 1 | about 0.3 | 0 | new, a `Taste` |
| **Chips**: how many, how long for their width | many, short | many, long splinters | none | new, a `Taste` |
| Chip colour | inside of a brick | fresh wood | | `exposed_linear_rgb`, there today |

- What is not dust is the shell's own soot, as over ground that lifts nothing.
- **Every substance states what a burst throws off its face.** Steel states no dust and no chips, so the shell's own soot is all that is drawn there: a black cloud on armour, by the same path as on brick, with no rule for armour in the code. It blinds the struck tank and hides part of it, and that is wanted (the owner, 2026-12-30): smoke hides by being there, and nothing softens it. MEASURED in the game's hosted pictures, by how much of the view's detail is gone in the struck tank's own sight, hit square in front:

| s after the hit | 0.3 | 0.6 | 1 | 2 | 2.5 | 3 | 3.5 | 4 | 5 |
|---|---|---|---|---|---|---|---|---|---|
| Tiger, by the 85 mm explosive shell | 91 | 94 | 100 | 100 | 100 | 88 | 59 | 36 | 13 % |
| T-34-85, by the 88 mm explosive shell | 97 | 99 | 93 | 100 | 100 | 77 | 49 | 23 | 6 % |

  Hit in the side, the sight stays clear (the page, `craters.md`, section 6). From outside, the cloud covers the nose, not the tank.
- **There is no plaster in the game** (READ: no substance, no wall, no picture of it). The page shows it, as the third wall. In the game it is one more row in `materials.ron` on the day a house wears it, and nothing here changes then.

## 4. How the player's machine learns the face
The server walks into the body to ask whether the fuze goes off (`entry_force`, READ), so it already holds the face and its substance. It hands them on: `PathImpact` gets one more kind, *burst on a face* (normal, feedback; its place is where the path resumes), and the local event `ShellBurst` gets `face`, absent in the open and on the ground. A shell that bursts while it lies in a wall already sends its face, as a stop. About 25 bytes, once a shell (DERIVED). What a substance throws rides in its surface answer, so every bounce, way through, stop and mark on a hull carries it too: 2 bytes for steel, 4 for brick or wood. It stays there because the next landing, hits by material, reads it from just those.
`PROTOCOL_REV` moves by one, after `reloading`'s 127. The blast's energy still never crosses: the player's machine has it from the round.

## 5. What is drawn
- **Cloud**: size by the cube root of the burst's energy, as for earth. The film's box is 17.6 m wide, 19.2 m high and reaches 11 m off the wall and 4 m behind it, at size 1 (1.75 MJ, `reference_j`); an 88 mm shell's 1.5 MJ gives 0.95 of that.
- **Flash**: the one we have. Its middle stands off along the face's normal; today it sits in the wall and half of it is lost.
- **Chips** by the law of the clods. They fall, and lie on the ground until the cloud is gone.
- **Shade** under the cloud, as for earth.
- **Variety**: mirrored, and turned by up to 12° about the normal.

## 6. What of `impact.rs` goes
**Nothing yet.** A shell that bursts never used it. What it draws at a wall, a small puff by `spawn_small_impact`, is for rounds that go in without bursting, and for the shell's nose, which flies on through the wall. It goes with "Hits by material", the landing after the guns. `rubble_dust.rs` stays: it belongs to what breaks.

## 7. In the module
`Kind::Earth` becomes one kind of cloud that names its film, colours and share of dust; `film.rs` reads films by name. The guns need exactly this, so it is not done twice. The longer steps through thin smoke come now, not with the guns: late dust before a house front is where they pay. Each frame's stamp says how dense its smoke is (`dense`: half of it is thicker), and smoke thinner than 1 a metre is looked through in steps up to three times as long. MEASURED on the page: the error against a picture without shortcuts stays the same (2.7 of 100, gun smoke and late bursts on HIGH), a late cloud costs about half. The earth's burst gets them too, and its pictures are compared before and after.
The fine lumps are damped where they stretch along a pale cloud, or pale dust shows grain like wood. Each film has its own damping (`Pour::fine_damped`): `0.4` for the wall, `0.06` as landed for the earth, whose grain the stronger one took away in the hosted pictures. A sharp cut-off instead of damping brought the lines back.
Cost, MEASURED in texture reads at 1080p, 2 s after the burst: near, 8.7 million on HIGH and 2.6 on LOW, against 19.3 and 5.4 for the burst on earth; from 50 m, 2.4 and 0.7. Nothing is timed on a card yet.
Weight: 48 MiB on the card, MEASURED. On LOW too, for now: its own level would be 5.5 MiB. I load only that if the T4 shows a 4 GB card running short.

## 8. Order
1. Page: the wall burst against a brick, a plastered and a boarded wall that do not break. DONE.
2. `fluid.js`, the wall film, the earth film anew.
3. A bay: the face on the wire, films by name, the wall, its specimen in the warm-up if the pictures need one. Hosted build and pictures.
4. One reviewer, Mac app, hand-back.

**Tests, one invariant each:** a burst on a face tells the player that face's normal and substance (the shipped march, brick and wood); a burst in the open tells none; the film's wall lies in the struck face for any normal, a ceiling's too; a face that gives no dust draws only soot; both films match their stamp.

## Against this design
- **A burst in the open** (a long delay, past the wall) still draws its flash alone. It needs a round cloud of its own; I would do it with "Hits by material".
- **A burst inside a hull** (#638) shows its flash through closed plates, and a round that comes to rest in an inner part would lay a small cloud against it. MEASURED: of four armour-piercing rounds through the two tanks' sides three burst between the parts and one past the far side, each with the flash alone.
- The film knows no ground: dust that slides down the face passes into the ground and does not spread there.
- It knows one wall, the same for every hit. Beside a corner nearer than 3.5 m the smoke still follows a wall that is not there; on a higher wall the smoke that rolls over the top is lost inside it, and someone behind that wall may see it come out. Through a hole that opens at once, and from behind a floor's edge, one looks at the cloud's flat back.
- **It hides the breaking.** MEASURED on the page, the share of the house that is covered, mean of four bursts:

| s after the burst | 0.3 | 0.6 | 1 | 1.5 | 2 | 3 | 4 | 5 | 6 | 8 |
|---|---|---|---|---|---|---|---|---|---|---|
| Brick house from 50 m | 55 | 80 | 86 | 92 | 93 | 89 | 82 | 68 | 43 | 8 % |
| Brick house from 150 m | 52 | 77 | 84 | 90 | 91 | 87 | 79 | 65 | 41 | 8 % |
| Tank behind a burst on earth | 100 | 100 | 100 | 100 | 100 | 96 | 75 | 49 | 25 | 5 % |

  So a house is never wholly hidden, but half of it is back only after about 5.7 s, against 5 s for the tank. For Yan to feel, not to trim. One number sets it: how fast the soot fades.
- Dust and chip numbers are tastes. Nothing measured stands behind them. What the chips add up to, DERIVED from the data at 1.5 MJ: 406 off brick, about 65 l (49 to 78 by the throw), 243 off wood, about 16 l. No wall loses that much today: a brick wall stands unharmed after an explosive shell, so chips fly and lie before a whole wall. How the wall breaks is another landing.
- **A house's own shade does not reach the cloud.** A wall that looks away from the sun is dark, and the cloud on it is still lit as if the sun reached it; only hills take the sun from a cloud. In the pictures it reads as dust in the light beyond the wall's shade.
- **Every size here is one number's** (`scale.size`), and #626 shows that number is too large for the earth. The wall follows it.
- **The soot is near black for every shell.** How dark it was hung on the filler, which the rounds' data names. That changes the burst on earth too, so it is an issue of its own (#623).
