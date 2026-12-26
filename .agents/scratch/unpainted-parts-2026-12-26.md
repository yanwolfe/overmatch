# What was not painted on a T-34-85 and a Tiger I, and the grooves in their guns (2026-12-26)

Looks only, for the game's tanks. READ = I read the page or looked at the photograph. EXCERPT = I saw only a
search result's quotation, the page itself did not open. MEASURED = from our model files. DERIVED = worked out here.
UNSOURCED = from memory, nothing found.

**Short answer.** The clear miss is the machine guns: both tanks' barrels and bodies wear `GunSteel`, which takes paint
(READ, our data). They were separate oiled weapons of dark steel. Also painted today and bare in truth: the inside of
the main gun. Its front face was very likely bare too.

| Part | T-34-85 | Tiger I | Basis |
|---|---|---|---|
| Machine-gun barrels, bodies | bare, blue-black, oiled; edges rubbed bright | bare, blued, going plum-brown | T-34: READ [1][2][3]. Tiger: a dealer's listing [4], weak |
| Machine-gun ball | dark steel on a museum piece, page leaves it painted | painted | T-34: READ [3], unsure for service tanks. Tiger: UNSOURCED |
| Main gun, inside | bare, greased or oiled after cleaning | bare, oiled | T-34: READ [5]. Tiger: EXCERPT, Tigerfibel |
| Main gun, front face | bare, greased: fine lines are cut in it for the sight check | under the brake: the barrel's end is unpainted | T-34: line marks READ [5], bare is my inference. Tiger: READ [6] |
| Main gun, sliding part | bare and greased, but the mantlet sleeve covers it | bare, covered by the sleeve | T-34: slides greased READ [7], sleeve MEASURED. Tiger: READ [8] |
| Main gun, outside | painted | painted | photographs, READ [9][10] |
| Unpainted gun surfaces in general | kept greased; painted ones must not be greased | same practice | T-34: READ [7]. Tiger: UNSOURCED |
| Exhaust pipes | paint burns off, scale and rust | factory paint on pipes and covers, then heavy rust; disputed | T-34: UNSOURCED. Tiger: EXCERPT, a forum |
| Tow cables | bare wire, dark with grease, glints | painted once fitted, soon rubbed | T-34: photograph, READ [9]. Tiger: EXCERPT, forums |
| Tow cable heads | not the tank's paint: a made, replaceable item; bare or a dark factory coat | same | the owner's reading; UNSOURCED, no source for the coat is known |
| Shackles, tow hooks | painted, rubbed where used | painted: same tone as the hull | T-34: UNSOURCED. Tiger: photograph, READ [10] |
| Tools | saw as we model it: bare blade, plain wood | hand tools bare steel and wood; jack and track tools painted | T-34: UNSOURCED. Tiger: EXCERPT, forums |
| Tool clamps, hinges, handles | painted, rubbed: wear | painted, rubbed: wear | UNSOURCED |
| Sprocket | painted; rollers and rims run bright | painted; tooth tips bright | T-34: contact READ [11], bright is inference. Tiger: photograph, READ [10] |
| Wheel faces and idler rim | painted; bright where the shoes' horns and the belt run | same | T-34: contact READ [11], bright is inference. Tiger: UNSOURCED |
| Track, spare shoes, tyres | bare steel, rubber | same | UNSOURCED, not in dispute |
| Lamp glass, periscope glass | bare glass; the housings painted | same | UNSOURCED; a US manual says sights are not painted, READ [12] |
| Aerial | insulator kept clean, so not painted; rod UNSOURCED | UNSOURCED | T-34: READ [13], inference. We model only the base |
| Canvas covers | bare cloth; on muzzle, breech, guns; off before action | muzzle cap, then none | T-34: READ [5][14]. Tiger: EXCERPT, Tigerfibel |
| Hatch seals, turret ring | bare rubber or greased steel, hidden when shut | same | UNSOURCED. Our T-34 cupola race does not show in the page's pictures from outside (MEASURED) |

A Soviet order of 1941 on painting guns says the same in general: unpainted parts of barrel and breech, sights and
labels are not painted over (READ [15]).

## Grooves

| | ZiS-S-53, 85 mm | KwK 36, 88 mm |
|---|---|---|
| Grooves | 24, READ [5] | 32, READ [6] |
| Direction | right, EXCERPT, service manual of 1969 | right, EXCERPT, sister gun Flak 18/36 [16] |
| Twist | constant, one turn in 25 calibres, READ [5] = 2.125 m (DERIVED) | not found. Flak: 1 in 45 growing to 1 in 30, EXCERPT [16] = 3.96 to 2.64 m (DERIVED) |
| Depth, width | 0.85 mm, 7.5 mm: EXCERPT for the 52-K, the 85 mm anti-aircraft gun; using it here is inference | 1.5 mm, 5 mm, READ [6]; Flak 1.0 mm, 5 mm, EXCERPT [16] |
| Our model's barrel | hollow, 42.5 mm radius, smooth (MEASURED) | open tube, 63 to 78 mm radius inside, so too wide for 44 mm (MEASURED) |

We do not model grooves. The page needs no triangles and no picture for them: the shader follows each view ray to the
true surface (land, side of a groove, or its floor), so the teeth hide what is behind them and notch the front edge.
At the real 0.85 mm they read as teeth, clear in the sun and fainter in the shade. The 0.5 mm broken edge at the mouth
is UNSOURCED. Turning stays at 60 pictures a second on this Mac, down the barrel too (MEASURED).
The T-34's whip antenna is made of 1 m rods, one to four; two reach 8 km on the move, READ [13]. Whether it was painted is UNSOURCED; the page paints it.

## What the game would change

- Both tanks: one new visual, blued steel, `takes_paint: false`, and a material key with GunSteel's own facts that wears it.
- T-34-85: `Hull_MG_Barrel`, `Hull_MG_Body`, `Coax_MG_Barrel`, `Coax_MG_Body` take that key.
- Tiger I: the same four parts take the same key.
- T-34-85: exhaust pipes leave the track-steel look for a burnt one; saw and cable wire are already bare.
- T-34-85: the cable heads (`Tow_Cable_*`, today `MildSteel`, so painted) take a dark coat with `takes_paint: false`.
- Tiger I: tools, cables with their heads, and lamps sit in one picture on `Hull_Decor`, `Turret_Decor`; they wait for that model's own material split.
- Both guns: groove count, direction, twist, depth and width become gun data; the shader needs barrel axis, muzzle and calibre too.
- Both guns: inside and front face are chosen in the shader from that data. Splitting them off as a second material key would cut the barrel's closed volume in two.
- Tiger I: the barrel needs an inner wall at 44 mm before grooves can show.

Sources:
[1] https://www.tankarchives.com/2014/09/preparation-of-aberdeen-t-34.html · [2] https://commons.wikimedia.org/wiki/File:DT_tank_machine_gun_1.JPG · [3] https://commons.wikimedia.org/wiki/File:Machine_gun_DP_and_DT.jpg · [4] https://www.deactivated-guns.co.uk/index.php?language=en-gb&product_id=3718&route=product%2Fproduct  
[5] https://www.wio.ru/tank/manual/t34manual9-6.htm · [6] https://tiger1.info/EN/Muzzle-brake.html · [7] https://www.wio.ru/tank/manual/t34manual3.htm · [8] https://tiger1.info/EN/Mantlet-sleeve.html  
[9] Wikimedia Commons, "Grupa jugoslovenskih boraca sa tenkom T 34, pred odlazak na proboj sremskog fronta marta 1945.jpg" · [10] Wikimedia Commons, "Bundesarchiv Bild 101I-022-2948-05, Russland, Panzer VI (Tiger I), Kettenschaden.jpg", 1943 · [11] https://www.wio.ru/tank/manual/t34manual6.htm  
[12] https://www.lonesentry.com/blog/painting-the-m4-tank.html · [13] https://www.wio.ru/tank/manual/t34manual8.htm · [14] https://www.wio.ru/tank/manual/t34manual9-2.htm · [15] https://www.tankarchives.com/2014/01/soviet-camouflage.html · [16] https://www.ibiblio.org/hyperwar/USA/ref/TM/PDFs/TME9-369A_Germ88.pdf
