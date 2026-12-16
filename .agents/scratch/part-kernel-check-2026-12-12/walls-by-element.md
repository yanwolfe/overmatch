# Each wall's elements inside its F3 kernel at rest, 2026-12-12

Subject: the game's building destruction model, game state only. MEASURED: the same run as
`at-rest-f3.md`. For each component of several elements, each element's worst tension ratio over
the joints inside it, and over every joint touching it (its element lines included), read from
the one wall kernel. The four hall `gable_0` rows reproduce the "gable" column of
`../hall-gable-at-rest-2026-12-12.md`'s table.

| construction | component | element | worst tension ratio inside it | worst tension ratio of joints touching it |
|---|---|---|---|---|
| hall_1 | east | east/pier_0 | 0.020 (j6) | 0.025 (j2) |
| hall_1 | east | east/sill_0 | 0.023 (j22) | 0.023 (j22) |
| hall_1 | east | east/lintel_0 | - | 0.025 (j2) |
| hall_1 | east | east/pier_1 | 0.054 (j145) | 0.054 (j145) |
| hall_1 | east | east/sill_1 | - | 0.005 (j49) |
| hall_1 | east | east/lintel_1 | - | 0.009 (j178) |
| hall_1 | east | east/pier_2 | 0.012 (j191) | 0.012 (j191) |
| hall_1 | west | west/pier_0 | 0.020 (j198) | 0.027 (j203) |
| hall_1 | west | west/sill_0 | - | 0.008 (j200) |
| hall_1 | west | west/lintel_0 | 0.001 (j215) | 0.027 (j203) |
| hall_1 | west | west/pier_1 | 0.043 (j327) | 0.043 (j327) |
| hall_1 | west | west/sill_1 | - | 0.012 (j237) |
| hall_1 | west | west/lintel_1 | 0.022 (j376) | 0.022 (j376) |
| hall_1 | west | west/pier_2 | 0.020 (j394) | 0.020 (j394) |
| hall_1 | north | north/pier_0 | 0.036 (j423) | 0.036 (j423) |
| hall_1 | north | north/lintel_0 | 0.032 (j469) | 0.032 (j469) |
| hall_1 | north | north/pier_1 | 0.034 (j479) | 0.034 (j479) |
| hall_1 | north | north/gable_0 | 0.012 (j544) | 0.032 (j472) |
| hall_1 | north | north/gable_1 | - | 0.004 (j562) |
| hall_1 | north | north/gable_2 | - | 0.014 (j563) |
| hall_1 | south | south/pier_0 | 0.037 (j620) | 0.037 (j620) |
| hall_1 | south | south/lintel_0 | 0.053 (j645) | 0.053 (j645) |
| hall_1 | south | south/pier_1 | 0.034 (j708) | 0.034 (j708) |
| hall_1 | south | south/gable_0 | 0.021 (j717) | 0.021 (j717) |
| hall_1 | south | south/gable_1 | - | 0.014 (j736) |
| hall_1 | south | south/gable_2 | - | -0.004 (j719) |
| hall_1 | inner_north | inner_north/pier_0 | 0.034 (j747) | 0.034 (j747) |
| hall_1 | inner_north | inner_north/lintel_0 | 0.066 (j808) | 0.066 (j808) |
| hall_1 | inner_north | inner_north/pier_1 | 0.042 (j818) | 0.042 (j818) |
| hall_1 | inner_north | inner_north/gable_0 | 0.021 (j881) | 0.029 (j814) |
| hall_1 | inner_north | inner_north/gable_1 | - | 0.004 (j892) |
| hall_1 | inner_north | inner_north/gable_2 | - | -0.001 (j893) |
| hall_1 | inner_south | inner_south/pier_0 | 0.023 (j913) | 0.023 (j913) |
| hall_1 | inner_south | inner_south/lintel_0 | 0.072 (j963) | 0.072 (j963) |
| hall_1 | inner_south | inner_south/pier_1 | 0.032 (j1017) | 0.032 (j1017) |
| hall_1 | inner_south | inner_south/gable_0 | 0.014 (j1050) | 0.014 (j1050) |
| hall_1 | inner_south | inner_south/gable_1 | - | 0.004 (j1057) |
| hall_1 | inner_south | inner_south/gable_2 | - | -0.001 (j1052) |
| house_1 | east | east/pier_0 | -0.019 (j1) | 0.017 (j9) |
| house_1 | east | east/sill_0 | -0.002 (j12) | 0.008 (j15) |
| house_1 | east | east/lintel_0 | - | 0.017 (j9) |
| house_1 | east | east/pier_1 | -0.057 (j18) | 0.016 (j16) |
| house_1 | east | east/lintel_1 | - | 0.013 (j20) |
| house_1 | east | east/pier_2 | - | 0.022 (j26) |
| house_1 | east | east/sill_2 | - | 0.008 (j28) |
| house_1 | east | east/lintel_2 | - | 0.024 (j30) |
| house_1 | east | east/pier_3 | 0.013 (j42) | 0.024 (j30) |
| house_1 | west | west/pier_0 | -0.026 (j48) | 0.008 (j49) |
| house_1 | west | west/sill_0 | 0.005 (j59) | 0.005 (j59) |
| house_1 | west | west/lintel_0 | - | 0.011 (j61) |
| house_1 | west | west/pier_1 | 0.002 (j67) | 0.019 (j69) |
| house_1 | west | west/sill_1 | - | 0.005 (j72) |
| house_1 | west | west/lintel_1 | - | 0.024 (j74) |
| house_1 | west | west/pier_2 | 0.020 (j84) | 0.024 (j74) |
| house_1 | north | north/pier_0 | 0.022 (j109) | 0.022 (j109) |
| house_1 | north | north/sill_0 | 0.016 (j115) | 0.016 (j115) |
| house_1 | north | north/lintel_0 | - | 0.016 (j119) |
| house_1 | north | north/pier_1 | 0.012 (j126) | 0.016 (j119) |
| house_1 | north | north/gable | 0.026 (j140) | 0.026 (j140) |
| house_1 | south | south/pier_0 | -0.009 (j169) | 0.026 (j170) |
| house_1 | south | south/sill_0 | - | 0.026 (j170) |
| house_1 | south | south/lintel_0 | - | 0.021 (j174) |
| house_1 | south | south/pier_1 | 0.008 (j181) | 0.021 (j174) |
| house_1 | south | south/gable | 0.028 (j200) | 0.028 (j200) |
