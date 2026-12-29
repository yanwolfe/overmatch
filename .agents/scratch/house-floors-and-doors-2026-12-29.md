# Floor and doors of the town house (2026-12-29)

How the game's buildings break, game state only. One input to the one design for everything that breaks. On paper, nothing built.
MEASURED = the baked file, a run, or my layout check of a scratch recipe (it reads today's house as 485 pieces, the bake 503). READ = in a source; EXCERPT = only in a search extract. DERIVED = by hand from the game's data.

## Answer

- **Floor:** boards on joists on two low brick walls of its own, 0.30 m above the ground. Under a 57 t tank the joists break in the middle and the tank drops about 7 cm: a lurch. A 32 t tank is at the limit.
- **It needs no law of its own, but must wait for one:** timber that snaps under what presses it. Put in today, it would carry any tank for ever.
- **It ties nothing: no more and no less of the house comes down when a corner goes.** What brings more down is hearing resting weight (#413), and a truth found on the way: a real ceiling carried clay, about five times the weight of our bare boards.
- **Doors:** a leaf nailed to one post and lightly held at the other. A hull bursts it off in one piece; it does not swing. Doors and timber lintels can go in as data now.

## 1. How it is built

| Part | In the recipe | Pieces | t |
|---|---|---|---|
| Joists 16 × 20 cm, 10 a room, 0.8 m apart, 5.2 m clear | `Beam` with `row`, cut `Lengths`: two halves each | 40 | 1.5 |
| Boards 30 mm | `Beam`, cut `Boards` 0.8 m wide | 42 | 1.1 |
| Sleeper walls, half a brick thick, under both joist ends | `Wall`, 6 cm clear of the house's walls | 20 | 3.8 |

- **Not in the wall,** though that was commoner around 1900 (EXCERPT, [1]): 20 pockets cut the walls into 75 more pieces, with slivers the bake would refuse (MEASURED). Sleeper walls 5 cm clear are also real practice (EXCERPT, [2]).
- **Height:** Vienna's code of 1883 asked for 15 cm above the street or more (EXCERPT, [3]); one measured house has 17 cm over a void of 25 (EXCERPT, [4]). Nothing found for this region. The game's ground cannot be dug out, so 0.30 m leaves a void of 7 cm.
- **Joist section and spacing:** Unknown for the period; these carry an ordinary room's 4 kN/m² at 10 MPa (DERIVED).
- **Hut and barn:** their floor is the ground.

## 2. What breaks it

A joist bears 42.9 kNm (DERIVED from the Wood row's measured 40.2 MPa). All below DERIVED, the track's load spread evenly.

| Load | Asked | Result |
|---|---|---|
| 57 t tank, 62 kN a track on each joist | 68 to 75 kNm | **breaks**, 1.6 to 1.7 times over |
| 32 t tank, 33 kN | 40 to 43 kNm | rides over or goes through, both believable |
| 57 t on the boards between joists | 29 of 40 MPa | they hold, and go down with the joists |
| Brick falling 2.7 m | a mean wall block of 0.47 t brings 12 kJ; a joist takes 1.3 | breaks the joist it lands on, away from the ends |
| Brick at rest | 15.6 kN/m² | holds a heap of about 1.2 m |
| A wall leaves | nothing: the joists do not stand on it | floor stays |
| 88 mm burst in the room, not close | 0.5 kJ a joist against 2.1 | holds. Close by a hole, by laws A and C of the shells paper |

**The tank is not slowed:** 20 joists cost 27 kJ of its 880 at 20 km/h. The halves lie on the soil and carry it.

**Why not today** (READ, `fracture/bound.rs`, `breakage/bounded.rs`): a push down runs through joist and sleeper wall into the ground, so that way is shut. Boards can only slide off sideways, at about 320 kN against a track's 280 (DERIVED). Nothing asks the joist to bend.

## 3. What it changes for the house

**Nothing falls because of the floor, and nothing is held by it.** It touches no wall; built in, it would tie them only 0.6 m above their foot, where they do not tip. That is less than the owner hopes for.

**The missing weight is on the ceiling.** Ours is bare board, 11 kg/m², 1.0 t (MEASURED). An attic floor in an old village house carried 50 to 70 kg/m² of clay (READ, [5]); at 60 that is 5 t more. When a wall leaves from under one end of a ceiling joist, the other end is asked for 37 kNm instead of 10 (DERIVED, neighbours left out). The joist bears 43, its mortar seat far less. So the ceiling over a lost corner should come down, where today it stays up as a sheet. It needs the Clay row parked on `park/post-frame` and about 34 pieces (ESTIMATE).

## 4. Doors and lintels

Four doors, one of them inside, all shut. All figures DERIVED unless marked.

- **Parts:** two posts 7 × 12 cm bedded in the brick; a leaf 0.81 m wide, 4 cm thick, one piece of 32 kg (old ones 28 to 43, EXCERPT, [6]).
- **A hinge is a joint we have:** `plank_nailed` along the leaf's edge comes to 9 nails, two strap hinges. The latch side is `plank_nailed_along`, one nail's worth.
- **A hull:** the leaf holds 10 kN and 53 J, so it comes off whole at once. **Its wall goes:** the leaf goes with its post.
- **A solid 88 mm round** leaves a hole and the door shut (10 J of 53). **A burst in the room** throws the leaf out at about 4 m/s.
- **No swing.** A hull 3.7 m wide takes the wall round a 0.95 m door in the same moment. On barn gates it would show. If the design lets a tree turn on its roots while still held, a hinge is a row of data.
- **Sight:** the leaf is a server piece, so it blocks the same view for everyone.
- **Lintels:** 15 beams, 38 × 15 cm, 20 cm into the wall each side (11 to 15 was usual, READ, [7]), asked for 2 % of their strength. No change under today's strong mortar. In lime they should carry the brick over the window whose joint the load gate refused (#413); not proven.
- **Windows:** drawn only, gone with the wall piece that holds them.

## 5. Cost

| | Pieces | Joints | File |
|---|---|---|---|
| Today (MEASURED) | 503 | 1,573 | 462 KB |
| Doors and lintels | +39 | about +190 (ESTIMATE) | +36 KB |
| Floor | +102 | about +330 (DERIVED) | +94 KB |
| **All** | **644, +28 %** | **about 2,090, +33 %** | **592 KB** |

- **The floor is a construction of its own** on the same spot. It shares no joint with the house, so the house's support check does not grow, and the server can solve both side by side.
- **Tick:** the worst is 13.5 to 16.0 ms on two cores, 6 to 10 of it that check (MEASURED). If it grows with the joints (ASSUMED), doors and lintels add 0.7 to 1.2 ms, inside the bar of 18.75; the floor's own check takes 1.3 to 2.1. What asking timber to bend costs is not known.

**Rejected:** a height surface like crushed brick's (#431), which never gives, so a floor would need a strength law of its own; drawn only, since falling brick would pass through the boards.

## 6. What the one design must give, and what can go in now

The floor adds no row to the table of missing truths. It needs four that are there:

1. **Timber snaps along its length**, asked by what presses it over its span. A tank on its tracks is awake, so hearing sleeping pieces alone is not enough. The baked cut in mid-joist is where bending peaks: no new cut.
2. **Resting weight is heard** (#413), for a heap on the floor.
3. **Boards are separate:** nailed to joists, only touching each other. That needs a resting joint that can close again (#575).
4. **A push has a lever arm**, so half a joist tips off its seat.

**Now, as data:** lintels, posts, leaves. **Once the Clay row lands:** clay on the ceiling. **After 1 to 3:** the floor, and door sills raised to it.

**Absurd ends, written before any run:** the floor is whole after 57 t; the tank drops over 30 cm, is held or thrown up; a house wall moves because the floor broke; a shut door stops a hull; a leaf hangs in the air without its post.

**The owner's choice: how high.** Two steps (0.30 m) keep the front as it is and drop the tank 7 cm. Three steps (0.45 m) drop it 22 cm, clearly felt, but the windows must rise about 15 cm. I took two.

**Main doubt:** 7 cm may be too little to notice, and from outside a floor is only some boards in a breach. The nails in a hinge and the clay in a town house also lack a good source.

**Sources:** [1] [building elements by age](https://jinlongli.me/2017/08/29/351/) · [2] [sleeper walls](https://websiteforengineers.com/floor-and-decor-types-and-materials/) · [3] [Vienna's codes](https://docplayer.org/34654897-Wiener-bauordnungen-und-planungsinstrumente-im-19-jahrhundert.html) · [4] [UCL, timber ground floors](https://discovery.ucl.ac.uk/id/eprint/1561505/1/Suspended%20timber%20ground%20floors%20measured%20heat%20loss%20compared%20with%20models.pdf) · [5] [clay off an attic floor](https://www.haart.pl/2016/05/remont-poddasza-usunac-polepe/) · [6] [house doors, about 1900](https://www.historische-bauelemente.com/catalogue/detail/haustur-doppelflugel-um-1900/26266) · [7] [timber lintels](https://www.localsurveyorsdirect.co.uk/arches-and-lintels-part-2-lintels)
