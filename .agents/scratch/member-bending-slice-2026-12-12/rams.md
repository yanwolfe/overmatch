MEASURED: local rehearsals on this lane's Mac (Apple M4, 10 cores), `scripts/perf/collapse.sh
--target local --rehearsal`, the dev profile, today's track contact, at `00a73fc2f` (this slice).
0, +, -: the recipe's approach, then moved 0.5 mm to either side. Creeps are the recipe's `rest`
contact, rams its `10kmh`. Main's and LANE's rows for the same runs are
`../timber-slice-1-2026-12-11/rams.md`. The fir's minus start ran twice: the first recipe carried
its lateral offset as -1.0354999999999999, which the harness refused as a recipe the server did
not echo; the row is the re-run at -1.0355.

| run | end | impact m/s | least forward m/s | crossing s | stall s | displaced chunks | largest piece, chunks | opening m2 | tick mean us | p99 us | worst tick us | overruns | bound us a tick | peak awake |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| fence north, slice 0 | rest | 0.628 | 0.748 | 2.6875 | 0.0 | 71 | 5 | 0.34 | 3257 | 5862 | 6526 | 0 | 54.7 | 27 |
| fence north, slice + | rest | 0.628 | 0.748 | 2.6875 | 0.0 | 75 | 5 | 0.65 | 2984 | 5807 | 6493 | 0 | 49.5 | 26 |
| fence north, slice - | rest | 0.628 | 0.748 | 2.71875 | 0.0 | 71 | 5 | 0.34 | 3484 | 6786 | 8492 | 0 | 74.2 | 27 |
| fence south, slice 0 | deadline | 0.779 | 0.888 | 2.71875 | 0.0 | 73 | 5 | 1.60 | 3698 | 6328 | 8165 | 0 | 40.7 | 26 |
| fence south, slice + | deadline | 0.779 | 0.888 | 2.75 | 0.0 | 71 | 5 | 1.60 | 3320 | 5076 | 5406 | 0 | 29.9 | 26 |
| fence south, slice - | deadline | 0.779 | 0.888 | 2.71875 | 0.0 | 70 | 5 | 1.60 | 3803 | 6697 | 7307 | 0 | 40.8 | 26 |
| fine wall ram, slice 0 | deadline | 2.657 | 2.434 | 3.09375 | 0.0 | 297 | 3 | 9.02 | 8887 | 31492 | 77681 | 4 | 2637.5 | 304 |
| fine wall ram, slice + | deadline | 2.659 | 1.584 | 3.34375 | 0.0 | 298 | 2 | 9.00 | 8980 | 35420 | 61945 | 6 | 2866.3 | 291 |
| fine wall ram, slice - | deadline | 2.658 | 1.606 | 3.375 | 0.0 | 302 | 3 | 9.13 | 10433 | 35660 | 95807 | 6 | 3454.4 | 311 |
| wall_brick ram, slice 0 | deadline | 2.653 | 1.262 | 3.4375 | 0.0 | 28 | 1 | 20.65 | 3098 | 5357 | 10872 | 0 | 51.1 | 28 |
| wall_brick ram, slice + | deadline | 2.656 | 0.847 | 3.53125 | 0.0 | 25 | 1 | 18.08 | 2884 | 5316 | 5656 | 0 | 58.3 | 26 |
| wall_brick ram, slice - | deadline | 2.653 | 1.042 | 3.46875 | 0.0 | 23 | 1 | 16.81 | 2382 | 3814 | 4083 | 0 | 41.6 | 24 |
| house face ram, slice 0 | deadline | 2.658 | 1.220 | 5.0625 | 0.0 | 53 | 1 | 5.83 | 3469 | 6826 | 9976 | 0 | 125.0 | 51 |
| house face ram, slice + | deadline | 2.658 | 1.778 | 4.78125 | 0.0 | 53 | 2 | 6.68 | 4242 | 7563 | 11522 | 0 | 237.6 | 61 |
| house face ram, slice - | deadline | 2.658 | 0.906 | 5.3125 | 0.0 | 52 | 2 | 5.83 | 3196 | 5702 | 9631 | 0 | 172.6 | 55 |
| hall wall ram, slice 0 | deadline | 2.671 | 0.369 | None | 0.0 | 38 | 1 | 14.60 | 4086 | 10874 | 14794 | 0 | 407.4 | 22 |
| hall wall ram, slice + | deadline | 2.671 | 0.398 | 9.75 | 0.0 | 35 | 1 | 13.59 | 3834 | 10069 | 11156 | 0 | 523.7 | 35 |
| hall wall ram, slice - | deadline | 2.671 | 0.014 | None | 0.0 | 36 | 1 | 14.01 | 4657 | 11459 | 13382 | 0 | 1014.3 | 35 |
| fir creep, slice 0 | deadline | 0.516 | 0.588 | 2.78125 | 0.0 | 37 | 36 | 1.47 | 3107 | 5869 | 6827 | 0 | 18.3 | 2 |
| fir creep, slice + | deadline | 0.516 | 0.585 | 2.8125 | 0.0 | 37 | 36 | 1.47 | 2330 | 4094 | 6611 | 0 | 15.5 | 2 |
| fir creep, slice - | deadline | 0.516 | 0.594 | 2.8125 | 0.0 | 37 | 36 | 1.47 | 3124 | 5971 | 7141 | 0 | 23.1 | 2 |

## The fine wall's impact ticks

MEASURED, from the same runs' `result.json`; main's are LANE's base arm (`ed457c645`). Process CPU
is the server's CPU time over the tick, every thread summed. The block law's stage
(`bound_us`) holds the trim. The largest plug is the largest way that held the hull that tick.

| run | tick from impact | tick ms | process CPU ms | block law ms | structure ms | largest plug leaving, cells at N |
|---|---|---|---|---|---|---|
| main 0 | 0 | 25.2 | 25.6 | 2.0 | 14.5 | 1 at 29849 |
| main 0 | 1 | 34.9 | 52.8 | 16.1 | 9.7 | 71 at 535766 |
| main 0 | 2 | 29.4 | 41.8 | 10.8 | 8.7 | 64 at 2041885 |
| main 0 | 3 | 24.6 | 30.7 | 8.5 | 9.1 | 6 at 344390 |
| main 0 | 4 | 23.1 | 30.3 | 9.3 | 7.9 | 7 at 351318 |
| main + | 0 | 32.4 | 33.9 | 3.2 | 19.6 | 1 at 29849 |
| main + | 1 | 32.7 | 47.8 | 17.4 | 9.2 | 66 at 497143 |
| main + | 2 | 28.6 | 41.2 | 10.9 | 8.2 | 58 at 1880766 |
| main + | 3 | 23.8 | 31.4 | 9.0 | 8.4 | 12 at 481078 |
| main + | 4 | 21.8 | 28.9 | 8.4 | 8.0 | 6 at 63233 |
| main - | 0 | 33.4 | 34.6 | 3.3 | 20.2 | 1 at 29849 |
| main - | 1 | 33.1 | 51.4 | 17.4 | 9.1 | 72 at 527137 |
| main - | 2 | 28.0 | 41.0 | 10.5 | 8.1 | 63 at 2041666 |
| main - | 3 | 21.6 | 29.1 | 8.3 | 7.7 | 6 at 344390 |
| main - | 4 | 21.5 | 28.3 | 8.0 | 7.6 | 7 at 215739 |
| slice 0 | 0 | 27.4 | 27.5 | 2.6 | 15.9 | 1 at 29956 |
| slice 0 | 1 | 70.8 | 397.8 | 55.9 | 8.8 | 71 at 202418 |
| slice 0 | 2 | 77.7 | 399.4 | 58.7 | 8.0 | 64 at 298735 |
| slice 0 | 3 | 31.1 | 39.2 | 17.8 | 7.5 | 6 at 344101 |
| slice 0 | 4 | 21.1 | 27.8 | 8.5 | 7.5 | 8 at 223511 |
| slice + | 0 | 21.5 | 22.0 | 1.7 | 13.1 | 1 at 29956 |
| slice + | 1 | 61.9 | 296.6 | 47.5 | 9.6 | 52 at 309061 |
| slice + | 2 | 60.6 | 330.1 | 43.2 | 8.0 | 39 at 183332 |
| slice + | 3 | 45.0 | 225.1 | 31.1 | 7.9 | 18 at 611605 |
| slice + | 4 | 21.0 | 29.9 | 8.3 | 8.0 | 8 at 87838 |
| slice - | 0 | 41.6 | 42.4 | 4.7 | 24.5 | 1 at 29956 |
| slice - | 1 | 95.8 | 461.2 | 76.4 | 10.0 | 72 at 203424 |
| slice - | 2 | 83.0 | 446.4 | 60.8 | 8.6 | 63 at 298534 |
| slice - | 3 | 34.4 | 43.9 | 18.8 | 8.6 | 7 at 215374 |
| slice - | 4 | 23.9 | 33.2 | 9.1 | 8.5 | 7 at 350000 |
