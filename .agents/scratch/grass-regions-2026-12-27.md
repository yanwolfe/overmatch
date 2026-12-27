# Grass design: the paragraphs that change

Replaces the paragraphs of the same name in `.agents/scratch/grass-design-2026-12-27.md`. What is not named here stays. The page shows it under key 5, "Where it grows". Counts are for LOW, 1920×1080, 18 places round the page's lap, "typical" being the middle one.

**Decision.** Straw stands only where it outlives the winter: the road's verge, the strip the plough leaves, old borders between plots, banks too steep to plough, round poles and trees, tall and close round wet ground, and in a few old patches set by hand. Everywhere else the grass lies flat and the ground shader draws it, with short tufts in loose clusters round the eye, gone by 42 m. On the page 16 % of the land (20 % of its grass) carries tall straw (MEASURED). So tall straw stands out to 200 m instead of 40, for the price asked in a typical view, 0.10 to 0.15 ms, but not in the worst, 0.21 to 0.32 (DERIVED). Past 200 m, and in the gun sight, the ground paints it. No setting touches grass.

## The picture

| View | What you see |
|---|---|
| To 40 m | Tall straw in its regions, all of it to 20 m; between them flat grass with loose clusters of short tufts |
| 40 to 140 m | Lines and islands: verges, borders, rims, the bank. Fewer tufts, three wider strips each, on a darker mat; open ground flat |
| 140 to 200 m | Tufts end at scattered distances while painted straw takes over |
| Gun sight | Nothing stands; the same regions, painted |

It does not copy the whole field: the open ground is calmer beyond 40 m, and a bare crest is a clean line except where a region crosses it.

## How it is drawn

- **Ground.** The closing term takes its density and height from the straw picture instead of one number for the whole field: 0.07 for flat grass, plus the tufts of that place which do not stand. Under a region the mat is a third darker, under a short cluster about a fifth.
- **Painted straw.** In the same shader, only past 140 m or in the sight. From a point of ground it walks back towards the eye through 2 m squares, at most eight and 10 m, and draws the straws whose height would cover the point. All of it hangs on the world, so nothing slides. One read first asks whether anything grows within 8 m, and where nothing does it stops there.
- **An edge of bare earth is never a row.** One rule for road, plough, old border and wet hollow: the strip is 1 to 4 m wide, its width wandering every few metres; whole stretches are missing; it is thickest a little way in and thins out into the flat grass, height falling with density.
- **Tufts.** Strewn by lot, not evenly spaced, and gathered in clumps a metre or two wide with the tallest in the middle. Each leans its own way as a whole, so they overlap.
- **Thinning, one form, two sets of numbers.** Tall: share = min(1, 20/distance), ramped to zero from 140 to 200 m. Short: min(1, 20/distance), ramped to zero from 28 to 42 m. Same ranks, same shrinking, so neither ends in a ring.
- **Strips.** Tall: six bent strips to 16 m (not eight), six straight to 24 m, falling to three by 36 m, a fifth wider. Short: four bent to 16 m, then three straight.
- **Tiles.** 105 to 185 tiles of 8 m with tall straw in view and 21 to 32 with short (MEASURED), each with up to 250 tufts. One shared mesh a tile would push mostly empty corners, so a shared mesh holds 32 tufts and a tile draws as many as it needs (not tried). Four strip counts, so four batches.
- **View.** The kill camera and the outside camera draw tufts; the optic never does.

## The data

| What | When |
|---|---|
| Regions in `ground_types.ron`: for each kind its width, density, height, tone (`Taste`) | Authored |
| Old patches and old borders: drawn on the map by hand | Authored |
| Where: a few plain rules over the map's roads, ploughed fields, slopes, water, poles and trees | Map build step |
| Straw picture: tall tufts, their tone and height, short tufts, plus a half-size one holding the most and the tallest within 8 m; about 5 MB at the mask's 1.46 m (DERIVED; the page uses 1 m) | Map build step |
| Tuft table: about 1.5 M tufts, 24 MB, no longer smaller than the design's 1.7 M and 25 MiB (DERIVED from the page's 0.7 tall and 1.1 short a square metre of grass) | Map build step |

Most a square metre on the page: 4 on the bank, 4.5 to 5.5 along edges, 6 round poles, 3.5 short tufts. Heights: 0.31 to 0.50 m in the middle of a region, short tufts 0.13 to 0.22.

## Settings and fairness

"None stands round an enemy over 40 m away" no longer holds: straw of 30 to 50 cm stands round a tank up to 200 m off, in the outside view, for everyone alike. In the sight nothing stands, so aiming is untouched.

## Cost on LOW

Counted on the page (`#count=1`; `work/grass-count.sh`, `work/grass-cost.py`). A point of straw costs its whole 2×2 square; ground points are those still seen. Prices are the design's: 0.5 to 0.8 ms per million points (DERIVED), 1.1 ms per million triangles (MEASURED on our trees).

| Typical / worst view | Triangles (MEASURED) | Straw points shaded (MEASURED) | ms, M4 (DERIVED) | If hidden ground is free (ASSUMED) |
|---|---|---|---|---|
| Two tufts to 40 m, patches | 28,000 / 39,000 | 0.10 / 0.22 M | 0.08–0.11 / 0.15–0.22 | 0.07–0.10 / 0.12–0.17 |
| Whole field, patches | 222,000 / 272,000 | 0.60 / 0.91 M | 0.55–0.73 / 0.71–0.98 | 0.48–0.61 / 0.59–0.79 |
| Where it grows, to 200 m | 24,000 / 39,000 | 0.15 / 0.34 M | **0.10–0.15** / 0.21–0.32 | 0.08–0.12 / 0.17–0.24 |

- **What the short tufts and the ragged edges were paid with.** Tall straw thins from 20 m instead of 36, drops to three strips by 36 m instead of 44, stands thinner on the bank (4 a square metre instead of 5), and the lone tufts far out in the open are gone. The worst view got dearer: 0.21–0.32 against 0.18–0.27.
- **Extra texture reads.** The first two ways: none. Where it grows: 1.0 a point of ground outside; in the sight 5.4 on average, 18 at most, 7 M in a full frame (MEASURED). The first read goes away if the mask carries the density. The sight's 7 M cost 0.1 to 0.3 ms (GUESS), but no tuft is drawn there.
- **The clock, on the page, M4, whole picture against bare ground, three places, ways drawn in turn:** two tufts 0.02 to 0.15 ms, whole field 0.22 to 0.75, where it grows 0.13 to 0.30, of which about 0.07 is the page's own arithmetic (MEASURED in two runs, other work running, before the short tufts and the ragged edges). A third run on a busier machine read about twice to four times that. It is WebGL with the page's light, so it supports the order, not the game's number.
- **Flicker.** Between two moments 0.1 s apart the picture changed a little less than with the whole field (mean 4.1 against 4.4), clearly less far out, slightly more in a band close to the tank (MEASURED at one place, noon).

## First trial

Step 3 is timed in a typical view and at the foot of the steep bank, with tall straw close to the eye: that was the page's worst view, and it is over 0.15.

**Kill number: 0.15 ms on LOW in the typical view.** One retry: thin tall straw from 14 m instead of 20 (0.08 to 0.12 typical, 0.19 to 0.28 worst, DERIVED from counts on the page). The worst view is dear because of tall straw close to the eye, so what helps there is fewer tufts along edges and on banks, not earlier thinning.

## Rejected, added

- **Straw all over, painted beyond 40 m:** up to six reads a point over most of the screen, and it could not break a crest's line.
- **Paint between the real tufts from 16 m on:** near by the painted rows look combed.
- **Two wide strips a tuft far off:** they read as teeth.
- **Evenly spaced tufts in a strip of one width along bare earth:** a picket fence.
