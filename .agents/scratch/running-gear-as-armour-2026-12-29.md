# Running gear as armour, and when a track is thrown (#565)

The game's damage model, game state only. A design, nothing built. Labels: READ (in code or data today), MEASURED,
DERIVED (arithmetic here), ASSUMED. Every new authored number also names its job.

## The answer
1. **Road wheels, arms, sprocket and idler stop rounds today and have no HP pools.** Wheels and arms stay that way.
   Sprocket and idler get a pool later: one out of action means that side's track is off.
2. **A round meets the belt as one closed steel strip a side**, laid at load along the pin line the server already
   has. The strip never moves; which shoe was struck is worked out from the place and the belt's phase. Its thickness
   comes from the shoes' own mass: 40 mm on the Tiger, 23 mm on the T-34-85.
3. **Each shoe has an HP pool, sized by its mass at one rate for every tank. Emptied, the track parts there.** How
   hard the track pulls decides nothing a player could see.
4. **Driving on one track** mostly falls out of the drivetrain that exists. One thing is missing: a side whose
   sprocket turns without a belt.
5. **The mend is the repair key that exists**, with each side's track as one more module.
6. **Spare links are the same shoes at places the sheet lists**: same plate, same pool, gone when it is emptied.
7. The first landing, the strip that stops rounds, adds no state and no wire bytes.

## 1. Wheels, arms, sprocket, idler
READ: all are `(external: true)` in both sheets: armour of `TrackSteel` or their own substance, no HP. The sheet
refuses `external` together with `hp`. A round meets them at their rest pose: the server never moves a wheel, only the
client's drawing does (`src/track/view.rs`).

**Wheels, arms, cranks: no pool.** The hull is carried by forces along the belt's rest line, not by wheels (READ,
`src/track/contact/forces.rs`), so a wheel out of action would change nothing. A pool with no consequence is a number
with no job.

**Sprocket and idler: a pool, in a later landing.** Without its sprocket a belt cannot be pulled, and without its
idler it has no tension. Both therefore mean what a parted belt means: that side's track is off, with the same driving
and the same mend. A trial agrees for the sprocket: a 45 mm hit left the Tiger's unusable [1].

Lost: *a pool per wheel* (nothing to notice until the suspension stands on wheels); *pools with no effect*.

## 2. What a round meets at the belt
**The server and the client can derive the same rest course, not the same drawn one** (READ). The rest pin line
(`RunningGear::rest_line`) is built from the tank's data on both. The drawn course adds wheel lifts, easing and a
slack spring, and keeps a memory of its own on each client. On flat ground they agree. Over bumps the lower run
differs by up to the wheel's travel, 0.14 to 0.17 m, and rounds already meet the wheels with that error.

**The shape: one strip a side**, the rest line made as thick as the plate and as wide as the shoe. It is built once
per tank kind and put into the hull's frame of the `ArmourSet` as `external`, as `src/tank/stowed.rs` does with its
shells. Nothing is written per tick. The shoe is `material_link(place along the line, phase)`, which exists.

| | Tiger | T-34-85, horned / plain | |
|---|---|---|---|
| Shoe mass | 30 kg | 17.69 / 13.61 kg | in the sheet: Unknown / Measured |
| Width, pitch | 0.729, 0.130 m | 0.50, 0.172 m | in the sheet |
| Substance | `TrackSteel`, 0.8 of reference steel | same | in the sheet, StandIn |
| **Plate thickness** | **40 mm** | **23 mm**, the mean of 26 and 20 | DERIVED: mass / (width × pitch × density) |
| Reference-mm, square on | 32 | 18 | DERIVED |

**The sheet authors nothing new.** The pin gets no entry: a hit on the pin and a hit on the web differ in reality [1],
but no player can aim at one, so the pool averages them. Where two kinds of shoe alternate, the strip has their mean
thickness (3 mm off either, DERIVED) and the pool is that of the shoe struck.

- **A shoe in the air** is a plate without backing by itself: the walk treats a gap over 2 mm as a new crossing (READ,
  `weld_perp`). It moves 1 to 2 mm while a shell passes (DERIVED), so it counts as held firm.
- **Behind and in front of wheels, the upper run, the curves** need no case: strip, wheel and hull are met in the
  order the round reaches them. From the side the belt is an edge about 40 mm high and as deep as the shoe is wide.
  From the front the curves show the full width, roughly a fifth of the Tiger's outline and a seventh of the T-34-85's
  (DERIVED, rough).
- **A known flaw stays:** layers closer than 2 mm count as one thicker plate (design doc §3b). The gap to the wheels
  is 5 and 8 mm (DERIVED), so it does not bite there. Where the T-34-85's drive wheel cuts into its shoes (#532) it
  does.

Lost: *194 moving parts a tank* (5,820 poses a tick for 30 tanks, for a difference of millimetres); *the drawn course*
(differs between clients, the server has none); *the shoe's own mesh* (608 to 900 triangles each, and its volume
weighs 23 to 43 % too much, MEASURED, since the real shoe is hollow where the model is solid).

## 3. When a track is thrown
**Does the pull matter? No.** A shoe's steel section holds about 20 MN on the Tiger and 7 to 9 MN on the T-34-85
(DERIVED: mass / (pitch × density) × 0.67 GPa); the pin lugs perhaps a quarter of that (ASSUMED). The drivetrain pulls
with at most 250 and 187 kN a side (READ, both Unknown in the sheets). That needs 1 to 3 % of the section, about 11 %
at worst at the lugs. A shoe must lose nearly everything before the pull breaks it, so "what is left against the pull"
and "a pool that runs empty" give the same moment. The honest form is the pool.

**The pool** = shoe mass × one shared rate, beside the crew's and shells' pools in `box_classes.ron`. Provisional: **3
HP per kg (Unit)**: Tiger 90, T-34-85 53 and 41 HP. The dose is the energy the round loses in the shoe, at the rate
all steel uses (3,000 J per HP).

Doses worked out by hand from the game's force law (DERIVED, square hit, not run in the game):

| One hit | Tiger, shoe of 90 HP | T-34-85, shoes of 53 and 41 HP |
|---|---|---|
| 88 mm solid, 100 / 1500 m | 150 / 140 | 63 / 59 |
| 85 mm solid, 100 / 1500 m | 142 / 131 | 62 / 57 |
| 45 mm solid, 100 m | 63 | 22 |
| 14.5 mm rifle | 10 | 6 |
| Machine gun | about 1, stopped | about 1, stopped |

**Against the record.** Soviet firing at a Tiger [1]: a 45 mm shot through the middle of a link leaves only a hole; at
45° one shot usually takes one or two links; a rifle needs 4 to 5 hits on the same pin. The table gives two square 45
mm hits, about one at 45°, and nine rifle holes in one shoe. Other trials disagree with each other: a 76 mm shot cuts
a Ferdinand's track and an 85 mm one takes out 0.75 m of it [2]; a T-34 trial says an AP hit does not tear the track
[3]. So the rate is of the right size, and no trial fixes it.

Three rules make it hold:
- **A hit counts by the depth it cuts.** A link holds by its section, so a round that stops in it doses its energy times
  the share of the shoe's thickness it went through; one that goes through, all it lost. The walk knows where a round
  stops. By this a machine gun needs about 230 bullets on one Tiger shoe at 100 m, and an 85 mm explosive shell three
  hits (DERIVED, `tmp/art/track`). Rejected: "a crater costs nothing" with a limit at the round's width against the
  shoe's thickness. It made that shell take 41, its nose piece being 0.7 mm too narrow.
- **Fragments count by their energy**, at steel's rate, not at the crew's burst unit. That unit gives 218 HP a
  direction at any distance (DERIVED), so any burst nearby would throw a track. By energy it is 2 HP.
- **A hit across two shoes** goes to the shoe under the round's axis (Resolution).

**A blast beside the track.** READ: a burst's pressure reaches buildings only, no tank part. The law to add: the
burst's energy × the share of its sphere the shoe covers. For a 0.9 kg filler that is about 90 HP at 0.3 m, 30 at 0.5
m, 9 at 1 m (DERIVED). The T-34 trial says a 76 mm HE burst on or within 0.1 to 0.2 m stops the tank [3]: it fits. But
one anti-tank grenade took only half a Tiger's track and two the whole [1], where this form would part it at once. The
share of pressure that steel takes up is missing: a StandIn, one number for all steel. Until this lands a direct HE
hit still counts by its nose piece: 124 HP on the Tiger's shoe, 52 on the T-34-85's (DERIVED).

**Believable:** one or two main-gun hits on the same shoe part it; HE against the belt usually does; a large burst
within about a metre may. **Absurd:** a machine gun parts a track; an 88 through a shoe does nothing at all; a burst
10 m away parts it. Between these, results are observations.

Lost: *a section and pull model* (same moment, more numbers); *one pool per belt* (hits at opposite ends would add
up); *a chance per hit* (hides a law that exists).

## 4. Driving with one track
READ: the drivetrain solves crank, left and right belt together. The Tiger's steering ties the sides, the T-34-85 has
a clutch and a brake per side; both can already put the whole pull on one side. So a side without a belt gives a turn
toward it with no new steering rule.

**Missing:** `TrackDrive.speed` means two things, how fast the sprocket turns and how fast the running surface moves.
With the belt off they part. The sprocket then meets no load, and the wheels roll freely: no pull, no brake, sideways
grip and rolling resistance as now. Both tracks off: no pull, no brakes, the tank rolls on a steep slope. Three more
truths are named and left out at first:
- Bare wheels press harder on soft ground and should roll harder. The resistance law reads pressure already; the
  wheels' own pressure is a StandIn (the belt's) until it is worked out.
- The hull would sit lower by a shoe's thickness: about 2° of lean on the Tiger (DERIVED).
- The automatic driver plans for two belts. It must be told, or it will fight the turn.

**The parted belt lies on the ground as each client's drawing only.** It blocks and carries nothing. All see it in the
same place, because it is laid from one public fact: side, place on the course, tick. The strip leaves the armour set
at that tick. Lost: *a belt of bodies on the server* (97 jointed bodies for something to look at).

## 5. The mend
READ: one key starts repair on every reduced module at once. Brakes hold, the tank stands, the owner sees the
progress, a second press stops it, at 20 HP/s (`assets/damage/repair.ron`). **No new key.**

**Missing: the track as a module.** Each side's belt becomes one, whole or off. A shoe's emptied pool empties it. Its
size is the work of laying the belt: belt mass × one shared rate, provisionally **0.15 HP per kg (Unit)**: 22 s on the
Tiger, 8 s on the T-34-85 (DERIVED), beside 24 s for the largest module today. When it is done, every shoe of that
side is whole. Shoes that are reduced but hold are not mended and not shown before landing 7. Lost: *a separate track
action* (a new key for the same act); *a fixed time* (a second repair law).

## 6. Spare links
READ: the T-34-85 has one node, `Spare_Shoes`, on the upper bow plate. No round meets it. **The Tiger's model has no
spare links at all**; its turret racks are a modelling decision first.

**The sheet lists places for the tank's own shoes**, by part and pose. Each is a plate worked out as in section 2,
with the same pool and the same rule of depth. Whether it stands off or lies on is not authored: the walk finds it. On
the T-34-85 the gap to the bow plate is about 12 mm (MEASURED on the shape file), so it is a plate standing off.
- **Hit and not emptied:** it stays, reduced. **Emptied:** it is gone until the tank's next life, one public bit a
  link; the falling piece is the client's. No mend: there is nothing to hang back.
- **Check before landing:** a 1944 trial hung links on a T-34's bow plate, and a 75 mm gun lost 200 m of range against
  it [4], about 2 to 4 % of its speed (DERIVED). The game's thin-plate law makes it about 20 % (DERIVED). The report
  as published gives no angle and no count, so it does not settle the law, but the gap is large and the design doc
  calls that law a StandIn. Touching links would be worse: welded into one thicker plate they would add 70 to 80 %
  (DERIVED). A listed place closer than the weld gap is refused at build until the sheet can say what is bonded.

Lost: *one line `external: true` on the node* (the solid model is a third too heavy, and it could never go); *decor
only* (against the owner's direction).

## 7. Where it shows
- **Garage, armour view and damage model:** the view draws main plates only (READ, `src/garage/armour.rs`); wheels and
  arms are being added there now. The belts and spare links join as armour, with thickness in the label. The viewer
  already points at single shoes (READ, `src/tank_viewer/pointing.rs`).
- **X view:** the same, with a track that is off marked as out of action.
- **In battle:** the crew panel gets "Left track" and "Right track" beside the other modules. **Labels:** Track link,
  Spare track links, Road wheel, Swing arm, Drive sprocket, Idler.
- **Marks:** sparks and sound come with landing 1. A mark that travels with its shoe comes last: a mark names a part
  of the tank, and a shoe is none. There is also a trap: the phase on the wire wraps every 1,024 m, which is no whole
  number of shoes, so a late joiner would number shoes differently. Until the wire also carries the count of wraps,
  **it names the place on the course, never the shoe.**

## 8. Cost

| | | |
|---|---|---|
| Round that misses the belt | two more boxes to reject a tank | DERIVED |
| Main-gun round through it | one more crossing, about 0.4 ms, plus its spall cone, about 0.35 ms | MEASURED in source; DERIVED |
| 30 tanks firing every 7 s | about 0.1 ms a tick on average, if every round meets a belt | DERIVED |
| Bullet | about 0.04 ms more | MEASURED in source |
| Per tick, nobody firing | nothing: no pose, no test | DERIVED |
| Wire | track parted or whole: 2 to 3 bytes a side on change; spare link: 1 bit; mend: as today | DERIVED |

To measure on the host: one round through belt, wheel and hull; 30 tanks with and without strips; the strip's triangle
count (expected near a thousand, ASSUMED; a T-34-85 road wheel has 6,060).

## 9. Landings

| | Landing | Useful alone because | Deletes |
|---|---|---|---|
| 1 | The strip stops rounds, and the views show it | shots stop passing through the belt | "track links wear no substance" in the Tiger's sheet; the "Track belt ballistics" gap in the design doc |
| 2 | Spare links as listed shoes, with the shoe's pool and its three rules, after the check in 6 | they protect | the `Spare_Shoes` decor node |
| 3 | The belt's shoes get that pool; track off, one-sided driving, mend | the owner's rule | the double meaning of the belt's speed |
| 4 | The belt on the ground, its sound | others see why a tank stands | the interim "belt not drawn" |
| 5 | Pressure on parts in the open | HE beside a track counts | nothing; the building's reader shares the law |
| 6 | Sprocket and idler pools | aimed shots at them pay | their `external` rows |
| 7 | Marks on shoes, reduced shoes shown | damage can be read before it parts | the "place, never the shoe" rule |

Landing 3 is the only large one. Do not split it: a thrown track without a mend ends a player's match.

## Open
- **The owner's:** should one clean main-gun hit on a shoe throw the track (3 HP per kg, recommended), or only a
  second hit on the same shoe (6)? On a moving belt a second hit on one shoe hardly ever comes, so 6 means tracks are
  seldom thrown.
- The Tiger's shoe mass: 30 kg is Unknown in the sheet and no source was found. Plate and pool follow from it.
- The strength of the pin and lugs: no source found. The pull would have to be about ten times larger to matter.
- How much of a burst's pressure steel takes up, and whether the thin-plate law overrates a shoe (section 6).

## Sources
All four are Soviet trial reports as translated on a blog, read there and not in the original scans.
[1] Tiger, 45 mm gun, rifles, grenades: https://www.tankarchives.com/2020/07/david-vs-goliath.html
[2] Ferdinand, 1943: https://www.tankarchives.com/2021/04/elephant-hunters.html
[3] T-34, about April 1941 (date from the scan's address): https://www.tankarchives.com/2020/11/t-34-protection-trials.html
[4] Links on a T-34 bow plate, March 1944: https://www.tankarchives.com/2014/04/spare-track-links.html
