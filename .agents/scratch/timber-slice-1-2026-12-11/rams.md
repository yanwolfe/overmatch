MEASURED: local rehearsals on this lane's Mac (Apple M4, 10 cores), `scripts/perf/collapse.sh --target local --rehearsal`, today's track contact. base: `ed457c645`; cut: this lane. 0, +, -: the recipe's approach, then moved 0.5 mm to either side. Creeps are the recipe's `rest` contact, rams its `10kmh`.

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
| fine wall creep, base 0 | deadline | 0.295 | -0.180 | 5.53125 | 0.625 | 299 | 2 | 8.90 | 7762 | 20997 | 23248 | 0 | 1292.9 | 323 |
| fine wall creep, base + | deadline | 0.295 | -0.184 | 5.46875 | 0.59375 | 297 | 4 | 8.94 | 8133 | 21374 | 30412 | 0 | 1385.9 | 320 |
| fine wall creep, base - | deadline | 0.295 | -0.191 | 5.53125 | 0.5 | 296 | 3 | 8.92 | 7972 | 21584 | 23674 | 0 | 1356.8 | 317 |
| fine wall creep, cut 0 | deadline | 0.295 | -0.186 | 5.5625 | 0.6875 | 292 | 17 | 8.80 | 8273 | 24004 | 30312 | 0 | 1707.8 | 292 |
| fine wall creep, cut + | deadline | 0.295 | -0.152 | 4.75 | 0.34375 | 305 | 4 | 9.21 | 8029 | 21380 | 31342 | 1 | 1385.6 | 330 |
| fine wall creep, cut - | deadline | 0.295 | -0.163 | 4.84375 | 0.40625 | 295 | 2 | 8.92 | 7880 | 23242 | 31610 | 1 | 1399.8 | 315 |
| wall_brick ram, base 0 | deadline | 2.655 | 0.352 | 3.75 | 0.0 | 26 | 2 | 18.89 | 2670 | 4196 | 4688 | 0 | 25.4 | 28 |
| wall_brick ram, base + | deadline | 2.654 | 0.637 | 3.71875 | 0.0 | 23 | 1 | 16.78 | 2748 | 4140 | 6986 | 0 | 33.0 | 25 |
| wall_brick ram, base - | deadline | 2.654 | 0.279 | 3.71875 | 0.0 | 20 | 1 | 13.79 | 2450 | 4282 | 6341 | 0 | 33.8 | 23 |
| wall_brick ram, cut 0 | deadline | 2.654 | 1.024 | 3.4375 | 0.0 | 31 | 1 | 21.60 | 2731 | 4240 | 4302 | 0 | 12.4 | 31 |
| wall_brick ram, cut + | deadline | 2.653 | 0.655 | 4.25 | 0.0 | 31 | 1 | 21.60 | 2683 | 4171 | 5966 | 0 | 14.1 | 31 |
| wall_brick ram, cut - | deadline | 2.655 | 1.143 | 3.59375 | 0.0 | 31 | 1 | 21.60 | 2472 | 4050 | 4444 | 0 | 11.3 | 31 |
| house face ram, base 0 | deadline | 2.659 | 1.692 | 4.84375 | 0.0 | 51 | 3 | 5.83 | 3376 | 5255 | 5933 | 0 | 72.6 | 55 |
| house face ram, base + | deadline | 2.658 | 1.806 | 4.625 | 0.0 | 56 | 2 | 7.58 | 3896 | 5777 | 6109 | 0 | 116.2 | 65 |
| house face ram, base - | deadline | 2.658 | 1.424 | 4.75 | 0.0 | 54 | 2 | 5.83 | 3275 | 5652 | 8485 | 0 | 63.0 | 53 |
| house face ram, cut 0 | deadline | 2.658 | 1.260 | 5.0 | 0.0 | 54 | 2 | 5.83 | 3650 | 5892 | 9857 | 0 | 107.5 | 55 |
| house face ram, cut + | deadline | 2.658 | 1.892 | 4.65625 | 0.0 | 53 | 1 | 5.83 | 3049 | 5554 | 8763 | 0 | 85.9 | 52 |
| house face ram, cut - | deadline | 2.658 | 1.947 | 4.65625 | 0.0 | 53 | 2 | 5.83 | 3255 | 5715 | 8785 | 0 | 91.6 | 52 |
| hall wall ram, base 0 | deadline | 2.671 | 0.557 | 9.875 | 0.0 | 39 | 1 | 14.60 | 4676 | 9027 | 11023 | 0 | 642.7 | 57 |
| hall wall ram, base + | deadline | 2.670 | -0.078 | None | 0.03125 | 37 | 1 | 13.12 | 3535 | 9553 | 14462 | 0 | 163.4 | 23 |
| hall wall ram, base - | deadline | 2.669 | 0.087 | None | 0.0 | 36 | 1 | 14.05 | 3594 | 10918 | 12349 | 0 | 225.5 | 25 |
| hall wall ram, cut 0 | deadline | 2.668 | 0.008 | None | 0.0 | 36 | 2 | 14.63 | 3983 | 10996 | 14381 | 0 | 496.9 | 24 |
| hall wall ram, cut + | deadline | 2.669 | 0.511 | 9.84375 | 0.0 | 37 | 1 | 14.05 | 3845 | 10802 | 13689 | 0 | 408.9 | 27 |
| hall wall ram, cut - | deadline | 2.669 | 0.187 | None | 0.0 | 37 | 2 | 13.19 | 3880 | 10948 | 12646 | 0 | 388.0 | 24 |
| fir creep, base 0 | deadline | 0.516 | -0.187 | 5.0625 | 0.09375 | 37 | 17 | 1.47 | 2671 | 4224 | 6105 | 0 | 28.8 | 5 |
| fir creep, cut 0 | deadline | 0.516 | 0.588 | 2.78125 | 0.0 | 37 | 17 | 1.47 | 2682 | 4348 | 5812 | 0 | 10.6 | 3 |
| fir ram, base 0 | deadline | 2.638 | 1.980 | 2.96875 | 0.0 | 37 | 17 | 1.47 | 2664 | 4111 | 6403 | 0 | 15.3 | 13 |
| fir ram, cut 0 | deadline | 2.638 | 2.288 | 2.71875 | 0.0 | 37 | 17 | 1.47 | 2688 | 4467 | 6945 | 0 | 10.2 | 6 |
