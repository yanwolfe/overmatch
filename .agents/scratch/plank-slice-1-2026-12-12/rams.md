# Plank slice 1: the runs (#436), game state only

MEASURED: local rehearsals on this lane's Mac (Apple M4, 10 cores), `scripts/perf/collapse.sh
--target local --rehearsal`, today's track contact, at `6acdd4db3` (slice 1 and the broken ends,
which are view only). 0, +, -: the recipe's approach, then moved 0.5 mm to either side (the
recipes R1 and R2 ran). Creeps are `--contact rest`, rams `--contact 10kmh`. Every run waited
until no other game or server ran; none had to.

## This slice

| run | end | impact m/s | least forward m/s | crossing s | stall s | displaced chunks | largest piece, chunks | opening m2 | tick mean us | p99 us | worst tick us | overruns | bound us a tick | peak awake |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| fence north, slice 0 | rest | 0.628 | 0.748 | 2.6875 | 0.0 | 73 | 5 | 0.34 | 3209 | 6116 | 6341 | 0 | 32.8 | 29 |
| fence north, slice + | rest | 0.628 | 0.748 | 2.6875 | 0.0 | 72 | 5 | 0.34 | 3326 | 6022 | 6168 | 0 | 27.6 | 27 |
| fence north, slice - | deadline | 0.628 | 0.748 | 2.6875 | 0.0 | 72 | 5 | 0.65 | 2821 | 5089 | 26256 | 0 | 20.5 | 28 |
| fence south, slice 0 | rest | 0.779 | 0.888 | 2.71875 | 0.0 | 70 | 5 | 1.60 | 2504 | 5577 | 5695 | 0 | 20.8 | 27 |
| fence south, slice + | deadline | 0.779 | 0.888 | 2.75 | 0.0 | 70 | 5 | 1.60 | 6667 | 25268 | 34322 | 1 | 44.8 | 26 |
| fence south, slice - | deadline | 0.779 | 0.888 | 2.71875 | 0.0 | 71 | 5 | 1.60 | 2493 | 3551 | 4780 | 0 | 13.6 | 27 |
| fine wall ram, slice 0 | deadline | 2.659 | 1.908 | 3.3125 | 0.0 | 293 | 4 | 8.84 | 8267 | 24815 | 28435 | 0 | 901.9 | 305 |
| fine wall ram, slice + | deadline | 2.659 | 1.498 | 3.4375 | 0.0 | 298 | 2 | 9.03 | 7517 | 21660 | 29160 | 0 | 940.0 | 305 |
| fine wall ram, slice - | deadline | 2.657 | 1.449 | 3.4375 | 0.0 | 290 | 3 | 8.76 | 7471 | 23445 | 32886 | 1 | 1001.3 | 306 |
| wall_brick ram, slice 0 | rest | 2.655 | 0.674 | 4.1875 | 0.0 | 23 | 2 | 15.76 | 1966 | 3223 | 3399 | 0 | 23.7 | 25 |
| wall_brick ram, slice + | deadline | 2.652 | 0.694 | 3.9375 | 0.0 | 25 | 1 | 18.96 | 2044 | 3777 | 6338 | 0 | 29.4 | 26 |
| wall_brick ram, slice - | deadline | 2.655 | -0.114 | 4.40625 | 0.1875 | 27 | 1 | 20.20 | 2089 | 3893 | 4869 | 0 | 24.4 | 29 |
| fir creep, slice 0 | deadline | 0.516 | -0.187 | 4.9375 | 0.09375 | 37 | 17 | 1.47 | 2159 | 3444 | 6960 | 0 | 22.8 | 8 |
| fir creep, slice + | deadline | 0.516 | -0.187 | 5.0625 | 0.09375 | 37 | 13 | 1.47 | 2003 | 4022 | 4295 | 0 | 20.0 | 5 |
| fir creep, slice - | deadline | 0.516 | -0.187 | 5.0625 | 0.09375 | 37 | 17 | 1.47 | 2121 | 3807 | 4630 | 0 | 20.6 | 5 |

Two worst ticks are the machine's, not the law's: fence north - (26.3 ms wall against 2.5 ms of
process CPU, 8 s after the crossing) and fence south + (34.3 ms wall against 6.1 ms CPU; the whole
run's process CPU was 0.95 of its wall time, against 1.47 to 1.72 in every other run here).

## References, MEASURED by R1 (`.agents/scratch/timber-slice-1-2026-12-11/rams.md`)

base: main at `ed457c645`, the whole fence; cut: R1's lane, the fence in lengths with the bonded
part's plug F1 deletes. Same machine and recipes.

| run | end | impact m/s | least forward m/s | crossing s | stall s | displaced chunks | largest piece, chunks | opening m2 | tick mean us | p99 us | worst tick us | overruns | bound us a tick | peak awake |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| fence north, base 0 | deadline | 0.628 | 0.748 | 2.6875 | 0.0 | 17 | 1 | 0.00 | 2461 | 4210 | 5017 | 0 | 16.4 | 25 |
| fence north, base + | deadline | 0.628 | 0.748 | 2.6875 | 0.0 | 17 | 1 | 0.00 | 2696 | 4432 | 4593 | 0 | 18.4 | 25 |
| fence north, base - | deadline | 0.628 | 0.748 | 2.71875 | 0.0 | 17 | 2 | 0.00 | 2645 | 4214 | 4323 | 0 | 19.1 | 24 |
| fence north, cut 0 | rest | 0.628 | 0.748 | 2.6875 | 0.0 | 73 | 5 | 0.34 | 3330 | 5813 | 6469 | 0 | 20.9 | 28 |
| fence north, cut + | deadline | 0.628 | 0.748 | 2.6875 | 0.0 | 75 | 5 | 0.65 | 3527 | 5418 | 5599 | 0 | 20.0 | 27 |
| fence north, cut - | rest | 0.628 | 0.748 | 2.6875 | 0.0 | 75 | 5 | 0.65 | 2844 | 5265 | 5584 | 0 | 18.8 | 28 |
| fence south, base 0 | deadline | 0.779 | 0.888 | 2.71875 | 0.0 | 17 | 1 | 1.60 | 2615 | 4090 | 5927 | 0 | 14.7 | 25 |
| fence south, base + | deadline | 0.779 | 0.888 | 2.71875 | 0.0 | 17 | 1 | 1.60 | 2904 | 4815 | 6186 | 0 | 18.4 | 25 |
| fence south, base - | deadline | 0.779 | 0.888 | 2.71875 | 0.0 | 17 | 1 | 1.60 | 2808 | 4402 | 5066 | 0 | 15.3 | 25 |
| fence south, cut 0 | deadline | 0.779 | 0.888 | 2.75 | 0.0 | 70 | 5 | 1.60 | 3117 | 5190 | 5913 | 0 | 21.1 | 27 |
| fence south, cut + | deadline | 0.779 | 0.888 | 2.71875 | 0.0 | 70 | 5 | 1.60 | 2517 | 5357 | 6694 | 0 | 18.0 | 25 |
| fence south, cut - | deadline | 0.779 | 0.888 | 2.71875 | 0.0 | 70 | 5 | 1.60 | 3103 | 5271 | 5800 | 0 | 20.6 | 27 |
| fine wall ram, base 0 | deadline | 2.658 | 1.981 | 3.28125 | 0.0 | 291 | 5 | 8.75 | 8188 | 24595 | 34876 | 1 | 952.7 | 303 |
| fine wall ram, base + | deadline | 2.658 | 1.497 | 3.40625 | 0.0 | 300 | 3 | 9.00 | 7458 | 23819 | 32679 | 2 | 974.8 | 302 |
| fine wall ram, base - | deadline | 2.659 | 1.913 | 3.3125 | 0.0 | 286 | 4 | 8.73 | 7398 | 21629 | 33419 | 2 | 881.4 | 298 |
| fine wall ram, cut 0 | rest | 2.658 | 1.731 | 3.0 | 0.0 | 741 | 1 | 21.60 | 7579 | 32337 | 47492 | 3 | 134.3 | 741 |
| fine wall ram, cut + | rest | 2.658 | 2.205 | 2.71875 | 0.0 | 741 | 1 | 21.60 | 8022 | 30469 | 45602 | 2 | 130.0 | 741 |
| fine wall ram, cut - | rest | 2.659 | 2.206 | 2.71875 | 0.0 | 741 | 1 | 21.60 | 7556 | 24921 | 44480 | 1 | 122.9 | 741 |
| wall_brick ram, base 0 | deadline | 2.655 | 0.352 | 3.75 | 0.0 | 26 | 2 | 18.89 | 2670 | 4196 | 4688 | 0 | 25.4 | 28 |
| wall_brick ram, base + | deadline | 2.654 | 0.637 | 3.71875 | 0.0 | 23 | 1 | 16.78 | 2748 | 4140 | 6986 | 0 | 33.0 | 25 |
| wall_brick ram, base - | deadline | 2.654 | 0.279 | 3.71875 | 0.0 | 20 | 1 | 13.79 | 2450 | 4282 | 6341 | 0 | 33.8 | 23 |
| wall_brick ram, cut 0 | deadline | 2.654 | 1.024 | 3.4375 | 0.0 | 31 | 1 | 21.60 | 2731 | 4240 | 4302 | 0 | 12.4 | 31 |
| wall_brick ram, cut + | deadline | 2.653 | 0.655 | 4.25 | 0.0 | 31 | 1 | 21.60 | 2683 | 4171 | 5966 | 0 | 14.1 | 31 |
| wall_brick ram, cut - | deadline | 2.655 | 1.143 | 3.59375 | 0.0 | 31 | 1 | 21.60 | 2472 | 4050 | 4444 | 0 | 11.3 | 31 |
| fir creep, base 0 | deadline | 0.516 | -0.187 | 5.0625 | 0.09375 | 37 | 17 | 1.47 | 2671 | 4224 | 6105 | 0 | 28.8 | 5 |
| fir creep, cut 0 | deadline | 0.516 | 0.588 | 2.78125 | 0.0 | 37 | 17 | 1.47 | 2682 | 4348 | 5812 | 0 | 10.6 | 3 |

## Main today, MEASURED at `d0da0963d`

The same recipes and harness, on this bay switched to main. Main's code is R1's base's: between
`ed457c645` and `d0da0963d` only `.agents/` moved. "0 again" is the 0 start run a second time.
Two worst ticks are the machine's: fine wall main 0 again (85.1 ms wall against 16.4 ms of process
CPU, 129 ticks after contact) and wall_brick main 0 (36.0 ms against 2.2 ms).

| run | end | impact m/s | least forward m/s | crossing s | stall s | displaced chunks | largest piece, chunks | opening m2 | tick mean us | p99 us | worst tick us | overruns | bound us a tick | peak awake |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| fine wall ram, main 0 | deadline | 2.656 | 1.560 | 3.40625 | 0.0 | 291 | 2 | 8.82 | 7120 | 21265 | 28646 | 0 | 922.1 | 296 |
| fine wall ram, main 0 again | deadline | 2.658 | 1.517 | 3.46875 | 0.0 | 286 | 2 | 8.65 | 8902 | 32694 | 85085 | 5 | 963.3 | 303 |
| fine wall ram, main + | deadline | 2.658 | 1.567 | 3.40625 | 0.0 | 295 | 5 | 8.84 | 7142 | 22133 | 29603 | 0 | 915.5 | 298 |
| fine wall ram, main - | deadline | 2.656 | 1.584 | 3.40625 | 0.0 | 294 | 2 | 8.85 | 10164 | 31060 | 46954 | 3 | 1051.2 | 294 |
| wall_brick ram, main 0 | deadline | 2.654 | 0.006 | 4.53125 | 0.0 | 21 | 1 | 15.46 | 2891 | 12675 | 35985 | 1 | 37.6 | 23 |
| wall_brick ram, main + | deadline | 2.653 | -0.125 | 4.1875 | 0.15625 | 22 | 2 | 16.06 | 2535 | 6540 | 8970 | 0 | 34.2 | 25 |
| wall_brick ram, main - | deadline | 2.656 | 0.575 | 3.625 | 0.0 | 21 | 1 | 15.64 | 2470 | 4091 | 4824 | 0 | 28.1 | 24 |

## The fix round, MEASURED at `4df8f038d`

The same recipes and harness, once each from the 0 start, on the slice with the fix round's two
commits (the report's Fix round). No run had to wait.

| run | end | impact m/s | least forward m/s | crossing s | stall s | displaced chunks | largest piece, chunks | opening m2 | tick mean us | p99 us | worst tick us | overruns | bound us a tick | peak awake |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| fence north, fix 0 | deadline | 0.628 | 0.748 | 2.6875 | 0.0 | 75 | 5 | 0.65 | 3569 | 5656 | 5839 | 0 | 36.9 | 29 |
| fence south, fix 0 | rest | 0.779 | 0.888 | 2.71875 | 0.0 | 70 | 5 | 1.60 | 3220 | 5636 | 6251 | 0 | 24.9 | 27 |
| fine wall ram, fix 0 | deadline | 2.658 | 1.480 | 3.40625 | 0.0 | 283 | 3 | 8.62 | 7304 | 21531 | 31212 | 0 | 859.4 | 293 |
| fir creep, fix 0 | deadline | 0.516 | -0.035 | 3.90625 | 0.03125 | 37 | 7 | 1.47 | 2863 | 4084 | 5665 | 0 | 16.0 | 17 |

## The law item, MEASURED at `9fca1b71c`

The same recipes and harness, once each from the 0 start, on the lane with the grain seam law (the
report's Fix round, the law item). No run had to wait.

| run | end | impact m/s | least forward m/s | crossing s | stall s | displaced chunks | largest piece, chunks | opening m2 | tick mean us | p99 us | worst tick us | overruns | bound us a tick | peak awake |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| fir creep, law 0 | rest | 0.516 | -0.401 | 3.84375 | 0.1875 | 37 | 11 | 1.47 | 2420 | 4358 | 6444 | 0 | 18.4 | 22 |
| fence south, law 0 | rest | 0.779 | 0.888 | 2.71875 | 0.0 | 70 | 5 | 1.60 | 3048 | 5457 | 5958 | 0 | 24.6 | 27 |

## The fir's trajectories, MEASURED at `6acfc507b` and `d0da0963d`

The fir creep from the three starts (0, +, -: the recipe's approach, then moved 0.5 mm to either
side), on the law tip and on main's code, each built in this bay. Held counts the ticks from
contact until the crossing with forward speed under 0.05 m/s; stall is the harness's, the ticks
from contact on at or under 0. The shedding blocks are the block law's `shed` ways over that
span. No run had to wait. The law's 0 start, run before at contact tick 151 (the table above),
reads the same hold, rebound, crossing, blocks and pieces at 158, where its hull runs the fix
round's 0 start's bit for bit until contact.

| run | contact tick | held s, under 0.05 m/s | stall s, at or under 0 | least forward m/s | crossing s | shedding blocks MN | chunks that leave | largest piece, chunks |
|---|---|---|---|---|---|---|---|---|
| fir creep, law 0 | 158 | 0.3125 | 0.1875 | -0.401 | 3.84375 | 5.2 to 16.0 | 37 | 11 |
| fir creep, law + | 159 | 0 | 0 | 0.074 | 3.96875 | 1.8 to 16.0 | 37 | 11 |
| fir creep, law - | 159 | 0.1562 | 0.09375 | -0.057 | 3.96875 | 4.1 to 14.0 | 37 | 12 |
| fir creep, main 0 | 158 | 0.8438 | 0.09375 | -0.187 | 5.0625 | 16.8 to 44.6 | 37 | 17 |
| fir creep, main + | 158 | 0.8438 | 0.09375 | -0.187 | 5.0625 | 17.8 to 44.6 | 37 | 17 |
| fir creep, main - | 159 | 0.8438 | 0.09375 | -0.187 | 5.0625 | 14.7 to 44.6 | 37 | 17 |
