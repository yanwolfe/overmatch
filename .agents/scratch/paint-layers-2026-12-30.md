# The paint layers go into the game: landing paper (30 December 2026)

What goes in is the approved page: `tmp/art/surface/index.html` (law: `work/weather/src/tank_weather.wesl`), with fading 60, grime 60, seam wash 70, rain streaks 90, soot/fuel/rust 100, plate tones 70, pale edges 70, polished steel 80, dried mud 80; Tiger 100 %, T-34 65 %. Uneven shine and many colours in one paint stay out. All of it is view only: no sim, no wire.

Read against main 84077ced9, `lane/shell-marks` and `lane/valley-mud`. M = measured, D = derived, A = assumed. **Nothing was timed.**

## Decided differently from your guess

- **Tables never land without a reader.** Your (a), tables first, would put files in main that nothing draws. Each table comes with the layer that reads it.
- **Seams do not share the open sky's table.** Sharing saves about 2 MB a kind (M) but costs every tank pixel one more read, on LOW too, and rewrites a picture that has shipped.
- **Places are looked up by cell, not by part.** A pixel then walks 0.4 places on the Tiger and 0.6 on the T-34, at worst 6; by part it walks 8 to 9, at worst 31 (M).
- **Two finds on the way.** The painted steels' third map is read on every painted pixel, and nothing of it reaches the picture: its shading channel is white (M, all three), and paint replaces the other two. Their colour maps ship and are never loaded. Together 5.9 MB on disk (M).

## 1. Landings

Each is whole, with its tests, its lines in `tank-surfaces.md` and a hosted look at both tanks before and after.

| | Lands | Shows |
|---|---|---|
| 1 | The one function between the livery's paint and the worn edges, with every layer that needs no new file | Fading, grime, rain streaks, pale edges |
| 2 | Plates, in the triangle file that exists (`<tank>.edges.bin`) | Plate tones |
| 3 | Seams from the build, one file a year; places | Seam wash; soot, fuel, rust, boots, drips |
| 4 | The two changes to a shipped law | Dried mud, polished steel, belts included |
| 5 | The painted steels' relief comes from the noise already read, and the texture packs go | Nothing new. If a picture shows the difference, it does not land |

**The shell marks (#593) go first.** They edit the same place in the shader and number each moving part. I need that number: one record a moving part says where it rests in its body, so a hatch or the gun reads the seams and the sky where it rests, open or shut. If the marks are not in main when I get the bay, I build on their branch.

**Seams** are found in Blender during the build, as the far shapes are (3 to 5 s a tank, M). **Drips** come from the build too, since fittings differ by year. **Hand-written places** are laid into the cells by the game while it loads, so an edited place needs no rebuild and cannot go stale.

Build output is recorded in the certificate and refused when its sources changed, as `edges.bin` and the open sky are. The fixture tank gets one seam, one plate border and one place.

## 2. What goes

| Goes | Landing | Reads a pixel | Else |
|---|---|---|---|
| The painted steels' third map; their unused colour maps | 1 | 1 map a projection | 6 files, 5.9 MB on disk |
| The dirt's own look at the open sky, shared with the layers | 1 | 1 on a dirty body | about 8 lines |
| The mud's wet and dry colour mixed on the processor | 4 | none | about 10 lines |
| The painted steels' normal maps; the pack of the spare track shoes, which becomes a plain finish with grain | 5 | 1 map a projection | 6 files, 6.2 MB; three texture bindings; 150 to 200 lines (A) |

Nothing goes from `tank_edges`, `tank_wear` or the livery: the edge lookup now serves the pale edges too, and paint worn to primer is still its own thing. The page's uneven shine, its test views and one of its noise reads are not carried over.

**What comes** (A, from the page's sources): shader 250 lines, build 200, Rust 200, tests 270.

## 3. Data

| Number | Where | Label |
|---|---|---|
| How weathered this tank is: Tiger 1.0, T-34 0.65 | its livery, beside `worn` | Taste. **The one new number a tank** |
| Places: boots, soot, fuel, rust, each on a named part | its `wear.ron`, beside `hands` | the point Measured or Derived with its source, the size Taste. Tiger 23, T-34 25, drafted; every part exists today (M) |
| The nine strengths | new `assets/materials/weather.ron` | Taste, for all tanks |
| Polished steel: colour, gloss, metal | `visuals.ron`, beside `worn_steel` | Taste, for all tanks |
| Soil in the grime | the livery's `dirt.colour`, there today | unchanged |
| Dried mud | the ground's own dry and wet colours, there today | unchanged |
| Cell and brick sizes, reach | the build and the loader | Resolution |

Nothing per paint. The nine strengths times the tank's number go into the record the shader already reads for its paint. As on the page, that number scales fading, grime, wash, streaks and stains only. The bare numbers inside the function stay in the shader under its standing "TASTE" note, as in the wear and the dirt.

**Tank three needs** a livery with that number, a `wear.ron` and a build. No code.

**Dried mud will differ from the page**, which made it from the valley's one dark soil times 2.1. The game takes the ground's own dry colour. On the valley lane's mud that is about half as light as the page (0.068 against 0.128), on loess a third lighter (0.165) (D). I land it without a factor and put the picture beside the page. If it reads weaker than what Yan approved, one Taste factor is added, and the report says so. On main, mud has no dry colour yet; the valley lane brings it.

## 4. What each case shows

| Case | Shows |
|---|---|
| Tiger's two paints, T-34's one | The layers work on the finished paint, whatever it is |
| A plain-coloured tank | The same. A livery without the number is refused |
| T-34 1944 and 1945 | Each its own seams and drips; plates and hand-written places are shared |
| A part with no place | An empty list, a stated fact: every other layer still shows |
| A place on a part the model lacks, or outside that part's box | Refused at load, naming file and part |
| A triangle without a plate | Only on what turns; anywhere else the build refuses |
| Wheels | No plate tones, pale edges, streaks or seam wash, as on the page; teeth and rims polish by the radius the belt runs on |
| Unpainted parts | Dirt only, as today |
| A damaged tank | Paint as when whole. The contact shade still opens up as today |
| Far away | Each layer thins out by pixel size, as the worn edges do |

## 5. Cost

Upper bounds (D) from reads timed before on a GTX 1650, on LOW at a quarter of its rated speed, with tanks over 30 % of the picture (A): a plain read 0.015 ms, a noise read up to four of those.

| | New reads, near and painted | At most |
|---|---|---|
| Fading, grime, pale edges | 3 noise | 0.18 ms |
| Plate tones | 1 buffer | 0.02 |
| Seams and places | 1 for the cell, 1 near a seam, 1 to 2 a place | 0.05 |
| Rain streaks | 3 noise on steep faces (half the Tiger's paint, a third of the T-34's, M) | 0.09 |
| Polished steel, dried mud | 1 noise on handled edges, teeth and shoes | about 0 |
| **All layers** | | **0.34** |
| Worn edges and dirt, today | 4 noise, about 3 buffers, the belts' sums | 0.33 |
| Gone with landings 1 and 5 | 2 maps | -0.06 |
| **All three together** | | **0.61, against a budget of 0.5** |

So LOW may not fit. If the timing says so, in this order:

1. **Worn edges read the layers' noise instead of their own two: -0.12.** Nothing is lost, but shipped edges change shape a little, so a picture decides.
2. **LOW drops the rain streaks: -0.09.** The dearest layer by reads, about 3 % of the picture (M), and thin lines that LOW's fewer pixels blur first.
3. **LOW drops the seam wash, then the places: -0.05.** Small dark marks that merge with the contact shade beside them.

LOW keeps fading, grime, plate tones and dried mud: the largest share of the picture for the fewest reads.

No preset reaches this shader today. A drop would be one new row in `Look`, applied to all tank surfaces at once, so the warm-up still draws one variant. It is not built before a timing asks for it.

**Memory a kind and year** (D): seams 3.7 MB on the Tiger, 2.9 on the T-34; plates 0.5; places under 0.1. One new texture binding, no new storage table: 12 of the 16 that the oldest DirectX 12 cards allow, as after the marks.

## 6. What the layers do not touch

X's view, the garage's damage model, the armour view and the insides draw materials of their own; the pen cam draws the model's plain colours. None of them changes. The garage's section view and a thrown turret wear the tank's surface, so they carry the layers with them.

## Not checked

- The page showed whole tanks at rest. How seams look on a hatch swung open is unseen.
- Dust shifts slightly in landing 1, since the shared look at the sky is taken a little farther off the surface. Before and after will show it.
- Prices are bounds from read counts, not timings.
