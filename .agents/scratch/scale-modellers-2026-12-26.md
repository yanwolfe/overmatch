# What scale-model painters can teach us about tanks and places that look used (2026-12-26)

Looks only, for the game's tanks, garage and map. Three readers studied the craft; this note compares it with our surface page.
READ = page opened. READ* = opened through a tool that summarised it. EXCERPT = search result only. SEEN = I looked at the picture.
OURS = read in the page's source, or seen in a picture of it. DERIVED, INFERENCE = worked out here. Letters in brackets: section 5.

**Short answer.** Painters overdo damage and underdo dirt; the good ones ask of every mark "what touched this, and when?". Our page
already has the hard part: earth sorted by height, rain that takes dust before mud. It is wrong in three places: the track is
orange however far it drives, every edge chips alike, and rust runs from every seam. All three get better by becoming simpler.

**"Consumables are likely to be unpainted": yes, with one addition.** They were not painted *with the tank*. Shoes, shells, rope and timber
are bare; cans, drums and crates are painted, but by another factory in another colour. No master states the rule outright; several
work by it ([W] READ, [N] SEEN), and one forum poster says it (EXCERPT [F]).

## 1. The five things worth taking
Ranked by how much a player would notice against what it costs to compute. Costs are guesses from the page's own price table.
### 1. Earth in layers that says where the tank has been
- *What:* pale dust on flat tops, old dry mud low down, fresh dark mud lowest and on the wheels. About half of Wilder's work is earth (READ [W]). In 1942 colour photographs pale earth covers much of a Sherman's sloped hull (READ, seen by the reader [L]).
- *Cause:* the ground under the tracks and the distance rolled on it. The game knows both, and `ground_types.ron` already gives each ground a dust colour and a softness. Rain and fords clean it; the game has no rain in a Battle yet.
- *Ours:* **mostly has it.** Dust by facing and open sky, mud by height and distance from the belt, rain in the right order, mud that dries and cracks. **Lacks:** fresh mud over old (one wetness for all mud, so a new splash wets last week's), and the ground's own colour (one dust, one mud).
- *Cost:* one more number per tank and one colour. No new picture.
- *Show it:* press Drying in the sun, then Wet field: a dark band climbs over the pale cracked one. Add a choice of ground: sand, dirt, mud.
### 2. Bright where it runs, rusty where it stands
- *What:* guide horns, the shoes' ground faces, sprocket teeth and wheel rims rub to dark steel with small bright points; rust stays in the hollows (READ [S], [W]). Parked, it all goes orange. Crews remember rust on the tracks in garrison, mud and dust in the field (READ, forum [C]). Paine disagrees: tracks "should always be rusty" (READ [P2]). I side with rubbing, because it has a cause.
- *Cause:* metres driven since the tank last stood wet; then weeks parked.
- *Ours:* **wrong.** The shoes' rust is a fixed pattern that no slider reaches, and the horns, which rub most, are among the most orange things on the tank (SEEN, wear at .6). Wheel, idler and sprocket faces are right: a list in the data says where the belt rubs.
- *Cost:* one number per tank. The list of rubbed faces exists.
- *Show it:* two buttons, "Drive all day" and "Stand a month". The spare shoes on the bow stay rusty while the running ones turn dark and bright, which explains itself.
### 3. What was not painted with the tank looks like itself, and has its own age
- *What:* each loose thing keeps its own material and colour, and shares only the last coat of dust. Wilder painted a scrounged fuel drum apart so it looks newer than the tank, then dusted both alike (READ [W]). A replaced part is the same idea: Paine's worn bomber wears parts from newer aircraft (READ [P4]).
- *Cause:* the thing's material, and when it came aboard. The game already repairs modules in a Battle, so a mended part can come back younger.
- *Ours:* **half.** Guns, pipes, cables, glass, tyres, saw and spare shoes have their own finish, from data. **Lacks:** age per part (one Wear for the whole tank; only hits remember when they came), cloth, and anything loose.
- *Cost:* one number per part, as the page already sends for touch. Loose things cost shapes to draw, so few of them.
- *Show it:* click a wheel, press Replace: it returns clean and a shade off, then catches up as Dust and Wear rise. Add one canvas roll and one can to "What is not painted".
### 4. Wear follows hands and boots, not every edge
- *What:* hatch rims, handles, steps and fillers go shiny and dust-free; the rest stays quiet. Side scrapes run lengthwise, from walls and trees; about 1 mark in 8 reaches metal (READ [W]). "If a chipping pattern is visible from every angle equally, it is probably too regular" (READ [T]). A Sherman commander: paint scuffed and shone, it hardly chipped (READ, second-hand [C]).
- *Cause:* the crew's path (hatches, handles, fillers, steps) times time in service; walls and trees touched; hits.
- *Ours:* **half wrong.** Right: shine first, then primer, steel last; touched places lose their dust. Wrong: every edge chips by the same rule, so at "a year" the box, the grille and each hatch wear one pale outline (SEEN). Left and right are mirrored, though crews favour a side.
- *Cost:* less than now: one term goes. The path is marked in each tank's data and enters the wear picture we already plan.
- *Show it:* at "a year", a button "Where the crew goes" that tints the path; the wear should sit under the tint and nearly nowhere else.
### 5. Stains start somewhere and run down
- *What:* rust below bare steel, hinges and thin straps; soot under the exhaust; fuel round the filler; grease at the hubs. Fresh is dark and shiny, old is dull and dusty (EXCERPT [T]). Fuel stains lasted until rain (READ, second-hand [C]).
- *Cause:* rain on bare steel, engine hours, refuelling. Each has a source, a size and an age.
- *Ours:* rust is **wrong**: it streaks near every seam, above it as well as below, because the page stores only the distance to a seam, so a painted box is striped red at "a year" (OURS, SEEN). Rust under a hit is **right**: it starts at bare steel and runs down. Soot is there; fuel and grease are **missing**.
- *Cost:* a short list of sources per tank, each a small sum like a hit mark, but far fewer.
- *Show it:* a Refuel button: a wet run from the filler cap that dulls under dust and leaves in Rain.

**Before any of this goes into the game:** the page's shader names places on this one tank (six boot spots, the exhaust mouths, the muzzle, part numbers). There they must be marks in each tank's data, with one law for all.

## 2. Technique by technique
| Technique | Imitates | Where it belongs | Cause | Ours today | Worth it |
|---|---|---|---|---|---|
| Dust coat | settled soil | flat tops; not on handles or narrow raised parts | dry ground, distance | yes; one colour for all ground | yes |
| Dry mud, spatter | old splash | below the fenders, wheels | soft ground, distance | yes | yes |
| Fresh mud over old | today's splash | lowest, wheel rims | the last ground crossed | no | yes |
| Rain runs, tide marks | washed dirt | steep faces, below edges | rain, slope | yes | yes, once it rains |
| Polished running gear | rubbed steel | horns, teeth, rims, ground faces | metres driven | wheels yes, shoes wrong | yes |
| Shine from hands and boots | rubbed paint | hatches, handles, steps | crew's path, time | yes, but mirrored; never on bare things such as the saw's handles | yes |
| Scratches, shallow chips | scuffed top coat | hatch rims, cupola, fender edges | crew, walls, trees | wrong: every edge | yes, fewer |
| Deep chips | steel showing, painted dark brown, not silver | centre of the larger marks | hard knocks | half: steel is last, but reads pale | yes, darker |
| Red primer in chips | the coat under the paint | deep chips only | a deep chip | yes; strong at "a year" | yes, less |
| Rust runs | oxidised bare steel | short, below its source | rain, time | wrong: every seam | yes |
| Soot, burnt pipe | exhaust | pipe mouth, plate below | engine hours | yes | yes |
| Fuel, oil, grease | spills | filler, grilles, hubs | refuelling, upkeep | no | yes |
| Fading | sun | flat tops, softly | months outdoors | yes, but tied to service, not sun | later |
| Part of another age | a repair | one wheel, one panel, a box | a mended module | no | yes |
| Canvas, tied load | the crew's home | off-centre, low, tied, clear of hatches and sights | the crew's choice | no | later, as kits |
| Chalk marks | work notes | new parts, arm's reach, short | a delivery, a repair | no | later, garage first |
| Dark wash in corners | shadow, and real grime | seams | weather | too strong: up to 62 % darker on top of real shade (OURS) | as thin brown dirt |
| Panel gradients, bright edges | light | nowhere | none | nearly none; keep it so | no |

## 3. Rules for places
### The garage
1. **One job half done**, its tools and the removed part beside it. What an open panel shows must exist (Paine, READ [P3]). The best cause is the player's own last Battle.
2. **Stains lie under their source:** oil under engine and hubs, wet track marks from the yard door that fade towards the stand (INFERENCE from Paine's hardstand stains, READ [P5]).
3. **New things look new, each in its own colour:** brass shells, bare shoes, painted crates and a blue hand truck beside a hull still in primer (SEEN [N]).
4. **Group by task, then leave floor empty,** and set nothing square to the walls. Clusters look natural because of the gaps (READ, a shop's guide [G]).
5. **Traces before people:** a newspaper left on a chair makes an empty room lived in (SEEN [M]).
### The map
1. **Every path leads somewhere:** gate, well, barn, field. No grass on it or under a parked vehicle; one set of ruts beats a perfect road (READ [H]).
2. **One interrupted task per yard:** a bucket at the well, half-stacked wood, a cart on three wheels. Van Gils's test: does it help the story? If not, out (READ [V]).
3. **One dirt for all:** wall feet, carts and tanks wear the colour of the ground they stand on. Judges mark down muddy wheels on clean track (READ [A]).
4. **Density is mood:** open reads as melancholy, crowded as comedy or action (READ [V]). Leave most yards quiet.
5. **What people do changes the ground:** the fire melts the snow round it, boots flatten the way to it (READ, SEEN [P1]). In a game an object also promises cover: small things must look too small to hide behind (INFERENCE).

## 4. What not to copy
- **Painted light:** gradients per panel, highlights from above, bright edges. They stand in for a sun a model never gets; our tanks turn under a real one. Test: turn the tank round; whatever stays lit is painted light. Watch our sun fade, which lightens tops by up to about a fifth (DERIVED).
- **Black in every corner.** The game's shade already does it. Keep the dirt, drop the darkness.
- **Lighter colours "for scale".** They imitate air; the game has haze.
- **Chips enlarged to be seen.** Nobody states a real size. Ours are cells of about 10 mm (DERIVED), which is believable: change where they are, not how big.
- **Everything at full strength.** Wilder says he took each step "to the extreme" to show it (READ [W]). A shelf model tells a whole life at once; a tank in play tells its last hour.
- **A red primer wheel as a habit.** Painters call it overdone (EXCERPT), and we found no wartime photograph of one. Only after a repair, one at a time.
- **One pattern for a whole platoon.** Parked tanks of one place and month differ in dirt (READ, seen by the reader: https://www.loc.gov/item/2017878399/ ).

## 5. Sources
### Ten pictures to look at
1. [W] http://www.missing-lynx.com/articles/other/awpaint/awpaint.htm , picture 7: scrapes sit round the cupola, and the big side plate stays nearly empty. SEEN
2. [W] picture 13: thin pale runs down the side, clean plate between them. SEEN
3. [W] picture 16: spare shoes, canvas and lamp each keep their own look under one dust. SEEN
4. [W] picture 17: soot only under the two pipes; small rust at the hinges. SEEN
5. [N] https://www.martinkovac.com/project/diorama/night-shift-at-the-tank-factory : bright brass shells, a grey gun, crates and a blue hand truck, each its own colour against one hull in primer. The chalk drawings are the artist's fun. SEEN
6. [B] https://commons.wikimedia.org/wiki/File:Bundesarchiv_Bild_101I-310-0898-25,_Italien,_Panzer_VI_(Tiger_I),_Reparatur.jpg : the real thing, 1944. Mud packs whole wheel faces, the side above is pale and dry, parts and tools lie where they were dropped. SEEN
7. [P1] http://sheperdpaine.atspace.com/mimi.htm : the camp beside the tank: can, coffee pot, bedrolls, and bare earth where the fire melted the snow. SEEN
8. [P2] http://sheperdpaine.atspace.com/sherman.htm : one strapped canvas bundle on the rear rack, buckles and all; the deck stays clear. SEEN
9. [M] https://craftsmanshipmuseum.com/wp-content/uploads/2022/09/MPS18-BarberShop.jpg : nobody there, and a newspaper on the chair. SEEN
10. [L] https://www.loc.gov/item/2017878416/ : colour, 1942. Pale earth over the hull, a darker turret, no obvious chips. Seen by the reader; the page refused me.

**Texts:** [P3] http://sheperdpaine.atspace.com/patton.htm · [P4] http://sheperdpaine.atspace.com/b17g.htm · [P5] http://sheperdpaine.atspace.com/b29.htm · [S] https://www.scalemodelshop.co.uk/how-to-weather-tank-tracks/ · [G] https://www.scalemodelshop.co.uk/1-35-tank-stowage-accessories/ · [T] https://not-toys.com/scale-models/modeling-guides/how-to-weather-tank-models/ · [C] https://forum.finescale.com/t/ww2-tankers-perspective-on-paint-wear-us-vehicle/150569 · [F] https://cs.finescale.com/fsm/modeling_subjects/f/3/t/1942.aspx · [V] https://modelphilosopher.com/storytelling-with-marijn-van-gils-and-barry-biediger/ · [A] https://www.amps-armor.org/Home/JudgingRules · [H] https://hobbyisthaven.com/blogs/blog/how-to-build-a-diorama-base-terrain . Also used: Rinaldi, http://www.missing-lynx.com/articles/other/oilpaintrenderingmr_1.html and http://www.missing-lynx.com/articles/other/modulationmr_1.html ; Zaloga, https://mojobob.com/stuff/Zaloga%20-%20Olive%20Drab.pdf

**Weak spots:** crew memories are forum posts; most track and spill advice comes from shops; nobody gives chip sizes or counts. Costs here are not measured.
