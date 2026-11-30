# Belt law per tick at 32 Hz: measurement (2026-12-01)

Measurement lane `lane/belt-32hz-measure`, based on the 32 Hz experiment commit `18418c15`.
Observation only: nothing tuned, damped, thresholded or fixed. The subject is the tank driving
physics (belt support and grip, suspension); game state only.

The question: does evaluating the belt force law once per tick block a move from 64 Hz x 6
substeps to 32 Hz, through (1) a period-two roll or pitch alternation of the hull, or (2)
instability over a light dynamic body (`belt-law-per-substep-design-2026-12-01.md` section 2
items 4-6; `belt-law-review/verdict.md` item 4).

## Verdicts

**Risk 1, period-two hull alternation: absent** at 64x6, 32x6 and 32x8, in every case measured:
at rest on all six shipped ground types, after a brake stop, parked across a side slope, after
a 0.2 rad/s roll or pitch kick, and in steady driving on open ground. The largest sustained
period-two pose amplitude in any of them is 0.017 mrad (MEASURED; pitch, the 5 s after a brake
stop on concrete at 32 Hz, where it is the reducer's floor under the pitch rebound, not an
alternation), 0.04 pixel in the gunner's sight;
at rest it is under 1e-6 mrad. The July roll cycle (ADR-0026 appendix, +-187 mrad/s) does not
exist under the current law: a 200 mrad/s roll kick decays to a roll rate under 2e-4 mrad/s peak
to peak within 5 s at every step.

**Risk 2, a light dynamic body under the track: two different things were found.**

- *Growth (the derived mass bound).* Present only at 0.5 t, and only at 32 Hz: the box is thrown
  out from under the track at tens of metres a second, at rest and when driven over, at 32x6
  and 32x8. At 64x6 the 0.5 t box stays bounded. From 1 t up nothing grows at any step. The
  smallest box mass that stayed bounded: **64x6: 0.5 t** (the lightest tried); **32x6: 1 t**
  (bounded, but rough when driven over; clean from 2 t); **32x8: 1 t**. The 8 t turret mass has
  a factor 8 of mass in hand at 32 Hz in this fixture, against the derived bounds of 2.5 t
  (64 Hz) and 5.5 to 6 t (32 Hz): those bounds are several times too pessimistic for a box
  that lies on firm ground.
- *A bounded tick-rate alternation that the mass bound does not describe.* **Present, and
  below one pixel except on single ticks at 32 Hz.** While the track is mounting or leaving a
  free slab (part of the ground run on it, part off), the hull's roll alternates every tick and
  the slab rocks about 0.5 mm off the ground every other tick. It is absent when the track is
  fully on the slab, absent at rest on it, and absent over the same slab fixed to the world.
  For the 8 t slab the roll pose amplitude over the worst half second is 0.045 mrad at 64x6,
  0.28 mrad at 32x6 and 0.34 mrad at 32x8 (MEASURED): 0.11, 0.7 and 0.8 pixel in the gunner's
  sight with the turret across the hull. At 32 Hz it holds above 0.1 mrad for 1.9 to 2.6 s of a
  17 s crossing, with single ticks up to 0.35 mrad (32x6) and 0.62 mrad (32x8, 1.5 pixels); at
  64 Hz it never holds 0.1 mrad. It does not shrink with the slab's mass (16 t reads the
  same as 8 t; 2 t reads less), so a heavier recipient is not the cure, and eight substeps
  read no better than six.

Whether the second item blocks the switch is the owner's call: it is a sub-pixel to
1.5 pixel shimmer for about two seconds while one track crosses the edge of a loose turret-mass
body, with the hull already rolling 0.12 rad over it.

## What ran

- Tank and ground: the shipped tank (`assets/tiger_1/tiger_1.tank.ron`) and each row of the
  shipped `assets/terrain/ground_types.ron`, on the track scorecard's flat or tilted height
  grid (`headless_test::track_scorecard::Bed`), headless, no window, no timing.
- Test: `src/headless_test/track_scorecard/belt_step_measure.rs` writes one per-tick CSV per run
  (hull pose, body-frame rates and speeds, the free body's pose and velocity, belt contacts on
  it). Reducer: `scripts/perf/belt_step_measure.py <trace root>`.
- Step: this lane added `OVERMATCH_STEP=<hz>x<substeps>` to the step owner (`sim_tick::step`),
  read once per process, so one binary runs all three steps; `net::physics::extensions` reads it.
  This replaces editing the constants between builds; the constants are untouched and remain the
  default. Each run's startup log confirmed its step (MEASURED: 15.625 ms x 6, 31.250 ms x 6,
  31.250 ms x 8) and the grip law's step shear floor (MEASURED: 6.88 mm per unit grip at 64 Hz,
  27.54 mm at 32 Hz).
- Kept from the experiment commit, at all three steps: the torque slope gate certifying one
  solver substep and the crank stepped once per substep; the cosmetic and harness tick counts;
  debris freeze switches per tick 16; `PROTOCOL_REV` 109. One exception: the grip element
  loss dwell, which the commit halved to 4 ticks so its 125 ms would hold at 32 Hz, is 8 ticks
  in the 64x6 arm here (`forces::grip_element_loss_dwell_ticks`), so that arm is the shipped
  64 Hz law.
- Every case ran at two spawn positions 3 mm (x) and 5 mm (z) apart. A table value is the
  larger of the two runs; `spread` is the ratio between the runs' roll `alt`.
- Sleep: a shipped tank with no command goes to rest (Avian `Sleeping`) and its law is no longer
  evaluated. Cases A, B, C therefore ran twice with the hull's island kept awake
  (`SleepingDisabled`, as `park_on_pieces` does), which is what the table rows are, and once as
  shipped, reported in the last column as the time into the window at which the hull was asleep.

### Reading the columns

All values are MEASURED from the traces unless the column says DERIVED.

- `p2p`, `rms`: of the end-of-tick rate over the window.
- `alt`: mean |x[n] - x[n-1]| / 2, the brief's statistic. It also counts smooth motion.
- `rate angle` (DERIVED): `alt * dt / 2`, the angle amplitude if all of `alt` were a per-tick
  sign alternation of the rate and the pose integrated that rate. The July figure converts the
  same way: 187 mrad/s x 15.625 ms / 2 = 1.46 mrad.
- `pose`: the sustained period-two amplitude of the pose itself, which is what a sight shows:
  with d2[n] = q[n+1] - 2 q[n] + q[n-1], the largest |mean((-1)^n d2)| / 4 over consecutive
  0.5 s windows. A pose `trend + A (-1)^n` reads A.
- `held`: how many 0.5 s windows hold a pose amplitude above 0.1 mrad.

The pose columns exist because the end-of-tick velocity is not the velocity the tick's pose
moved by (see Surprises 1): in the one case with a real alternation the rate conversion
overstates the pose amplitude 3.6 times.

## E. One pixel in the most magnified sight (DERIVED)

The only magnified view the shipped tank authors is the gunner's (`tiger_1.tank.ron` `views`,
`Optics::Magnified(magnification: 2.5, field_deg: 25.0)`; `spec::Optics::vertical_fov` makes
`field_deg` the camera's vertical field). At 1080 vertical pixels:

| quantity | value |
|---|---|
| vertical field | 25 deg = 436.3 mrad (authored; the data comment calls it MEASURED off the instrument sheet) |
| one pixel at the centre | 2 tan(12.5 deg) / 1080 = **0.41 mrad** (DERIVED) |
| one pixel, mean over the field | 436.3 / 1080 = 0.40 mrad (DERIVED) |
| hull pitch, or hull roll with the turret across the hull | moves the picture 1 pixel per 0.41 mrad (DERIVED) |
| hull roll with the gun forward | rotates the picture about its centre: 1 pixel at the edge of a 1920-wide frame per 1 / 960 = 1.04 mrad (DERIVED, 16:9 assumed) |
| the July cycle, for scale | 1.46 mrad = 3.6 pixels (DERIVED) |

## Tables

### A. At rest on flat ground: 10 s, after 8 s of settling

| case | step | roll rate p2p / rms (mrad/s) | pitch rate p2p / rms (mrad/s) | vertical speed p2p / rms (mm/s) | alt: roll / pitch (mrad/s) / vertical (mm/s) | rate angle: roll / pitch (mrad) | pose: roll / pitch (mrad) / height (mm) | held: roll / pitch | spread | shipped run: asleep from (s) |
|---|---|---|---|---|---|---|---|---|---|---|
| A_concrete | 64x6 | 0.00021 / 3.1e-05 | 0.017 / 0.0024 | 0.00086 / 0.0001 | 3.3e-06 / 3e-05 / 5.1e-06 | 2.6e-08 / 2.4e-07 | 3.9e-09 / 6.9e-08 / 1e-07 | 0 / 0 | 1.09 | 0.00 |
| A_concrete | 32x6 | 0.0003 / 3.8e-05 | 0.03 / 0.0041 | 0.001 / 0.00013 | 8e-06 / 0.00011 / 1.2e-05 | 1.3e-07 / 1.7e-06 | 3.3e-08 / 7.4e-07 / 1.9e-06 | 0 / 0 | 1.01 | 0.00 |
| A_concrete | 32x8 | 0.00029 / 4.6e-05 | 0.032 / 0.0043 | 0.0013 / 0.00016 | 9.2e-06 / 0.00011 / 1.4e-05 | 1.4e-07 / 1.8e-06 | 2.6e-08 / 7.7e-07 / 2e-06 | 0 / 0 | 1.01 | 0.00 |
| A_dirt | 64x6 | 0.00024 / 3.3e-05 | 0.018 / 0.0025 | 0.00087 / 0.00011 | 3.4e-06 / 3.3e-05 / 5.2e-06 | 2.7e-08 / 2.6e-07 | 2.5e-09 / 7e-08 / 1.3e-07 | 0 / 0 | 1.02 | 0.00 |
| A_dirt | 32x6 | 0.00029 / 4.1e-05 | 0.03 / 0.0041 | 0.001 / 0.00012 | 8.7e-06 / 0.00011 / 1.1e-05 | 1.4e-07 / 1.7e-06 | 3e-08 / 7.4e-07 / 1.9e-06 | 0 / 0 | 1.03 | 0.00 |
| A_dirt | 32x8 | 0.00027 / 4.4e-05 | 0.032 / 0.0043 | 0.0014 / 0.00016 | 9.2e-06 / 0.00011 / 1.5e-05 | 1.4e-07 / 1.8e-06 | 1.7e-08 / 7.9e-07 / 1.9e-06 | 0 / 0 | 1.03 | 0.00 |
| A_gravel | 64x6 | 0.0002 / 3.1e-05 | 0.017 / 0.0024 | 0.00094 / 0.00011 | 3.4e-06 / 3.1e-05 / 5.5e-06 | 2.7e-08 / 2.4e-07 | 2.7e-09 / 8.6e-08 / 7.8e-08 | 0 / 0 | 1.07 | 0.00 |
| A_gravel | 32x6 | 0.00031 / 4.2e-05 | 0.03 / 0.0041 | 0.0011 / 0.00013 | 9e-06 / 0.00011 / 1.2e-05 | 1.4e-07 / 1.7e-06 | 2.8e-08 / 7.8e-07 / 2e-06 | 0 / 0 | 1.06 | 0.00 |
| A_gravel | 32x8 | 0.00029 / 4.5e-05 | 0.032 / 0.0043 | 0.0014 / 0.00016 | 9.1e-06 / 0.00011 / 1.5e-05 | 1.4e-07 / 1.8e-06 | 2.1e-08 / 8.1e-07 / 1.9e-06 | 0 / 0 | 1.09 | 0.00 |
| A_mud | 64x6 | 0.00023 / 3.1e-05 | 0.015 / 0.0022 | 0.00074 / 0.0001 | 3.3e-06 / 3.1e-05 / 4.8e-06 | 2.6e-08 / 2.5e-07 | 2.7e-09 / 9.1e-08 / 6.2e-08 | 0 / 0 | 1.03 | 0.00 |
| A_mud | 32x6 | 0.00033 / 3.8e-05 | 0.025 / 0.0036 | 0.00087 / 0.00011 | 8.2e-06 / 9.6e-05 / 1.2e-05 | 1.3e-07 / 1.5e-06 | 3.1e-08 / 9.1e-07 / 2.9e-06 | 0 / 0 | 1.05 | 0.00 |
| A_mud | 32x8 | 0.00034 / 4.1e-05 | 0.027 / 0.0038 | 0.00094 / 0.00012 | 9.1e-06 / 0.0001 / 1.2e-05 | 1.4e-07 / 1.6e-06 | 3.6e-08 / 9.7e-07 / 2e-06 | 0 / 0 | 1.02 | 0.00 |
| A_sand | 64x6 | 0.00023 / 3.2e-05 | 0.018 / 0.0025 | 0.00085 / 0.00011 | 3.4e-06 / 3.3e-05 / 5.1e-06 | 2.6e-08 / 2.6e-07 | 2.7e-09 / 6.9e-08 / 9.8e-08 | 0 / 0 | 1.06 | 0.00 |
| A_sand | 32x6 | 0.00027 / 4.3e-05 | 0.03 / 0.0041 | 0.00097 / 0.00012 | 8.7e-06 / 0.00011 / 1.2e-05 | 1.4e-07 / 1.7e-06 | 3.4e-08 / 8.7e-07 / 2e-06 | 0 / 0 | 1.02 | 0.00 |
| A_sand | 32x8 | 0.0003 / 4.1e-05 | 0.031 / 0.0043 | 0.0011 / 0.00013 | 9.2e-06 / 0.00011 / 1.2e-05 | 1.4e-07 / 1.8e-06 | 2.3e-08 / 8.8e-07 / 1.9e-06 | 0 / 0 | 1.05 | 0.00 |
| A_sandy_loam | 64x6 | 0.00023 / 3.2e-05 | 0.018 / 0.0025 | 0.0009 / 0.00011 | 3.3e-06 / 3.2e-05 / 5.2e-06 | 2.5e-08 / 2.5e-07 | 3.4e-09 / 7.9e-08 / 8.6e-08 | 0 / 0 | 1.00 | 0.00 |
| A_sandy_loam | 32x6 | 0.00029 / 4.1e-05 | 0.03 / 0.0041 | 0.001 / 0.00013 | 7.4e-06 / 0.00011 / 1.1e-05 | 1.2e-07 / 1.7e-06 | 2.1e-08 / 7.4e-07 / 2e-06 | 0 / 0 | 1.00 | 0.00 |
| A_sandy_loam | 32x8 | 0.00025 / 4e-05 | 0.032 / 0.0043 | 0.0014 / 0.00017 | 8.4e-06 / 0.00011 / 1.5e-05 | 1.3e-07 / 1.8e-06 | 2.7e-08 / 7.6e-07 / 1.9e-06 | 0 / 0 | 1.02 | 0.00 |

### B. After a brake stop from 5 m/s: the 5 s after the hull stops

| case | step | roll rate p2p / rms (mrad/s) | pitch rate p2p / rms (mrad/s) | vertical speed p2p / rms (mm/s) | alt: roll / pitch (mrad/s) / vertical (mm/s) | rate angle: roll / pitch (mrad) | pose: roll / pitch (mrad) / height (mm) | held: roll / pitch | spread | shipped run: asleep from (s) |
|---|---|---|---|---|---|---|---|---|---|---|
| B_concrete | 64x6 | 0.00019 / 3.1e-05 | 4e+02 / 80 | 1e+02 / 17 | 1.2e-05 / 1.6 / 0.39 | 9.7e-08 / 0.012 | 1.3e-08 / 0.0019 / 0.00044 | 0 / 0 | 1.02 | 0.97 |
| B_concrete | 32x6 | 0.00031 / 5.8e-05 | 4.2e+02 / 84 | 1.1e+02 / 18 | 3.1e-05 / 3.4 / 0.87 | 4.9e-07 / 0.053 | 1e-07 / 0.017 / 0.0027 | 0 / 0 | 1.03 | 0.94 |
| B_concrete | 32x8 | 0.00028 / 5.2e-05 | 4.3e+02 / 85 | 1.1e+02 / 19 | 2.5e-05 / 3.4 / 0.9 | 3.9e-07 / 0.054 | 7.6e-08 / 0.017 / 0.0027 | 0 / 0 | 1.05 | 1.44 |
| B_dirt | 64x6 | 0.0002 / 3.1e-05 | 2.6e+02 / 52 | 50 / 6.7 | 1.1e-05 / 0.98 / 0.16 | 8.4e-08 / 0.0077 | 7.8e-09 / 0.0008 / 0.0001 | 0 / 0 | 1.00 | 0.83 |
| B_dirt | 32x6 | 0.00038 / 6.3e-05 | 2.7e+02 / 52 | 49 / 5.9 | 3e-05 / 2 / 0.34 | 4.7e-07 / 0.032 | 9.5e-08 / 0.011 / 0.0015 | 0 / 0 | 1.10 | 0.78 |
| B_dirt | 32x8 | 0.00035 / 5.6e-05 | 2.7e+02 / 52 | 51 / 6.1 | 2.7e-05 / 2.1 / 0.35 | 4.2e-07 / 0.032 | 9e-08 / 0.011 / 0.0015 | 0 / 0 | 1.04 | 0.78 |

### B (late). Seconds 5 to 10 after the stop

| case | step | roll rate p2p / rms (mrad/s) | pitch rate p2p / rms (mrad/s) | vertical speed p2p / rms (mm/s) | alt: roll / pitch (mrad/s) / vertical (mm/s) | rate angle: roll / pitch (mrad) | pose: roll / pitch (mrad) / height (mm) | held: roll / pitch | spread | shipped run: asleep from (s) |
|---|---|---|---|---|---|---|---|---|---|---|
| B_concrete | 64x6 | 0.00016 / 2.8e-05 | 3.7 / 0.75 | 0.088 / 0.018 | 9.4e-06 / 0.014 / 0.00034 | 7.3e-08 / 0.00011 | 7.8e-09 / 1.9e-05 / 1.2e-05 | 0 / 0 | 1.03 | 0.00 |
| B_concrete | 32x6 | 0.00032 / 5.6e-05 | 5.5 / 1.1 | 0.13 / 0.026 | 2.5e-05 / 0.042 / 0.00094 | 4e-07 / 0.00065 | 7.1e-08 / 0.0002 / 2.3e-05 | 0 / 0 | 1.30 | 0.00 |
| B_concrete | 32x8 | 0.00034 / 5.3e-05 | 5.7 / 1.1 | 0.13 / 0.027 | 2.5e-05 / 0.043 / 0.00096 | 4e-07 / 0.00068 | 6.4e-08 / 0.00021 / 1.9e-05 | 0 / 0 | 1.07 | 0.00 |
| B_dirt | 64x6 | 0.0002 / 3e-05 | 2.5 / 0.49 | 0.062 / 0.013 | 8.2e-06 / 0.0092 / 0.00023 | 6.4e-08 / 7.2e-05 | 8.3e-09 / 1.2e-05 / 5.6e-06 | 0 / 0 | 1.07 | 0.00 |
| B_dirt | 32x6 | 0.00028 / 4.9e-05 | 3.5 / 0.69 | 0.096 / 0.019 | 2e-05 / 0.025 / 0.00068 | 3.1e-07 / 0.00039 | 6e-08 / 0.00011 / 1.2e-05 | 0 / 0 | 1.06 | 0.00 |
| B_dirt | 32x8 | 0.00029 / 5.3e-05 | 3.6 / 0.69 | 0.088 / 0.017 | 3.2e-05 / 0.025 / 0.00063 | 4.9e-07 / 0.0004 | 1.1e-07 / 0.0001 / 2.3e-05 | 0 / 0 | 1.03 | 0.00 |

### B (context). The stop itself

| case | step | time to 5 m/s (s) | brake time to zero forward speed (s) | shipped run: pitch rate at the last awake tick (mrad/s) |
|---|---|---|---|---|
| B_concrete | 64x6 | 4.67 | 0.91 | -1.3e+02 |
| B_concrete | 32x6 | 4.66 | 0.94 | -1.5e+02 |
| B_concrete | 32x8 | 4.66 | 0.94 | 31 |
| B_dirt | 64x6 | 5.72 | 1.09 | -78 |
| B_dirt | 32x6 | 5.84 | 1.12 | -75 |
| B_dirt | 32x8 | 5.81 | 1.12 | -77 |

### C. Parked across a side slope at 0.9 of the grip limit: 10 s, after 10 s

| case | step | roll rate p2p / rms (mrad/s) | pitch rate p2p / rms (mrad/s) | vertical speed p2p / rms (mm/s) | alt: roll / pitch (mrad/s) / vertical (mm/s) | rate angle: roll / pitch (mrad) | pose: roll / pitch (mrad) / height (mm) | held: roll / pitch | spread | shipped run: asleep from (s) |
|---|---|---|---|---|---|---|---|---|---|---|
| C_dirt | 64x6 | 0.001 / 0.00021 | 0.0045 / 0.00055 | 0.0013 / 0.00033 | 2.2e-05 / 6.5e-06 / 3.2e-05 | 1.7e-07 / 5.1e-08 | 0 / 4.7e-07 / 1.9e-06 | 0 / 0 | 2.51 | 0.00 |
| C_dirt | 32x6 | 0.0025 / 0.00029 | 0.0061 / 0.0009 | 0.0041 / 0.00051 | 3.8e-05 / 2.7e-05 / 4.3e-05 | 5.9e-07 / 4.3e-07 | 2e-06 / 3e-06 / 5.5e-06 | 0 / 0 | 1.04 | 0.00 |
| C_dirt | 32x8 | 0.0016 / 0.00021 | 0.005 / 0.00081 | 0.0017 / 0.00031 | 3.5e-05 / 3.1e-05 / 4.5e-05 | 5.5e-07 / 4.9e-07 | 3.7e-06 / 3e-06 / 7.5e-06 | 0 / 0 | 1.04 | 0.00 |
| C_gravel | 64x6 | 0.001 / 0.0002 | 0.004 / 0.00069 | 0.0016 / 0.00037 | 1.8e-05 / 9.4e-06 / 3.1e-05 | 1.4e-07 / 7.3e-08 | 7e-07 / 7e-07 / 9.5e-07 | 0 / 0 | 3.42 | 0.00 |
| C_gravel | 32x6 | 0.002 / 0.00029 | 0.0077 / 0.0012 | 0.0034 / 0.00041 | 3.1e-05 / 3.2e-05 / 4.2e-05 | 4.9e-07 / 5e-07 | 6.3e-06 / 6e-06 / 7.4e-06 | 0 / 0 | 1.34 | 0.00 |
| C_gravel | 32x8 | 0.0031 / 0.0004 | 0.0086 / 0.001 | 0.0078 / 0.00083 | 5.8e-05 / 3e-05 / 6.3e-05 | 9e-07 / 4.6e-07 | 8.7e-06 / 3.7e-06 / 6.5e-06 | 0 / 0 | 3.39 | 0.00 |

### K. After a 0.2 rad/s roll or pitch kick at rest: the first 5 s

| case | step | roll rate p2p / rms (mrad/s) | pitch rate p2p / rms (mrad/s) | vertical speed p2p / rms (mm/s) | alt: roll / pitch (mrad/s) / vertical (mm/s) | rate angle: roll / pitch (mrad) | pose: roll / pitch (mrad) / height (mm) | held: roll / pitch | spread | shipped run: asleep from (s) |
|---|---|---|---|---|---|---|---|---|---|---|
| K_concrete_pitch | 64x6 | 0.00024 / 3.9e-05 | 2.6e+02 / 37 | 11 / 2 | 1.3e-05 / 0.85 / 0.07 | 1e-07 / 0.0066 | 1.6e-08 / 0.0015 / 3.5e-05 | 0 / 0 | 1.00 | - |
| K_concrete_pitch | 32x6 | 0.00029 / 6.1e-05 | 2.4e+02 / 37 | 12 / 2.2 | 3.2e-05 / 1.7 / 0.15 | 5e-07 / 0.027 | 1e-07 / 0.0034 / 0.00041 | 0 / 0 | 1.05 | - |
| K_concrete_pitch | 32x8 | 0.00039 / 5.8e-05 | 2.4e+02 / 37 | 12 / 2.2 | 3e-05 / 1.7 / 0.16 | 4.7e-07 / 0.027 | 7e-08 / 0.0034 / 0.00042 | 0 / 0 | 1.04 | - |
| K_concrete_roll | 64x6 | 1.2e+02 / 11 | 0.032 / 0.0047 | 0.65 / 0.073 | 0.38 / 0.00014 / 0.0019 | 0.003 / 1.1e-06 | 0.0024 / 5.4e-07 / 3.9e-06 | 0 / 0 | 1.00 | - |
| K_concrete_roll | 32x6 | 98 / 8.9 | 0.052 / 0.0075 | 0.65 / 0.071 | 0.74 / 0.00038 / 0.0037 | 0.012 / 6e-06 | 0.011 / 3.4e-06 / 5.1e-05 | 0 / 0 | 1.00 | - |
| K_concrete_roll | 32x8 | 98 / 8.9 | 0.052 / 0.0075 | 0.68 / 0.073 | 0.74 / 0.00039 / 0.0038 | 0.012 / 6.1e-06 | 0.012 / 3.5e-06 / 6.3e-05 | 0 / 0 | 1.00 | - |
| K_dirt_pitch | 64x6 | 0.00025 / 4.2e-05 | 2.7e+02 / 37 | 11 / 2 | 1e-05 / 0.85 / 0.069 | 8.2e-08 / 0.0067 | 9e-09 / 0.001 / 4.2e-05 | 0 / 0 | 1.01 | - |
| K_dirt_pitch | 32x6 | 0.00044 / 6.3e-05 | 2.4e+02 / 37 | 12 / 2.2 | 3.1e-05 / 1.7 / 0.15 | 4.9e-07 / 0.027 | 8.7e-08 / 0.0048 / 0.00039 | 0 / 0 | 1.05 | - |
| K_dirt_pitch | 32x8 | 0.00037 / 6.3e-05 | 2.5e+02 / 37 | 12 / 2.2 | 3.1e-05 / 1.7 / 0.16 | 4.8e-07 / 0.027 | 8.7e-08 / 0.0049 / 0.00041 | 0 / 0 | 1.02 | - |
| K_dirt_roll | 64x6 | 1.4e+02 / 10 | 0.034 / 0.0051 | 0.71 / 0.08 | 0.32 / 0.00014 / 0.0021 | 0.0025 / 1.1e-06 | 0.003 / 5.5e-07 / 2.3e-06 | 0 / 0 | 1.00 | - |
| K_dirt_roll | 32x6 | 67 / 7.5 | 0.049 / 0.0074 | 0.63 / 0.072 | 0.45 / 0.00037 / 0.0029 | 0.007 / 5.8e-06 | 0.0022 / 3.3e-06 / 2.1e-05 | 0 / 0 | 1.00 | - |
| K_dirt_roll | 32x8 | 67 / 7.6 | 0.048 / 0.0074 | 0.65 / 0.074 | 0.45 / 0.00038 / 0.003 | 0.0071 / 5.9e-06 | 0.0024 / 3.4e-06 / 3.1e-05 | 0 / 0 | 1.00 | - |

### K (late). Seconds 5 to 10 after the kick

| case | step | roll rate p2p / rms (mrad/s) | pitch rate p2p / rms (mrad/s) | vertical speed p2p / rms (mm/s) | alt: roll / pitch (mrad/s) / vertical (mm/s) | rate angle: roll / pitch (mrad) | pose: roll / pitch (mrad) / height (mm) | held: roll / pitch | spread | shipped run: asleep from (s) |
|---|---|---|---|---|---|---|---|---|---|---|
| K_concrete_pitch | 64x6 | 0.00023 / 3.5e-05 | 2.4 / 0.35 | 0.058 / 0.0088 | 8.4e-06 / 0.0077 / 0.00019 | 6.6e-08 / 6e-05 | 6.1e-09 / 4.4e-06 / 9.2e-06 | 0 / 0 | 1.09 | - |
| K_concrete_pitch | 32x6 | 0.0003 / 5.1e-05 | 3.1 / 0.47 | 0.074 / 0.012 | 2.3e-05 / 0.022 / 0.00055 | 3.6e-07 / 0.00035 | 8.8e-08 / 4.3e-05 / 1.7e-05 | 0 / 0 | 1.04 | - |
| K_concrete_pitch | 32x8 | 0.00023 / 4.1e-05 | 3.2 / 0.49 | 0.077 / 0.012 | 1.6e-05 / 0.023 / 0.00057 | 2.6e-07 / 0.00036 | 4.6e-08 / 4.4e-05 / 1.5e-05 | 0 / 0 | 1.05 | - |
| K_concrete_roll | 64x6 | 0.00016 / 3.4e-05 | 0.00024 / 4.6e-05 | 0.00025 / 5.9e-05 | 5.4e-06 / 1.2e-06 / 3.8e-06 | 4.2e-08 / 9.7e-09 | 6.3e-09 / 2.8e-08 / 4.7e-08 | 0 / 0 | 1.11 | - |
| K_concrete_roll | 32x6 | 0.00013 / 2.7e-05 | 0.00045 / 9.3e-05 | 0.00033 / 6.7e-05 | 9.5e-06 / 4.6e-06 / 9.8e-06 | 1.5e-07 / 7.2e-08 | 3e-08 / 5.5e-08 / 7e-08 | 0 / 0 | 1.39 | - |
| K_concrete_roll | 32x8 | 0.00013 / 2.4e-05 | 0.00049 / 0.0001 | 0.00027 / 6.2e-05 | 8e-06 / 5.3e-06 / 9.5e-06 | 1.3e-07 / 8.3e-08 | 2.2e-08 / 6.6e-08 / 7.8e-08 | 0 / 0 | 1.05 | - |
| K_dirt_pitch | 64x6 | 0.00024 / 3.4e-05 | 2.4 / 0.37 | 0.059 / 0.0091 | 7.4e-06 / 0.0079 / 0.0002 | 5.8e-08 / 6.2e-05 | 5.3e-09 / 4.8e-06 / 5.7e-06 | 0 / 0 | 1.03 | - |
| K_dirt_pitch | 32x6 | 0.00034 / 5.5e-05 | 3.1 / 0.47 | 0.074 / 0.012 | 2.3e-05 / 0.022 / 0.00055 | 3.6e-07 / 0.00034 | 5.7e-08 / 4.3e-05 / 1.7e-05 | 0 / 0 | 1.02 | - |
| K_dirt_pitch | 32x8 | 0.00032 / 4.7e-05 | 3.2 / 0.49 | 0.076 / 0.012 | 2.2e-05 / 0.023 / 0.00056 | 3.5e-07 / 0.00036 | 7.3e-08 / 4.4e-05 / 1e-05 | 0 / 0 | 1.07 | - |
| K_dirt_roll | 64x6 | 0.00012 / 2.4e-05 | 0.00024 / 4.8e-05 | 0.00028 / 5.6e-05 | 2.5e-06 / 1.3e-06 / 3.8e-06 | 1.9e-08 / 1e-08 | 1.8e-09 / 3.4e-08 / 2.3e-08 | 0 / 0 | 1.26 | - |
| K_dirt_roll | 32x6 | 0.00014 / 2.5e-05 | 0.00042 / 8.6e-05 | 0.00027 / 5.3e-05 | 1.2e-05 / 4.5e-06 / 8.4e-06 | 1.9e-07 / 7e-08 | 7.6e-08 / 5.5e-08 / 7e-08 | 0 / 0 | 1.28 | - |
| K_dirt_roll | 32x8 | 0.00013 / 2.5e-05 | 0.00049 / 9.7e-05 | 0.00027 / 5.9e-05 | 1e-05 / 5.3e-06 / 8.3e-06 | 1.6e-07 / 8.2e-08 | 1.9e-08 / 5.8e-08 / 1.1e-07 | 0 / 0 | 1.06 | - |

### M. Steady driving on flat ground: 10 s, after 10 s on the pedal

| case | step | roll rate p2p / rms (mrad/s) | pitch rate p2p / rms (mrad/s) | vertical speed p2p / rms (mm/s) | alt: roll / pitch (mrad/s) / vertical (mm/s) | rate angle: roll / pitch (mrad) | pose: roll / pitch (mrad) / height (mm) | held: roll / pitch | spread | shipped run: asleep from (s) |
|---|---|---|---|---|---|---|---|---|---|---|
| M_concrete_full | 64x6 | 0.00034 / 5.9e-05 | 8.1 / 1.4 | 36 / 12 | 3.5e-05 / 0.038 / 0.12 | 2.7e-07 / 0.0003 | 5e-08 / 3.9e-05 / 0.00013 | 0 / 0 | 1.00 | - |
| M_concrete_full | 32x6 | 0.00058 / 0.00011 | 8.2 / 1.5 | 37 / 12 | 5.1e-05 / 0.086 / 0.24 | 7.9e-07 / 0.0013 | 2.3e-07 / 0.00042 / 0.00036 | 0 / 0 | 1.05 | - |
| M_concrete_full | 32x8 | 0.00065 / 0.00011 | 9.7 / 1.7 | 37 / 12 | 5e-05 / 0.1 / 0.26 | 7.8e-07 / 0.0016 | 1.5e-07 / 0.00032 / 0.00038 | 0 / 0 | 1.07 | - |
| M_concrete_quarter | 64x6 | 0.00021 / 3.2e-05 | 0.56 / 0.12 | 3.8 / 0.92 | 1.2e-05 / 0.02 / 0.097 | 9.7e-08 / 0.00015 | 1.1e-08 / 1.2e-05 / 3.7e-05 | 0 / 0 | 1.03 | - |
| M_concrete_quarter | 32x6 | 0.00032 / 5.5e-05 | 0.67 / 0.13 | 3.9 / 0.94 | 3e-05 / 0.045 / 0.2 | 4.7e-07 / 0.0007 | 1.2e-07 / 8e-05 / 0.00027 | 0 / 0 | 1.01 | - |
| M_concrete_quarter | 32x8 | 0.00031 / 5.4e-05 | 0.69 / 0.14 | 3.9 / 0.93 | 3.2e-05 / 0.045 / 0.2 | 4.9e-07 / 0.0007 | 7.1e-08 / 8.8e-05 / 0.00031 | 0 / 0 | 1.07 | - |
| M_dirt_full | 64x6 | 0.00035 / 5.4e-05 | 63 / 8.4 | 96 / 14 | 2.1e-05 / 0.16 / 0.26 | 1.7e-07 / 0.0012 | 4.8e-08 / 7.3e-05 / 0.00015 | 0 / 0 | 1.02 | - |
| M_dirt_full | 32x6 | 0.00067 / 0.00011 | 72 / 9.4 | 1.1e+02 / 16 | 3.6e-05 / 0.35 / 0.59 | 5.6e-07 / 0.0054 | 9.8e-08 / 0.0035 / 0.00035 | 0 / 0 | 1.06 | - |
| M_dirt_full | 32x8 | 0.00063 / 0.00011 | 71 / 9.4 | 1.1e+02 / 16 | 3.6e-05 / 0.35 / 0.59 | 5.7e-07 / 0.0055 | 1e-07 / 0.0031 / 0.00034 | 0 / 0 | 1.03 | - |
| M_dirt_quarter | 64x6 | 0.0002 / 3.1e-05 | 0.64 / 0.16 | 4 / 1 | 1.1e-05 / 0.02 / 0.11 | 8.8e-08 / 0.00016 | 1.1e-08 / 8.8e-06 / 3.2e-05 | 0 / 0 | 1.02 | - |
| M_dirt_quarter | 32x6 | 0.00032 / 5.8e-05 | 0.67 / 0.16 | 4.2 / 1 | 3.2e-05 / 0.041 / 0.22 | 5e-07 / 0.00065 | 1.3e-07 / 7.3e-05 / 0.00034 | 0 / 0 | 1.01 | - |
| M_dirt_quarter | 32x8 | 0.00038 / 5.9e-05 | 0.66 / 0.16 | 4.2 / 1 | 3e-05 / 0.041 / 0.22 | 4.8e-07 / 0.00064 | 1.3e-07 / 7.4e-05 / 0.00033 | 0 / 0 | 1.00 | - |

### D1. Resting with the right track on a free box: 10 s, after 8 s

| body | step | window (s) | belt contacts on body (mean) | body speed peak: first third / last third / whole (mm/s) | body spin peak (mrad/s) | body linear alt (mm/s) | body height pose (mm) | body net travel (m) / mean creep (mm/s) | hull roll rate peak (mrad/s) | hull alt: roll / pitch (mrad/s) | hull rate angle: roll / pitch (mrad) | hull pose: roll / pitch (mrad) / height (mm) | held: roll / pitch | hull travel (m) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| slab0.5t | 64x6 | 10.0 | 88 | 1.1e+02 / 1.5e+02 / 1.8e+02 | 1.2e+02 | 2.4 | 0.029 | 0.493 / 49 | 24 | 0.18 / 0.042 | 0.0014 / 0.00033 | 0.00021 / 2.9e-05 / 0.0003 | 0 / 0 | 0.010 |
| slab0.5t | 32x6 | 10.0 | 24 | 4.6e+04 / 1.1e+05 / 1.1e+05 | 8.1e+04 | 2.9e+02 | 37 | 531.564 / 1.6e+04 | 1.9e+03 | 15 / 4.3 | 0.24 / 0.068 | 0.54 / 0.23 / 0.34 | 2 / 2 | 0.464 |
| slab0.5t | 32x8 | 10.0 | 60 | 3.5e+02 / 2.5e+04 / 2.9e+04 | 3.6e+04 | 2.3e+02 | 40 | 31.645 / 3.2e+03 | 1.5e+03 | 11 / 3.6 | 0.17 / 0.056 | 0.44 / 0.15 / 0.19 | 2 / 1 | 0.353 |
| slab1t | 64x6 | 10.0 | 87 | 25 / 50 / 50 | 30 | 0.99 | 0.0044 | 0.151 / 15 | 2.1 | 0.027 / 0.0042 | 0.00021 / 3.3e-05 | 4.1e-05 / 3.1e-06 / 3e-05 | 0 / 0 | 0.002 |
| slab1t | 32x6 | 10.0 | 88 | 64 / 84 / 1.2e+02 | 75 | 2.9 | 0.091 | 0.492 / 49 | 22 | 0.33 / 0.063 | 0.0051 / 0.00098 | 0.0018 / 0.00039 / 0.0017 | 0 / 0 | 0.015 |
| slab1t | 32x8 | 10.0 | 88 | 8.9 / 59 / 59 | 40 | 0.51 | 0.024 | 0.315 / 32 | 5.8 | 0.037 / 0.013 | 0.00058 / 0.0002 | 0.0012 / 9.3e-05 / 0.00026 | 0 / 0 | 0.007 |
| slab2t | 64x6 | 10.0 | 87 | 2.4 / 2.2 / 2.4 | 2.2 | 0.083 | 0.00054 | 0.098 / 9.8 | 0.29 | 0.0031 / 0.0016 | 2.4e-05 / 1.2e-05 | 1.4e-05 / 9e-07 / 2.6e-05 | 0 / 0 | 0.001 |
| slab2t | 32x6 | 10.0 | 88 | 4.6 / 2.5 / 4.6 | 3.5 | 0.36 | 0.0029 | 0.156 / 16 | 0.41 | 0.018 / 0.0034 | 0.00029 / 5.4e-05 | 0.00015 / 7.6e-06 / 7.8e-05 | 0 / 0 | 0.003 |
| slab2t | 32x8 | 10.0 | 88 | 1.2 / 0.4 / 1.7 | 1.3 | 0.068 | 0.0002 | 0.119 / 12 | 0.31 | 0.0037 / 0.0037 | 5.8e-05 / 5.8e-05 | 1.3e-05 / 9e-06 / 3.1e-05 | 0 / 0 | 0.002 |
| slab4t | 64x6 | 10.0 | 88 | 0.56 / 0.31 / 0.82 | 0.58 | 0.007 | 3.8e-05 | 0.077 / 7.7 | 0.026 | 0.00018 / 0.00054 | 1.4e-06 / 4.2e-06 | 2.6e-06 / 6.2e-07 / 2.4e-05 | 0 / 0 | 0.001 |
| slab4t | 32x6 | 10.0 | 87 | 1.2 / 0.42 / 1.2 | 1.1 | 0.029 | 0.0004 | 0.122 / 12 | 0.16 | 0.0014 / 0.0022 | 2.2e-05 / 3.4e-05 | 1e-05 / 5.7e-06 / 3.1e-05 | 0 / 0 | 0.002 |
| slab4t | 32x8 | 10.0 | 87 | 0.27 / 0.48 / 0.48 | 0.67 | 0.0078 | 0.00017 | 0.103 / 10 | 0.14 | 0.00088 / 0.002 | 1.4e-05 / 3.1e-05 | 5.7e-06 / 5.5e-06 / 2.9e-05 | 0 / 0 | 0.001 |
| slab8t | 64x6 | 10.0 | 86 | 0.71 / 0.15 / 0.71 | 0.4 | 0.022 | 0.0006 | 0.037 / 3.8 | 0.061 | 0.00049 / 0.00053 | 3.8e-06 / 4.2e-06 | 3.1e-06 / 6.2e-07 / 1.1e-05 | 0 / 0 | 0.000 |
| slab8t | 32x6 | 10.0 | 88 | 0.11 / 0.38 / 0.38 | 0.87 | 0.0038 | 3e-05 | 0.075 / 7.5 | 0.021 | 0.00024 / 0.0011 | 3.7e-06 / 1.7e-05 | 3.4e-06 / 4.7e-06 / 2.6e-05 | 0 / 0 | 0.001 |
| slab8t | 32x8 | 10.0 | 88 | 0.12 / 0.046 / 0.12 | 0.52 | 0.00059 | 3.1e-05 | 0.058 / 5.8 | 0.014 | 7.8e-05 / 0.0011 | 1.2e-06 / 1.8e-05 | 3.3e-06 / 4.9e-06 / 2.3e-05 | 0 / 0 | 0.001 |
| slab16t | 64x6 | 10.0 | 86 | 0.33 / 0.19 / 0.33 | 0.44 | 0.0017 | 1.1e-05 | 0.018 / 1.8 | 0.018 | 8.5e-05 / 0.00051 | 6.6e-07 / 4e-06 | 4.9e-06 / 8.8e-07 / 2.6e-05 | 0 / 0 | 0.001 |
| slab16t | 32x6 | 10.0 | 85 | 0.45 / 0.052 / 0.81 | 1.4 | 0.025 | 0.0019 | 0.036 / 3.6 | 0.05 | 0.0026 / 0.0016 | 4e-05 / 2.6e-05 | 2e-05 / 4.1e-06 / 3.1e-05 | 0 / 0 | 0.000 |
| slab16t | 32x8 | 10.0 | 86 | 0.014 / 0.45 / 0.45 | 0.43 | 0.005 | 0.0026 | 0.026 / 2.6 | 0.038 | 0.00091 / 0.0017 | 1.4e-05 / 2.6e-05 | 1.2e-05 / 4.3e-06 / 2.7e-05 | 0 / 0 | 0.000 |

### D2. Driving over the box at a quarter pedal: the ticks from first to last belt contact on it (the open-ground control: the whole drive)

| body | step | window (s) | belt contacts on body (mean) | body speed peak: first third / last third / whole (mm/s) | body spin peak (mrad/s) | body linear alt (mm/s) | body height pose (mm) | body net travel (m) / mean creep (mm/s) | hull roll rate peak (mrad/s) | hull alt: roll / pitch (mrad/s) | hull rate angle: roll / pitch (mrad) | hull pose: roll / pitch (mrad) / height (mm) | held: roll / pitch | hull travel (m) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| slab0.5t | 64x6 | 15.7 | 57 | 1.7e+02 / 8.8e+02 / 8.8e+02 | 8.1e+02 | 25 | 1.6 | 0.613 / 39 | 73 | 0.97 / 0.45 | 0.0075 / 0.0035 | 0.01 / 0.00089 / 0.0077 | 0 / 0 | 9.139 |
| slab0.5t | 32x6 | 21.4 | 37 | 3.8e+02 / 1.7e+04 / 1.7e+04 | 4.8e+04 | 2e+02 | 12 | 2.593 / 1.2e+02 | 1.3e+03 | 12 / 2.8 | 0.19 / 0.043 | 0.21 / 0.044 / 0.22 | 4 / 0 | 5.394 |
| slab0.5t | 32x8 | 13.5 | 53 | 3.4e+02 / 4e+04 / 4e+04 | 6.6e+04 | 2.9e+02 | 41 | 1.910 / 1.4e+02 | 1.4e+03 | 17 / 4.7 | 0.27 / 0.073 | 0.63 / 0.18 / 0.35 | 3 / 1 | 5.853 |
| slab1t | 64x6 | 15.0 | 52 | 1.2e+02 / 4.2e+02 / 4.2e+02 | 3e+02 | 15 | 0.54 | 0.401 / 27 | 43 | 0.91 / 0.44 | 0.0071 / 0.0035 | 0.0021 / 0.00085 / 0.0035 | 0 / 0 | 8.638 |
| slab1t | 32x6 | 18.7 | 59 | 1.7e+02 / 1.7e+03 / 1.9e+03 | 3.8e+03 | 1.1e+02 | 9.3 | 0.243 / 14 | 4.3e+02 | 11 / 1.7 | 0.18 / 0.027 | 0.26 / 0.018 / 0.17 | 3 / 0 | 8.543 |
| slab1t | 32x8 | 17.5 | 55 | 1.8e+02 / 7.5e+02 / 7.5e+02 | 7.1e+02 | 41 | 1.1 | 0.337 / 19 | 1.5e+02 | 6 / 1.4 | 0.093 / 0.022 | 0.06 / 0.0078 / 0.054 | 0 / 0 | 8.776 |
| slab2t | 64x6 | 15.8 | 50 | 66 / 1.5e+02 / 1.5e+02 | 1.3e+02 | 4.9 | 0.087 | 0.230 / 15 | 65 | 0.91 / 0.49 | 0.0071 / 0.0038 | 0.0024 / 0.0011 / 0.0026 | 0 / 0 | 8.347 |
| slab2t | 32x6 | 16.1 | 53 | 1e+02 / 4.6e+02 / 4.6e+02 | 3.3e+02 | 22 | 2 | 0.453 / 28 | 58 | 2.4 / 0.9 | 0.038 / 0.014 | 0.045 / 0.0073 / 0.036 | 0 / 0 | 8.602 |
| slab2t | 32x8 | 17.2 | 53 | 78 / 2.8e+02 / 2.8e+02 | 1.9e+02 | 12 | 1.2 | 0.371 / 22 | 92 | 4.6 / 1.4 | 0.071 / 0.022 | 0.1 / 0.026 / 0.073 | 1 / 0 | 8.343 |
| slab4t | 64x6 | 15.7 | 51 | 27 / 89 / 89 | 68 | 4.6 | 0.54 | 0.098 / 6.3 | 45 | 1.7 / 0.63 | 0.013 / 0.0049 | 0.017 / 0.0046 / 0.015 | 0 / 0 | 8.138 |
| slab4t | 32x6 | 16.7 | 51 | 54 / 1.8e+02 / 1.8e+02 | 1.5e+02 | 12 | 1.9 | 0.224 / 13 | 83 | 5 / 1.4 | 0.078 / 0.022 | 0.15 / 0.033 / 0.11 | 2 / 0 | 8.342 |
| slab4t | 32x8 | 17.2 | 52 | 43 / 1.6e+02 / 1.6e+02 | 1.3e+02 | 8.6 | 1 | 0.195 / 11 | 97 | 6.8 / 1.9 | 0.11 / 0.03 | 0.19 / 0.059 / 0.15 | 5 / 0 | 8.289 |
| slab8t | 64x6 | 15.3 | 51 | 13 / 55 / 55 | 43 | 2.8 | 0.13 | 0.043 / 2.8 | 50 | 2.3 / 0.8 | 0.018 / 0.0063 | 0.045 / 0.013 / 0.042 | 0 / 0 | 8.133 |
| slab8t | 32x6 | 17.0 | 51 | 25 / 1e+02 / 1e+02 | 88 | 3.8 | 0.65 | 0.104 / 6.2 | 89 | 5.8 / 1.6 | 0.09 / 0.025 | 0.28 / 0.067 / 0.22 | 5 / 0 | 8.138 |
| slab8t | 32x8 | 16.3 | 51 | 15 / 1e+02 / 1e+02 | 81 | 3.1 | 0.21 | 0.089 / 5.5 | 93 | 5.4 / 1.5 | 0.084 / 0.023 | 0.34 / 0.1 / 0.29 | 6 / 1 | 8.150 |
| slab16t | 64x6 | 15.2 | 51 | 3.2 / 12 / 12 | 17 | 0.38 | 0.007 | 0.013 / 0.84 | 66 | 2.2 / 0.66 | 0.017 / 0.0052 | 0.058 / 0.017 / 0.055 | 0 / 0 | 8.114 |
| slab16t | 32x6 | 16.6 | 51 | 5.2 / 26 / 26 | 31 | 0.72 | 0.022 | 0.041 / 2.5 | 81 | 5.4 / 1.4 | 0.084 / 0.021 | 0.3 / 0.077 / 0.26 | 5 / 0 | 8.120 |
| slab16t | 32x8 | 17.1 | 51 | 9.8 / 19 / 19 | 14 | 0.95 | 0.02 | 0.041 / 2.5 | 79 | 4.3 / 1.1 | 0.067 / 0.017 | 0.34 / 0.094 / 0.32 | 3 / 0 | 8.129 |
| turretbox | 64x6 | no belt contact on the body | - | - | - | - | - | - | - | - | - | - | - | - |
| turretbox | 32x6 | no belt contact on the body | - | - | - | - | - | - | - | - | - | - | - | - |
| turretbox | 32x8 | no belt contact on the body | - | - | - | - | - | - | - | - | - | - | - | - |
| fixedslab | 64x6 | 18.0 | 47 | 0 / 0 / 0 | 0 | 0 | 0 | 0.000 / 0 | 81 | 0.37 / 0.32 | 0.0029 / 0.0025 | 0.006 / 0.0026 / 0.0051 | 0 / 0 | 8.120 |
| fixedslab | 32x6 | 17.5 | 48 | 0 / 0 / 0 | 0 | 0 | 0 | 0.000 / 0 | 80 | 0.67 / 0.62 | 0.01 / 0.0097 | 0.046 / 0.017 / 0.036 | 0 / 0 | 8.111 |
| fixedslab | 32x8 | 17.6 | 48 | 0 / 0 / 0 | 0 | 0 | 0 | 0.000 / 0 | 79 | 0.8 / 0.62 | 0.012 / 0.0096 | 0.047 / 0.019 / 0.035 | 0 / 0 | 8.095 |
| noslab | 64x6 | 22.9 | 0 | 0 / 0 / 0 | 0 | 0 | 0 | 0.000 / 0 | 0.00012 | 1.1e-05 / 0.067 | 8.8e-08 / 0.00053 | 1.1e-08 / 0.00028 / 4.1e-05 | 0 / 0 | 14.050 |
| noslab | 32x6 | 22.6 | 0 | 0 / 0 / 0 | 0 | 0 | 0 | 0.000 / 0 | 0.00018 | 3.1e-05 / 0.15 | 4.8e-07 / 0.0023 | 1.3e-07 / 0.0022 / 0.00039 | 0 / 0 | 14.045 |
| noslab | 32x8 | 22.6 | 0 | 0 / 0 / 0 | 0 | 0 | 0 | 0.000 / 0 | 0.0002 | 2.9e-05 / 0.15 | 4.5e-07 / 0.0023 | 1.3e-07 / 0.0022 / 0.00039 | 0 / 0 | 14.064 |

### D2 (after). The 4 s with no pedal after the drive

| body | step | window (s) | belt contacts on body (mean) | body speed peak: first third / last third / whole (mm/s) | body spin peak (mrad/s) | body linear alt (mm/s) | body height pose (mm) | body net travel (m) / mean creep (mm/s) | hull roll rate peak (mrad/s) | hull alt: roll / pitch (mrad/s) | hull rate angle: roll / pitch (mrad) | hull pose: roll / pitch (mrad) / height (mm) | held: roll / pitch | hull travel (m) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| slab0.5t | 64x6 | 4.0 | 0 | 0.083 / 0.083 / 0.083 | 0.068 | 0 | 0 | 0.000 / 0 | 0.026 | 0.00039 / 0.3 | 3e-06 / 0.0023 | 5.8e-07 / 0.0028 / 7.3e-05 | 0 / 0 | 0.638 |
| slab0.5t | 32x6 | 4.0 | 0 | 0.2 / 0.2 / 0.2 | 0.14 | 0 | 0 | 0.000 / 0 | 0.021 | 0.00079 / 0.65 | 1.2e-05 / 0.01 | 4.5e-06 / 0.016 / 0.00057 | 0 / 0 | 0.607 |
| slab0.5t | 32x8 | 4.0 | 0 | 1.7e+05 / 2e+05 / 2e+05 | 4.3e+04 | 1.5e+02 | 0.0094 | 705.297 / 3.3e+04 | 0.023 | 0.00081 / 0.65 | 1.3e-05 / 0.01 | 4.3e-06 / 0.01 / 0.00034 | 0 / 0 | 0.558 |
| slab1t | 64x6 | 4.0 | 0 | 0.0014 / 0.0014 / 0.0014 | 0.0026 | 0 | 0 | 0.000 / 0 | 0.02 | 0.00028 / 0.32 | 2.2e-06 / 0.0025 | 5.9e-07 / 0.0027 / 4e-05 | 0 / 0 | 0.645 |
| slab1t | 32x6 | 4.0 | 0 | 0.11 / 0.11 / 0.11 | 0.088 | 0 | 0 | 0.000 / 0 | 0.065 | 0.0018 / 0.66 | 2.8e-05 / 0.01 | 5.4e-06 / 0.013 / 0.00083 | 0 / 0 | 0.995 |
| slab1t | 32x8 | 4.0 | 0 | 0.033 / 0.033 / 0.033 | 0.02 | 0 | 0 | 0.000 / 0 | 0.049 | 0.00081 / 0.68 | 1.3e-05 / 0.011 | 2.5e-06 / 0.014 / 0.0009 | 0 / 0 | 0.926 |
| slab2t | 64x6 | 4.0 | 0 | 0.018 / 0.018 / 0.018 | 0.011 | 0 | 0 | 0.000 / 0 | 0.036 | 0.0004 / 0.28 | 3.1e-06 / 0.0022 | 8.9e-07 / 0.0028 / 0.00016 | 0 / 0 | 0.523 |
| slab2t | 32x6 | 4.0 | 0 | 0.18 / 0.18 / 0.18 | 0.099 | 0 | 0 | 0.000 / 0 | 0.059 | 0.0015 / 0.83 | 2.4e-05 / 0.013 | 1e-05 / 0.015 / 0.00066 | 0 / 0 | 1.062 |
| slab2t | 32x8 | 4.0 | 0 | 0.2 / 0.2 / 0.2 | 0.12 | 0 | 0 | 0.000 / 0 | 0.086 | 0.0019 / 0.73 | 3e-05 / 0.011 | 1.1e-05 / 0.011 / 0.00087 | 0 / 0 | 0.684 |
| slab4t | 64x6 | 4.0 | 0 | 0.01 / 0.01 / 0.01 | 0.016 | 0 | 0 | 0.000 / 0 | 0.038 | 0.0004 / 0.29 | 3.1e-06 / 0.0023 | 1.4e-06 / 0.0035 / 3.2e-05 | 0 / 0 | 0.394 |
| slab4t | 32x6 | 4.0 | 0 | 0.012 / 0.012 / 0.012 | 0.0072 | 0 | 0 | 0.000 / 0 | 0.046 | 0.0012 / 0.73 | 1.9e-05 / 0.011 | 5e-06 / 0.012 / 0.00036 | 0 / 0 | 0.640 |
| slab4t | 32x8 | 4.0 | 0 | 0.046 / 0.046 / 0.046 | 0.052 | 0 | 0 | 0.000 / 0 | 0.059 | 0.0014 / 0.73 | 2.2e-05 / 0.011 | 6.4e-06 / 0.012 / 0.00034 | 0 / 0 | 0.647 |
| slab8t | 64x6 | 4.0 | 0 | 0.018 / 0.018 / 0.018 | 0.021 | 0 | 0 | 0.000 / 0 | 0.03 | 0.00031 / 0.29 | 2.4e-06 / 0.0023 | 7.4e-07 / 0.0026 / 2.6e-05 | 0 / 0 | 0.413 |
| slab8t | 32x6 | 4.0 | 0 | 0.029 / 0.029 / 0.029 | 0.035 | 0 | 0 | 0.000 / 0 | 0.063 | 0.0015 / 0.7 | 2.3e-05 / 0.011 | 8.7e-06 / 0.012 / 0.00032 | 0 / 0 | 0.653 |
| slab8t | 32x8 | 4.0 | 0 | 0.24 / 0.24 / 0.24 | 0.14 | 0 | 0 | 0.000 / 0 | 0.051 | 0.0014 / 0.67 | 2.2e-05 / 0.011 | 8.2e-06 / 0.012 / 0.00032 | 0 / 0 | 0.636 |
| slab16t | 64x6 | 4.0 | 0 | 0.029 / 0.029 / 0.029 | 0.028 | 0 | 0 | 0.000 / 0 | 0.026 | 0.00031 / 0.29 | 2.4e-06 / 0.0023 | 1e-06 / 0.0027 / 5.8e-05 | 0 / 0 | 0.361 |
| slab16t | 32x6 | 4.0 | 0 | 0.032 / 0.032 / 0.032 | 0.042 | 0 | 0 | 0.000 / 0 | 0.048 | 0.0012 / 0.7 | 1.9e-05 / 0.011 | 7.5e-06 / 0.0099 / 0.00032 | 0 / 0 | 0.656 |
| slab16t | 32x8 | 4.0 | 0 | 0.036 / 0.036 / 0.036 | 0.04 | 0 | 0 | 0.000 / 0 | 0.047 | 0.0012 / 0.62 | 1.9e-05 / 0.0097 | 4e-06 / 0.011 / 0.00045 | 0 / 0 | 0.585 |
| turretbox | 64x6 | 4.0 | 0 | 1.5e+02 / 4.8 / 1.5e+02 | 2.3 | 0.3 | 1.3e-05 | 0.018 / 4.4 | 14 | 0.1 / 0.19 | 0.00081 / 0.0015 | 0.0011 / 0.00017 / 0.00063 | 0 / 0 | 0.008 |
| turretbox | 32x6 | 4.0 | 0 | 1.5e+02 / 7.9 / 1.5e+02 | 9.6 | 0.63 | 0.00013 | 0.017 / 4.3 | 22 | 0.25 / 0.42 | 0.004 / 0.0066 | 0.0066 / 0.0055 / 0.0035 | 0 / 0 | 0.006 |
| turretbox | 32x8 | 4.0 | 0 | 1.5e+02 / 2.4 / 1.5e+02 | 2.9 | 0.6 | 0.00012 | 0.014 / 3.6 | 22 | 0.27 / 0.42 | 0.0043 / 0.0066 | 0.0062 / 0.0021 / 0.003 | 0 / 0 | 0.005 |
| fixedslab | 64x6 | 4.0 | 0 | 0 / 0 / 0 | 0 | 0 | 0 | 0.000 / 0 | 0.044 | 0.0005 / 0.33 | 3.9e-06 / 0.0026 | 6.6e-07 / 0.0026 / 8.6e-05 | 0 / 0 | 0.706 |
| fixedslab | 32x6 | 4.0 | 0 | 0 / 0 / 0 | 0 | 0 | 0 | 0.000 / 0 | 0.053 | 0.0014 / 0.73 | 2.1e-05 / 0.011 | 8e-06 / 0.012 / 0.00033 | 0 / 0 | 0.664 |
| fixedslab | 32x8 | 4.0 | 0 | 0 / 0 / 0 | 0 | 0 | 0 | 0.000 / 0 | 0.052 | 0.0012 / 0.69 | 1.9e-05 / 0.011 | 3.7e-06 / 0.01 / 0.00032 | 0 / 0 | 0.642 |
| noslab | 64x6 | 4.0 | 0 | 0 / 0 / 0 | 0 | 0 | 0 | 0.000 / 0 | 0.00011 | 4.3e-06 / 0.31 | 3.4e-08 / 0.0024 | 1.5e-08 / 0.0025 / 4.7e-05 | 0 / 0 | 0.690 |
| noslab | 32x6 | 4.0 | 0 | 0 / 0 / 0 | 0 | 0 | 0 | 0.000 / 0 | 0.00013 | 1.1e-05 / 0.67 | 1.8e-07 / 0.011 | 6.2e-08 / 0.012 / 0.00037 | 0 / 0 | 0.639 |
| noslab | 32x8 | 4.0 | 0 | 0 / 0 / 0 | 0 | 0 | 0 | 0.000 / 0 | 0.00016 | 1.2e-05 / 0.67 | 1.8e-07 / 0.01 | 3.9e-08 / 0.012 / 0.00026 | 0 / 0 | 0.638 |

## Notes on the cases

**A, at rest.** Six ground types, three steps: nothing. The awake hull's largest motion is a
pitch rate of 0.03 mrad/s peak to peak. As shipped the hull is asleep for the whole window.

**B, brake stop.** The window is dominated by the suspension's pitch rebound (pitch rate
260 to 430 mrad/s peak to peak, the same at every step), so `alt` and `rate angle` there measure
the rebound, not an alternation; the pose column reads 0.002 mrad at 64 Hz and 0.011 to 0.017 mrad at
32 Hz in the first half second and falls with the rebound, which is the reducer's own response
to a smooth 20 mrad, 1.2 Hz rebound (DERIVED dt^3 q''' / 8, about 0.03 mrad at 32 Hz), not an
alternation. Seconds 5 to 10 hold 2e-4 mrad or less.

**C, side slope.** A sloped fixture exists (the scorecard's tilted grid). Across a slope at 0.9
of `atan(grip)` (gravel 31.9 deg, dirt 20.4 deg, DERIVED from the shipped grip) the hull holds:
it travels under 0.02 mm in the 10 s window and nothing alternates (pose under 1e-5 mrad).

**K, kick (added).** The July cycle saturated at 187 mrad/s, so a limit cycle of that kind
should catch from a 200 mrad/s roll kick. It does not: the roll pose alternation reads at most
0.012 mrad in the first 5 s and 8e-8 mrad after.

**M, steady driving on open ground (added).** A quarter and a full pedal on dirt and concrete:
pose alternation at most 0.0035 mrad (pitch, full pedal on dirt at 32 Hz).

**D1, resting on a box.** Fixture data: a 2.4 x 0.4 x 3.0 m box (the turret inertia box's 3.0 x
2.4 m plan, 0.4 m tall so the belt can mount it) of 0.5, 1, 2, 4, 8 and 16 t on the vehicle
layer, with the scorecard's brick fixture friction, on flat dirt under the right track; the hull
spawned rolled to stand on it.
- 2 to 16 t: the box's end-of-tick speed stays under 5 mm/s and the hull's pose alternation
  under 2e-4 mrad at every step. Settled, apart from the creep in Surprises 2.
- 1 t: bounded at every step, with bursts to 50 mm/s (64x6), 120 mm/s (32x6), 59 mm/s (32x8).
- 0.5 t: bounded at 64x6 (bursts to 180 mm/s, the box squeezed out at 49 mm/s mean). At 32x6
  the box is thrown out 10 to 12 s after spawn and at 32x8 14 to 16 s after, in both spawn
  positions.

**D2, driving over the box.** A quarter pedal, about 0.5 m/s; the hull crosses in 15 to 17 s.
Controls (case N): the same slab fixed to the world, and open ground.
- Growth: 0.5 t is thrown out at 32x6 and 32x8 and stays bounded at 64x6. 1 t stays bounded
  everywhere but is rough at 32x6 (box speed to 1.9 m/s, hull roll rate to 430 mrad/s against
  43 at 64x6 and 150 at 32x8). From 2 t the box's peak speed is about twice (32x8) to three times
  (32x6) its 64 Hz value and the hull's roll rate peak is the same as over the fixed slab (45 to
  97 against 80 mrad/s).
- The alternation: see the second verdict. Roll pose amplitude over the worst half second, by
  mass, 64x6 / 32x6 / 32x8 (mrad): 2 t 0.002 / 0.045 / 0.10; 4 t 0.017 / 0.15 / 0.19; 8 t 0.045 /
  0.28 / 0.34; 16 t 0.058 / 0.30 / 0.34; fixed slab 0.006 / 0.046 / 0.047; open ground under
  2e-7. It comes with a hull height alternation of 0.04 mm (64x6) and 0.2 to 0.3 mm (32 Hz) at
  8 t. The ticks it lives in are those with roughly 15 to 50 of the track's 88 contacts on
  the box, on the way on and on the way off.
- Turret-size box (3.0 x 1.2 x 2.4 m, 8 t, the shipped turret's mass and inertia box): at a
  quarter pedal the tank pushes it along the ground at 0.15 m/s for the whole 40 s and never
  mounts it. No belt support contact, so it says nothing about the belt law; the hull's roll
  rate stays under 50 mrad/s at every step.

## Surprises

1. **The end-of-tick velocity is not the velocity the pose moved by.** In the D2 alternation at
   32x6 the hull's roll rate reads -20 and +87 mrad/s on alternate ticks, while the roll pose
   steps by -0.39 and -1.31 mrad on those ticks, which is 12 and 42 mrad/s. So the brief's
   conversion from a rate alternation overstates the pose alternation 3.6 times there, and a
   reading of velocities alone would have called this case visible at 2 pixels.
2. **A box under a resting track creeps, with end-of-tick velocities near zero.** In D1 the box
   slides out sideways and rearward at 1.8 mm/s (16 t), 3.8 mm/s (8 t), 9.8 mm/s (2 t) at 64x6;
   3.6, 7.5 and 16 mm/s at 32x6; 2.6, 5.8 and 12 mm/s at 32x8 (MEASURED net travel over the 10 s
   window). Its sampled speed in that window peaks under 1 mm/s at 8 t. The rate falls with
   mass and roughly follows the substep length across the three steps (DERIVED reading, not
   tested: a whole tick's reaction impulse is given to the box before the step and the solver's
   ground friction takes it back within the first substeps, leaving a displacement each tick).
   The hull does not move (1 mm in 10 s) and never sleeps on a support that can move, so the
   creep continues: an 8 t body would leave from under a parked track in minutes.
3. **Eight substeps do not help the alternation.** 32x8 reads the same as or worse than 32x6 in
   D2 (0.34 against 0.28 mrad at 8 t; the single-tick peak 0.62 against 0.35 mrad). It helps the
   near-unstable cases: the 1 t drive is two to three times calmer and the 0.5 t box lasts 4 s longer.
4. **The alternation does not follow the recipient's mass.** It is largest for the heaviest
   free slabs and smallest for the 2 t one and for the fixed one, so it is not the light-recipient
   bound of the design's item 5. That agrees with the review's caveat (item 4) that rotation and
   load redistribution invalidate a mass-only limit: the slab rocks.
5. **As shipped, the tank goes to rest mid-rebound after a brake stop.** The hull is asleep 0.8
   to 1.4 s after it stops, with a pitch rate of 31 to 150 mrad/s at its last awake tick, and
   stays pitched 11 to 21 mrad and 1.2 to 2.0 mm away from the attitude the awake run settles to
   (MEASURED, all three steps). Not a belt-law matter and not new at 32 Hz; noted because the
   at-rest cases are otherwise decided by sleep before the law gets a say.
6. **The measured mass bound is far below the derived one.** 2.5 t (64 Hz) and 5.5 to 6 t
   (32 Hz) were derived for a recipient free to translate; a box lying on firm ground stayed
   bounded down to 0.5 t and 1 t.

## Not measured

- A real detached turret body. The game can launch one headless (`damage::LaunchedTurret`, from
  a cooked-off volume), but resting or driving a track on its hull-shaped colliders needs the tank
  placed on a 1.2 m body; the turret-size box above shows a quarter pedal only pushes it. The
  8 t slab stands in for its mass, not its shape. A turret lying on a curved or uneven face can
  rock where the flat slab cannot, which is the direction the alternation found here points.
- A recipient that is not backed by firm ground (a body on a pile of other loose bodies), two
  tanks on one body, and pedals other than a quarter over the box.
- Anything on a hosted server or with a client: these are offline headless runs of the shipped
  plugin.
- Whether the alternation is seen through the client's view interpolation; the pixel figures
  assume the sight shows the tick pose.
