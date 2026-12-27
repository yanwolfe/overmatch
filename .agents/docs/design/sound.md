# How the game should sound: design for #223

2026-12-27. The owner played it and said: "this is in a good enough state to start integrating into the game", and "we iterate later". Built so far: steps 1 and 2 below (`src/sfx`): the sound engine, the guns and the ear. The numbers are in `assets/sfx.ron`.
What to match: the owner's sound page, checkpoint 2026-12-27b (`tmp/art/sound/`, local, not in git: it holds clips that may not be passed on; `dsp.js` and `app.js` there are the recipe). Its `SOURCES.md`, `NOTES.md` (guesses), `research-hearing.md` and `research-craft.md` lie beside it.

## The rules

1. Sounds are layered from real recordings. What plays, how often and how hard comes from the game's state.
2. Nothing slides in pitch except what turns. Pitching a whole recording with the revs made the "whoosh" the owner rejected.
3. No two takes in a row are the same. Sequences (loading) are put together afresh each time.
4. Three seats: out of the hatch, inside with the hatch shut, behind the tank. Each has its own loudness and dullness per layer; inside, breech and turret come forward, engine and rain go dull. Lean, to be judged in the first build: the gunner's sight hears from inside, third person hears as if out of the hatch.
5. Loud things make quiet things quieter for a while. The quiet after the engine stops is part of the design.
6. Tank and gun facts are data; laws are generic; tastes sit in `assets/sfx.ron`.

## What each sound follows

| Sound | Follows | In the game today | Missing |
|---|---|---|---|
| Engine, how often it bangs | crank speed, cylinder count | `EngineRpm`, on every client | nothing |
| Engine, how hard it bangs | load: torque asked for against torque available | owner can work it out from `TankTransmission` and `DriveSignal`; others cannot | one public byte of load beside `EngineRpm` |
| Track links | distance rolled, link pitch, ground hardness | `TrackDrive` phase and speed, on every client; ground types | how hard each ground is to the ear (taste) |
| Squeaks | low speed, dry or cold weather | no weather state | a weather fact on the map, or one fixed value |
| Deep shake | the same link and bump knocks, through two slow hull notes | as above | hull notes per tank |
| Turret | true turning speed; the drive kind (electric, oil from the engine) | pose, on every client | drive kind as a sound choice |
| Gun, body | blast: powder energy left after the shell has gone, by its cube root | built (`src/guns/blast.rs`, `src/sfx/gun.rs`) | true powder weights for the high-explosive rounds |
| Gun, edge | speed of the round, bore | built | nothing |
| Gun, brake slap | muzzle construction | built, off `MuzzleShape` | a plain muzzle; the 85 mm carries a stand-in today |
| The land answering | blast for loudness; the landscape for timing, never the gun | built, one answer everywhere | the landscape |
| Gun running back out | the gun's recoil time and what pushes it (gas or spring) | built, off the barrel's own spring in the tank sheet | what pushes it |
| The place's echo | what stands around the ear | trees and houses as they stand now | the rays, and three echoes |
| A round passing you | the round's path, speed and bore: a crack where its pressure cone meets the ear, then the gun's boom at the speed of sound | built; your own round is never heard | nothing |
| Loading and breech | the load's progress, its direction and who does it (below) | `WeaponGate`, to the owner only | the loading rule of #492; others should not hear it |
| Empty case | gun fired, case material and size | built for a whole brass case, which both tanks' guns throw out | what a gun throws out, once one burns its case |
| Ears: dulling, ringing | peak decibels at the ear | built (`src/sfx/ear.rs`) | measured numbers for what a hull keeps out |

## The gun's numbers

- Blast = 3.8 MJ per kg of powder, less 1.2 times the shell's energy. Size = cube root, 1 at the T-34-85's gun.
- Gives 0.41 at 37 mm, about 1 at 75, 85 and 88 mm, 1.4 at 120 and 122 mm, 1.5 at 152 mm. DERIVED.
- The game's own rounds, as the gun files have them: 85 mm 2.48 kg, 88 mm 2.5 kg and 2.85 kg for the tungsten-cored round. No source names the high-explosive rounds' charges: they carry the armour-piercing ones'.
- Powder weights found: [75 mm, 2.41 kg](https://en.wikipedia.org/wiki/KwK_40), [88 mm, 2.5 kg](https://en.wikipedia.org/wiki/8.8_cm_KwK_36), [85 mm, 2.48 kg](https://ww2data.blogspot.com/2015/09/soviet-explosive-ordnance-85mm-and.html). All second hand, read in search excerpts. The 37, 120, 122 and 152 mm are guesses.
- The spread between guns is widened by a power of 1.4: a taste, named as such.
- Inside, the hull has its own low notes whichever gun fires, and does not ring: struck steel in that layer sounded like a bell and was taken out.
- Hiss belongs to the first moment of the blast and dies with it. Any hiss that arrives later reads as a separate sound.
- Recoil: the T-34-85's gun slides [280 to 320 mm](https://firearmcentral.fandom.com/wiki/ZiS-S-53), the Merkava 3's [300 mm](https://en.wikipedia.org/wiki/IMI_120_mm_gun); both are pushed back by gas. The Tiger's is assumed to be. The game hears the run-out its own barrel makes: 0.49 s for both main guns (DERIVED from the recoil springs in the tank sheets), where the page guessed 0.60 and 0.65 s.
- Passing round: peak by Whitham's formula, about 160 dB for an 88 mm at 6 m (DERIVED). From 800 m the 85 mm's boom follows its crack by 1.3 s (DERIVED), so the gap tells a player how far off the gun is.
- At the ear the level starts from 165.5 dB for a [105 mm gun with hatches open](https://apps.dtic.mil/sti/tr/pdf/AD0627820.pdf) (search excerpt). Hulls keep out 18 to 25 dB: guesses, 18 for the T-34-85 and 20 for the Tiger.

## After a shot

- **The case is tank data.** Each gun names what it throws out: a whole brass case (T-34-85, Tiger) or the short steel base of a case that burns up (Merkava 3; the owner's fact). [One blog](https://stormridersbrainstorm.wordpress.com/2009/01/11/massacre-for-dummies-2/) also gives a steel stub for the Merkava's M325 round; [tankers](https://www.ar15.com/forums/general/Question_for_the_tankers/5-484042/) put a 120 mm base at 5.5 to 7 in across and 3 to 4 in tall; the [M256's](https://www.inetres.com/gp/military/cv/weapon/M256.html) seals with rubber at the mouth. Where the Merkava's base goes after the breech was not found: the page lets it land on the floor.
- **One ear for everything.** A peak at the ear (dB, from the blast, the distance and the hull) sets how far all sound drops, how long it stays away and how strongly the ears ring. You hear the shot's first punch, then the top goes from everything at once, the gun's own boom and echo included; the deep notes come back first, the highs last, over a small ring. The shape of the loss follows [ears measured after gunfire](https://doi.org/10.1017/S0022215100007799); the depth of the level drop, the seconds and the ring are taste. It scales with how loud the peak sounds (halved every 10 dB): only a gun like a 152, with your head out, deafens you; an 85 is a short dip, because you hear it all match. Facts, sources and numbers: `research-hearing.md`. The SOUND tab has a setting for the ring alone, as [Battlefield 6 has](https://gamingaccessibility.org/battlefield-6s-tinnitus-sound-effects-control-is-more-than-a-volume-setting/).
- Other tanks' guns strike the same ear, when their sound arrives; a weaker strike is lost under a stronger one, so a battle never holds an ear shut.
- Not done: a round's crack going past does not yet shut the ear, though the same law should cover it. Automatic guns are silent and strike nothing: their bursts are not recorded yet.

## The place around you

Nothing simulates the air. These are the known tricks, and what fits this game:

| Trick | Who does it | For us |
|---|---|---|
| Record or build one short echo per kind of place, and cross-fade | [Battlefield 4](https://eprints.leedsbeckett.ac.uk/id/eprint/2216/1/The%20Reality%20Paradox_AuthorPrepublication.pdf): tails for interiors, urban, far and open field, mixed by where the gun fires | yes: open, wood, built-up |
| Ask the world with a few rays, and place echoes where they hit | [Call of Duty: Modern Warfare](https://www.pcgamer.com/call-of-duty-modern-warfare-ray-tracing/) | yes: it follows houses as they fall |
| Search for the cheapest way round the walls | [Rainbow Six Siege](https://www.gamedeveloper.com/design/game-design-deep-dive-dynamic-audio-in-destructible-levels-in-i-rainbow-six-siege-i-) | later, if at all: it is made for rooms |
| Simulate the waves beforehand, keep four numbers per spot | [Gears of War](https://learn.microsoft.com/es-mx/gaming/acoustics/what-is-acoustics) | no: baked for a world that stands still |

Proposal, all of it view only:

1. A few times a second, about 16 flat rays go out from the ear. What they hit (wall, trunk, nothing) and how far off gives three shares: open, wood, built-up. The three echoes are mixed by those shares.
2. The nearest three or four walls each send back an echo of their own, from their side, as late as their distance says. A house that falls stops answering, with no extra rule.
3. One ray from each loud sound to the ear. If a house or a hill is in the way, the sound is duller and quieter.
4. Distance makes a sound quieter, duller and later (340 m/s).

Cost: about 20 rays a few times a second and three fixed echoes, whatever the map holds. Not measured.

## Inside the turret: loading

The states are `src/tank/loading.rs`'s (`design/loading.md`): `ShellSupply::view` gives the progress, `ShellSupply::breech` which way a shell goes and whether the loader refills. The way sound follows them:

- **Sound hangs on progress, not on a clock.** A load is a share from 0 to 1 that can run backwards at twice the speed and turn round at any moment. *Marks* are short pieces at a given share (the nose on the ring, the rim, the breech), played when progress crosses them, with a second piece for the way back. *Movers* are scrapes and motors whose loudness follows how fast the progress moves, so they stop and turn with it.
- **Who does it picks the set.** A person: cloth, breath, hands on steel, never the same twice. A machine: a motor, a step, a lift, a rammer, the same every time. That difference alone should tell a player which kind of tank they are in.
- **Only your own crew.** Nobody outside hears a tank being loaded.
- **No time of its own is needed after a shot.** The gun running back, the breech opening and the empty case (0.4 to 1.0 s) play over the start of the load, while the loader reaches for the next shell. The one condition: the shell meets the breech after the gun is back, which every load time on the list allows (the shortest is 2.5 s).

| State | What you hear | Recorded today |
|---|---|---|
| Fetching from further back | boots on the steel floor, a lid or clip, the lift, brass knocking; lower and farther off | hands and brass; not boots or lids |
| Loading by hand | unclamp, nose on the ring, one or two shoves, rim, breech slam | yes: this is what the page plays |
| Loading by machine | motor, the drum or wheel stepping round, lift, rammer, breech | a motor, teeth and clunks from the turret; no drum, wheel or rammer |
| Undoing, taking a shell out | the breech opened by hand, the scrape back, the clip closing | in parts |
| Refilling the rack | the fetching, then a shell set into its clip: softer than a load, so the ear can tell them apart. One latch when the rack is full | in parts; no latch |
| Refilling a drum or wheel | two people; one heavy click as each shell goes in | no |
| Called back to the gun | the same work backwards, in a hurry | in parts |
| A machine gun's drum, bag or box | off, on, the belt laid in, the cover shut, the cocking handle | no |
| Nothing to do | nothing: the quiet is what makes the rest count | yes |

Next step for this part: the missing pieces go on the sound page first, for the owner's ear, once the list is agreed.

## How to build it

- **Use [bevy_seedling 0.9.0](https://docs.rs/bevy_seedling/0.9.0/bevy_seedling/) in place of Bevy's own audio.** It is made for [Bevy 0.20 on Firewheel 0.15](https://github.com/CorvusPrudens/bevy_seedling/releases/tag/v0.9.0). It has groups, sends, effects per sound, places in 3D and custom nodes, and Firewheel has an [echo node, filters and a sampler](https://docs.rs/firewheel-nodes/0.15.0/firewheel_nodes/). Firewheel is [planned to become Bevy's own default](https://github.com/BillyDM/Firewheel), so this goes the engine's way. Its device part is replaced by `src/sfx/output.rs`.
- **Two nodes of our own**, straight from the page: the engine and tracks (`dsp.js`: bangs, links, the hull's two notes) and the soft rounding of loud shots. The ear, the seats, the room's answer and the final limiter are the library's volumes, filters, echo and limiter.
- The rounding does not oversample. MEASURED on the shots' own clips: what it folds back lies 20 dB or more under the shot in every band, against one that runs 16 times as fine.
- The [echo node](https://docs.rs/firewheel-nodes/0.15.0/src/firewheel_nodes/convolution.rs.html) takes echoes up to 4 s by default (ours run 2.6 s), gives the echo alone, and fades out and in when the echo is swapped. Three places mixed by share therefore means three nodes with a level each. It works in blocks of 1,024 samples, 21 ms at 48 kHz (DERIVED).
- MEASURED in a throwaway hosted build on Windows, Linux and macOS: an echo is not late (0 samples), but a pool made by its own first sound loses that sound's send, so every pool stands before play; swapping an echo dips it 13 dB for 25 ms. Forty plain sounds cost 0.1 ms of a 10.7 ms block on macOS. Twenty-four placed by the shape of the head and three echoes besides cost 2.2 to 6.1 ms on average and up to 9.5 ms on Windows, 25 ms on a hosted Mac: so that placing is for the nearest few only.
- Rejected: one mixer of our own behind Bevy's `Decodable`. It would work, but we would write and keep the groups, sends, echo and resampling ourselves.
- Cost: the page's code runs one tank 35 to 67 times faster than real time on this Mac (MEASURED, in node). Far tanks use loops only, no single links.

Order of work, each ending in a build the owner can play:

1. **The new sound engine**, playing what the game played before (the click and the guns' reports), with a volume setting. Built.
2. **The gun and the ear:** shot layers, run-out, breech, case, the mute, and a setting for the ringing; other tanks' guns by the same law, late, duller and quieter by their distance; rounds passing you. Replaces the click and the five 88 mm shots, which had no known source. Built. (The far guns and the passing round stood in step 4 at first. One law for every gun is simpler than two, and without it others' guns would have kept the old shots.)
3. **Engine and tracks**, with one public byte for how hard the engine pulls (a change on the wire).
4. **The turret.**
5. **The place:** rays and echoes.
6. **Loading and turret life**, after #492.

New data still to come: per gun, gas or spring, what it leaves behind, a plain muzzle; per tank, drive kind of the turret, hull notes, cylinders and link pitch where missing.

## Clips and licences

- Public domain (CC0) clips may go in the public repository.
- Most engine, track, turret and shot layers come from the Sonniss GDC bundles: free to use in the game, not to be passed on as sounds. They must stay out of the public repository, edited or not.
- **They live in the private art repository.** This repository holds their register (`assets/sfx/clips.ron`): what each was made from, the art repository's commit and one `sha256` for all of them. `scripts/sound-pack` fetches them into `assets/sound.pack`, which git ignores: 0.77 MB, 12 s (MEASURED). Whatever packs a client for a player runs it (`.github/actions/sound-pack`). Compiling, linting and testing need no clip, and neither does a run nobody sits at, which is silent. A person's run without the pack, or with another version's, stops while loading and names the script. The check of the `sha256` costs 0.4 ms at each start (MEASURED, a hosted Linux machine). For a person at a checkout: run it once, and again when it is asked for.
- **Neither a cache nor an artifact of this public repository may hold a clip on its own:** anyone can open a pull request that reads the cache.
- Offered, not bought: Panther pack, 299 USD.

## Later, not in this pass

Crew voices and radio, machine guns, boots in mud, impacts by material, bursts far away, the howl of a round that glances off, building and tree breaks, garage ambience.
