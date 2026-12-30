# X in battle, on the tank viewer (#619)

A video game's damage model, game state only. A design, built in its two landings. Labels: READ (in code or data today), MEASURED,
DERIVED (arithmetic here), ASSUMED.

## The answer
1. **X shows the Garage's damage model on the live tank**: armour and running gear as glass, crew, modules and shells
   solid in their own colours, with the state of the fight on them. The pieces hang on the tank's own moving nodes, so
   turret, gun, recoil and later the breech block move by themselves.
2. **The tank casts its whole shadow while X is on.** One setting on its root takes it from the cameras and leaves it to
   the sun. Today only the belts keep theirs.
3. **`pen_cam` stops drawing tanks and keeps drawing hits**: the round's path, the rings, the fields, their timing. The
   corner and the kill cam stay, with the viewer's picture in them. About 1,700 lines of code and 350 of shader go.
4. **Nothing new is sent.** X is for the own tank alone. Of an enemy the player sees what the record of their own hit
   says, as today.
5. **Cost:** nothing while X is off, one tank whatever the number in the Battle, and no full-screen pass any more.
6. Two landings.

## 1. What X shows
Picture: `tmp/art/viewer/second/shots/x-crew-tint.jpg` (the page's X with a sample state; Yan tried the page and gave the
go for the Garage). In the game so far, all whole: `tmp/orchestrator/out/look-garage-views2/tiger-00006.7000s.png`.

| | whole | less HP | out of action |
|---|---|---|---|
| Crew | green | the whole figure paler | grey |
| Module | blue | red from below up to the share of HP gone, a light line there | charcoal under a red hatch |
| Shell | brass | not known to the client | gone from its place |
| Armour, running gear | glass | no HP | no HP |

- Every step also differs in brightness or pattern, never in colour alone. The level lies inside the part at any gun
  angle (today's rule from #461, which moves over).
- HP comes from `NetCrew`, the shells from `WeaponGate`, both of them sent to the tank's owner only (READ,
  `LiveState::read`). A shell's HP is not sent: it lies there or it does not.
- **Every layer is on, and there is no panel, section or label.** The mouse turns the camera in a Battle; names and
  numbers stand in the crew bar and the status panel. The page's panel there was made for a free pointer.
- **The colours carry their own light.** In the Garage lamps light the parts. A Battle may be at dusk, and a part inside
  a tank that still casts lies in its shadow. So parts take no shadow and are shaded from a fixed direction, as in X
  today. One material for both places; the Garage's picture is then judged again by eye.
- **Belts are not in the picture** until a round meets them (#565); then their strip comes as glass like the wheels.
- **Wheels** hang where they are drawn. A round meets them at rest height, so over bumps X is off by up to 0.17 m (READ,
  `running-gear-as-armour-2026-12-29.md` §2) until the server moves them (#556). It is the one place where X does not
  show exactly what a round meets.
- **Newer shapes (#624)** need nothing here: the pieces are made from whatever volumes the tank's sheet names. Until then
  the crew are boxes, in X as in the Garage. The block moves once #556 moves its node in a Battle; today only the Garage
  moves one (READ, `src/tank_viewer/moving.rs`).
- Off in the sight, while knocked out and during the kill cam, as today. Hatches stay shut.

## 2. What the viewer gives, and what it lacks
There today: the pieces of armour, running gear, crew, modules and shells (`damage.rs`, `landing.rs`, `inside.rs::stow`);
the glass one layer deep; the section with cut faces; colours in `assets/ui/tank_viewer.ron`; warm-up specimens. Lacking:
- **State on a part.** One material for components: tint, share gone, out of action. The Garage hands it full HP.
- **Pieces for any tank, not only the one on view.** Today they are laid when a model lands under `Viewed` and shown by
  the screen's `View` and `Opening`. The laying becomes a component on a tank's root ("drawn as its damage model") that
  the Garage, X, the corner and the kill cam each put on. Panel, card, mouse and motion stay the Garage's.
- **Laying after the landing.** X is pressed late. The tank's own nodes are found again through its scene instance; the
  mesh a primitive landed with stays its own for good, the coarser levels being siblings (READ, `geometry_lod.rs`).
- **Glass among smoke.** Veil and glass sort 10 and 20 km nearer than they are (READ, `glass.rs`), fit for a room. In a
  Battle they would draw over smoke in front of the tank, so they get 8 and 16 m, more than a tank's half length. The record is drawn
  before the veil: path and fields lie inside the glass.

- **Glass before sunlit ground.** Pale glass was set for the Garage's dark floor. SEEN in the first battle pictures: it
  reads where the tank's own shadow lies behind it and falls apart over sunlit ground. So a dark backing under the glass
  dims what is behind the tank by a share, once for each pixel, and leaves what is in the tank alone; the pixel's alpha
  tells the two apart (`glass.rs`). It is a third layer of the armour's meshes and no pass of its own. Denser glass was
  the other way: it would grey the crew and the shells.

## 3. The belts' shadow
READ: today's X swaps the material of every mesh for one without a shadow. The belts' shadow comes from a hidden ribbon
that X passes over on purpose (`xray.rs::dress`), so it alone remains.

Instead the tank's root gets the scope `SHADOW_PROXY`, "drawn by no camera, seen by every light", while X is on. Root
scopes already have one writer (`sight.rs::mark_view_subject_body`), which gains this third case. Everything under the
tank follows: hull, gun, belts, ribbon, hit marks. Nothing is swapped, so nothing has to be put back, and the soft shade
on the ground stays too. Lost: *no shadow at all* (the tank floats), which is also what hiding the root gives, the Garage's way.

## 4. A hit on the own tank
**With X on:** the round comes in along its path, slowed, the parts it reached go from their state before to the state
now as it passes, and the last hit stays drawn until the next. Once a hit, as Yan decided in October. The same record,
timing and fields as today, over the new picture.

- **Fields end at the parts by the view's own depth** (`MainPassDepth`, which the player's camera has), no longer by an
  extra camera's picture. The corner's camera gets the same with landing 2.
- **Fields no longer paint the parts they reach.** That trial (`playtest-forks/field-footprints.md`) dates from grey
  parts. On green and blue ones it would lay a second colour over the state, which already says what the hit did.
- **A field is sand, near the path's warm white:** what a hit does has no hue, what the tank is keeps its own. SEEN on one
  hit in three colours: the teal it was mixes with the crew's green, a violet turns the shells' brass to red.
- **A field thins once the hit has played,** so that what it reached reads behind it; the path and the rings stay.

**With X off** nothing opens by itself, in the sight neither: Yan decided so on 18 October, when X took this over from the
corner, and again on 29 December.

## 5. What is seen of an enemy
- X never works on another tank, friend or enemy.
- **The corner** opens for the player's own hits, one frame a verdict, as decided in October:
  - went through: the damage model in glass, path and fields in it;
  - stopped: the armour cut along the path, so the struck plate shows its thickness and the round in it;
  - stopped, but it reduced something: the damage model, whole. READ: what a round reduces without going through lies
    behind the plate, hit by what the plate threw off, and the tank as it is drawn shows none of it;
  - bounced: the tank as it is drawn.
- **Only parts this hit took HP from show a state.** The server sends the shooter no other part's (READ,
  `wire.rs::shooter_view`). All others wear their whole look, which here means "nothing taken by this hit", not "whole".
  Shells the record does not name are not drawn, since even their absence would tell something.
- **The kill cam's slow replay** is the own tank with the full record: same picture, same four beats.

## 6. What of `pen_cam` goes
| Goes | Lines, about (DERIVED from item lengths) |
|---|---|
| `look.rs`: grey hull and parts, belts' copy, both mask cameras, painting | 600 of 1,514 |
| `game/xray.rs`: swapping materials, keeping and restoring them, mask copies | 500 of 1,375 |
| `view.rs`, `stage.rs`, `material.rs`, `warm.rs`: tiers, dressing the stage, slice, outline | 600 of 3,196 |
| Shaders: slice, outline and belt whole; masks, base, state and painting of `pen_cam_look` | 350 of 936 |

Their tests go with them. New: the state material and the driver, about 400 lines (ASSUMED).

**Stays:** the plan of a record, its path, rings and pieces, the fields with their pictures, the camera work, the
corner's frame and queue, the kill cam's beats. Corner and kill cam still place a second copy of the tank, posed as the
record says: the live one has moved on, or lost its turret. The sandbox's X on a struck tank uses the same component.
**The battle log (#491)** then finds all it needs in place: pieces with a state, a record over them, a section.

## 7. Cost on LOW, 30 tanks
Nothing was timed for this paper, and I found no figure from a GTX 1650.
- **X off: nothing.** Pieces are laid at the press and gone at the next. The other 29 tanks never get any.
- **X today:** about +6 ms p50 on the M4 at 2560x1440 (DERIVED in `slice9b-frame-cost-2026-10-20.md` from the kill cam's
  +6.0, MEASURED, which draws the same three passes). Two of them are the mask cameras, and they go.
- **X then,** on the Tiger / T-34-85 (DERIVED from the model files):

| | Tiger | T-34-85 |
|---|---|---|
| Pieces, armour three times (backing, veil and glass) | 499 | 348 |
| Triangles, all layers | 348,000 | 314,000 |
| Triangles of the drawn tank that leave the camera, belts included | about 280,000 | about 270,000 |

  Somewhat more triangles than it replaces, in three layers of the shortest shaders there are. ASSUMED within 0.5 ms of X
  off; shadows cost the same.
- **While a hit with fields plays** their march through the volume remains, the dearest part left, as today.
- **The corner:** +4.3 ms p50 on the M4 (MEASURED, same paper) with three cameras; one is left.
- **The press:** at most 499 entities in one frame, and no pipeline: every material has its warm-up specimen (#462).

To measure on a quiet machine after landing 1: LOW, 30 tanks, X on against X off. Over 0.5 ms at p50 means a wrong
assumption here, to be found and not tuned away.

## 8. Landings
1. **X on the viewer.** State material, pieces on any tank, the root's shadow scope, the record over it, fields by the
   view's depth. The old X's dressing goes. Useful alone: both faults noted on #619 are cured, and the cost falls.
2. **Corner and kill cam on the viewer.** Pieces on the posed copy, section for a stopped round. The rest of section 6
   goes; after it nothing else draws a tank for inspection, which closes #619.

Neither waits for #624 or #565; X takes their shapes when they land.
