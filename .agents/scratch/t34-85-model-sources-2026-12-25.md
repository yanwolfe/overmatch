# T-34-85: which one to model, from what, and how to start (2026-12-25)

Research for a video game's vehicle model; "crew" and "ammunition" below are boxes in its data. Nothing was
downloaded, bought or opened in Blender: shapes are judged from preview pictures and the sites' own 3D
viewers. Prices are of 25 December 2026.

**DERIVED** = worked out here or by a checker. **By eye** = read off a picture. Why this tank and what
it must do in the game: `.agents/scratch/second-tank-2026-12-25.md`.

**Superseded sizes:** where this sheet and `t34-85-measurements-2026-12-25.md` (three scans and the base against the drawings) or
`t34-85-blueprints-2026-12-25.md` (factory drawings of 1944) differ, those two win. The turret outline and its place on the hull are
settled there: axis 1257 mm behind the first axle, casting 2735 long, 1950 wide at the gun pivot, roof 840 above the hull roof.

## 1. Recommendation

**Model a Factory No. 183 (Nizhny Tagil) T-34-85 of January to April 1945.**

Why this one:

- No. 183 built the most: about 13,900 of the wartime tanks, against 6,300 and 2,900 (one source).
- The best photographed tank we found is one of these: the Padikovo museum tank, 223 photos outside,
  on top and inside.
- The factory hull drawings we have are No. 183's own, of the T-34/76. The wheel spacing on them was
  checked against photos of real T-34-85s and holds.
- The months are a clean window. The one-piece cupola hatch is on every No. 183 tank from January 1945,
  the final drive covers change about May, and the bow loses its joining beam in late October.

What it looks like. Do not mix in features from outside this list:

| Part | This tank | Not this |
|---|---|---|
| Bow | Two plates meeting at a joining beam | A sharp edge with no beam (No. 183 from late October 1945, and post-war) |
| Turret | Cast, flattened sides, low casting seam, bulge low on the left for the traverse motor | Pistol-port bosses (dropped August 1944) |
| Cupola | Large, one-piece hatch | Small, two-leaf hatch (1944) |
| Roof fans | Two domes side by side at the rear | One forward, one rear (later; Fig. 10 of the 1949 manual shows these) |
| Gun | ZIS-S-53, late mantlet | D-5T with a round bolted collar |
| Front fenders | Angular | Rounded (1944) |
| Road wheels | Cast, ribbed, holes round the hub, rubber tyre | Smooth stamped discs; five-armed "starfish" (post-war) |
| Track | 500 mm waffle shoes, every second one with a horn | 550 mm plate track (1940) |
| Rear plate | Butt joint, narrow hinges, one bolt after the hinge | Overlapping plate, wide hinges (No. 112) |
| Gearbox | 4-speed (see section 3) | |

**The bow does not decide the model.** On the Padikovo photos the beam is there: a weld line crosses the
front plate just under the spare track, with a strip below it in line with the plate, and the edge still looks
fairly sharp (by eye). Beam and sharp bow differ by weld lines and a small blunt edge, not by outline. The best
scans and the best paid model do have the sharp bow. The rework is small: cut both plates back and set in one
closed beam. Number 1 below already has the strip.

### The set, chosen by the owner

By eye, from a page of twelve; numbers are those of section 2.

| | Model | What we take | Edit or look |
|---|---|---|---|
| 4 | KCISA, **the base, open first** | Hull, turret, wheels, fittings, interior, reworked to the sizes in section 3 | Edit, with credit |
| 8, 9 | Ryzhkov's turret and tank, not bought | The accurate shape to work towards: look, measure, build our own | Look only |
| 2, 7, 10 | The three scans | Angles and sizes, never surfaces: a plane fitted over a whole plate averages the noise out, and a size counts when the scans agree | Guide |

Numbers 1 and 6 are rejected and not used. Number 5 is a spare source of small fittings. **Where sections 4 and 5
below still start from number 1, read number 4:** its known faults are messy triangles, tracks in whole runs, a
sharp bow and late rear drums.

**Buy nothing to begin.** Two paid files give what the free ones do not, to look at and measure only:

- [Ryzhkov's turret with cutaway](https://www.cgtrader.com/3d-models/military/gun/t-34-85-turret-high-poly), **104.30 USD** (149.00 before a
  sale): wall thickness all round, gun cradle, breech and ring. Buy it only if the gun mount defeats us.
- Formix "311" on Fab, **572,368 VND** (about 20 USD, DERIVED roughly): the most convincing whole tank for the
  money. TurboSquid sells the same model for 59 USD under another seller's name, so its maker is unclear.

**Terms.** CGTrader's licence forbids passing the file on. Its "no AI" label is explained as "Training or
fine-tuning AI models"; the full terms say machine learning, more loosely. Measuring is not training, but
the careful way is that the owner opens and measures the file. Fab's standard licence allows sharing only with
collaborators; the "311" page says AI use is allowed.

**Clean room.** Paid files live outside the repository, in a Blender file of their own. Only measurements and
our own drawings cross over: this repository and its large files are public, and git accepts any blend.

**Credit.** Each edited CC-BY model gets a line in the tank's `cc.txt`, in the Tiger's form.

## 2. Sources

### Models, checked

About 130 listings seen: 106 Sketchfab previews and some 30 shop and CAD pages. 32 were opened in Sketchfab's
3D viewer. "No." is the choosing page's number.

| No. | Model | Licence, price | Triangles | Good | Wrong |
|---|---|---|---|---|---|
| 1 | [nikita_kravtsov](https://sketchfab.com/3d-models/xyz-school-coursework-t-34-85-draft-e61212f6ffa342c4aeb8da3a2462827f) | CC-BY, free | 232,241 | Mostly four-sided faces, 12-rib wheels, wide second gap, twin domes, large cupola, strip at the bow | Bar across the front plate, plain inner wheel faces, muzzle ring, thin skins, no texture, scale not stated |
| 2 | [Zdbice scan](https://sketchfab.com/3d-models/tank-t-34-85-raw-scan-81c27bb3b22b4a0aa329175cd22d6976) | CC-BY, free | 1,756,532 | Front, sides, roof, deck and rear all crisp; full turret with seam; ribbed wheels | One fused surface, ragged barrel, no belly, sharp bow, factory not proven |
| 3 | [Formix "311"](https://www.fab.com/listings/0d130be3-09aa-47e8-8bbc-2346a151ba37) | Fab standard, 572,368 VND | 2,342,642 | Turret form, roof, fenders; true scale claimed | Thin wheel ribs, maker unclear |
| 4 | [KCISA No. 237](https://www.fab.com/listings/8aa6220b-b15a-4f90-b614-ee1756230671), also on [Sketchfab](https://sketchfab.com/3d-models/t-34-85-687b54c5b6a44a398e2db5afc565819c) | CC-BY, free | 194,609 | From a museum tank; crew interior; the Unreal version comes in 27 parts with inner walls | Messy triangles, sharp bow, likely later rear drums |
| 5 | [joeshu](https://sketchfab.com/3d-models/t34-85-with-mesh-wire-shields-e13b0b006d924092b78113b25f3303c2) | CC-BY, free | 394,066 | Clean fittings, strip at the bow; length 8.03 m at a 3705 wheelbase (DERIVED) | Screens hide the sides, open-spoked wheels, front plate perhaps 3 degrees upright (DERIVED) |
| 6 | [DedRam](https://sketchfab.com/3d-models/t-34-85-2ee073a782b149f88c3cb223293feaaf) | CC-BY, free | 1,141,315 | Four-sided faces, engine deck, suspension arms | Many-holed sprocket, sharp bow, plain shoes, no turret collar |
| 7 | [Lubecki scan](https://sketchfab.com/3d-models/t-3485-tank-980b9bf5fc95480bbea21605846a5597) | CC-BY, free | 776,636 | Turret sides, front and collar; near pure side view; rear plate | Turret roof mostly missing, disc wheels first and last, sharp bow, factory unknown |
| 8 | [Ryzhkov turret](https://www.cgtrader.com/3d-models/military/gun/t-34-85-turret-high-poly) | Royalty free, 104.30 USD | 782,459 | Cutaway, cradle, breech, true scale claimed | Smoother than a casting |
| 9 | [Ryzhkov full tank](https://www.cgtrader.com/3d-models/military/military-vehicle/t-34-85-high-poly) | Royalty free, 209.30 USD | 5.9 M | Best geometry, sprung arms, true scale claimed | Sharp bow, no cutaway. Its [chassis](https://www.cgtrader.com/3d-models/military/military-vehicle/t-34-85-tank-chassis-high-poly) is 139.30, its [gun](https://www.cgtrader.com/3d-models/military/gun/zis-s-53-tank-gun) 55.30 |
| 10 | [Neo_minigan scan](https://sketchfab.com/3d-models/t-34-85-71442c66ad92427c98a14ddd7206cc91) | CC-BY, free | 1,375,162 | The one scan showing the bow beam | Roof and deck ragged, disc wheels |
| 11 | [Track set](https://www.cgtrader.com/3d-models/vehicle/vehicle-part/t-34-tank-tracks-set) | Royalty free, 6.30 USD | 1,418 or 906 | Both shoes, both sides, horn and pin | Scale not stated. Number 1 has both shoes, so it is hardly needed |
| 12 | [Track scan, IWM](https://sketchfab.com/3d-models/t34-tank-track-bc2251ee92a94cf789c63eec605b4b43) | CC-BY, free | 536,292 | Crisp tread of both shoes | Outer face only; post-war Czechoslovak tank |

**Useful, not on the page:** [museum scan at Bruckneudorf](https://sketchfab.com/3d-models/kampfpanzer-t-34-f5919537383d4844925feae5acc39006),
complete and crisp but view only, disc wheels; [NumoScan](https://sketchfab.com/3d-models/tank-t-34-85-realistic-raw-scan-8589095659604d6f9f00fde7fe460c2b),
whole turret and barrel, starfish wheels, 15 USD by the site's data though its page showed no price;
[sprocket](https://grabcad.com/library/t-34-sprocket-1) (right form, needs a sign-in, terms not read);
[cast wheel](https://vmasshtabe.ru/transport/tank-weapons/opornyiy-katok-tanka.html) and
[horned shoe](https://vmasshtabe.ru/transport/tank-weapons/trak-s-grebnem-tanka-t34-85.html) (site points, licence
not stated); [fittings set](https://www.cgtrader.com/3d-models/vehicle/vehicle-part/ww2-soviet-tank-external-equipment-set), 34.30 USD.

**Passed over, by eye:** turret, gun or wheels wrong or coarse: 3D ARMOR (both), Stafford, keomops,
delovoy_ilyxa, CrisL4k3s, Federico.Oviedo, julianrijken, romanbuneev1991, vladrompus, DrageoN, Basic Hsu,
SamTT7. No lower hull: Mr_Hmob. Paid and no better than number 3: NOKNOIcg (4.20 USD, rounded fenders), sanchiesp,
OK3D, armorworks3d (35 to 48.30 USD). Editorial licence, not for a game: dragosburian's interior (279 USD),
TurboSquid's Rusted (399 USD).

**Stay away:** [CGBuildings2](https://www.fab.com/listings/e58ee100-d832-4410-a924-680eaa7ff518) (text matches
another seller's older model); GrabCAD "Tank T-34-85" by Andrei Serzhan (suspected, not proven, to come from a
game); anything labelled War Thunder, World of Tanks or Call of Duty, whatever licence it shows.

### References, checked

| Reference | What it gives | Limits |
|---|---|---|
| [Padikovo tank, 223 photos](http://web.archive.org/web/20250325022608/https://legion-afv.narod.ru/T-34-85_Padikovo.html) | Our tank, outside and inside | Factory judged by eye; use this archived page, the live site did not answer. No engine bay, belly or view from above. One unchecked page says it served after the war: watch for later fittings |
| [Factory album 1940](https://t34inform.ru/photo/photo_Album_T-34-1940.html), [1941](https://t34inform.ru/photo/photo_Album_T-34-1941.html) | Dimensioned hull and running gear | T-34/76. Use the written numbers, never a ruler: the 1941 sheet is stretched. Bow, roof, turret, track and wheels are not ours |
| [Service manual 1949](https://archive.org/details/nikita_201905) | Dimensions, weights, both shoes, running gear | Scanned; check numbers on the page image. Later roof fans |
| [Proving ground cards 1945](https://t34inform.ru/photo/photo_Album_NIBP-1945.html) | Near pure side view of a wartime ZIS-S-53 tank (photo NIBP-010-2) | It is a 1944 tank: rounded fenders, two-leaf hatch. The card's track pitch and "torsion bar" are errors |
| [Polish wreck catalogue](https://wraki39.pobitwie.pl/index.php?/category/966) | Named No. 183 tanks by serial, some from straight above; 523 comparison photos | Perspective; some tanks are mixed. Czarnkow (49582) now has disc wheels |
| [Factory guide, tankist_31](http://web.archive.org/web/20250924014030/https://tankist-31.livejournal.com/232834.html), [riaslov on No. 183](https://riaslov.livejournal.com/2423.html) | What changed, where and when | Hobby research; the first opens in the archive with pictures |
| [Service manual 1963](http://web.archive.org/web/20261011211807/https://www.military-references.com/wp-content/uploads/books/tanks/ussr/t-34/%D0%A2-34-85_%D0%A0%D1%83%D0%BA%D0%BE%D0%B2%D0%BE%D0%B4%D1%81%D1%82%D0%B2%D0%BE_%D0%BF%D0%BE_%D0%BC%D0%B0%D1%82%D0%B5%D1%80%D0%B8%D0%B0%D0%BB%D1%8C%D0%BD%D0%BE%D0%B9_%D1%87%D0%B0%D1%81%D1%82%D0%B8_%D0%B8_%D1%8D%D0%BA%D1%81%D0%BF%D0%BB%D1%83%D0%B0%D1%82%D0%B0%D1%86%D0%B8%D0%B8_%D1%82%D0%B0%D0%BD%D0%BA%D0%B0_1963.pdf) | Clean drawings of sprocket, wheel section, shoes; ring diameter | Post-war fittings |
| [Polish repair manual 1958, drawings](https://zbrojownia.cbw.wp.mil.pl/Content/649/268219_INW_268220_RYSUNKI_H.pdf) | Sections of idler, tensioner, wheel with arm, springs, rear plate | No dimensions; Polish-service tanks |
| [US analysis 1951](https://archive.org/details/cia-readingroom-document-cia-rdp81-01044r000100070001-4) | Measured plates, tooth counts, weights | Text only read; no overall drawing |
| [MiniArt 35290 sheet](https://miniart-models.com/product/35290-t-34-85-w-d-5t-plant-112-spring-1944-interior-kit/) | The clearest pictures of the whole interior; 1:35 side, front and rear views | No. 112 with D-5T: not its turret, gun or wheels |
| [T-34 manual 1944](https://wio.ru/tank/manual/t34manual.htm), [album 1944](https://t34inform.ru/photo/photo_Album_T-34-1944.html), [No. 112 turret report](https://drawingstanks.blogspot.com/2014/03/112.html), [British examination](https://www.tankarchives.com/2023/02/t-34-on-tour.html) | Gears; hull layers; turret walls and dates; hull angles | Mostly T-34/76 or No. 112 |
| *T-34 Mythical Weapon*, Michulec, 2007 ([review](http://web.archive.org/web/20240523214718/http://perthmilitarymodelling.com/reviews/books/airconnection/arc01.htm)) | 23 turrets in 1:35 plans, by factory | The only lead for our largest gap. Plans not seen, accuracy and price unknown |

Little use today: [Parola](https://legion-afv.narod.ru/T-34-85_Parola_1.html) (the best early No. 183 pair)
and the [loose parts page](https://legion-afv.narod.ru/T-34_detail_2.html) keep only thumbnails in the
archive. The [Aladdin print kit](https://www.aladdinmodel.com/product-page/1-35-full-interior-t-34-85) is
good for engine bay pictures only; its terms forbid taking the geometry out.

**Method, not checked:** [cast turret in Blender](https://www.ryzhkov-3d-models.com/2023/12/25/making-of-high-poly-is-2-tank-turret-sculpting-with-blender/)
(the seam is a mould line, not a weld); [turret sketches by factory](http://www.missing-lynx.com/articles/russia/rpt34/rpt34.htm)
(not to scale); [stowage drawings](https://t34inform.ru/photo/photo_ZIP_T-34.html).

## 3. Dimension sheet

Millimetres unless stated. **Confirmed** = an independent second source agrees. **Single** = one source, or
several Soviet papers that copy each other. **Unchecked** = one scout's reading, not repeated by a checker.
"76" marks a number from a T-34/76 drawing that no T-34-85 source confirms.

Sources: **F40, F41** factory albums · **M44, M49, M63** manuals, counted as one source · **N45** proving
ground 1945 · **US** analysis 1951 · **UK** British examination · **Z112** No. 112 report · **TA** Tank
Archives translations ([armour](https://www.tankarchives.com/2016/08/improved-t-34-85-armour.html),
[upgrade](https://www.tankarchives.com/2014/04/t-34-85-upgrade.html)) · **P** measured on photos.

### The two known gaps

| Gap | State now |
|---|---|
| **Road wheel spacing** | **Closed: 935 / 1030 / 870 / 870, front to rear.** Written on F40 (F41 agrees; same factory). Photos of T-34-85s from all three factories fit within 2-9 mm; equal spacing misses by 17-26. No T-34-85 drawing states it |
| **Speed in each gear** | **Closed for the 4-speed box, as calculated speeds. Still open:** no measured speed gear by gear exists here, no tooth count for the 5-speed box, and no paper says which box our tank had |

The two checkers differed on the spacing. One scaled drawings to 3850 between the first and last axle and
got 970 / 1063 / 904 / 914. The other showed 3850 is the track on the ground and the axles are 3705
apart. Rescaled, the first set is 933 / 1023 / 870 / 880 (DERIVED): they agree.

### Overall

| Quantity | Value | Source | Status |
|---|---|---|---|
| Length without gun | 6100 | M49, N45, P 6073 and 6126 | Confirmed |
| Length, gun forward | 8100 or 7940 | M49, M63: 8100. N45: 7940 with ZIS-S-53, 8100 with D-5T | **Disputed** |
| Width | 3000 | M49, N45; UK 2997 | Confirmed |
| Height | 2700 | M49, N45 | Single |
| Height without turret | 1700 | M49; M44 1697; F40 about 1680, to the engine deck | Single |
| Hull roof above ground | 1554 (76) | F40; equals clearance 400 + hull 1154 | Unchecked, but the sum closes |
| Turret above hull roof, with cupola | 1146 | DERIVED, 2700 - 1554, if the roof height carried over. Not 1000: the 1700 is the engine deck, not the roof | Derived |
| Ground clearance | 400 | M49, N45; US 406; UK 406 | Confirmed |
| Clearance under final drives | 305 (76) | UK | Unchecked |
| Weight | 32 t; 32.3-32.4 t with the thick turret | M49, N45; TA | Single |
| Turret weight | 4800-4900 kg thick; 4500 kg thin (No. 112) | TA | Single |

### Running gear

| Quantity | Value | Source | Status |
|---|---|---|---|
| Axle gaps | 935 / 1030 / 870 / 870 | F40, F41, P | Confirmed |
| First to fifth axle | 3705 | F40, F41, P | Confirmed. 3850 here is **wrong** |
| Track on the ground | 3850 (M44: 3840) | M49 | Single; fits the stated ground pressure |
| Idler crank axis to first arm pivot | 335 (76) | F40, F41 | Single |
| Fifth arm pivot to sprocket axis | 1179.3 (76) | F40, F41 | Single |
| Sprocket axis to hull rear | 306.7 (76) | F40, F41 | Single |
| Arm length, all wheels | 430 (76) | F40 | Single |
| Arm reach at rest | about 425 | DERIVED | Moves all five wheels together against the hull |
| Axles behind the idler crank axis | 760 / 1695 / 2725 / 3595 / 4465; sprocket 5219 | DERIVED from the above | Single |
| Sprocket behind fifth axle | about 754 | DERIVED; P 709-783 | Confirmed to about 30 |
| Idler ahead of first axle | about 700-760, adjustable | F40 scaled 702; P 712-859 | Confirmed as a range |
| Idler and sprocket centre above ground | about 600-613 (76) | Scaled from F41 | Unchecked |
| Idler crank axis above hull bottom | 326 (76) | F40 | Single |
| Road wheel | 830 across, two tyres 150 wide | M49, F41, moulded on a real tyre | Confirmed |
| Gap between the two tyres | about 50 (76) | F41 | Unchecked |
| Wheel centreline from hull side | 302 (76); equals 1225 - 923 | F40 | Unchecked |
| Wheel travel | up 140; down 75 (first), 115 (others). F40 first arm: down 80 | M49 | Single |
| Road wheel weight | 125 kg, about 200 kg with arm | M49 | Single |
| Arm; spring unit | 105 kg; 58 kg | US | Unchecked |
| Idler | 500 across, cast; 220 kg with crank | M49 | Single |
| Sprocket across | 634, or 634 or 650 | M44; M49 | **Disputed** |
| Sprocket weight | 150 kg; stripped 143 kg | Manuals; US | Unchecked |
| Sprocket drive | 6 rollers, no teeth | M63, UK, P | Confirmed |
| Worn-out limits: wheel journal 79.9; arm journal 96.5 / 69.5 front, 91.5 / 69.5 others; pin 18; shoe eye 24 | limits, not new sizes | [Polish manual, text](https://zbrojownia.cbw.wp.mil.pl/Content/648/268219_INW_268219_H.pdf) | Unchecked |

### Track

| Quantity | Value | Source | Status |
|---|---|---|---|
| Pitch, width | 172, 500 | M49, M63; the US tooth counts need 172 | Confirmed |
| Shoes a side | 72: 36 horned, 36 plain | M49, M63 | Confirmed |
| Track centre distance | 2450 | M49, F40; UK 2457 | Confirmed |
| One track | 1070 kg or 1150 kg | M49; M63 | **Disputed** |
| Plain shoe with pin; horned | 13.6 kg; 17.7 kg | US | Unchecked. 36 of each is 1127 kg (DERIVED) |
| Track length | 12,384 | DERIVED, 72 x 172. A taut loop round the positions above is 12,300 to 12,470: they fit | Derived |
| Fold per shoe round the idler | about 36-39 degrees | DERIVED, pin line 10-30 outside a 250 radius | The sheet's inward shoe angle must exceed it |

In our sheet, `teeth` is **12**: shoes per sprocket turn, six rollers taking two shoes each. The build then
puts the pins on a 332 mm radius (DERIVED).

### Hull

| Quantity | Value | Source | Status |
|---|---|---|---|
| Lower hull width | 1846 outside; 1756 inside (76) | F40, F41 | Single; inside unchecked |
| Upper hull width | 2580 or 2562 (76) | F40; F41 | **Open:** two sheets, two numbers |
| Hull height | 1154 (76) | F40 | Single |
| Hull length over plates | 5681; about 5736, blurred (76) | F40; F41 | Single. Our bow: **not found** |
| Turret axis behind the idler crank axis | 2035 (76) | F40, F41 | Single, for the smaller 1420 ring. **Do not assume it** |
| Upper bow plate, from vertical | 60 degrees (76) | F40; UK 60 | Confirmed |
| Joining beam, strip seen on the upper bow plate | about 150, between 110 and 220 | By eye on Padikovo photo DSCN7065, scaled on the 1846 width | By eye |
| Lower bow plate | 61 degrees (76) | UK | Unchecked |
| Upper side | 40 degrees (76) | F40; UK 41 | Confirmed |
| Lower side | 0 (76) | F40, UK | Confirmed |
| Upper rear; lower rear | 47 deg 32 min; 45 degrees (76) | F40; UK 49 and 43 | Confirmed to about 2 degrees |
| Front and sides | 45 thick | US, measured 46-48; N45 | Confirmed |
| Rear | 45 or 40 | US; N45 | **Disputed;** use 45, the measured 1945 tank |
| Roof, engine cover | 20 thick | US, roof measured 20.6; N45 roof 20, unchecked | Single |
| Floor | 20; 16 front and 13 rear in 1940; 21 | N45; F40; UK | **Disputed**, unchecked |

### Turret and gun

| Quantity | Value | Source | Status |
|---|---|---|---|
| Ring, clear diameter | 1600 | M63, Z112 | Confirmed |
| Ring ball race | 1675 | Z112, December 1943 turret | Single |
| Ring teeth, pinion teeth | 362, 13 | US | Single |
| **Outline, side angles, roof heights** | **not found** | | **Largest gap** |
| Front; sides; rear | 90; 75 tapering to 52; 52 | Z112, TA; US measured side 73 | Confirmed. N45's "60" fits neither turret |
| Mantlet, mid-height | 90 | Z112 | Single |
| Turret roof | 20.6 | US | Unchecked |
| Cupola wall | 75, from September 1944 | Z112 | Single |
| Thick turret introduced | No. 183: ordered 1 April 1944; Z112 says July at the lead factory | TA; Z112 | **Disputed**, but before our tank |
| Barrel length | 4645, 54.6 calibres; rifled part 3495 | M49 | **Disputed:** N45 prints 52 calibres, which fits the D-5T |
| Elevation | +22 to -5 degrees | M49 | Single |
| Gun axis above ground | 2020 | M63; M49 2000-2020 | Single |
| Recoil | 280-320, limit 330 | M49 | Single |
| Gun weight | 1150 kg | Museum page | Unchecked |
| Hull machine gun | 12 degrees each side, +16 to -6 | M49 | Unchecked |
| Powered traverse | 25-30 degrees/s at most | M49; motor and gearing give 25; UK 26 (76) | Confirmed. US gearing gives 7: doubted |
| Traverse motor | 1350 W, 5800 rpm, 1389:1 | M49 | Unchecked |
| Slowest powered traverse | 12, or 1.5-2 degrees/s, by control type | M49 | Unchecked |
| Hand traverse, degrees a turn | 0.9, 1.26 or 0.36 | Magazine; M49 gears; US | **Disputed** |

### Drive

| Quantity | Value | Source | Status |
|---|---|---|---|
| Engine | 500 hp at 1800 rpm; 450 at 1750; 400 at 1700 | M49 | Single; the last unchecked |
| **4-speed, km/h at 1700 rpm** | **7.40 / 15.45 / 25.60 / 48.30; reverse 6.90** | M44; US tooth counts give the same | **Confirmed, calculated not measured** |
| 5-speed, km/h at 1700 rpm | 6.65 / 14.25 / 20.00 / 30.50 / 48.30; reverse 7.50 | M44, M49, M63 | Single, calculated |
| 4-speed ratios | 5.000 / 2.390 / 1.450 / 0.765; reverse 5.350 | M44, US | Manuals print 0.756 for top, very likely swapped digits: use 0.765 |
| 5-speed ratios | 5.570 / 2.600 / 1.855 / 1.215 / 0.756; reverse 4.950 | M44 | Single; top should probably read 0.765 |
| Final drive | 5.7 (57/10) | M44, US | Confirmed |
| Which gearbox | 4-speed | N45 and US show 4; M44 and M49 list both; M63 only 5 | **Disputed;** 4 is the better bet |
| Top speed | 55 km/h | M49, N45 | Single. Needs about 1935 rpm, past the rated 1800 |
| Climb; side slope; trench; ford; step | 30 deg; 25 deg; 2.5 m; 1.3 m; 0.73 m | M49 | Unchecked |

**A trap for the sheet:** `forward_speeds_kmh` is read at `rated_rpm` (`src/spec.rs:1122`), but these speeds
are at 1700. At 1800 rpm they are 7.84 / 16.36 / 27.11 / 51.14, reverse 7.31 (DERIVED).

**Not for this tank:** 550 mm track of 167 pitch, 1420 ring, 7.18 / 15.05 / 29.45 / 47 km/h (1940); 60 km/h
(1963 engine setting); 1500 kg, 51.6 calibre D-5T.

## 4. Who does what in Blender

One working file, both in it. The models sit in a scene called `Sources`; the tank grows in the export scene.
**A part has one owner:** once a hand has shaped it, no script touches it again.

**The owner's eye and hand:** which model wins for each part; the turret, pulled over the scan until it looks
cast, with flattened sides, low seam and left bulge; the mantlet; bent fenders and cables; whether it *looks*
like a T-34.

**Claude Code, by scripts in the same file:** scaling each model to 3705 between first and fifth axle and
reporting where it misses the sheet; splitting it into named parts; deleting what is wrong; moving wheels to
the sheet's gaps; building plates; giving the turret its inner surface (90 front, 75 falling to 52 at the
sides, 52 rear, 20 roof) and closing it; pivots, crew and module boxes, colliders; checking every solid.

**As armour, almost nothing of a downloaded hull survives.** These hulls are thin skins; ours must be closed
plates of true thickness. Thickening a skin gives bad corners where plates meet, so a plain new plate laid over
the model is quicker for the bow, sides, rear, floor, roof and deck.

| From the models | Fate |
|---|---|
| Hull plates | Replaced; the model shows where edges, cut-outs and fittings go |
| Turret outer skin | Survives after reshaping, then gets an inner surface |
| Wheels, idler, sprocket, shoes, barrel | Survive after scaling, closing and lightening |
| Fenders, grilles, hatches, lights, boxes, drums | Survive, mostly as decoration |

### Faults that cost the Tiger repeated repairs

From the commit log of `assets/tiger_1/` (MEASURED). Seventeen of its 44 model commits were repairs.

| Fault | From the first file | Does the build catch it? |
|---|---|---|
| Numbers came last: wheels, belly and idler were moved to the sourced positions in November | Numbers first; the script reads one table | No |
| Object scale left unapplied | Build at true size; by hand, scale only in Edit Mode | Refuses |
| Rotation dust, 0.00000016 rad on 17 parts | No object is ever rotated; tilt the points instead | Warns |
| "Smooth by angle" left as a modifier, so it was not exported | No modifiers; mark sharp edges in the mesh | Refuses |
| Open or inside-out plates, one with 52 open edges | The script checks every solid as it makes it | Refuses |
| Plates and sprockets passing through themselves | Cut rather than overlap within one part. Two separate parts may overlap | Refuses |
| Faces of more than four corners on textured parts | Triangles and quads only | Refuses |
| Stock names such as `Cylinder.004`, stray edges | Name object and mesh together; delete loose edges | Warns |
| A shoe nudged 12 mm by accident; an idler's origin 3 m from its wheel | Lock positions; the script compares every pivot with the table | No |
| A shoe reduced from 5,552 triangles by program, then rejected by the owner | Draw it light: the Tiger's shoe is now 1,520 | No |
| One ornate decoration mesh taking most of an hour-long build | Decoration in many small objects | No |
| Substance typed as a name | Link `RHA`, `Cast`, `MildSteel`, `Rubber`, `GunSteel` and the rest from `assets/materials/materials.blend` | Refuses |

Also: `Hull`, `Center_Of_Mass`, `Link`, `Link_Box`, `Pin_Start` and `Pin_End` are fixed names. Other
names are free but must match the sheet. A plate is either all substance or all decoration, never both.
Everything in the active scene is exported, so the scan never goes in that scene.

## 5. The first session

**The owner downloads** numbers 1, 2, 5, 6 and 7 from Sketchfab (it needs a sign-in), or whichever they kept.
Take the maker's original file where one is offered: the glTF version holds triangles only, which are harder
to edit. **Open:** Blender 5.1.2 (the build refuses any other version), the choosing page and the Padikovo album.

1. **Look at number 1 together.** Separate parts or one lump? Right close up? If not, number 6 takes its place.
2. **Claude Code scales it** by the 3705 axle distance, nose toward +Y, ground at Z = 0, origin midway between
   first and fifth axles. It reports the 830 wheel, 2450 track distance, 1846 hull width and 6100 length.
3. **Scale the Zdbice scan the same way** and lay it over. If its sizes disagree with the sheet, it is distorted:
   use it for form only.
4. **Claude Code splits and cleans:** the bar and muzzle ring go, parts get names, wheels move to their gaps.
5. **New hull plates** go over the model from the sheet, beam included. The owner compares them with Padikovo.
6. **Place the turret** by the scan. The 1675 race must fit between the sloped sides. The owner starts pulling
   the turret toward the scan, sides first.
7. **Bring in one part each** from numbers 5 and 6, the machine gun ball and a deck grille, to prove the way.

Positions for steps 2 and 4 (DERIVED, mm along Y): axles +1852.5, +917.5, -112.5, -982.5, -1852.5; sprocket
-2607; hull rear -2914; idler about +2550 to +2610; turret axis +577.5 if the T-34/76 position held. Sideways:
track from 975 to 1475, tyres from 1050 to 1400, lower hull side at 923.

**At the end:** a plain grey tank anyone who knows it names from its outline. New closed hull plates, wheels at
their true gaps with the second the widest, a turret half way to the scan, every part separate and named.

**Not in this session:** textures, weld beads, most fittings, interior, and the second shoe in the game, which
holds one shoe shape today. **Next:** a draft `t34_85.tank.ron` (a proposed name), because
`scripts/tank/build.py lint` needs the sheet beside the blend. Lint compiles the game's own checker, so it waits
until the machine is free for a build.

## 6. What we did not find

1. **Any drawing of a T-34-85 turret.** Two good scans now give its form; neither states a scale or factory.
   The Michulec book is still the lead for a drawing.
2. The hull length over plates with our bow, and where the turret sits. The scans can suggest both.
3. Which upper hull width the later hulls kept.
4. A measured speed in each gear, tooth counts for the 5-speed box, and proof of our tank's gearbox.
5. Shoe thickness, horn size, idler width.
6. A scan of any tank named by factory, a scan of an interior, or a survey with a stated scale.
7. Good photos of a real engine or transmission bay, or of the whole belly.
8. A usable model of the V-2 engine or gearbox, and any model proven to be a No. 183 tank of 1944-45.
9. The running gear atlas behind the CAD shoe (probably Volkov and Shchudrov, 1949). It should hold
   dimensioned wheels, sprocket and shoes, so it is the best paper to chase next.
10. Whether number 1's parts are separate objects. Its page does not say; only opening the file will tell.
