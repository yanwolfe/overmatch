# What makes a tank and a scene look good (2026-12-26)

The question: is there a secret ingredient beside meshes and textures, and is it camera effects, or lighting?
The page that shows it: `tmp/art/light/index.html` (local, not tracked). One T-34-85, one field, eight stops.

**Answer.** There are seven ingredients, and which one leads depends on the day. With a low sun or a lamp, light leads.
On a grey day it does not: relief in the ground, wet mirrors and dark gaps add up to more than sun, haze and film
(DERIVED from the table: 10.7 against 7.5 from the photograph camera, 11.5 against 9.9 from the game's).
Camera effects proper (glow, lens, blur) are the smallest part. Exposure and the tone curve matter; the rest is seasoning.

## What was measured

Method (MEASURED on the page, six views: three lights, two cameras): take the finished picture, leave one ingredient out, and
average the colour change over all picture points (Lab distance; 0 none, 100 black to white). It is crude: it counts area, so it
undersells Contact, which is small and sits exactly where the eye looks. It also depends on how strongly I set each ingredient.

| Left out | Grey noon (photo / game camera) | Low sun | Dusk, lamp | Mean |
|---|---|---|---|---|
| Sun (or lamp) | 1.3 / 3.4 | 13.3 / 13.9 | 8.9 / 8.5 | 8.2 |
| Sky | 5.6 / 4.3 | 6.0 / 8.2 | 8.9 / 7.7 | 6.8 |
| Ground (ruts, clods, straw, water) | 4.4 / **5.3** | 5.6 / 9.3 | 3.3 / 3.7 | 5.3 |
| Film (exposure, curve, grade, glow) | 3.8 / 3.9 | 3.5 / 4.6 | 5.4 / 6.3 | 4.6 |
| Air (haze) | 2.4 / 2.6 | 3.4 / 4.4 | 6.9 / 6.9 | 4.4 |
| Shine (wet, mirror) | 3.8 / 3.3 | 4.0 / 5.4 | 2.5 / 2.8 | 3.6 |
| Contact | 2.5 / 2.9 | 1.6 / 1.8 | 0.9 / 0.8 | 1.8 |

The rough Blender frame and the same frame painted by an image model (same camera, same daylight; MEASURED, linear brightness):
darkest 2 % .038 against .011; brightest 2 % .63 against .79; share darker than 5 %: .04 against .19; fine detail twice as strong.
So the painted one wins by range and by small disorder, not by a different light. Our real game frames sit in the middle too:
the darkest 2 % is .023 to .057 in tonight's four captures, against .001 to .005 in the four garage pictures.

## Ranked by change against cost in our engine (Bevy 0.20.1). No cost below was measured: all are guesses

1. **Film, with a brighter sky.** Cheap: the tone pass already runs. `ColorGrading` (exposure, temperature, saturation, and lift,
   gamma, gain, contrast for darks, middles and lights), `Tonemapping` (default TonyMcMapface; AgX needs `tonemapping_luts`), `Exposure`,
   `Bloom`. HAVE: `Bloom::NATURAL`, the default curve, a sky no brighter than the ground. MISSING: any chosen value.
2. **Ground.** Medium, mostly making it. HAVE: relief in the textures, belt prints with real dents. MISSING: deep ruts, clods,
   straw, standing water. Bevy has nothing for wetness; it would go into our terrain shader. Smooth water there mirrors
   the sky through the environment light we already have, so the first half of Shine comes with it.
3. **Air.** Cheap, one short sum per point. DESIGNED, not built (`.agents/docs/design/map-surroundings.md` §3.2): `DistanceFog`, `FogFalloff`.
   `VolumetricFog` with `FogVolume` gives beams round a lamp: dear, for the garage only.
4. **Contact.** Cheap if worked out once and kept with the model (hull, wheels, a soft dark patch on the ground under it). HAVE: only
   the grain of paint and ground. `ScreenSpaceAmbientOcclusion` needs a depth and a normal prepass and `Msaa::Off`, and we
   use 4x MSAA; `ContactShadows` needs a depth prepass, which we dropped. Neither is a switch to flip.
5. **Shine.** Darker, smoother mud: nearly free. Mirror images of the tank: dear. `ScreenSpaceReflections` needs deferred rendering; ours is forward.
6. **Sky.** HAVE: an analytic sky that lights the shadows. DESIGNED: clouds and a sun disk. Cheap, baked once.
7. **Sun.** HAVE: one shadowed sun. No more work; choosing its height and side per map is free and changes the most of all.

Leave alone: `Vignette`, `ChromaticAberration`, `LensDistortion`, `DepthOfField`, `MotionBlur`. They exist, cost little to try, and the
page needed none except a faint vignette. Blur and lens faults also hide what a player must see.

## Order to build

1. Exposure, curve, grade and sky brightness, set together on one real battlefield frame. A few numbers, judged by eye.
2. Wet ground in the terrain shader: puddles where the ground is low, darker and smoother mud around them. Then ruts, clods, straw.
   Our world is a muddy spring under cloud, the day on which the ground does twice what haze does.
3. Haze as designed. It must share one colour with the sky, so look at step 1's numbers again.
4. Stored darkness for tanks and buildings, and a soft dark patch under each tank. 5. Clouds. 6. Mirror images, only if still missed.

## Sources

- READ (through a summarising fetch): worldoftanks.eu, "New Graphics Engine and Technologies": lighting models, global illumination, screen
  space reflections, bloom, tanks that get wet, photographic skies for every map; three years for the engine, one more for maps.
- READ (same way): worldoftanks.com, "Remastered Graphics, Part 1": "Lighting is one of the most important components of graphics."
- READ (same way): War Thunder news on Dagor 5.0: contact shadows "give depth to maps", global illumination.
- EXCERPTS only: the World of Tanks graphics settings guide; GDC "6 Years of Optimizing World of Tanks"; Frostbite "HDR Color Grading and Display".
- Bevy: docs.rs pages for the pbr and post_process indexes, `ScreenSpaceAmbientOcclusion`, `ScreenSpaceReflections`, `DistanceFog`,
  `ContactShadows`; the other names from the 0.20.1 source. Ours: `src/sky.rs`, `src/camera.rs`, `src/scene_depth.rs`, `src/track_prints.rs`.
