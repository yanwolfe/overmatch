# Haze: how far a map lets the land be seen

**Status:** open · settles by eye on the map's own hills, then in play

**The question.** How thick is the air? Haze is what tells a hill at 1000 m from one at 600 m, and
the same haze takes contrast from a tank that stands between them.

**Default: 8 km** (`visibility_m`). The approved preview of the low sun had 7.8 km (DERIVED: its haze
leaves a third of the contrast at 2.6 km), and in clearer air the far hills are too orange under that sun.
Haze has the sky's brightness, so in thick air even the ground near the eye glows: at 4 km, 10 m of it add
35 cd/m² to soaked black earth, which has 45 in the shade, and at 8 km 17 (DERIVED, under a clear sky with
the sun 14° high). Land keeps e^(−2.996·d/V) of its contrast (DERIVED, Bevy's exponential fog at a contrast
threshold of 0.05):

| V | at 600 m | at 1000 m | across the map, 2.1 km |
|---|---|---|---|
| 3.5 km | 60 % | 42 % | 16 % |
| 5 km | 70 % | 55 % | 28 % |
| **8 km** | **80 %** | **69 %** | **45 %** |
| 12 km | 86 % | 78 % | 59 % |
| 15 km | 89 % | 82 % | 66 % |

**Alternatives kept.**
- **3.5 km**: a wet, grey day. The study of a field at grey noon whose depth was liked lies between
  3 and 4.5 km along the ground (DERIVED from its own haze, which thins with height; this one does
  not).
- **5 km**: a tank at 1000 m keeps little more than half its contrast.
- **12 km**: crisp, for a dry, clear light.
- **15 km**: the clear air after rain. A tank at 1000 m keeps what 8 km leaves it at 600 m.

**Why it's a playtest call.** Watch whether the hills 600 to 1000 m off step back clearly from what
stands before them, and whether a tank at 600 m still stands out, in third person and in the optic.
At 1.5 to 2 km: does distance read as depth or as murk?

**Not a setting.** Every player in a match gets the same haze, on every preset: a clearer view is not
for sale.

**Revert cost.** Low: one row, no sim, wire or record change. Smoke, dust and tracer trails are drawn
without haze, so the thicker it is, the more they stand out far off.

**Lives in.** Design doc §3.2 (`.agents/docs/design/map-surroundings.md`), the files in the map's `view/sky/`,
`src/sky.rs`.
