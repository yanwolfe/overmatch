| run | steps | fastest piece (m/s, tick, phase), hull then | steps past hull + 1.25 m/s: count; verdicts; tank colliders touched | highest rise (m) | piece-steps freed | end: awake pieces, tank asleep | pin wall µs mean / p99 / max | pin CPU µs mean / p99 / max |
|---|---|---|---|---|---|---|---|---|
| pivot-0 | 1353 | 17.97 (t103, approach), hull 9.56 | 109; freed 24, neither 85; none 109 | 0.310 | 307 | 63, False | 6 / 66 / 247 | 6 / 64 / 158 |
| pivot-1 | 741 | 7.41 (t156, approach), hull 24.90 | 2; freed 1, neither 1; none 2 | 1.604 | 76 | 63, True | 7 / 119 / 183 | 7 / 120 / 182 |
| pivot-2 | 663 | 23.47 (t210, approach), hull 13.17 | 178; freed 13, neither 165; none 178 | 0.321 | 351 | 63, True | 18 / 227 / 314 | 18 / 229 / 314 |
| straight-0 | 892 | 17.97 (t103, drive), hull 9.56 | 107; freed 24, neither 83; none 107 | 0.424 | 842 | 63, True | 25 / 343 / 448 | 24 / 342 / 447 |
| straight-1 | 453 | 7.41 (t156, drive), hull 24.90 | 2; freed 1, neither 1; none 2 | 1.604 | 76 | 63, True | 11 / 147 / 191 | 11 / 147 / 190 |
| straight-2 | 595 | 23.47 (t210, drive), hull 13.17 | 168; freed 13, neither 155; none 168 | 0.321 | 351 | 63, True | 20 / 235 / 345 | 20 / 240 / 345 |
