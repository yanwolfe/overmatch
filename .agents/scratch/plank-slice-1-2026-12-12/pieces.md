# Plank slice 1: the pieces (#436), game state only

MEASURED from the runs in `rams.md` (`result.json`'s piece census): every piece a run released,
by its chunk count, `n×size`. Born: as released, groups that later split included. At the end:
the pieces still in the world when the run ended, since one that split, retired or despawned is
gone (`net::contact_census`). A fence board is 5 lengths, a post 2, the sill 5; wall_brick has 31
unburied chunks, the fine wall 741, fir_1 37.

| run | born | at the end |
|---|---|---|
| fence north 0 | 10×1, 8×2, 1×3, 1×4, 12×5, 1×10, 1×60 | 10×1, 7×2, 1×3, 1×4, 10×5 |
| fence north + | 7×1, 8×2, 2×3, 1×4, 12×5, 1×10, 1×60 | 7×1, 7×2, 2×3, 1×4, 10×5 |
| fence north - | 11×1, 7×2, 12×5, 1×10, 1×60 | 11×1, 5×2, 12×5 |
| fence south 0 | 7×1, 9×2, 3×3, 14×5, 1×7, 1×13, 1×20, 2×30 | 7×1, 8×2, 3×3, 10×5 |
| fence south + | 7×1, 7×2, 1×3, 14×5, 1×7, 1×13, 1×20, 2×30 | 7×1, 6×2, 1×3, 12×5 |
| fence south - | 8×1, 7×2, 1×3, 1×4, 14×5, 1×9, 1×13, 1×20, 2×30 | 8×1, 6×2, 1×3, 1×4, 11×5 |
| fine wall ram 0 | 318×1, 27×2, 12×3, 6×4, 7×5, 7×6, 2×7, 3×8, 1×10, 1×12, 1×14, 1×52 | 318×1, 4×2, 1×3, 1×4 |
| fine wall ram + | 320×1, 33×2, 12×3, 5×4, 4×5, 3×6, 1×8, 1×9, 1×10, 2×12, 1×15, 1×67 | 320×1, 5×2 |
| fine wall ram - | 320×1, 27×2, 14×3, 8×4, 4×5, 4×6, 1×7, 1×9, 1×12, 1×14, 1×15, 1×52 | 320×1, 4×2, 1×3 |
| wall_brick ram 0 | 26×1, 5×2, 4×3, 1×6 | 26×1, 1×2 |
| wall_brick ram + | 28×1, 4×2, 3×3, 1×4, 1×5 | 28×1 |
| wall_brick ram - | 29×1, 3×2, 2×3, 1×5, 1×7 | 29×1 |
| fir creep 0 | 4×1, 2×2, 1×3, 1×5, 1×9, 1×10, 1×12, 2×17, 1×18 | 4×1, 2×2, 1×3, 1×9, 1×17 |
| fir creep + | 5×1, 1×2, 1×5, 1×12, 1×13, 1×15, 2×17, 1×18 | 5×1, 1×2, 1×5, 1×12, 1×13 |
| fir creep - | 3×1, 1×2, 1×3, 1×12, 1×15, 1×17, 1×18 | 3×1, 1×2, 1×3, 1×12, 1×17 |

## The fir's first second, fir creep 0

MEASURED, per tick from the run's impact tick (159): the hull's forward speed, then each block
pressing it, by the way it would give, its cells, the force it holds and the work its bonds have
taken.

| tick | forward m/s | blocks |
|---|---|---|
| 159 | 0.043 | shed 2 cells 37.1 MN 8814 J |
| 160 | 0.044 | shed 2 cells 43.4 MN 8815 J |
| 161 | 0.041 | shed 2 cells 33.5 MN 8815 J |
| 162 | 0.032 | shed 2 cells 43.4 MN 8816 J |
| 163 | 0.019 | shed 2 cells 33.1 MN 8816 J |
| 164 | 0.006 | shed 2 cells 39.8 MN 8816 J |
| 165 | 0.011 | shed 2 cells 40.4 MN 8818 J |
| 166 | 0.001 | shed 2 cells 39.2 MN 8818 J |
| 167 | 0.010 | shed 2 cells 40.3 MN 8819 J |
| 168 | -0.187 | shed 2 cells 40.5 MN 8819 J |
| 169 | -0.097 | shed 1 cells 21.2 MN 8819 J |
| 170 | -0.028 | shed 6 cells 21.6 MN 0 J; shed 1 cells 21.6 MN 0 J |
| 171 | 0.009 | shed 6 cells 21.6 MN 0 J; shed 1 cells 21.6 MN 0 J |
| 172 | 0.026 | shear_out 6 cells 10.8 MN 0 J; shed 1 cells 21.6 MN 0 J |
| 173 | 0.035 | shed 6 cells 21.6 MN 0 J; shed 1 cells 21.6 MN 0 J |
| 174 | 0.039 | shed 6 cells 21.6 MN 0 J; shear_out 1 cells 7.0 MN 0 J |
| 175 | 0.042 | shed 6 cells 21.6 MN 0 J; shed 1 cells 21.2 MN 0 J |
| 176 | 0.044 | shed 6 cells 21.6 MN 0 J; shed 1 cells 22.7 MN 0 J |
| 177 | 0.044 | shed 6 cells 21.6 MN 0 J; shed 1 cells 23.9 MN 0 J |
| 178 | 0.203 | shed 6 cells 21.6 MN 1 J; shed 1 cells 22.2 MN 0 J |
| 179 | 0.023 | shed 6 cells 21.6 MN 1936 J; shed 1 cells 22.4 MN 1933 J |
| 180 | 0.032 | shed 6 cells 21.6 MN 1945 J; shed 1 cells 44.2 MN 1942 J |
| 181 | 0.039 | shed 6 cells 21.6 MN 1945 J; shed 1 cells 44.3 MN 1943 J |
| 182 | 0.045 | shed 6 cells 21.6 MN 1951 J; shed 1 cells 44.4 MN 1949 J |
| 183 | 0.052 | shed 6 cells 21.6 MN 1952 J; shed 1 cells 44.5 MN 1949 J |
| 184 | 0.058 | shed 6 cells 21.6 MN 1952 J; shed 1 cells 44.6 MN 1950 J |
| 185 | 0.063 | shed 6 cells 21.6 MN 1954 J; shed 1 cells 21.4 MN 1951 J |
| 186 | 0.060 | shed 6 cells 21.6 MN 1967 J; shed 1 cells 21.5 MN 1964 J |
| 187 | 0.065 | shed 6 cells 21.6 MN 1978 J; shed 1 cells 21.5 MN 1976 J |
| 188 | 0.069 | shed 6 cells 21.6 MN 1979 J; shed 1 cells 43.5 MN 1976 J |
| 189 | 0.073 | shed 6 cells 21.6 MN 1982 J; shed 1 cells 43.4 MN 1979 J |
| 190 | 0.076 | shed 6 cells 21.6 MN 1982 J; shed 1 cells 43.2 MN 1979 J |
