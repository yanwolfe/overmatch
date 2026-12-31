# The trees' landing: build plan (landing 6 of #637, with #635)

Game state only. Labels: **M** measured, **D** derived, **R** read (paper, code or source), **G** guess. Design: `breaking-one-design-2026-12-30.md`; behaviour: `trees-that-hold-2026-12-29.md`. Nothing here was run.

## 1. Do trees read nothing of landings 3 to 5?

**True.** Foot, fall and crown read no blow by energy, house data or holes; the crown snaps by today's landing law. Rounds and bursts at a tree wait for 3 and 5.

They stand on **1**, Carry holding a tree through its roots' joint, and **2**: `spent` by joint, and the cheapest cut priced for turning too. The design does not yet say how that cut is found.

Missing from every landing:

| Missing | Smallest piece |
|---|---|
| A pull of bounded, fading force: Avian caps only prismatic and revolute motors (R) | One solver row in the game's `src/avian_ext/hold.rs`: an impulse against a point's motion, at most force × step. Ties and soil share it; no fork patch |
| Matter under the ground line that can leave: `Footing::Buried` never does (R) | It may leave where its ground joint opens longer than the touching distance; mortared footings stay |
| The ground's strength | Section 2 |
| The valley's tree kinds, not on main (R) | Merge them first |

## 2. What the ground bears (#635)

One field per ground type: rigid, or a shear strength, kPa, for a wet March.

| Ground | Range | **Take** | Source |
|---|---|---|---|
| Wet loam (reference, not on this map) | 12–30 R | 20 | [SNiP 2.02.01-83](https://elima.ru/scripts/ground.php), soft loam |
| Turf | 15–45 G | **25** | [Topsoil vane tests](https://doi.org/10.1111/j.1475-2743.1991.tb00847.x) give 38–44 settled (D, from an excerpt); [forest soil](https://www.seefor.eu/vol-9-no-1-duka-et-al-soil-measurements) 32 at its wettest (R); lowered for March |
| Loess: road, yard, cut bank | 8–30 R | **17** | [Saturated 12 kPa, 21°](https://www.mdpi.com/2673-7094/6/4/107), at 0.75 m (D) |
| Black earth, ploughed | 10–40 G | **15** | No March value found; loosened, so below turf |
| Mud | 3–20 G | **8** | "Very soft" clay is under 12 (R) |
| Gravel | 5–15 G | **10** | Friction 35° at 0.75 m (D) |
| Concrete | – | rigid | |
| River sand, no type yet | 5–10 G | 7 | Friction 30° at 0.75 m (D) |
| Snow | – | none | Only a look (R) |

**It must not set how hard a tree is to turn over.** At the peak, soil gives about 7 % of the hold, windward roots 54 %, the plate's weight 31 % ([Coutts 1986](https://academic.oup.com/forestry/article-abstract/59/2/173/567584), R through a thesis). The roots' pull stays the tree's own datum: 10 kPa, 2–15 kJ/m² (R). Check: a 2.2 m plate gives 211 kNm (D); pulling tests give 167–283, wet 122–206 (D from R).

| Use | Law | When |
|---|---|---|
| Root block, sliding | Up to 9 × strength × width per metre of depth, plus strength × base. In place 215 kN on mud, 630 on turf (D), against 210–350 to turn it (R): it turns first, but may slide on mud. Torn out at 30 km/h it slides 5.2 m on mud, 1.8 on turf (D), not the drawing's 11. Its edge bears 5 × strength: 125 kPa on turf, 40 on mud (D); the drawing assumed 150 | With the trees |
| Foot of a fence or pole | Today's rows (`dug_in_mud` 20 kPa, `staked_in_mud` 17, R) keep their coefficients and read the site's strength | With the trees |
| Treading a post in | Take's held press, the ground as the weaker side, 5 × strength × area | Waits |

A piece trodden in stops being a body and stays drawn where it was pressed (today's `Crushed` record). Driving reads none of this.

## 3. The laws

| Law | Reads | Adds to the owner's state | In the tick | On the wire |
|---|---|---|---|---|
| **Tie** (Part) | Strength left, opening length, distance between faces | A list of ties; pays into `spent` | Born in Part; acts in the next solve; paid in Give's account | Cracked when the piece leaves, parted when paid |
| **Rooted earth** | Its substance: density, pull | Nothing: ordinary chunks, about 8 sectors a tree (Resolution: which side tore is visible) | Leaves with its piece | The piece's pose |
| **Soil** | Ground strength, depth and width under the line | Nothing | Same row, same solve; replaces terrain contact for earth chunks | Nothing |
| **Brush** | Its strength against the press; true mass | Pressed or not, one byte a tuft | Take; a pressed tuft pins its limb | The byte |

- **Limbs** stay rigid until they part: wood opens 1.7 mm (R), so no tie. Bending first, or hanging by fibres, is left out.
- **Nothing says "tree".** A pole in mud opens 15 cm, a stake 3 cm (R): both get ties. A hedge is brush on stakes.
- **`RootPlate` and `AreaShare` go** with their stand-ins (1 J/m² to open, 1 MPa to slide, R). A ground joint, the fir's too, becomes an ordinary seam: area, pull, tear work.

## 4. What the player sees

Speeds are the tank's, km/h. Lime: R, hand model (T-34-85: the Tiger's outline at 32 t). Others: G, scaled by foot strength.

| Kind (foot, D) | Hull's middle, 10–20 km/h | Track line, 10–20 km/h | 30 km/h |
|---|---|---|---|
| **Lime**, 74–87 cm (167–415 kNm) | Both stop, belly on the block. Down in 3–6 s; on mud or against the T-34-85 it may stay leaning, 28–66° | Tiger passes, at about 2 from 10 and 6–9 from 20, rolling 27°. T-34-85 stops from 10; from 20 passes, swinging up to 36° | Roots tear by 0.5 s, down 1.5, still 4. Middle: Tiger usually passes at 6–11, T-34-85 stops. Track: passes at 13–18, 6 on mud |
| **Poplar**, 85–96 cm (300–700) | Both stop; it leans, may stand | Tiger stops or crawls; T-34-85 stops | Tiger passes slowly or stops; T-34-85 stops; down in 2–5 s |
| **Willow**, pollard (20–78) | Both pass, losing 2–8; down in 1–3 s | Same, with a lurch | Hardly slows; still by 4 s |
| **Fruit**, 47–49 cm (17–73) | Both pass, losing 2–6; the drawn 20 cm tree costs 0.1 (R). Crushed in 1–3 s | Same | Over at 1 s, still by 3 |

**Absurd:** a 20 cm tree stops a tank; a lime falls at 10 km/h with no slowing, or stands unmoved at 30; one second after landing a limb still turns faster than once a second; a piece is pushed over 10 m; torn roots carry no earth; a tree hangs in the air.

## 5. What it costs

| | One lime | Ten trees |
|---|---|---|
| Ties, and as many soil rows, at most | 8 (D) | 80 |
| Moving bodies | 1–5 (G); today 40 (M) | 10–50 |
| Poses, 28 bytes × 32/s (R) | 1–4.5 kB/s; today 36 | 9–45 kB/s |

The client draws pit, torn roots, twigs and dust, each with its warm-up specimen. Map: 568 trees × 8 = 4,544 more chunks (D), without colliders until they leave. **Rethink** if ten falls add over 2 ms a tick (G; mean bar 18.75, R).

## 6. The build

**First, measure today** with the ram recorder (`ram-tree.json`, comes with the valley), hosted: middle and track line, both tanks, three nudged runs each; the lime at 10, 20 and 30 km/h, the others at 20: 72 runs (D). After commit 2, bench the row: a block on eight ties under a parked tank.

| # | Commit | Files | Test: invariant → mutant |
|---|---|---|---|
| 1 | Ground strength; fence and pole feet read it | `ground_types.ron/.rs`, `ground_field.rs`, `attachments.ron/.rs`, siting in `breakage.rs` | A foot holds in proportion to its ground → constant left in the row |
| 2 | The row | `avian_ext/hold.rs` | Never adds energy, never exceeds its force → clamp dropped, sign flipped |
| 3 | Ties; buried matter may leave | `fracture.rs`, `breakage.rs` | Work paid equals work owed; none pulls after → debit skipped. Mortared footing stays → criterion dropped |
| 4 | Rooted earth baked; old plate deleted | tree bake, `materials.ron`, `attachments.rs`, `species.ron`, fir | Earth leaves with its tree → sector left behind |
| 5 | Soil on earth chunks | `hold.rs`, `breakage.rs` | A block slides less on stronger ground → strength ignored |
| 6 | Brush | tree bake, `debris/press.rs` | A pressed tuft stays pressed and pins its limb → state not kept |
| 7 | Wire and view | `net/protocol.rs`, `view/wood.rs` | A late joiner sees the same ties parted → record dropped |

Then glossary, design, the recorder again; the owner drives.

**Goes:** `RootPlate`, `AreaShare`, `broadleaf_root_plate`, their rows and tests; the soil's "grips without bound" stand-in.

**Risks, worst first:**
1. The row works outside the contact solve while the tank stands on the block it lifts: jitter or creep. Hence the bench.
2. Trees stop tanks more often than is fun: the owner's drive judges.
3. Landing 2's cut is late; commits 1 and 2 do not need it.

**How long (estimate):** 1.5–2.5 days after landing 2; commit 1 alone 2–4 hours. Comparables, first commit to merge (M): strength-limited contact 48 h, lasting wrecks 16, guns' blast 8; Carry 18, unmerged.

## 7. Still a guess

| Guess | Settled by |
|---|---|
| Black earth and turf in March | A hand vane test |
| Rooted earth 1.7 t/m³; how far roots draw before they part | Winching tests carried past 40° |
| How wide a torn block digs | Photographs of pushed stumps |
| Poplar, willow, fruit | Recorder runs after commit 5 |
| T-34-85's own bow and belly | Its game model in the same runs |
| Pollard feet: height understates them | A pollard's pulling test |
| Brush strength, about 1 kPa | The owner's eye |
