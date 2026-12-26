# The Tiger's three years, part by part (#515)

26 December 2026. A list, nothing modelled. READ = on the page named; MEASURED = by me in number 02, the late CAD model (sizes only, its licence forbids more); † = from memory.

## Which year today's body is

**It does not mix years. It is one real Tiger, of May or June 1943**, and close to no other month:
- The 700 hp engine starts with the 251st tank, May 1943 [W][P]. The smoke launchers end in June [H], from turret 286 [P]. The low cupola comes in July [H], from turret 391 [P]. So the tall cupola, the launchers and the new engine stood on the same tanks for about two months.
- The body itself follows number 250122 (Bovington), built three months earlier. For May it lacks two small things: the loader's periscope (March) and the spare track links on the turret's sides (April) [H][B].

But neither year of the plan wants that month. **Recommended: call today's body 1942 and give it the 650 hp engine.** Then it is a Tiger of December 1942 with nothing to model. 1943 becomes the new turret of July.

## One month for each year

| Year | Month | Why this one |
|---|---|---|
| 1942 | December | Escape hatch, wide fenders, last form of the skirts and air cleaners are all there by then [H][B]. An August tank has none of them: another turret wall, narrow fenders, no skirts |
| 1943 | July | The redesigned turret, nothing else moved ("the hull was not altered at this time" [B]). October instead would also move the headlight and drop air cleaners and toolbox: it looks further from 1942, about 5 minutes more |
| 1944 | April | The first month with everything: steel wheels, thick roof, one-eyed sight, small muzzle brake |

## The parts

"Shared" is everything not named here: hull plates, decks, stern, swing arms, sprockets, final drives, hull gun, coaxial gun, bin, cables, jack, exhausts.
Fit names say what a part is. The frame is the node its empty hangs from.

| Row | 1942 | 1943 | 1944 | Frame | Separate today? |
|---|---|---|---|---|---|
| Turret walls | `Walls_Large_Port`: ours | `Walls_Plugged_Port`: plain hole with a plug on a chain, new chin, escape hatch without bevels, splash bars above and below the gun [B] | `Walls_Closed`: the plug is gone since October 1943 [H] | `Turret_Yaw` | Yes: `Turret_Side`, `_Pistol_Port`, `_Port_*`, `_Escape_*`, `_Front_Bars`, `_Welds` |
| Turret roof | `Roof_Rear_Fan`: ours, 25 mm | `Roof_Centre_Fan`: 25 mm, fan 15 mm right of the middle, hole for the new cupola, loader's lid with a lock from outside, loader's periscope [B] | `Roof_Thick`: 40 mm, the extra on the outside, a step at the wall's top [B]; short-hinged loader's hatch [H]; close-defence launcher [T] | `Turret_Yaw` | Yes: `Turret_Top`, `Turret_Fan_*`, `Loader_Hatch*` |
| Cupola | `Cupola_Drum`: ours | `Cupola_Low`: seven periscopes, lid that swings aside, rail for a machine gun [B]; it stands in another place [B] | as 1943 | `Turret_Yaw` | Yes: `Commander_Cupola`, `Commander_Hatch`, `Cupola_*` |
| Smoke launchers | `Smoke_Launchers`: ours | none | none | `Turret_Yaw` | Yes |
| Spare links on the turret | none | `Turret_Links`, 180 mm apart [B] | 205 mm apart [B]; one make could serve both | `Turret_Yaw` | New |
| Mantlet and sight | `Mantlet_Two_Holes`: ours | same | `Mantlet_One_Hole`: left hole closed by a welded plug [B] | `Main_Gun_Pitch` | Yes: `Gun_Mantlet`, `Gun_Mask`, `Gunner_Telescope` |
| Muzzle brake | `Brake_Large`: ours | same | `Brake_Small` [H] | `Main_Gun_Recoil` | **No**: one piece with `Main_Gun_Barrel`, to be cut off |
| Road wheels | `Wheels_Rubber`: ours, three discs an axle | same | `Wheels_Steel`: two an axle, 800 by 86, middles 1146, 1260, 1371 and 1485 from the hull's (MEASURED) | each wheel | Yes, 16 |
| Idler | `Idler_700`: ours | same | `Idler_600`, from February [T]; 602 (MEASURED) | each idler | Yes, 2 |
| Air cleaners | `Air_Cleaners`: ours, from November [H] | same | none | `Hull` | Yes: `Air_Cleaner_*`, `Air_Hose_*` |
| Headlight | `Headlights_Corners`: ours | same; the right one goes in August [B] | `Headlight_Centre`, since October 1943 [B] | `Hull` | Yes: `Headlight_*`, `Headlight_Socket_*` |
| Ring guard | none | none | `Ring_Guard`: three bolted segments of 95 degrees, 30 high, sloped, from hull 850 [B]. Armour: it covers the 10 mm gap under the turret | `Hull` | New |
| Toolbox at the stern | ours | same | none since October 1943 [H] | `Hull` | Yes: `Toolbox`, `Toolbox_Frame` |
| Shovel on the front | ours | same | none since January [H] | `Hull` | Yes: `Shovel`, `Shovel_Clips` |

**Data only:** engine 650 hp at 3,000 rpm in 1942, 700 after [W]; sight 2.5x with two eyes, from 1944 one eye with 2.5x and 5x†; roof 25 or 40 mm.
**Surface only:** Zimmerit, from July [H] or August [T] 1943.
**Left out, small:** mine launchers on the hull (January to October 1943), ice cleats on the links (from October 1943), 20 t jack and notched hull ends (January 1944), two cleaning rods fewer in 1942. The gun's travel lock (November 1943 to February 1944) falls between our months.

## What this asks of the design

1. **The idler changes with the wheels.** A smaller idler moves the track's path, its length and perhaps the number of links (97 today). The design lists `roadwheels`; it needs the idler and the link count beside it.
2. **Wheels: one empty per make and frame means 16 and 2 empties.** Simpler: the moving nodes `Wheel_L_0`... stay shared, and the make hangs below each. Nothing else on the Tiger speaks against the four naming rules; none of its names holds a year.
3. **1943 is not "cupola and launchers" only**, as step 3 of the landing order says. Fan, loader's lid, pistol port and chin change with it, so walls and roof are new pieces of armour, with their own ray check.
4. Mass: the ring guard and 15 mm more roof weigh something; no source gives two weights.

## Sources for the shapes

- Low cupola, roof edge, ring guard, periscope cover, links' holders, chin and bars, sight holes: Byrden's measured drawings, one page each [B].
- Steel wheels, small idler, small brake, centre headlight, low cupola: number 02, sizes only. New turret with rubber wheels: number 09.
- **Thin:** the small brake (02 alone; Byrden draws the early one only), the short-hinged hatch, the close-defence launcher.

## My own time

From today: hull, running gear and turret took about 30 minutes to a first stage, the hull gun's port 12.
- 1942: none, but for the new names and empties, about 5 minutes for the whole tank.
- 1943: about 30 minutes. 1944: about 40 more.
- Then ray check and exports, 20 to 30 minutes on GitHub a round; today's body took several rounds.

## Where the sources disagree

- Turret bin: January 1943 [H], or from turret 56 [P], which may still be December. It stays on 1942.
- End of the air cleaners: October [H], August [P], "after spring" 1943 [T]. All before our 1944, all after July but [T].
- Steel wheels: February [H], January 1944 [T], from 250823 [P]. One-eyed sight: March [H], April [P]. Small brake: April [H][T], start of 1944 [P].

[H] [Hamby, changes by month](https://www.alanhamby.com/changes.shtml), after Jentz and Doyle · [P] [Preserved Tanks](https://preservedtanks.com/Types.aspx?TypeCategoryId=170&Select=127) ·
[T] [Tank Encyclopedia](https://tanks-encyclopedia.com/ww2/germany/panzer-vi_tiger.php) · [W] [Wikipedia](https://en.wikipedia.org/wiki/Tiger_I) ·
[B] Byrden, tiger1.info: [new turret](https://tiger1.info/EN/New-turret-external.html), [low cupola](https://tiger1.info/EN/Low-cupola.html), [roof edge](https://tiger1.info/EN/Turret-roof.html),
[ring guard](https://tiger1.info/EN/Turret-ring-protector.html), [headlights](https://tiger1.info/EN/Headlights.html), [links' holders](https://tiger1.info/EN/Turret-track-holders.html), [sight holes](https://tiger1.info/EN/Telescope-holes.html),
[loader's periscope](https://tiger1.info/EN/Loaders-periscope.html), [escape hatch](https://tiger1.info/EN/Escape-hatch.html), [skirts](https://tiger1.info/EN/Side-skirts.html), [fenders](https://tiger1.info/EN/Front-mudguards.html)
