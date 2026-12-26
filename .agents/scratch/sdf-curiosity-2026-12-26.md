# Shapes made of distance: a curiosity talk

*A talk, not a project. It concerns pictures and game state only.*

**What it is.** A signed distance field (SDF) stores a shape as one answer at every point: how far is the surface, and am I inside? Joining, cutting, hollowing and melting shapes become small sums.

**We already use the idea.** Shoot through a house wall and look at the hole. The wall's mesh never changes: each pixel asks how far it is from the shell's path, then shows what lies behind or the hole's inner wall. Sunlight passes through too (READ, `assets/shaders/construction_holes.wesl:3`).

**Play:** `tmp/art/sdf/index.html`

- Fire a hole from where the sun stands, then walk behind: sunlight lands in the plate's shadow.
- From the side, press F: the raised lips fall flat. Our real marks fake depth better than this flat version.
- Press B to melt lumps into a hollow casting.

## For our models

- **Good for cast steel.** Metaballs flow together and stay movable (READ, [Blender manual](https://docs.blender.org/manual/en/5.1/modeling/metas/introduction.html)).
- **Heavy.** About 300,000 triangles for one turret's walls before simplifying (DERIVED); the Tiger's whole hit model has 39,451 (MEASURED).
- **Poor for rolled plate.** Sharp edges soften (DERIVED).

## In the game

**Where distances add something**

1. **Real holes in thin tank parts.** War Thunder's makers publish [a shader that does this](https://github.com/GaijinEntertainment/DagorEngine/blob/main/prog/gameLibs/render/shaders/decals/dynamic_decals_inc.dshl) (READ). Thick armour would show little behind the hole.
2. **Better gouges.** Ours already have raised lips and fake depth (READ, `src/vfx/hull_marks.rs:195`). Distances would add a true outline and clean overlaps.

My guess for either: 0.1–0.5 ms on a GTX 1650.

**Good ideas that need no SDF**

- **Craters that stay.** Today's flat scar fades in 6 s (READ, `assets/vfx/presentation.ron:66`). This is a close-range effect: at 100 m a 2 m crater is 26 pixels wide but about one tall (DERIVED).
- **Rims that glow, then cool** (DERIVED).
- **Smoke sliding round a hull** (FROM MEMORY).

## Where it is the wrong tool (DERIVED)

- **What a shell passes through.** A stored field rounds corners and loses thin plates; triangles give exact thickness.
- **Rubble.** Pieces are already simple convex blocks.
- **Blast round corners.** That needs the path through open air.

It would pay if players could dig freely, as in [Claybook](https://media.gdcvault.com/gdc2018/presentations/Aaltonen_Sebastian_GPU_Based_Clay.pdf) (READ).

## Two small trials

1. **Daylight through the T-34-85's fender**, borrowing the house-wall method. Each mark already records place, direction and calibre (READ, `src/hull_marks.rs:205`). Shows whether real holes are worth having on tanks.
2. **One turret cheek, shaped twice in Blender:** melted lumps, and an ordinary coarse cage that Blender smooths and thickens. You drag both. Shows which you enjoy, and which stays light with the right thickness.

## Not known

- Cost on a player's PC. On this Mac the page draws 11 marks in 6–7 ms, and 24 heaped together turn blocky (MEASURED). Our game keeps up to 50 per vehicle.
- Whether either cheek can taper from 90 to 52 mm accurately.
