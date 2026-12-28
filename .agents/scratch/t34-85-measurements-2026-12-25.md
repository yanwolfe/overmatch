# T-34-85: what the scans and drawings say about the base

Millimetres and degrees. Every model was scaled so that first to fifth axle is 3705, found by fitting circles to the tyres.
Model columns are MEASURED on the scaled models. Drawing column: W = written on the sheet, M = measured on it, D = derived.
Ground is the underside of the track. The 35 under the tyre is read off the base's own track; no source gives it.
"Ahead" and "behind" count from the middle of the wheelbase unless it says otherwise.

**The scans show three different real tanks** (different wheels, markings and stands), so each counts on its own.
A number counts as settled when at least two scans agree.

| Scan | Trust it for | Not for |
|---|---|---|
| **Zdbice** (PGSimulation) | turret shape, roof, cupola, plate angles, nose | widths at the back: the scan is warped, 160 too wide there, and its right side is 1.5 % longer than its left |
| **Lubecki** | hull length and width, plate angles, upper turret walls | turret roof (a guess by the scanning program), low turret edge, gun, front fenders (missing) |
| **Neo_minigan** | wheel positions, the joining beam on the nose, muzzle | roofs (gaps), fine shapes; the coarsest of the three |

## 1. Size check after scaling: how far each model is off

| Quantity | Should be | Base | Zdbice | Lubecki | Neo_minigan |
|---|---|---|---|---|---|
| Scale applied to the file | | x 0.9291; it came 7.6 % too big | x 0.12918 | x 16.645 | x 0.34465 |
| Axle gap 1 | 935 | 946: +11, +1.2 % | 934: -1, -0.1 % | 928: -7, -0.7 % | 933: -2, -0.2 % |
| Axle gap 2 | 1030 | 1017: -13, -1.3 % | 1033: +3, +0.3 % | 1040: +10, +1.0 % | 1031: +1, +0.1 % |
| Axle gap 3 | 870 | 870: 0 | 868: -2, -0.2 % | 869: -1, -0.1 % | 868: -2, -0.2 % |
| Axle gap 4 | 870 | 872: +2, +0.2 % | 870: 0 | 868: -2, -0.2 % | 869: -1, -0.1 % |
| First to fifth axle, left / right | 3705 | 3705 / 3705 | 3677 / 3733 | 3704 / 3706 | 3696 / 3714 |
| Road wheel across | 830 | 813: -17, -2.0 % | 818 to 842: -12 to +12, 1.4 % | 824 to 854: -6 to +24, up to 2.9 % | 831 to 859: +1 to +29, up to 3.5 % |
| Track centres | 2450 | 2456: +6, +0.2 % | 2428 at the front: -22, -0.9 % | 2440 to 2457: within 10, 0.4 % | 2430: -20, -0.8 % |
| Width over fenders | 3000 | **3095: +95, +3.2 %** | 3038 to 3050: +1.7 %; back 3137: +4.6 % | 3022 to 3044: +0.7 to 1.5 % | 2978 to 3018: within 0.7 % |
| Height | 2700 | 2580 at the cupola rim: -120, -4.4 % | 2546, hatch closed: -154, -5.7 % | 2590: -110, -4.1 % | not scanned |
| Length without gun | 6100 | **6200: +100, +1.6 %** | 6133 to 6172: +0.5 to 1.2 % | no front fenders | 6162 to 6169: +1.1 % |

**Stretch:** only Zdbice is distorted (it widens towards the back). The base is not stretched: its wheels are round and its turret fits the factory drawing in both directions.

**Height:** no model reaches 2700. The 1944 turret drawing puts the cupola top near 2570 to 2600 too (D), so 2700 probably counts a periscope above it. That is my guess.

## 2. Flat plates: angle from vertical, hull made level

The spread is how far the answer moves when the plate is fitted again in six patches.

| Plate | Zdbice | Lubecki | Neo_minigan | Base | Drawing | Verdict |
|---|---|---|---|---|---|---|
| Upper bow | 60.5 ± 0.3 | 60.5 ± 0.2 | 59.5 ± 0.8, weak | 60.2 | 60 W | Settled: 60. Base good |
| **Lower bow** | 59.5 ± 0.3 | 59.6 ± 0.5 | 60.4 ± 0.8 | **52.4** | 61 W | Settled: 60. **Base 8 degrees too steep** |
| Upper + lower bow together | 120.0 | 120.1 | 119.9 | **112.5** | 121 | Three scans within 0.2; this needs no levelling |
| Upper side, right / left | 41.4 / 40.4 | 39.8 / 41.5 ± 1.4 | 41.2 / 39.7 ± 1.4 | 40.2 / 38.1 to 39.2 | 40 W | Settled: 40 to 41. Base's left plate 1 to 2 too steep |
| Lower side | 0.2 / -0.4 | too noisy | none | 0.4 / 0.5 | 0 W | One scan and the drawing agree |
| Upper rear | 47.8 ± 0.6 | 47.7 ± 0.3 | 45.5 ± 0.2 | 48.0 | 47.5 W | Settled: 47.7. Base good |
| Lower rear | 44.9 ± 0.2 | 45.5 ± 0.6 | 46.7 ± 0.4 | 44.2 | 45 W | Settled: 45. Base good |
| Turret roof against hull roof | parallel within 0.1 | gaps | gaps | parallel within 0.1 | parallel, M | One scan and the drawing agree |

## 3. Hull

| Quantity | Zdbice | Lubecki | Neo_minigan | Base | Drawing | Verdict |
|---|---|---|---|---|---|---|
| Nose tip, ahead | 2930 | 2948 | 2858, **with joining beam** | 2921, sharp | bow plate 34-28-376 ends at 2858 (D) | Our tank has the beam: use 2858. One scan and the factory plate agree |
| Stern edge, behind | 2970 | 2928 | 2940 | 2912 | | Scans within 42 |
| Length over plates | 5900 | 5876 | 5798 with beam | 5833 | 5681 W (T-34/76), 5691 M (hull plan) | **Open.** Scans are 100 to 200 longer than the sheets |
| Front edge of roof, ahead | 1483 | 1495 | 1538, weak | 1499 | | Settled: 1489 |
| Roof length | 3708 | 3680 | 3772, weak | 3659 | 3700 M | Settled: about 3695 |
| Upper hull width, front / middle / back | 2526 / 2580 / 2649, warped | 2602 / 2604 / 2608 | 2600 / 2617 / 2639 | 2594 / 2567 / 2533 | 2580 or 2562 W | Parallel, about 2600. **Base tapers 61** |
| Lower hull width | 1764 to 1884 across the scans, too rough | | | 1836 to 1845 | 1846 W | Base good |
| Belly above ground | 305 to 409 | 359 to 373 | 353 to 397 | **251 to 277** | 400 W | **Base hangs 125 to 150 low** |
| Hull roof above ground, at the turret | 1496 | 1516 | 1518, weak | 1525 | 1554 W (T-34/76) | Scans settle near 1515; suspension sag may explain the rest |
| Idler centre, ahead / above ground | 2574 to 2662 / 697 to 715 | 2702 / 620 | 2614 to 2635 / 574 | 2528 / **735** | 2550 to 2610 / 600 | Adjustable, so scattered. Base sits too high |
| Sprocket centre, behind / above ground | 2556 to 2642 / 557 to 626, across the scans | | | 2612 / 588 | 2607 / 600 | Base good |

## 4. Turret

Heights are above the hull roof. The turrets were found turned (Zdbice 4.5 left, Lubecki 3.0 right, Neo_minigan 0.7 left) and were turned straight for this.

| Quantity | Zdbice | Lubecki | Neo_minigan | Base | 1944 drawing, No. 183 | Verdict |
|---|---|---|---|---|---|---|
| **Turret axis behind the first axle** | 1257 | 1258 | 1233 | 1260 | none | **Settled: 1257**, two scans 1 apart, third 24 less |
| Turret axis behind the roof's front edge | 887 | 900 | 919, weak | 907 | 985 on the archive sheet | The archive sheet is about 90 out |
| **Length, back wall to front of casting** | 2735 to 2750 | 2728 to 2745 | 2732 | 2720 | 2730 M | **Settled: 2735**, within 20 |
| **Width at the gun pivot** (460 up) | 1948 | 1961 | 1942 | 1949 | 1949 M | **Settled: 1950**, within 20 |
| Width at 300 / 500 / 700 / 800 up | 2067 / 1920 / 1781 / 1717 | 1998 / 1934 / 1791 / 1723 | 2039 / 1916 / 1825 / 1728 | 2061 / 1921 / 1781 / 1711 | | Within 20 from 500 up; 44 at 700 |
| **Widest, at the low edge** (about 250 up) | 2105 | 2002 | 2041 | 2073 | 2110 M (level section), 2028 M (roof plan) | **Not settled:** the low edge differs from tank to tank |
| **Height, hull roof to turret roof** | 838 to 843 | 851, one corner | none | 841 to 844 | 813 to 832 above the collar's own lower edge | **840**, two scans within 13; one is only a corner |
| Collar across | 1936 | 1946 | 1922 to 1934 | 1888, widening to 1932 | 1905 M at its foot | Scans within 24 |
| Walls lean, right / left / back | 21 / 20 / 10 | 20 / 18 / 9 | 18 / 18 / - | 20 / 21 / 10 | | Within 3 |
| Cupola across | 811 to 817 | 811 to 818 | gaps | 788 | 785 to 805 M | Settled: 815. Base 25 too narrow |
| Cupola centre, left / behind axis | 368 / 447 | 373 / 447 | gaps | 356 / 438 | 352 / 446 M; 430 W | Settled: 370 / 447 |
| Loader's hatch | flat, nothing raised | gaps | gaps | **raised ring 698 across, about 85 high** | flat lid, 585 across, 369 right, 381 behind | **Base has the wrong hatch** |
| Muzzle ahead of turret axis, along the bore | 4550 | incomplete | 4530 | 4597 | | Settled: 4540, within 20 |

**Slices every 100 mm** (`shots/turret_slices.png`). Typical distance, all round:

| Height | 100 | 200 | 300 | 400 | 500 | 600 | 700 | 800 |
|---|---|---|---|---|---|---|---|---|
| Scans from each other | 13 | 41 | 23 | 16 | 17 | 13 | 16 | 14 |
| Base from the middle of the scans | 3 | 12 | 10 | 8 | 8 | 10 | 13 | 14 |

Between scans, the base is closer than the scans are to each other. Its back wall is 22 to 29 too far in from 300 up, its left wall 11 to 15 too far in from 600 up, and its front top edge about 20 to 40 too thin at 700 to 800.

## 5. What the drawings left open

1. **Same casting as the drawing? Yes, above the low edge.** Cut at the gun pivot, every scan lies on the drawn outline: half of it within 5, nine tenths within 16, with a size difference of 0.4 to 1.2 %. See `shots/turret_against_the_factory_drawing.png`.
2. **Casting width, 2000 or 2110?** At the gun pivot it is 1950: three scans, base and drawing. The widest place is the low edge, about 250 up. There the drawing (2110) and Zdbice (2105) have a sharp edge; Lubecki (2002) and Neo_minigan (2041) are blunter. Two scans do not agree, so the rule does not settle it. **I would build about 2105**, because our factory's drawing shows it.
3. **Turret axis, 1275 or 85 further back?** Neither exactly: **1257 behind the first axle**. The 85 is an error of the archive sheet, which puts the axis 985 behind the roof edge where the scans show 887 and 900.

## 6. The drawings in the file

| Drawing | Scaled by | Stretched? |
|---|---|---|
| Turret side section | ring 1646 and 1742 W | Height may be 1.7 % short (its 440); one pixel is 1 %, so this cannot be told |
| Turret level section | bolt circle 1690 W | No: circles round within 0.3 %. The sheet cuts off its right edge |
| Turret roof plan, small and larger | same scale as the level section | No, but its small written figures (430, 350, 360, 232) ask for 4 to 7 % less. Cupola, back wall and scans say the scale is right |
| Bow plate 34-28-376 | 344 and 390 W | 0.8 % between across and along |
| Hull plan 34-28-143-5 | 6100 over fenders | No, but **the draughtsman left out a strip about 1250 wide along the middle**. I placed the two halves by their outer edges. Never trace its full width |
| Later plan 1944-45 | side and top by 3705; front and back by 3000 | Top view 0.9 % narrow |

The turret drawing sits on the scans' turret axis, with its roof on the base's roof. The three turret views show; the rest are hidden, and the larger roof plan is hidden because it repeats the small one.

## 7. How clean the base mesh is

194,189 triangles, no four-sided faces. 1,289 loose pieces, 576 of them closed. About 7,280 open edges, 494 edges shared by three or more faces, 292 doubled triangles, 6 collapsed ones (left out of the working copy). No inside-out pieces found.
Good to measure from and to trace; not good to edit directly. The turret casting is closed and has a real inner wall. The hull shell has 72 open edges. Track shoes are separate pieces, 72 a side. There is an interior.

## 8. The ten biggest corrections, largest first

1. **Raise the belly 125 to 150**, to 400 above the ground. Lay the lower bow plate flatter, from 52 to 60 degrees. The base's inner floor is already at the right height; only the outer skin hangs low.
2. **Lower the idler wheels about 135**, centre from 735 to 600 above the ground, and lead the track round them again.
3. **Replace the loader's hatch.** Remove the raised ring (698 across, 85 high). Put in a flat lid about 585 across, centre 369 right of and 381 behind the turret axis.
4. **Make the fenders smaller:** 47 narrower on each side (3095 to 3000) and 100 shorter, mostly at the front (front tip from 3179 to about 3097 ahead).
5. **Cut the sharp nose back 63** (2921 to 2858 ahead) and put in the joining beam. It shows as a strip about 100 wide along the foot of the upper bow plate.
6. **Make the upper hull parallel.** It narrows by 61 from front to back and sits off centre. Use about 2600 all the way, centred, with both side plates at 40 degrees.
7. **Shorten the gun about 55:** muzzle 4540 ahead of the turret axis, not 4597.
8. **Widen the tyres** from 112 to 150 each, and close the gap between them from 97 to 50.
9. **Fill out the turret:** back wall out 10 to 25 (drawing and scans), upper left wall out 11 to 15, front top edge 20 to 40 fuller, low edge out to about 2105 wide.
10. **Small sizes:** road wheels from 813 to 830; second axle 11 forward; cupola from 788 to 815 across, its centre 14 further left and 9 further back.

Also: the base has late fuel drums on the stern, its hatches are modelled open, and its gun is raised.

## 9. Least sure

- **Hull length over plates.** The scans say 5876 to 5900 without the beam and 5798 with it; the sheets say 5681 to 5699. The turret fits its drawing within about 1 % at the scans' scale, so I trust the scans more. Needs one written number for a 1945 hull.
- **The widest part of the turret**, 2002 to 2110.
- **Heights above ground.** They hang on the 35 for the track shoe and on how far each tank sags.
- **The joining beam and the flat loader's hatch** each rest on one scan and one drawing.
- **The front top edge of the turret:** only Zdbice is clean there.

## 10. The turret corrected, 2026-12-26

Measured after the model was first in the game. Heights are over the hull roof, Y ahead of the middle of the wheelbase.
"Guide" is the set of turret drawings by factory and date at missing-lynx.com (rpt34).

| What | Value | From |
|---|---|---|
| Gun sleeve | 170 in radius, four channels 11 deep and about 45 wide at the bolts, a rounded nose | M, sections of two scans at Y 1300 to 1500 with the gun laid level; the third shows the same four |
| Swelling for the turret motor | left wall, 39 out at Y 415, height 355; Y 203 to 627, height 213 to 497; the wall keeps its thickness | M, Zdbice and Lubecki less the bare wall; the third scan's turret has none. Dated late summer 1944 by the guide |
| Swelling under the cupola | left wall, 18 out below the roof's edge, Y -705 to -475 | M, the same two scans, left wall less right wall |
| Pistol ports | one in each wall, Y 172, height 368; a hole of 62, a plug with a head of 72 standing 35 out | M, the hole on one scan, the plug on another |
| Vision slit | right wall only | M, all three scans. The guide has a left one only on Factory 112's first turrets, with the D-5T gun |

## 11. The bow machine gun and the driver's hatch, 2026-12-28

A video game's vehicle; game state only. Y ahead of the middle of the wheelbase, heights over the ground.

| What | Value | From |
|---|---|---|
| Ball | its middle at Y 2120, height 1226, 543 right of the middle | M, the 1949 manual's fig. 48 laid on our bow plate, and two scans moved onto it; the three within 15 |
| Bore, muzzle | 25 under the ball's middle; the muzzle at Y 2531 | M, fig. 48 |
| Opening behind the housing in the bow plate | 300 wide, 470 along the plate, its upper end cut level | oval, the housing welded to its edge: W, the 1949 manual, p. 32; length and upper end M, fig. 48; **the width is a stand-in**, the widest the housing covers, which leaves 15 of the housing's foot outside it. A works drawing of the upper bow plate with its cut-outs would settle it, or a photograph of the bare plate |
| Hole for the sight in the ball | 23 across, 55 over the ball's middle | M, fig. 48 |
| Sight until late 1944 | the gun's own: a post with a small eye, 770 behind the muzzle; a bead in the ball's hole, which stays open | place M, fig. 48; form, the DTM manual of 1962, fig. 12; widths E |
| Sight from December 1944 | the telescope PPU-8T; its front tube, 21 across, fills the hole | M, fig. 48; the date, Baryatinsky, T-34-85 |
| Driver's periscopes | two slots of 156 by 50 through the hatch, in each a prism in a sheet case, 44 deep and 169 high, an armoured flap over it, open by 20 degrees | depth, height and flaps M, the 1949 manual's fig. 21, and a scan; widths and the flaps' wall of 13 E |

**An open route the real tank had.** In 1944 a 7.62 mm round can reach the volume `BowGunner` through the sight's hole in
the ball, beside the open sight. Measured on the model, by straight lines 1 mm apart:

| What | Value |
|---|---|
| Place | the hole's middle, 543 right, Y 2120, height 1281 with the gun at rest; it turns with the gun, and is there at every position of it |
| Size | the hole passes 390 mm² along the gun, of which the sight leaves 120 clear; the most is 227, from 2 degrees below |
| Directions | up to 8 degrees off the gun's axis, to either side and from above; up to 6 from below |
| A whole round | touches nothing only with its middle in a patch of 27 mm² at the most |
| Cause | the hole of the real ball was open until the telescope came in December 1944 |

In 1945 the telescope fills the hole: the thinnest line there crosses 35 mm of steel with the gun at rest.

**The driver's hatch.** The prisms are solid mild steel in the game, a stand-in for glass (#609): a round that passes a
flap's wall, 14 of steel from steeply above, meets them in the slot. Round each prism 3 stay open.

**Two single lines that stay.** The game's check, a million rays for each of the seeds 1, 7 and 11, finds them in both
years. Only the two machine guns' rounds get through (7.62 and 7.92 mm). Places: right of the middle (minus is left), ahead, height.

| Seed, ray | Round, box | Where | Cause |
|---|---|---|---|
| 11, 525760 | DT 7.62 mm, `Commander` | under a roof fan's cover, -165, -489, 2395 | the cover's windows for the air (W, the 1949 manual, p. 53): the round runs round inside the ring of the fan's mount and drops into the turret with under 1 of its 14 reference-mm |
| 11, 326325 | DT 7.62 mm, `BowGunner` | the upper left corner of the driver's hatch, -498, 1662, 1453 | the joint between hatch and bow plate, which the real tank has: a strip is welded on against splash through it (W, the manual, p. 32). The round cuts 12 off the hatch's corner, turns on its edge with 2.5 left and follows the joint. D: a replay of the line stops there; moved by 1 to 4 to the side, up to a quarter of the lines get in, most to `Driver` |

**Three lines past the telescope's opening, until the elevation gearbox is a body rounds meet (#560).** The same runs
find them, for both machine guns' rounds, to `Gunner`: 1, 125828 and 7, 441080 in both years; 7, 802141 in 1944.

- Cause (D, a replay of each line): the round glances off the mantlet's left edge at about -320, 1824, 2055, follows the
  opening's lower lip down the inside of the turret's front, and leaves it at -340, 1650, 1838 with under 4 of its 14.5 reference-mm.
- What stood round the telescope closes nothing there (M, the 1949 manual, figs. 54 and 61): a cast bracket on the cradle, its
  plate 15 thick and 294 to 309 left of the bore, ends 82 below the trunnions; the round leaves the wall 168 below them. The
  bracket's shutter stands open in battle. Fig. 54 is scaled by the toothed arc's radius, good to about 3 %.
- What stood in the way is the gun's elevation gearbox (D, on the inside's model): all three lines meet its body about 515
  behind the lip and would cross 107 to 186 of it. Of the lines within 30 of each, 56 to 96 % meet it: the way gets narrower, not shut.

Pictures, drawings and the Blender file are not in the repository: they stay on the machine that made them, under `tmp/art/t34/`.
