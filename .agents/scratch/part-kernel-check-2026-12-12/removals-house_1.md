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
| 3 | east/sill_0 | 0 | 0 | - | 0 | 0 | - | same |
| 4 | east/sill_0 | 0 | 0 | - | 0 | 0 | - | same |
| 5 | east/lintel_0 | 0 | 0 | - | 0 | 0 | - | same |
| 6 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 7 | east/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 9 | east/lintel_1 | 0 | 0 | - | 0 | 0 | - | same |
| 10 | east/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 11 | east/sill_2 | 0 | 0 | - | 0 | 0 | - | same |
| 12 | east/lintel_2 | 0 | 0 | - | 0 | 0 | - | same |
| 13 | east/pier_3 | 0 | 0 | - | 0 | 0 | - | same |
| 14 | east/pier_3 | 0 | 0 | - | 0 | 0 | - | same |
| 15 | east/pier_3 | 0 | 0 | - | 0 | 0 | - | same |
| 16 | east/pier_3 | 0 | 0 | - | 0 | 0 | - | same |
| 17 | east/pier_3 | 0 | 0 | - | 0 | 0 | - | same |
| 18 | east/pier_3 | 0 | 0 | - | 0 | 0 | - | same |
| 19 | west/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 20 | west/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 21 | west/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 22 | west/sill_0 | 0 | 0 | - | 0 | 0 | - | same |
| 23 | west/sill_0 | 0 | 0 | - | 0 | 0 | - | same |
| 24 | west/lintel_0 | 0 | 0 | - | 0 | 0 | - | same |
| 25 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 26 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 27 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 28 | west/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 29 | west/sill_1 | 0 | 0 | - | 0 | 0 | - | same |
| 30 | west/lintel_1 | 0 | 0 | - | 0 | 0 | - | same |
| 31 | west/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 32 | west/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 33 | west/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 34 | west/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 35 | west/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 36 | west/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 37 | west/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 38 | west/pier_2 | 0 | 0 | - | 0 | 0 | - | same |
| 39 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 40 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 41 | north/pier_0 | 1 | 0 | j100 Tension 934997/690000 | 0 | 0 | - | F3 holds where today cracks |
| 42 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 43 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 44 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 45 | north/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 46 | north/sill_0 | 0 | 0 | - | 0 | 0 | - | same |
| 47 | north/sill_0 | 0 | 0 | - | 0 | 0 | - | same |
| 48 | north/lintel_0 | 0 | 0 | - | 0 | 0 | - | same |
| 49 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 50 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 51 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 52 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 53 | north/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 54 | north/gable | part law first: j195 Tip 0/0, j196 Tip 0/0, j197 Tip 0/0, j198 Tip 0/0, j199 Tip 0/0, j162 Tip 0/0, j194 Tip 0/0, j161 LiftForce 0/0, j160 LiftForce 0/0, j192 Tip 0/0, j193 Tip 0/0, j159 LiftForce 0/0, j214 Shear 20961/7016, j223 Tension 6750/3240, j224 Tension 8068/3240, j225 Tension 4083/3240, j226 Tension 28065/3240, j227 Tension 9993/3240, j228 Tension 23637/3240, j229 Tension 20406/3240, j230 Shear 4664/3947, j231 Tension 25833/3240 | | | | | | deferred |
| 55 | north/gable | 0 | 0 | - | 0 | 0 | - | same |
| 56 | north/gable | part law first: j203 Tip 0/0, j204 Tip 0/0, j205 Tip 0/0, j206 Tip 0/0, j207 Tip 0/0, j208 Tip 0/0, j209 Tip 0/0, j210 Tip 0/0, j211 Tip 0/0, j212 Tip 0/0, j155 Tip 0/0, j156 LiftForce 0/0, j157 Tip 0/0, j164 Tip 0/0, j189 Tip 0/0, j202 Tip 0/0, j190 LiftForce 0/0, j213 Tip 0/0, j138 Tip 0/0, j158 LiftForce 0/0, j159 LiftForce 0/0, j191 LiftForce 0/0, j199 Tip 0/0, j160 LiftForce 0/0, j192 LiftForce 0/0, j161 Tip 0/0, j193 Tip 0/0, j214 Shear 8342/3408, j217 Shear 93957/17915, j218 Tension 4838/3240, j220 Tension 72245/3240, j221 Tension 91094/3240, j222 Tension 23712/3240, j224 Tension 8682/3240, j225 Tension 5531/3240, j233 Tension 55076/3240, j235 Tension 45451/3240, j236 Tension 75335/3240, j237 Tension 88343/3240, j238 Tension 84474/3240, j239 Tension 63729/3240, j240 Tension 26107/3240, j241 Tension 10085/3240, j242 Tension 80405/3240, j243 Tension 118350/3240, j244 Tension 5182/3240 | | | | | | deferred |
| 57 | north/gable | 0 | 0 | - | 0 | 0 | - | same |
| 58 | north/gable | part law first: j189 Tip 0/0, j202 Tip 0/0, j190 Tip 0/0, j191 Tip 0/0, j192 Tip 0/0, j193 Tip 0/0, j194 Tip 0/0, j203 Tip 0/0, j134 Tip 0/0, j135 Tip 0/0, j144 Tip 0/0, j145 LiftForce 0/0, j195 Tip 0/0, j196 Tip 0/0, j204 Tip 0/0, j136 Tip 0/0, j137 LiftForce 0/0, j146 LiftForce 0/0, j197 Tip 0/0, j198 LiftForce 0/0, j205 LiftForce 0/0, j138 Tip 0/0, j147 LiftForce 0/0, j199 Tip 0/0, j206 LiftForce 0/0, j148 Tip 0/0, j207 Tip 0/0, j214 Shear 93957/17915, j215 Tension 4838/3240, j217 Shear 8292/3346, j220 Tension 55076/3240, j221 Tension 91094/3240, j223 Tension 45452/3240, j224 Tension 75336/3240, j225 Tension 88343/3240, j226 Tension 84474/3240, j227 Tension 63729/3240, j228 Tension 26107/3240, j229 Tension 10085/3240, j230 Tension 80405/3240, j231 Tension 118351/3240, j232 Tension 5182/3240, j233 Tension 72244/3240, j234 Tension 23711/3240, j236 Tension 8682/3240, j237 Tension 5531/3240 | | | | | | deferred |
| 59 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 60 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 61 | south/pier_0 | 0 | 0 | - | 0 | 0 | - | same |
| 62 | south/sill_0 | 0 | 0 | - | 0 | 0 | - | same |
| 63 | south/lintel_0 | 0 | 0 | - | 0 | 0 | - | same |
| 64 | south/pier_1 | part law first: j175 Shear 188051/170807 | | | | | | deferred |
| 65 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 66 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 67 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 68 | south/pier_1 | 0 | 0 | - | 0 | 0 | - | same |
| 69 | south/gable | part law first: j134 Tip 0/0, j163 Tip 0/0, j135 Tip 0/0, j136 Tip 0/0, j137 Tip 0/0, j138 Tip 0/0, j157 Tip 0/0, j158 Tip 0/0, j159 Tip 0/0, j160 Tip 0/0, j161 Tip 0/0, j162 Tip 0/0, j145 Tip 0/0, j202 Tip 0/0, j203 LiftForce 0/0, j204 LiftForce 0/0, j144 Tip 0/0, j164 Tip 0/0, j146 LiftForce 0/0, j147 LiftForce 0/0, j205 LiftForce 0/0, j206 Tip 0/0, j148 Tip 0/0, j207 Tip 0/0, j214 Shear 93956/17915, j215 Tension 4838/3240, j217 Shear 8292/3346, j220 Tension 55077/3240, j221 Tension 91094/3240, j223 Tension 45452/3240, j224 Tension 75336/3240, j225 Tension 88343/3240, j226 Tension 84474/3240, j227 Tension 63728/3240, j228 Tension 26107/3240, j229 Tension 10084/3240, j230 Tension 80404/3240, j231 Tension 118350/3240, j232 Tension 5181/3240, j233 Tension 72245/3240, j234 Tension 23712/3240, j236 Tension 8682/3240, j237 Tension 5531/3240 | | | | | | deferred |
| 70 | south/gable | part law first: j144 Tip 0/0, j164 Tip 0/0, j145 Tip 0/0, j146 Tip 0/0, j147 Tip 0/0, j148 Tip 0/0, j149 Tip 0/0, j150 Tip 0/0, j151 Tip 0/0, j152 Tip 0/0, j153 Tip 0/0, j155 Tip 0/0, j156 Tip 0/0, j157 Tip 0/0, j189 Tip 0/0, j190 LiftForce 0/0, j138 Tip 0/0, j158 LiftForce 0/0, j159 LiftForce 0/0, j191 LiftForce 0/0, j199 Tip 0/0, j160 LiftForce 0/0, j192 LiftForce 0/0, j161 Tip 0/0, j193 Tip 0/0, j214 Shear 8342/3408, j217 Shear 93957/17915, j218 Tension 4838/3240, j220 Tension 72245/3240, j221 Tension 91095/3240, j222 Tension 23712/3240, j224 Tension 8683/3240, j225 Tension 5532/3240, j233 Tension 55077/3240, j235 Tension 45452/3240, j236 Tension 75336/3240, j237 Tension 88343/3240, j238 Tension 84474/3240, j239 Tension 63729/3240, j240 Tension 26108/3240, j241 Tension 10085/3240, j242 Tension 80405/3240, j243 Tension 118350/3240, j244 Tension 5182/3240 | | | | | | deferred |
| 71 | south/gable | 0 | 0 | - | 0 | 0 | - | same |
