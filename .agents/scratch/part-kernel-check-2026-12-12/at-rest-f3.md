# Every component at rest under F3 (arm 1), 2026-12-12

Subject: the game's building destruction model, game state only. MEASURED: one run on `460b17597`
of a throwaway test, not kept (`../part-kernel-check-2026-12-12.md`, section 2). Each set is the
standing, unburied chunks of one component that touching seams join, held under the loads its
attachments hand it in the at-rest part field. `sets`: the component's sets; `elements`: those
with chunks in the set; `loose`: joints a mechanism parted; `failures`: `Kernel::hold`'s, as
joint, cause, demand/capacity in Pa. A ratio is a bonded edge's demand over its capacity as the
kernel judges it (tension over tensile strength; shear over cohesion plus friction on the face's
compression); past 1 it cracks. A one-chunk set has no bond to judge (`-`).

| construction | component | sets | elements | chunks | unknowns | factor.ops | loose | failures | worst tension ratio (joint) | worst shear ratio (joint) |
|---|---|---|---|---|---|---|---|---|---|---|
| fir_1 | trunk | 1 | 1 | 37 | 222 | 401165 | 0 | - | 0.000 (j77) | 0.003 (j127) |
| hall_1 | east | 1 | 7 | 64 | 384 | 545084 | 0 | - | 0.054 (j145) | 0.222 (j49) |
| hall_1 | west | 1 | 7 | 67 | 402 | 591863 | 0 | - | 0.043 (j327) | 0.158 (j373) |
| hall_1 | north | 1 | 6 | 64 | 384 | 557288 | 0 | - | 0.036 (j423) | 0.173 (j399) |
| hall_1 | south | 1 | 6 | 64 | 384 | 630404 | 0 | - | 0.053 (j645) | 0.323 (j613) |
| hall_1 | inner_north | 1 | 6 | 57 | 342 | 454641 | 0 | - | 0.066 (j808) | 0.460 (j809) |
| hall_1 | inner_south | 1 | 6 | 61 | 366 | 547697 | 0 | - | 0.072 (j963) | 0.360 (j964) |
| hall_1 | east/plate | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/plate | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/rafter_0 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/rafter_0 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/rafter_1 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/rafter_1 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/rafter_2 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/rafter_2 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/rafter_3 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/rafter_3 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/rafter_4 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/rafter_4 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/rafter_5 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/rafter_5 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/rafter_6 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/rafter_6 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/rafter_7 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/rafter_7 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/rafter_8 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/rafter_8 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/rafter_9 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/rafter_9 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/rafter_10 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/rafter_10 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/rafter_11 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/rafter_11 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/rafter_12 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/rafter_12 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/rafter_13 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/rafter_13 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/rafter_14 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/rafter_14 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/rafter_15 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/rafter_15 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/rafter_16 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/rafter_16 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | ridge_0 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | ridge_1 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | ridge_2 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/board_0 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/board_1 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/board_2 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/board_3 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/board_4 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/board_5 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/board_6 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/board_7 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/board_8 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/board_9 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/board_10 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/board_11 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/board_12 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/board_13 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/board_14 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | east/board_15 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/board_0 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/board_1 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/board_2 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/board_3 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/board_4 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/board_5 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/board_6 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/board_7 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/board_8 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/board_9 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/board_10 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/board_11 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/board_12 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/board_13 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/board_14 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| hall_1 | west/board_15 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | east | 1 | 9 | 18 | 108 | 56034 | 0 | - | 0.024 (j30) | 0.106 (j3) |
| house_1 | west | 1 | 7 | 20 | 120 | 67840 | 0 | - | 0.024 (j74) | 0.134 (j71) |
| house_1 | north | 1 | 5 | 20 | 120 | 108088 | 0 | - | 0.026 (j140) | 0.169 (j97) |
| house_1 | south | 1 | 5 | 13 | 78 | 53321 | 0 | - | 0.028 (j200) | 0.196 (j175) |
| house_1 | east/plate | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | west/plate | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | east/board_0 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | east/board_1 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | east/board_2 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | east/board_3 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | east/board_4 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | east/board_5 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | east/board_6 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | east/board_7 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | east/board_8 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | east/board_9 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | east/board_10 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | east/board_11 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | east/board_12 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | west/board_0 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | west/board_1 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | west/board_2 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | west/board_3 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | west/board_4 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | west/board_5 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | west/board_6 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | west/board_7 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | west/board_8 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | west/board_9 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | west/board_10 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | west/board_11 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| house_1 | west/board_12 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_boards | plinth | 1 | 1 | 7 | 42 | 10055 | 0 | - | 0.001 (j1) | 0.007 (j7) |
| wall_boards | sill | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_boards | post_0 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_boards | post_1 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_boards | post_2 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_boards | post_3 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_boards | post_4 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_boards | board_0 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_boards | board_1 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_boards | board_2 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_boards | board_3 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_boards | board_4 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_boards | board_5 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_boards | board_6 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_boards | board_7 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_boards | board_8 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_boards | board_9 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_boards | board_10 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_boards | board_11 | 1 | 1 | 1 | 0 | 0 | 0 | - | - | - |
| wall_brick | leaf | 1 | 1 | 31 | 186 | 255299 | 0 | - | 0.019 (j51) | 0.078 (j35) |
| wall_brick_coarse | leaf | 1 | 1 | 6 | 36 | 10758 | 0 | - | 0.004 (j0) | 0.035 (j4) |
| wall_brick_corner | run | 1 | 1 | 15 | 90 | 78195 | 0 | - | 0.022 (j13) | 0.100 (j12) |
| wall_brick_corner | return | 1 | 1 | 18 | 108 | 115506 | 0 | - | 0.008 (j48) | 0.092 (j77) |
| wall_brick_double | leaf_north | 1 | 1 | 38 | 228 | 265570 | 0 | - | 0.019 (j95) | 0.114 (j21) |
| wall_brick_double | leaf_south | 1 | 1 | 27 | 162 | 147987 | 0 | - | 0.015 (j243) | 0.075 (j218) |
| wall_brick_fine | leaf | 1 | 1 | 742 | 4452 | 46582430 | 0 | - | 0.038 (j675) | 0.113 (j540) |
| wall_brick_long | leaf | 1 | 1 | 50 | 300 | 390298 | 0 | - | 0.016 (j70) | 0.103 (j37) |
