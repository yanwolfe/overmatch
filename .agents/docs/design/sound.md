# How the game should sound: design for #223

2026-12-27. The owner played it and said: "this is in a good enough state to start integrating into the game", and "we iterate later". Built so far (`src/sfx`): steps 1 to 3 below, and the loader of step 6. Of the guns in the game the owner said: "very, very good. feels so hefty and thumpy, especially on the inside." Whether the ringing gets old from outside is still open. The numbers are in `assets/sfx.ron`.
What to match: the owner's sound page, checkpoint 2026-12-27b (`tmp/art/sound/`, local, not in git: it holds clips that may not be passed on; `dsp.js` and `app.js` there are the recipe). Its `SOURCES.md`, `NOTES.md` (guesses), `research-hearing.md` and `research-craft.md` lie beside it.

## The rules

1. Sounds are layered from real recordings. What plays, how often and how hard comes from the game's state.
2. Nothing slides in pitch except what turns. Pitching a whole recording with the revs made the "whoosh" the owner rejected.
3. No two takes in a row are the same. Sequences (loading) are put together afresh each time.
4. The ears are where the player looks from, and each view has its own loudness and dullness per layer. In the gunner's sight they are in the gunner's head, hatch shut: breech and turret come forward, engine and rain go dull. Each part of a sound is heard from where it is made, in either view and for any tank ("Where a sound is made", below). The owner's words: "i would imagine the ears being where the camera actually is, and the sound originating from it's respective locations".
5. Loud things make quiet things quieter for a while. The quiet after the engine stops is part of the design.
6. Tank and gun facts are data; laws are generic; tastes sit in `assets/sfx.ron`.

## What each sound follows

| Sound | Follows | In the game today | Missing |
|---|---|---|---|
| Engine, how often it bangs | crank speed, cylinder count | built, off `EngineRun` | nothing |
| Engine, how hard it bangs | load: what it burns, as a share of what it could at these revs; and the revs | built, off `EngineRun` | nothing |
| A gear that sings | the crank's speed, or the belt's, by its teeth; how hard the engine pulls | built, off `EngineRun`, `TrackDrive` and the tank sheet | which wheel it is, measured for either tank |
| Cooling fans | the engine's revs | built, off `EngineRun` | a tank's own fans |
| Gear change | the end of the change, and how long it took | built for the player's own tank, off `TankTransmission` | nothing |
| Track links | how far each belt has run, link pitch, each shoe's mass, how soft the ground is | built, off `TrackDrive`, the tank sheet and the ground types | whether the tracks touch the ground: a tank on its roof slaps its links all the same |
| Squeaks | low speed, dry or cold weather | built, with one share of dry pins, less on mud and sand | a weather fact on the map |
| Bumps, lumps of earth, the ground's own sound | how far the tank has rolled, the ground under it, where its road wheels stand | built, off the hull's speed and the painted ground | roughness finer than the map's height grid |
| Deep shake | the same link and bump knocks, through two slow hull notes | built, for the player's own tank | hull notes per tank |
| Turret | true turning speed; the drive kind (electric, oil from the engine, by hand) | built for the player's own tank, off the angle it is drawn at and the drive on its sheet | the teeth of its ring, its weight, and what stands between power and gearing: an electric motor that drives an oil pump sounds as a bare one |
| Gun, body | blast: powder energy left after the shell has gone, by its cube root | built (`src/guns/blast.rs`, `src/sfx/gun.rs`) | true powder weights for the high-explosive rounds |
| Gun, edge | speed of the round, bore | built | nothing |
| Gun, brake slap | muzzle construction | built, off `MuzzleShape` | nothing |
| The land answering | blast for loudness; the landscape for timing, never the gun | built, one answer everywhere | the landscape |
| Gun running back out | the gun's recoil time and what pushes it (gas or spring) | built, off the barrel's own spring in the tank sheet | what pushes it |
| The place's echo | what stands around the ear | trees and houses as they stand now | the rays, and three echoes |
| A round passing you | the round's path, speed and bore: a crack where its pressure cone meets the ear, then the gun's boom at the speed of sound | built; your own round is never heard | nothing |
| Loading and breech | the load's progress, its direction and who does it (below) | built, off the player's own `WeaponGate` | machines that load |
| Empty case | gun fired, case material and size | built for a whole brass case, which both tanks' guns throw out | what a gun throws out, once one burns its case |
| What breaks: walls, trees, what strikes a hull | the energy of it, off the pieces' own ways and the record of breaks (below) | built (`src/sfx/breaking.rs`) | what a tree's branches are; what loose brick costs a belt |
| The burst of an explosive shell | its blast, by its cube root; what it bursts on; what it tears off, as that is drawn landing (below) | built (`src/sfx/shell_burst.rs`) | the density of each ground |
| Ears: dulling, ringing | peak decibels at the ear | built (`src/sfx/ear.rs`) | measured numbers for what a hull keeps out |

## The engine

- **One node for each tank reads the recordings from where the crank stands** (`src/sfx/engine/synth.rs`), so no loop starts over and none is pitched as a whole. The library's sampler cannot hold two loops at one place of the crank. Load changes how sharply each cylinder bangs and how open the highs are, and at low revs how loud it all is; no filter slides.
- **The two exhausts read a loop half its length apart**, which makes them two. So a loop must be level along its length, and its bass the same in every cycle: whatever drifts along it swings from one side to the other, once a loop, for as long as the revs stand still. The Tiger's fastest loop drifted by 9 dB, and in a long turn on the spot its engine swung by 2.8 dB each way every three seconds; cut level, by 0.3 (MEASURED in the game's mixer, with made-up sound as loud along its length as the recordings). With one bass for all cycles, an engine's loops are also shifted along the crank's cycle to where that bass adds to the cylinders' bangs; elsewhere it cancels them between 100 and 200 Hz.
- **An engine turned fast stays loud when its throttle shuts**, and sinks with its revs. By load alone, every change of gear is a hole in the sound: 10 to 16 dB within a quarter of a second (DERIVED, with the law run outside the game, above 100 Hz), where recorded tanks fall by 3 dB at most and lose the rest with their revs, over a second or two (MEASURED: a Tiger II by its engine, a T-34 from inside, a Panzer IV's exhaust, of which only the hiss goes at once). The price is less between coasting and pulling. At high revs a shut throttle takes 2 to 5 dB, a light one 1 to 4 and top speed 1 to 2 (DERIVED).
- Load leaves the governor out of its whole: with it, a tank that holds its top speed would sound flat out. It is measured against a healthy engine, so in the game's damage model a reduced engine, or a short-handed Drive task, sounds duller, and at low revs weaker. Matching revs, turning on the spot and catching the idle burn too, and are heard. MEASURED in scripted drives of both tanks: 0.14 to 0.17 idling, 1 pulling, about 0.7 at top speed, 0 for as long as the tank drags its engine along or changes gear.
- Revs and load reach a client once a tick at most, up to 97 rpm apart (MEASURED). They are blended on the view cursor, as the hull and the belts are, so a tank is heard straining where it is seen climbing.
- No recording was made near a governor. Above about 1,200 rpm the pitch climbs less than the crank does: a taste the owner has accepted.
- A petrol engine spits in its pipes when the throttle shuts, because it is petrol. What a tank's own pipes ring at, and whether they have a silencer, is on its sheet, unmeasured for both tanks.
- **One wheel of the drive sings by its teeth** (`sings` on the tank sheet). A Tiger II's gears whine with the crank in every gear and a T-34's howl with the road (MEASURED: against the crank's angle the one's lines stay level, the other's jump with each gear). So the T-34 holds its note while its engine drops through a change. On the owner's page the whine was "very dominant": inside and under load the Tiger's stood 4 dB over the sound a third of an octave around its note, the T-34-85's 10. Now it is 0 and 2, and the Tiger's comes 3 dB forward as the throttle shuts (DERIVED, with the law run outside the game).
- **The cooling fans** grow louder with the revs, their high half more steeply than their deep one. The recording is an air conditioner's, for no tank's fan was found alone.
- **Only the player's own engine has the full form:** the engine from inside, and the weight under it. Another's is its exhausts, its fans and its gear, each bank from its own pipe as the player's are. Share of a block of sound, by the revs and most at low ones: 0.5 to 0.6 % for the own and 0.3 to 0.4 % for another's on the faster of two hosted machines, half as much again on the slower (MEASURED; "How to build it" has the whole battle). Far engines keep their bangs: those cost next to nothing over the loops and carry the low notes, which travel furthest.
- A bigger engine sounds fuller: its loudness follows its peak torque. All of them are heard as a V whose cylinders fire into two pipes in turn; another construction needs a field on the sheet.
- A tank brings its node when it spawns. MEASURED: forty added under a steady tone left the tone the same to the sample.
- The silence after an engine stops needs a way to stop it. In the game's damage model it stops only when it, or the Driver, is out of action.

## The tracks

- **One node for each tank counts its links** (`src/sfx/tracks/synth.rs`): each is laid once each time round, at the sample it comes down, so the rhythm is the belt's own at any speed and either way. Each link has its strength and its dry or greased pin for good, so a squeak comes back with its link.
- **Two speeds.** The belts' drives what the belts do; the hull's drives what the ground does. Tracks that spin in mud slap without rolling, and a tank that turns on the spot grinds the ground though it goes nowhere.
- At a crawl links knock and pins squeak; from about 7 m/s both are all but gone, and the links run together over the ground's own sound.
- **The deep shake is not a recording at a speed.** Links and bumps strike two low notes of the hull, over a recorded rumble: pitching a rumble with the speed is the "whoosh" again.
- How a link rings on a ground follows how far a track sinks into it, a number the ground types already have. What else a ground does (`grounds` in the mix) is by its name, and a terrain pack whose ground has no row stops the game while loading. Mud is as the owner heard it, and black earth as they heard dirt; turf and loess nobody has judged.
- A shoe's mass makes it sound deeper, and of a belt's shoes the lighter knock softer: the T-34-85's plain ones between its horned ones.
- Pins squeak as on a dry night, for no rain falls in the game; on the owner's page, in rain, less than a third as many did.
- The game's grounds are natural, so the page's paved road, where links clunk most, has none here.
- Another's tank has no shake in it.
- **The eight loudest are heard**, by speed and nearness, the player's own always among them; the others fade out and cost nothing. At 14 m/s one costs 0.3 to 0.5 % of a block of sound, by its links and wheels, on the faster of two hosted machines and 1.7 times that on the slower (MEASURED). So on the faster the eight take up to 4 %, and a battle's thirty would take 15 (DERIVED). One more sound for the drowned ones together is the next step if a big attack sounds thin.

## The turret

- **Five loops go by the turret's true speed** (`src/sfx/turret/synth.rs`): the electric motor, or the oil motor and its pump; the teeth, heard one by one at a slow turn; the ring, its weight. The laws take degrees a second, never a share of the tank's own best, so a slow turret sounds slow.
- **The gearing knocks** as the turret sets out and as it halts, harder after a faster swing. A turn under 2 degrees a second makes none: the gunner's small corrections, and every turret turned by hand.
- An oil drive's pump turns with the crank and sounds by the oil it gives, so with the engine at rest only teeth and ring are left.
- **Only the player's own is made.** On the owner's page the turret, heard from behind its tank, was let through 29 dB softer than the exhausts. Over an engine that is out of action it would be heard, and is missing.

## The gun's numbers

- Blast = 3.8 MJ per kg of powder, less 1.2 times the shell's energy. Size = cube root, 1 at the T-34-85's gun.
- Gives 0.41 at 37 mm, about 1 at 75, 85 and 88 mm, 1.4 at 120 and 122 mm, 1.5 at 152 mm. DERIVED.
- The gun files hold each round's powder and where it was read. For guns the game does not have: [75 mm, 2.41 kg](https://en.wikipedia.org/wiki/KwK_40), read in a search excerpt; the 37, 120, 122 and 152 mm are guesses.
- The spread between guns is widened by a power of 1.4: a taste, named as such.
- Inside, the hull has its own low notes whichever gun fires, and does not ring: struck steel in that layer sounded like a bell and was taken out.
- Inside, the own shot and the land's answer to it keep their middle notes, and the land lasts after the thump. Cut to a thud at 420 Hz, the gun was "a bit too quiet" there once engines and tracks played under it, and the Tiger's peak leaves no room to raise it as a whole. Another's gun stays that thud, on layers of its own.
- Hiss belongs to the first moment of the blast and dies with it. Any hiss that arrives later reads as a separate sound.
- Recoil: the T-34-85's gun slides [280 to 320 mm](https://firearmcentral.fandom.com/wiki/ZiS-S-53), the Merkava 3's [300 mm](https://en.wikipedia.org/wiki/IMI_120_mm_gun); both are pushed back by gas. The Tiger's is assumed to be. The game hears the run-out its own barrel makes: 0.53 s for both main guns (DERIVED from the recoil springs in the tank sheets), where the page guessed 0.60 and 0.65 s.
- Passing round: peak by Whitham's formula, about 160 dB for an 88 mm at 6 m (DERIVED). From 800 m the 85 mm's boom follows its crack by 1.3 s (DERIVED), so the gap tells a player how far off the gun is.
- At the ear the level starts from 165.4 dB for a [105 mm gun with hatches open](https://apps.dtic.mil/sti/tr/pdf/AD0627820.pdf) (search excerpt). Hulls are said to keep out 18 to 25 dB; the tank sheets hold a guess for each. A muzzle brake strikes the ear harder beside its gun and behind it, not in front.

## The machine guns

One round at a time (`src/sfx/burst.rs`), never a recorded burst: so the rate is the gun's own, and so is the end. Chosen on a page where each part could be switched off: a deep round with a wide field's echo, calm cases.

- **The gun's sheet makes its sound**, by one law: the cube root of the blast makes it louder and deeper, its rate sets the beat, its bore the ring of its cases, the tank's belts whether links drag or a drum's pan steps. The blast of the 7.92 mm gun the law starts from is 7.0 kJ; a .50 is 1.7 times its size (DERIVED).
- **A round is heard at its own moment, to the sample.** Started with the picture that shows it, a burst of 850 a minute stumbles by up to a quarter of its beat at 60 pictures a second (DERIVED). So each is heard `AHEAD_S` after it left, or when its sound arrives if that is later, by the moment the game stamps its picture with, which is up to a picture before the sound's clock is read. One told of later still is heard from as far into it, so that rounds held up together do not go off as one.
- **Two guns on one trigger are heard as two.** On the server they fire in the same step at one rate, which is heard as one gun twice as loud. So each shot is heard behind its round by a delay that wanders slowly, in the sound alone: the rate stays true and nothing goes over the wire. It hangs on the gun and the round's moment, so no pattern comes round. Each gun walks within `walk.within_s`, the second behind the first; two walks over the whole of both widths would meet within 5 ms in half of all shots (MEASURED). The owner chose the width by ear, 30 ms for two guns. With 10 or 20 ms for the two their low ends cancel: no louder than one gun, or swelling and sinking by 6 dB (MEASURED). Not taken: a second gun that is later and slower, which would have to be true on the server.
- **The bolt, the feed and the case are heard by the crew alone,** at their places between two rounds. Every gun of the game fires from an open bolt and drops its cases into a bag (Tiger: D 656/22, pp. 16-17; T-34: the DTM's manual, fig. 36). No bolt goes home after the last round. The first gun that differs brings the field to its sheet. A short last belt is heard as if its bag were already part full.
- **They hardly touch the ear.** An unprotected ear may take any number of peaks up to 140 dB ([MIL-STD-1474E](https://cvgstrategy.com/wp-content/uploads/2023/04/MIL-STD-1474E.pdf), search excerpt), and below that nothing shuts; over it the harm grows from nothing. A rifle-calibre round is 137 dB at 12 m, and over the limit only nearer than 8 m; where the closest camera sits, 6.5 m from the muzzle, a burst takes 2 dB from the world (DERIVED). A .50 takes 1.5 dB at 12 m (DERIVED).
- Echoes: the recordings' own were 9 dB apart and one of them spiked in every burst. All eight are now equally loud. In a burst, any one take that is louder than its fellows is heard as a fault.
- Cost, MEASURED in a hosted Linux build with our own code hardly optimised: the player's two guns take 5 % of a block of sound, and with every voice of `Round` taken too, which four other tanks do, 11 %, the same with twenty. Then the library takes a voice that still sounds, and plays the new round's first 3 ms as it is handed over, up to `AHEAD_S` early (READ, `upstream/firewheel-sampler-waits.md`). A picture takes 0.1 ms more for the player's own and 0.3 ms with forty guns more firing. So the 140 rounds that a stalled connection can bring in one picture cost it some 7 ms, once (DERIVED).
- Not done: the land's answer apart from the shot, which these recordings have in them, so that a hill dulls both; cases on a steel floor (no tank drops them there); the empty belt that falls into the Tiger's bag with them.

## After a shot

- **The case is tank data.** Each gun names what it throws out: a whole brass case (T-34-85, Tiger) or the short steel base of a case that burns up (Merkava 3; the owner's fact). [One blog](https://stormridersbrainstorm.wordpress.com/2009/01/11/massacre-for-dummies-2/) also gives a steel stub for the Merkava's M325 round; [tankers](https://www.ar15.com/forums/general/Question_for_the_tankers/5-484042/) put a 120 mm base at 5.5 to 7 in across and 3 to 4 in tall; the [M256's](https://www.inetres.com/gp/military/cv/weapon/M256.html) seals with rubber at the mouth. Where the Merkava's base goes after the breech was not found: the page lets it land on the floor.
- **The land's answer falls 20 dB in 1.6 s (MEASURED) and has no thunder in it.** The first one took 3.4 s and swelled again at 7 s (MEASURED): of a battle the owner said "the shots echo for a very long time, like a thunder". A real gun recorded in a real wood falls 20 dB in 0.35 to 0.75 s (MEASURED, four shots); the map is 1.5 km of fields, trees and houses. Chosen by ear among three lengths.
- **One ear for everything.** A peak at the ear (dB, from the blast, the distance and the hull) sets how far all sound drops, how long it stays away and how strongly the ears ring. You hear the shot's first punch, then the top goes from everything at once, the gun's own boom and echo included; the deep notes come back first, the highs last, over a small ring. The shape of the loss follows [ears measured after gunfire](https://doi.org/10.1017/S0022215100007799); the depth of the level drop, the seconds and the ring are taste. It scales with how loud the peak sounds (halved every 10 dB): only a gun like a 152, heard from outside, deafens you; an 85 is a short dip, because you hear it all match. Facts, sources and numbers: `research-hearing.md`. The SOUND tab has a setting for the ring alone, as [Battlefield 6 has](https://gamingaccessibility.org/battlefield-6s-tinnitus-sound-effects-control-is-more-than-a-volume-setting/).
- Other tanks' guns strike the same ear, when their sound arrives; a weaker strike is lost under a stronger one, so a battle never holds an ear shut.
- Not done: a round's crack going past does not yet shut the ear, though the same law should cover it.

## The place around you

Nothing simulates the air. These are the known tricks, and what fits this game:

| Trick | Who does it | For us |
|---|---|---|
| Record or build one short echo per kind of place, and cross-fade | [Battlefield 4](https://eprints.leedsbeckett.ac.uk/id/eprint/2216/1/The%20Reality%20Paradox_AuthorPrepublication.pdf): tails for interiors, urban, far and open field, mixed by where the gun fires | yes: open, wood, built-up |
| Ask the world with a few rays, and place echoes where they hit | [Call of Duty: Modern Warfare](https://www.pcgamer.com/call-of-duty-modern-warfare-ray-tracing/) | yes: it follows houses as they fall |
| Search for the cheapest way round the walls | [Rainbow Six Siege](https://www.gamedeveloper.com/design/game-design-deep-dive-dynamic-audio-in-destructible-levels-in-i-rainbow-six-siege-i-) | later, if at all: it is made for rooms |
| Simulate the waves beforehand, keep four numbers per spot | [Gears of War](https://learn.microsoft.com/es-mx/gaming/acoustics/what-is-acoustics) | no: baked for a world that stands still |

Built:

- **Distance** makes a gun quieter, duller and later.
- **A hill** (`src/sfx/hill.rs`) makes the gun behind it quieter and, more so, duller: sound bends over a crest, low notes better than high ones. The loss goes by the extra way over the crest, by [Maekawa's law](https://www.stline.it/en/wiki/maekawa/), but from nothing where the gun just goes out of sight. His 5 dB there come by degrees while the line still passes over the crest; taken all at once they would jump with every bump it grazes. The land's answer keeps its strength, so more of a hidden gun is echo.
- On Hreblyn's ground, trees and houses left out, 46 % of the ways of 150 to 300 m are hidden and 66 % of those of 300 to 500 m; half of the latter lose more than 6 dB at 125 Hz and 14 at 1 kHz (MEASURED on the height map, 4,000 ways each, a gun 2.2 m and an ear 2.6 m up, about a gunner's). The camera outside stands higher and sees over more.
- Each shot of another's costs one ray through the ground's cells, and only where that hits, one walk over the heights of the whole way, one every 1.5 m and 1,450 at the most (DERIVED); not timed.
- Not done: houses and woods in the way; engines behind a hill, which are heard over short ways, and of those of 50 to 150 m 17 % are hidden; the strike at the ear, where a hill would change what an 85 mm at 150 m does by about 1 dB (DERIVED).

Proposed. On Hreblyn about 1 spot in 200 has six trees or more within 30 m, and 1 in 60 has three houses or more within 40 m (MEASURED on a grid of 20 m); the rest is the open field that the land's one answer was chosen for.

1. A few times a second, about 16 flat rays go out from the ear. What they hit (wall, trunk, nothing) and how far off gives three shares: open, wood, built-up. The three echoes are mixed by those shares.
2. The nearest three or four walls each send back an echo of their own, from their side, as late as their distance says. A house that falls stops answering, with no extra rule.

Its cost: about 16 rays a few times a second and three fixed echoes, whatever the map holds. Not measured.

## Two ears

Chosen on a page with three ways to hear the same battle. The owner: "the directional sense is greater with binaural, but the reflections are confusing, and there's a bit of a weird effect to the sound, particularly while moving the camera around"; then, with the echoes off: "yes, into the game".

- **Every sound that has a place goes through a head** (`src/sfx/head.rs`): for either ear a short filter, which is what the head and the ear's own shell do to a sound from that side, and a delay, by which it reaches the far ear later. So a player tells ahead from behind and above from below, which a balance between two loudspeakers cannot say. Distance, air and hill stay the laws they are.
- The head is a measured one, a dummy's (subject D1 of the SADIE II database, `assets/sfx/head.txt`). What all its directions have in common is taken out, since headphones are tuned to put that in themselves, and under 250 Hz it leaves a sound alone. One ear is in the table and the other is its mirror: 155 KB.
- **No clear copies off the ground or a wall.** Each came through the head from its own side, and against the straight sound it swung a steady tone by 28 dB in one turn of the camera; without them the tone stays level (MEASURED on the page). That was the "weird effect", and it was plainest on an idling tank. The soft tail behind a shot is no such copy: it goes past the head, in both channels as it was recorded.
- **Not the library's own** (`hrtf`): its filters hold the delay between the ears within them, and a blend of two such filters is a comb, heard whenever anything turns; and it can hear no two sounds as one.
- A filter and its delay change over one block of sound (10.7 ms), and a sound goes round to where it is told within about 12 ms: a flick of the mouse makes no step.
- **What lies within a degree to the ear is one sound.** The parts of a tank that the sharpest ears cannot tell apart (Mills, 1958) are summed before the head, and part again past two degrees: a tank far off costs one way through the head, a near one as many as it has places.
- **Speakers:** both ears hear both of them, past the player's own head, so another head in front of it is wrong. The setting "Audio output" has headphones from the start; for speakers the same places are told by level alone, between the two. So they are on a device with one channel, whatever the setting says: the sum of two ears that have a sound up to 0.7 ms apart is a comb, and it would move with each turn of the camera.

## Where a sound is made

The owner: "yes, into the game - and making sure that composed sounds all originate from their correct locations?" So every part of a tank's sound is heard from the part of the tank that makes it, for the player's own and everybody else's. The places come from the tank's sheet and its model (`src/sfx/places.rs`), never from code: a sheet that lacks one is refused, naming the field. What the crew hear is heard from the head of whoever `gunner.requires` names, which turns with the camera.

| What | Was heard from | Is made at | Which entry says so |
|---|---|---|---|
| Engine: each bank's bangs | the middle of the pipes | its own pipe, the left bank's the left one | `engine.exhaust.nodes` |
| Engine: itself, as its crew hear it | all around | the engine's middle | the volume whose function is `Engine` |
| Engine: the weight under it | all around | nowhere: under 250 Hz no ear places it in a hull | |
| Cooling fans | the middle of the pipes | each outlet | `engine.fans` (new) |
| The gear that sings | the middle of the pipes | the gearbox, if it turns with the crank; each sprocket by its own belt, if with the road | `sings`; the volume whose function is `Transmission`; `track.sprocket.nodes` |
| A gear change | all around | the gearbox | the same volume |
| Links | the tank's origin, both tracks as one | on the ground under the first road wheel of each side, and in reverse under the last | `roadwheels`, `track.pin_plane_x` |
| Squeaks | the same | each side's sprocket, where a pin bends the most under load | `track.sprocket.nodes` |
| The ground's own sound, clods | all around | under the middle of each track | the road wheels |
| Bumps | all around | on the ground under the wheel that meets one, first and last | the road wheels |
| The hull's shake | all around | nowhere: all of it shakes | |
| Turret: motor, pump, teeth, knocks | the tank's origin, in both channels | the gear that turns it, wherever the turret is | `turret.traverse_gear` (new) |
| Turret: the ring, its weight | all around | nowhere: it runs round the whole ring | |
| Elevation | there is no such sound (#658) | the gun's elevating gear | |
| A shot, a brake's slap, a machine gun's round | the muzzle | the same, one point | the shot |
| The land's answer | around the player | the same: both channels as recorded | |
| The hull's answer to the own shot | from outside the tank's origin, in the sight around the player | the same: the whole hull rings, over there or about them | |
| Running out, the breech opening and shut | all around | the breech, which goes with its gun | the volume whose function is `Breech` |
| The empty case | all around | the floor at the loader's feet | the seat of whom the gun's `load` names |
| A machine gun's bolt, feed and cases; its belt or drum changed | all around | where its bore begins | its muzzle and `bore_length` |
| The loader at work | all around | the loader | the seat of whom the gun's `load` names |
| A hit, a burst, what breaks, earth coming down | where it is | the same | |
| A passing round | where its crack left it | the same | |

- **A place has one channel**, its recording's first. Of two channels that were made apart the sum is thinner than either: by 3.5 to 4.3 dB for the empty case, and by 10 in one band; of the others by less than 0.6 (MEASURED on the recordings). What comes from nowhere keeps both.
- **Two new entries on the sheet**, for the model has no part that says it is one: the traverse gear's middle, and the parts that the cooling air leaves by. Nothing else was missing.
- A gun's `bore_length` does not lead back to its breech: on either tank it ends 0.7 m from it (MEASURED on the models), so the breech is its own volume, and a sheet with a gun fed by shells and no such part is refused.
- A turret that was launched takes what is on it along, in the game's damage model; a tank out of action is heard from where its parts are then.
- Two tracks heard apart are two sounds of half the power each, so nothing is louder for it but what leans to one side.
- **At the gunner's ear** nothing got thinner, so no layer was kept as it was: with equal noise for every recording, each has its level from before within 1 dB up to 1 kHz, both ears together. What is behind them is duller, as it is behind any head: the engine by 3.4 dB in the left ear and 0.8 in the right from 1 to 3 kHz, and by 5.8 and 2.5 from 3 to 9; the fans by 2.2 and 0.5, and by 4.8 and 2.8. The tracks are within 1.5 dB wherever they can be heard, but for a bump, which now is on its own side (MEASURED).

## Inside the turret: loading

Built for a person who loads (`src/sfx/loader.rs`, `assets/sfx/loader.ron`), as the owner approved it on a page of its own: "good enough for this stage". What the crew is at, and how far it has come, is read where the display reads it (`src/own_guns.rs`).

- **Sound hangs on progress, not on a clock.** A load is a share from 0 to 1 that can run backwards at twice the speed and turn round at any moment. *Beats* are short pieces at a given share (the nose on the ring, the rim, the breech), played when progress crosses them; a shell that turns round gets the beats of being put back.
- **The loader stands still and reaches.** Steps all through the work sounded like somebody walking round a room.
- **Few sounds and long quiet when nothing is urgent.** A shell is moved up in several ways, none again too soon (`refills`, `not_again_within`).
- **For a later pass, in the owner's words:** "it doesn't sound like a *round* is being moved around, deadened brass case and metal head against the tanks body". A first try was turned down.
- **Who does it picks the set.** A person: cloth, breath, hands on steel, never the same twice. A machine: a motor, a step, a lift, a rammer, the same every time. That difference alone should tell a player which kind of tank they are in.
- **Only your own crew.** Nobody outside hears a tank being loaded.
- **No time of its own is needed after a shot.** The gun running back, the breech opening and the empty case (0.4 to 1.0 s) play over the start of the load, while the loader reaches for the next shell. The one condition: the shell meets the breech after the gun is back, which every load time on the list allows (the shortest is 2.5 s).

| State | What you hear | Built |
|---|---|---|
| Fetching from further back | a sleeve, fingers on a latch, the clip, the shell knocking its way out, now and then a foot | yes |
| Loading by hand | unclamp, nose on the ring, one or two shoves, rim, breech slam | yes, several ways |
| Loading by machine | motor, the drum or wheel stepping round, lift, rammer, breech | no tank has one |
| Undoing, taking a shell out | the breech opened by hand, the scrape back, the clip closing | yes |
| Refilling the rack | the fetching, then a shell set into its clip: softer than a load, so the ear can tell them apart. One latch when the rack is full | yes |
| Refilling a drum or wheel | two people; one heavy click as each shell goes in | no tank has one |
| A machine gun's drum, bag or box | off, on, the belt laid in, the cover shut, the cocking handle | yes: a drum has no cover. The sheet says which (`held_in`) |
| Nothing to do | nothing: the quiet is what makes the rest count | |

## Breaking

The game's buildings and trees, game state only. Built (`src/sfx/breaking.rs`) from a page the owner approved after two rounds: "Yes, into the game".

- **One measure for everything: energy, J.** The size of a sound is its cube root, 1 at 1 kJ, and makes it louder and deeper and picks the recording. A brick, a beam and a wall need no rule of their own.
- **Nothing is sent for it.** A player's machine already knows where each piece is in every step and what broke in it.

| What is heard | Its energy |
|---|---|
| A joint that parts, or cracks and holds | what the substance takes to open over the joint's area |
| A piece that is struck, or lands | what the step in its speed took, its own weight left out |
| A tank that rams | what it lost in the step while its hull touches something that stood until then, less what the pieces carried off; on a loose piece, no more than it gave that |
| A round through a wall | the hole's volume, times what the substance takes to crush: the hole was made from that (`Hole::crushed`) |
| Matter crushed to rubble | what opening all its joints takes |
| Dragged along; leaves in the air; small rubble landing | weight, friction and speed over what bears it, the ground or a tank's deck; the air's drag; each drawn brick's own landing |

- **Contacts in one step or the next (62.5 ms) and within 3 m are one sound** with the energy of all, where the largest is.
- **A push at a hull is a blow only if it is well over what went on there just before,** and what comes down is one unless it falls in the wake of a much stronger one. The rest is grinding, or rubble coming down, and is heard as loops that follow its power (`src/sfx/breaking/beds.rs`), for the four loudest constructions.
- At most 16 voices. What is 20 dB under the loudest is not played; the weight, the hull and a snapping branch are, for nothing covers them.
- **The hull is thick steel, struck.** Recordings that held a note were turned down as "too much like a bell and not a hefty chunk of metal": all in use have fallen by 20 dB within 0.3 s (MEASURED). It is heard for the player's own tank alone.
- **Two stand-ins, for laws the game does not have:** what rolling over rubble costs a tank, and the branches of a tree.
- A piece is known by its middle, so a long beam that comes down on one end sounds too soft.
- What a tank pushes over rubble that lies still, and not over the ground, passes for carried by the tank and is not heard to grind: what bears a piece is not told.
- Not done: what a burst throws off a wall's far side; a hill or a house in the way; the answer of the walls around.

## Shell bursts

Game state only. Built (`src/sfx/shell_burst.rs`) from a page with three directions. The owner chose "Crack", a sharp edge over a short body and little bass, over "Crump" and "Roll".

- **It reads what the drawn burst reads**, and nothing is sent for it: `ShellBurst` for the burst, `Scattered` for each lump as it is drawn landing.
- **One law: a burst is played as the pieces of a gun's shot**, of a gun whose size is the cube root of the burst's blast. So it is late, far, dull, hidden by a hill and hard on the ear as a gun is, and no shell has a number of its own. The blast is the filler's energy less what the casing takes. It is heard from where its flash stands, clear of the ground: a way from the ground itself would be hidden by every bump.
- **Where it bursts sets the levels**: the ground dulls its edge; a wall, wood and the air leave it bare, softer below, which keeps room for the breaking; a plate rings. A burst inside a hull is a thud through steel with the hull's notes and its hatches rattling, which tells players that a shell went through. Whoever sits in that hull hears it bare.
- **Inside is what the sheet's compartments say** (`src/tank/air.rs`, one question for any tank, for the client and the server alike), asked 5 cm before the struck face. Of the hits from outside 0.8 % on the T-34-85 and 0.3 % on the Tiger are taken for inside (MEASURED on the models, 1,500 lines at each).
- From the gunner's seat a struck plate rings through the hull as all else outside does, and bright only if it is of their own tank. No fact says whose a plate is: one within the reach of their own hull is taken for theirs.
- An armour-piercing shell's casing takes more of its small filler's energy than a high-explosive one's. The page sized both by the filler alone, so a burst inside a hull sounds 1.32 times as large as by its blast: as its filler, for the armour-piercing shell, the one that gets there.
- **The earth comes down for seconds**: the nine hardest clods one by one, the rest as a bed that follows their energy, among those of the four loudest places (`beds.rs`). Off a wall only the five hardest chips are heard, as the matter struck.
- Stand-in: one density for every ground.
- Not done: a solid shot striking armour or earth is silent; a wall or a house between a burst and the ear takes nothing.

## How to build it

- **Use [bevy_seedling 0.9.0](https://docs.rs/bevy_seedling/0.9.0/bevy_seedling/) in place of Bevy's own audio.** It is made for [Bevy 0.20 on Firewheel 0.15](https://github.com/CorvusPrudens/bevy_seedling/releases/tag/v0.9.0). It has groups, sends, effects per sound, places in 3D and custom nodes, and Firewheel has an [echo node, filters and a sampler](https://docs.rs/firewheel-nodes/0.15.0/firewheel_nodes/). Firewheel is [planned to become Bevy's own default](https://github.com/BillyDM/Firewheel), so this goes the engine's way. Its device part is replaced by `src/sfx/output.rs`.
- **Nodes of our own**: the engine, the tracks, the turret, what the two ears have of a sound from its place (`src/sfx/hearing.rs`) and the soft rounding of loud shots. The ear, the room's answer and the final limiter are the library's volumes, filters, echo and limiter.
- The [echo node](https://docs.rs/firewheel-nodes/0.15.0/src/firewheel_nodes/convolution.rs.html) takes echoes up to 4 s by default (ours run 2.6 s), gives the echo alone, and fades out and in when the echo is swapped. Three places mixed by share therefore means three nodes with a level each. It works in blocks of 1,024 samples, 21 ms at 48 kHz (DERIVED).
- MEASURED in a throwaway hosted build on Windows, Linux and macOS: an echo is not late (0 samples), but a pool made by its own first sound loses that sound's send, so every pool stands before play; swapping an echo dips it 13 dB for 25 ms. Forty plain sounds cost 0.1 ms of a 10.7 ms block on macOS. Twenty-four placed by the shape of the head and three echoes besides cost 2.2 to 6.1 ms on average and up to 9.5 ms on Windows, 25 ms on a hosted Mac.
- **What a battle costs**, of a block of 10.67 ms, on average and at worst. MEASURED on two hosted Linux machines, optimized: every node and the room's echo, the view turning all the time, the tanks within 600 m and on the move. A battle with shots takes a third of the sound thread's time on the one and over half on the other.

  | | AMD EPYC 9V45, ms | Xeon 8573C, ms |
  |---|---|---|
  | The own tank, its turret turning | 0.5, 2.2 | 1.0, 1.5 |
  | Thirty tanks, the tracks of eight | 3.0, 5.1 | 5.5, 7.4 |
  | The same and 32 shots at once | 3.5, 7.5 | 6.5, 8.7 |
  | The same through speakers | 2.3, 4.8 | 4.3, 5.8 |

  Of the thirty tanks' time 1.6 ms is what the two ears have of each place, a third of that the filters and the rest 60 ways through the head (MEASURED alone, on a third machine). A view that stands still saves a fifth.
- Rejected: one mixer of our own behind Bevy's `Decodable`. It would work, but we would write and keep the groups, sends, echo and resampling ourselves.
- Cost: the page's code runs one tank 35 to 67 times faster than real time on this Mac (MEASURED, in node).

Order of work, each ending in a build the owner can play:

1. **The new sound engine**, playing what the game played before (the click and the guns' reports), with a volume setting.
2. **The gun and the ear:** shot layers, run-out, breech, case, the mute, and a setting for the ringing; other tanks' guns by the same law, late, duller and quieter by their distance; rounds passing you. Replaces the click and the five 88 mm shots, which had no known source. The far guns and the passing round belong here, not with the turret: one law for every gun is simpler than two.
3. **Engines, then tracks.** The engines came with one public byte for how hard each works (a change on the wire).
4. **The turret.**
5. **The place:** rays and echoes.
6. **Loading and turret life.**

New data still to come: per gun, gas or spring, what it leaves behind, a plain muzzle; per tank, what carries the turret's power, the teeth of its ring, its weight, hull notes.

## Clips and licences

- Public domain (CC0) clips may go in the public repository.
- Most engine, track, turret and shot layers come from the Sonniss GDC bundles: free to use in the game, not to be passed on as sounds. They must stay out of the public repository, edited or not.
- **They live in the private art repository.** This repository holds their register (`assets/sfx/clips.ron`): what each was made from, the art repository's commit and one `sha256` for all of them. `scripts/sound-pack` fetches them, and how each engine's was cut, into `assets/sound.pack`, which git ignores: 10.3 MB (MEASURED), and as much fetched from there by each packed build. Whatever packs a client for a player runs it (`.github/actions/sound-pack`). Compiling, linting and testing need no clip, and neither does a run nobody sits at, which is silent. A person's run without the pack, or with another version's, stops while loading and names the script. The check of the `sha256` costs 0.4 ms at each start (MEASURED, a hosted Linux machine). For a person at a checkout: run it once, and again when it is asked for.
- **Neither a cache nor an artifact of this public repository may hold a clip on its own:** anyone can open a pull request that reads the cache.
- Offered, not bought: Panther pack, 299 USD.

## Later, not in this pass

Crew voices and radio, boots in mud, impacts by material, the howl of a round that glances off, garage ambience.
