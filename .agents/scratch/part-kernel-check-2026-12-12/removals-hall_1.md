# Each unburied brick chunk removed alone (arm 4), 2026-12-12

Subject: the game's building destruction model, game state only. MEASURED: one run on
`460b17597` of a throwaway test, not kept (`../part-kernel-check-2026-12-12.md`, section 6). The
chunk is removed from the design at rest; the part law's tick runs as `Assessment::advance` runs
it (`rebuild`, then `settle`); then the first pass of `holes` beside the hole, under both
boundaries on the same field and state. A row the part law answers first is `deferred`: the hole
waits a tick, alike under both. `failures` counts distinct joints; `joints` lists each as joint,
cause, demand/capacity in Pa.

| chunk | element | today: failures | today: separated | today: joints | F3: failures | F3: separated | F3: joints | class |
|---|---|---|---|---|---|---|---|---|
| 0 | east/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 1 | east/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 2 | east/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 3 | east/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 4 | east/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 5 | east/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 6 | east/sill_0 | 0 | 0 | - | 0 | 0 | - | same |
| 7 | east/sill_0 | 0 | 0 | - | 0 | 0 | - | same |
| 8 | east/sill_0 | 0 | 0 | - | 0 | 0 | - | same |
| 9 | east/lintel_0 | 0 | 0 | - | 0 | 0 | - | same |
| 10 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 11 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 12 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 13 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 14 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 15 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 16 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 17 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 18 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 19 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 20 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 21 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 22 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 23 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 24 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 25 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 26 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 27 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 28 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 29 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 30 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 31 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 32 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 33 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 34 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 35 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 36 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 37 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 38 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 39 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 40 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 41 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 42 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 43 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 44 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 45 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 46 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 47 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 48 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 49 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 50 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 51 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 52 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 53 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 54 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 55 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 56 | east/sill_1 | 0 | 0 | - | 0 | 0 | - | same |
| 57 | east/lintel_1 | 0 | 0 | - | 0 | 0 | - | same |
| 58 | east/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 59 | east/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 60 | east/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 61 | east/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 62 | east/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 63 | east/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 64 | west/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 65 | west/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 66 | west/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 67 | west/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 68 | west/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 69 | west/sill_0 | 0 | 0 | - | 0 | 0 | - | same |
| 70 | west/lintel_0 | 0 | 0 | - | 0 | 0 | - | same |
| 71 | west/lintel_0 | 0 | 0 | - | 0 | 0 | - | same |
| 72 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 73 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 74 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 75 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 76 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 77 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 78 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 79 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 80 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 81 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 82 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 83 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 84 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 85 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 86 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 87 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 88 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 89 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 90 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 91 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 92 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 93 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 94 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 95 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 96 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 97 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 98 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 99 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 100 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 101 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 102 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 103 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 104 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 105 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 106 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 107 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 108 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 109 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 110 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 111 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 112 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 113 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 114 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 115 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 116 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 117 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 118 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 119 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 120 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 121 | west/sill_1 | 0 | 0 | - | 0 | 0 | - | same |
| 122 | west/lintel_1 | 0 | 0 | - | 0 | 0 | - | same |
| 123 | west/lintel_1 | 0 | 0 | - | 0 | 0 | - | same |
| 124 | west/lintel_1 | 0 | 0 | - | 0 | 0 | - | same |
| 125 | west/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 126 | west/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 127 | west/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 128 | west/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 129 | west/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 130 | west/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 131 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 132 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 133 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 134 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 135 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 136 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 137 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 138 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 139 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 140 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 141 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 142 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 143 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 144 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 145 | north/pier_0 | 1 | 1 | j451 Tension 2540932/690000 | 0 | 0 | - | F3 holds where today cracks |
| 146 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 147 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 148 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 149 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 150 | north/pier_0 | 1 | 1 | j544 Tension 849342/690000 | 0 | 0 | - | F3 holds where today cracks |
| 151 | north/pier_0 | 1 | 1 | j544 Tension 702552/690000 | 0 | 0 | - | F3 holds where today cracks |
| 152 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 153 | north/pier_0 | 1 | 0 | j554 Tension 716486/690000 | 0 | 0 | - | F3 holds where today cracks |
| 154 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 155 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 158 | north/lintel_0 | 0 | 0 | - | 0 | 0 | - | same |
| 159 | north/lintel_0 | 0 | 0 | - | 0 | 0 | - | same |
| 160 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 161 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 162 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 163 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 164 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 165 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 166 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 167 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 168 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 169 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 170 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 171 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 172 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 173 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 174 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 175 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 176 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 177 | north/pier_1 | 1 | 1 | j544 Tension 746963/690000 | 0 | 0 | - | F3 holds where today cracks |
| 178 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 179 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 180 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 181 | north/pier_1 | 2 | 2 | j531 Tension 698667/690000, j544 Tension 732841/690000 | 0 | 0 | - | F3 holds where today cracks |
| 182 | north/gable_0 | 4 | 2 | j537 Tension 1347708/690000, j539 Tension 964137/690000, j540 Tension 925525/690000, j544 Tension 694916/690000 | 0 | 0 | - | F3 holds where today cracks |
| 183 | north/gable_0 | part law first: j567 LiftForce 0/0 | | | | | | deferred |
| 184 | north/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 185 | north/gable_0 | 3 | 2 | j531 Tension 3261854/690000, j533 Tension 2987114/690000, j542 Tension 778242/690000 | 0 | 0 | - | F3 holds where today cracks |
| 186 | north/gable_0 | 2 | 1 | j540 Tension 1273133/690000, j545 Tension 2036245/690000 | 0 | 0 | - | F3 holds where today cracks |
| 187 | north/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 188 | north/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 189 | north/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 190 | north/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 191 | north/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 192 | north/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 193 | north/gable_0 | 2 | 1 | j533 Tension 1921238/690000, j542 Tension 1197344/690000 | 0 | 0 | - | F3 holds where today cracks |
| 194 | north/gable_0 | part law first: j565 Tip 0/0 | | | | | | deferred |
| 195 | north/gable_1 | 0 | 0 | - | 0 | 0 | - | same |
| 196 | north/gable_2 | 0 | 0 | - | 0 | 0 | - | same |
| 197 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 198 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 199 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 200 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 201 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 202 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 203 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 204 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 205 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 206 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 207 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 208 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 209 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 210 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 211 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 212 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 213 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 214 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 215 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 216 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 217 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 218 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 219 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 220 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 221 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 224 | south/lintel_0 | 0 | 0 | - | 0 | 0 | - | same |
| 225 | south/lintel_0 | 0 | 0 | - | 0 | 0 | - | same |
| 226 | south/lintel_0 | 1 | 0 | j645 Tension 754017/690000 | 0 | 0 | - | F3 holds where today cracks |
| 227 | south/lintel_0 | 0 | 0 | - | 0 | 0 | - | same |
| 228 | south/pier_1 | 2 | 2 | j735 Tension 733464/690000, j738 Tension 792296/690000 | 0 | 0 | - | F3 holds where today cracks |
| 229 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 230 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 231 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 232 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 233 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 234 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 235 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 236 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 237 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 238 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 239 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 240 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 241 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 242 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 243 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 244 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 245 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 246 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 247 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 249 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 250 | south/gable_0 | 2 | 1 | j728 Tension 1133515/690000, j729 Tension 2661530/690000 | 0 | 0 | - | F3 holds where today cracks |
| 251 | south/gable_0 | part law first: j745 LiftForce 0/0 | | | | | | deferred |
| 252 | south/gable_0 | 1 | 0 | j738 Tension 15387938/690000 | 0 | 0 | - | F3 holds where today cracks |
| 253 | south/gable_0 | part law first: j743 LiftForce 0/0 | | | | | | deferred |
| 254 | south/gable_0 | 1 | 0 | j711 Tension 16091657/690000 | 0 | 0 | - | F3 holds where today cracks |
| 255 | south/gable_0 | 3 | 3 | j712 Tension 3200974/690000, j714 Tension 1035820/690000, j725 Shear 205067/165000 | 0 | 0 | - | F3 holds where today cracks |
| 256 | south/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 257 | south/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 258 | south/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 259 | south/gable_0 | 2 | 0 | j716 Tension 6224386/690000, j723 Tension 755420/690000 | 0 | 0 | - | F3 holds where today cracks |
| 260 | south/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 261 | south/gable_0 | part law first: j745 Tip 0/0 | | | | | | deferred |
| 262 | south/gable_1 | 0 | 0 | - | 0 | 0 | - | same |
| 263 | south/gable_2 | 0 | 0 | - | 0 | 0 | - | same |
| 264 | inner_north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 265 | inner_north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 266 | inner_north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 267 | inner_north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 268 | inner_north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 269 | inner_north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 270 | inner_north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 271 | inner_north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 272 | inner_north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 273 | inner_north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 274 | inner_north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 275 | inner_north/pier_0 | 2 | 2 | j874 Tension 788689/690000, j879 Tension 715298/690000 | 0 | 0 | - | F3 holds where today cracks |
| 276 | inner_north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 277 | inner_north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 278 | inner_north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 279 | inner_north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 280 | inner_north/pier_0 | 3 | 2 | j874 Tension 972127/690000, j879 Tension 948555/690000, j884 Tension 777996/690000 | 1 | 1 | j778 Shear 255503/165000 | both crack, F3 fewer |
| 281 | inner_north/pier_0 | 4 | 2 | j874 Tension 792152/690000, j879 Tension 741867/690000, j884 Tension 712951/690000, j887 Tension 704144/690000 | 0 | 0 | - | F3 holds where today cracks |
| 282 | inner_north/pier_0 | 2 | 2 | j874 Tension 778197/690000, j879 Tension 706473/690000 | 0 | 0 | - | F3 holds where today cracks |
| 283 | inner_north/pier_0 | 1 | 1 | j874 Tension 701143/690000 | 0 | 0 | - | F3 holds where today cracks |
| 284 | inner_north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 287 | inner_north/lintel_0 | 0 | 0 | - | 0 | 0 | - | same |
| 288 | inner_north/lintel_0 | 2 | 2 | j874 Tension 748060/690000, j879 Tension 702842/690000 | 0 | 0 | - | F3 holds where today cracks |
| 289 | inner_north/lintel_0 | 1 | 1 | j874 Tension 763216/690000 | 0 | 0 | - | F3 holds where today cracks |
| 290 | inner_north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 291 | inner_north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 292 | inner_north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 293 | inner_north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 294 | inner_north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 295 | inner_north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 296 | inner_north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 297 | inner_north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 298 | inner_north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 299 | inner_north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 300 | inner_north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 301 | inner_north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 302 | inner_north/pier_1 | 2 | 2 | j874 Tension 766556/690000, j879 Tension 705793/690000 | 0 | 0 | - | F3 holds where today cracks |
| 303 | inner_north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 304 | inner_north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 305 | inner_north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 306 | inner_north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 307 | inner_north/pier_1 | 2 | 2 | j874 Tension 770182/690000, j879 Tension 699750/690000 | 0 | 0 | - | F3 holds where today cracks |
| 308 | inner_north/pier_1 | 3 | 2 | j868 Tension 783239/690000, j874 Tension 852752/690000, j879 Tension 742016/690000 | 0 | 0 | - | F3 holds where today cracks |
| 309 | inner_north/pier_1 | 3 | 3 | j871 Tension 690569/690000, j874 Tension 1014732/690000, j879 Tension 860754/690000 | 1 | 1 | j809 Shear 270261/165000 | both crack, F3 fewer |
| 310 | inner_north/gable_0 | part law first: j902 LiftForce 0/0 | | | | | | deferred |
| 311 | inner_north/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 312 | inner_north/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 313 | inner_north/gable_0 | 2 | 2 | j874 Tension 384226080/690000, j879 Tension 844219/690000 | 0 | 0 | - | F3 holds where today cracks |
| 314 | inner_north/gable_0 | 2 | 0 | j877 Tension 1064352/690000, j891 Tension 1095693/690000 | 0 | 0 | - | F3 holds where today cracks |
| 315 | inner_north/gable_0 | 4 | 2 | j874 Tension 853352/690000, j881 Tension 856151/690000, j884 Tension 696441/690000, j885 Tension 1141658/690000 | 0 | 0 | - | F3 holds where today cracks |
| 316 | inner_north/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 317 | inner_north/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 318 | inner_north/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 319 | inner_north/gable_0 | part law first: j902 LiftForce 0/0 | | | | | | deferred |
| 320 | inner_north/gable_0 | 2 | 1 | j874 Tension 788596/690000, j879 Tension 28848594/690000 | 0 | 0 | - | F3 holds where today cracks |
| 321 | inner_north/gable_1 | 2 | 2 | j874 Tension 768492/690000, j879 Tension 696327/690000 | 0 | 0 | - | F3 holds where today cracks |
| 322 | inner_north/gable_2 | 2 | 2 | j874 Tension 776186/690000, j879 Tension 696018/690000 | 0 | 0 | - | F3 holds where today cracks |
| 324 | inner_south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 325 | inner_south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 326 | inner_south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 327 | inner_south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 328 | inner_south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 329 | inner_south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 330 | inner_south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 331 | inner_south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 332 | inner_south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 333 | inner_south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 334 | inner_south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 335 | inner_south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 336 | inner_south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 337 | inner_south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 338 | inner_south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 339 | inner_south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 340 | inner_south/pier_0 | 1 | 1 | j1062 Tension 795666/690000 | 0 | 0 | - | F3 holds where today cracks |
| 341 | inner_south/pier_0 | 1 | 0 | j1062 Tension 967105/690000 | 0 | 0 | - | F3 holds where today cracks |
| 342 | inner_south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 345 | inner_south/lintel_0 | 0 | 0 | - | 0 | 0 | - | same |
| 346 | inner_south/lintel_0 | 0 | 0 | - | 0 | 0 | - | same |
| 347 | inner_south/lintel_0 | 0 | 0 | - | 0 | 0 | - | same |
| 348 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 349 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 350 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 351 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 352 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 353 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 354 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 355 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 356 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 357 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 358 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 359 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 360 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 361 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 362 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 363 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 364 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 365 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 366 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 367 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 368 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 369 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 370 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 371 | inner_south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 372 | inner_south/pier_1 | 1 | 1 | j1062 Tension 716180/690000 | 0 | 0 | - | F3 holds where today cracks |
| 373 | inner_south/gable_0 | 1 | 0 | j1039 Tension 273496640/690000 | 0 | 0 | - | F3 holds where today cracks |
| 374 | inner_south/gable_0 | part law first: j1071 Tip 0/0 | | | | | | deferred |
| 375 | inner_south/gable_0 | 1 | 0 | j1038 Tension 25653400/690000 | 0 | 0 | - | F3 holds where today cracks |
| 376 | inner_south/gable_0 | 1 | 0 | j1043 Tension 27508308/690000 | 0 | 0 | - | F3 holds where today cracks |
| 377 | inner_south/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 378 | inner_south/gable_0 | 1 | 1 | j1047 Tension 9905526/690000 | 0 | 0 | - | F3 holds where today cracks |
| 379 | inner_south/gable_0 | part law first: j1071 LiftForce 0/0 | | | | | | deferred |
| 380 | inner_south/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 381 | inner_south/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 382 | inner_south/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 383 | inner_south/gable_0 | 0 | 0 | - | 0 | 0 | - | same |
| 384 | inner_south/gable_0 | 1 | 0 | j1059 Tension 6173632/690000 | 0 | 0 | - | F3 holds where today cracks |
| 385 | inner_south/gable_1 | 0 | 0 | - | 0 | 0 | - | same |
| 386 | inner_south/gable_2 | 0 | 0 | - | 0 | 0 | - | same |
