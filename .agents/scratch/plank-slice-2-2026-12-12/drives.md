# Plank slice 2: drives (#436), game state only

MEASURED: `scripts/perf/collapse.sh --target local --rehearsal --ram RECIPE --contact CONTACT`, the
server and one client on one 10-core Apple M4 in a dev build, run one at a time. Five drives:
fence north (`ram-wall-boards.json`, `rest`), fence south (the same, heading 0°), fine wall ram
(`ram-wall-fine.json`, `10kmh`), wall_brick ram (`ram-wall-brick.json`, `10kmh`) and fir creep
(`ram-fir.json`, `rest`), each from its recipe's start (0) and from that start moved 0.5 mm either
way across the heading (+, -). Arms: main at `1e1c7822d`, the slice at `2d1d48c77`.

The fields are the harness's (`definitions` in each run's result): the least forward speed is
from the contact tick on; displaced chunks are those no longer in place (moved over 0.1 m, or no
longer carried); the opening is the struck panel's face area over those chunks; the largest piece
is the loose piece carrying the most chunks at the capture's end; overruns are window ticks over
the 31.25 ms tick. Landings, passes and operations are the landing law's counters summed over the
window, from the contact tick to the capture's end (operations a DERIVED count); crumble ms is the
landing system's wall time summed over the window, and its worst tick. Times are local wall
times, never a hosted price.

| drive | arm | start | end | impact m/s | least forward m/s | crossing s | stall s | displaced chunks | largest piece, chunks | opening m² | tick mean µs | tick p99 µs | worst tick µs | overruns | peak awake | landings | landing passes | landing operations | crumble ms | worst crumble tick ms |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| fence north | main | 0 | deadline | 0.628 | 0.748 | 2.69 | 0.00 | 75 | 5 | 0.65 | 3,361 | 5,175 | 9,594 | 0 | 29 | 818 | 822 | 370,784 | 23.1 | 0.26 |
| fence north | main | + | rest | 0.628 | 0.748 | 2.69 | 0.00 | 72 | 5 | 0.34 | 3,410 | 5,907 | 6,588 | 0 | 27 | 629 | 632 | 403,212 | 15.1 | 0.29 |
| fence north | main | - | deadline | 0.628 | 0.748 | 2.69 | 0.00 | 72 | 5 | 0.65 | 2,790 | 5,066 | 7,299 | 0 | 28 | 675 | 679 | 309,997 | 14.2 | 0.29 |
| fence north | slice | 0 | rest | 0.628 | 0.748 | 2.69 | 0.00 | 72 | 5 | 0.34 | 3,357 | 5,995 | 6,378 | 0 | 27 | 626 | 638 | 1,244,256 | 26.2 | 0.58 |
| fence north | slice | + | rest | 0.628 | 0.748 | 2.69 | 0.00 | 73 | 5 | 0.34 | 3,199 | 5,637 | 5,744 | 0 | 27 | 779 | 791 | 1,375,145 | 27.4 | 0.59 |
| fence north | slice | - | rest | 0.628 | 0.748 | 2.69 | 0.00 | 74 | 5 | 0.34 | 3,072 | 5,795 | 5,959 | 0 | 26 | 595 | 606 | 1,153,400 | 21.3 | 0.65 |
| fence south | main | 0 | rest | 0.779 | 0.888 | 2.72 | 0.00 | 70 | 5 | 1.60 | 3,202 | 5,607 | 5,716 | 0 | 27 | 612 | 615 | 456,580 | 16.6 | 0.26 |
| fence south | main | + | deadline | 0.779 | 0.888 | 2.75 | 0.00 | 70 | 5 | 1.60 | 3,325 | 5,313 | 6,141 | 0 | 26 | 483 | 486 | 319,967 | 15.9 | 0.29 |
| fence south | main | - | deadline | 0.779 | 0.888 | 2.72 | 0.00 | 71 | 5 | 1.60 | 3,170 | 5,316 | 6,161 | 0 | 27 | 455 | 458 | 331,026 | 13.8 | 0.26 |
| fence south | slice | 0 | deadline | 0.779 | 0.888 | 2.72 | 0.00 | 71 | 5 | 1.60 | 3,071 | 5,574 | 6,340 | 0 | 27 | 582 | 589 | 1,032,697 | 21.3 | 0.52 |
| fence south | slice | + | deadline | 0.779 | 0.888 | 2.72 | 0.00 | 71 | 5 | 1.60 | 2,887 | 5,012 | 5,254 | 0 | 27 | 536 | 544 | 1,079,091 | 19.3 | 0.55 |
| fence south | slice | - | rest | 0.779 | 0.888 | 2.75 | 0.00 | 70 | 5 | 1.60 | 3,361 | 5,485 | 6,055 | 0 | 26 | 810 | 821 | 1,583,051 | 29.7 | 0.61 |
| fine wall ram | main | 0 | deadline | 2.658 | 1.500 | 3.47 | 0.00 | 297 | 3 | 8.90 | 7,343 | 21,412 | 28,461 | 0 | 310 | 5127 | 5228 | 789,649 | 61.6 | 1.15 |
| fine wall ram | main | + | deadline | 2.659 | 1.547 | 3.38 | 0.00 | 291 | 3 | 8.79 | 7,320 | 21,811 | 34,885 | 1 | 303 | 5027 | 5109 | 749,280 | 60.0 | 1.18 |
| fine wall ram | main | - | deadline | 2.659 | 1.524 | 3.38 | 0.00 | 289 | 2 | 8.73 | 7,441 | 20,863 | 31,302 | 1 | 306 | 4809 | 4902 | 717,070 | 62.7 | 1.19 |
| fine wall ram | slice | 0 | deadline | 2.658 | 1.454 | 3.44 | 0.00 | 302 | 2 | 9.08 | 7,746 | 22,246 | 38,504 | 2 | 298 | 5073 | 5250 | 2,884,769 | 94.7 | 2.36 |
| fine wall ram | slice | + | deadline | 2.658 | 2.245 | 3.03 | 0.00 | 291 | 4 | 8.77 | 6,969 | 21,967 | 28,534 | 0 | 313 | 4614 | 4831 | 3,489,609 | 92.2 | 2.79 |
| fine wall ram | slice | - | deadline | 2.659 | 1.507 | 3.50 | 0.00 | 308 | 3 | 9.21 | 7,627 | 22,405 | 36,442 | 1 | 315 | 5442 | 5648 | 4,202,062 | 100.4 | 2.33 |
| wall_brick ram | main | 0 | deadline | 2.654 | 0.775 | 3.91 | 0.00 | 22 | 1 | 16.03 | 2,595 | 4,053 | 4,730 | 0 | 23 | 575 | 588 | 12,829 | 11.6 | 0.18 |
| wall_brick ram | main | + | deadline | 2.656 | 0.336 | 3.38 | 0.00 | 26 | 1 | 19.38 | 2,619 | 4,349 | 5,371 | 0 | 27 | 439 | 453 | 56,122 | 10.7 | 0.35 |
| wall_brick ram | main | - | deadline | 2.654 | 0.509 | 4.06 | 0.00 | 25 | 1 | 18.08 | 2,619 | 4,237 | 5,471 | 0 | 25 | 500 | 511 | 17,781 | 9.8 | 0.18 |
| wall_brick ram | slice | 0 | deadline | 2.655 | 0.614 | 3.62 | 0.00 | 22 | 1 | 15.73 | 2,521 | 4,219 | 5,510 | 0 | 24 | 513 | 536 | 31,357 | 14.9 | 0.37 |
| wall_brick ram | slice | + | deadline | 2.653 | 0.476 | 4.00 | 0.00 | 20 | 3 | 14.45 | 2,541 | 3,959 | 4,387 | 0 | 23 | 563 | 576 | 15,461 | 14.9 | 0.24 |
| wall_brick ram | slice | - | deadline | 2.654 | 0.036 | 3.88 | 0.00 | 21 | 1 | 15.34 | 2,601 | 4,178 | 5,938 | 0 | 21 | 508 | 523 | 31,230 | 14.3 | 0.30 |
| fir creep | main | 0 | rest | 0.516 | -0.401 | 3.84 | 0.19 | 37 | 11 | 1.47 | 2,578 | 4,368 | 5,908 | 0 | 22 | 357 | 370 | 8,066,668 | 22.7 | 1.05 |
| fir creep | main | + | rest | 0.516 | 0.074 | 3.97 | 0.00 | 37 | 11 | 1.47 | 2,591 | 4,011 | 6,010 | 0 | 8 | 164 | 174 | 6,873,539 | 18.7 | 0.49 |
| fir creep | main | - | rest | 0.516 | -0.057 | 3.97 | 0.09 | 37 | 12 | 1.47 | 2,699 | 3,917 | 6,055 | 0 | 7 | 204 | 209 | 10,352,828 | 23.1 | 0.58 |
| fir creep | slice | 0 | rest | 0.516 | -0.401 | 3.84 | 0.19 | 37 | 12 | 1.47 | 2,540 | 4,236 | 5,745 | 0 | 6 | 177 | 208 | 12,454,591 | 30.7 | 1.64 |
| fir creep | slice | + | rest | 0.516 | 0.074 | 3.97 | 0.00 | 37 | 12 | 1.47 | 2,523 | 4,051 | 4,583 | 0 | 6 | 143 | 160 | 9,429,255 | 25.7 | 0.88 |
| fir creep | slice | - | rest | 0.516 | -0.057 | 3.97 | 0.09 | 37 | 20 | 1.47 | 2,522 | 4,245 | 5,071 | 0 | 4 | 164 | 172 | 14,183,350 | 29.0 | 1.12 |
