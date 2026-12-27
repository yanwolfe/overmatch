# One machine-gun round and the board wall (2026-12-27)

Subject: the game's building destruction model, game state only. Question: `blow-32hz-measure-2026-12-01.md`
measured that one 7.9 mm round fells the yard's `wall_boards`. Does it still, and why did it?
MEASURED = GitHub run 52131870911 (main `05e254f6f` plus a test-only probe, commit `8a52a0a91` on
`park/board-wall`, test `headless_test::board_wall`, shipped data, strike speeds of 100 m).
READ = code, data or the older run. DERIVED = by hand or a separate port of the part law.

## Answer
- **No.** One 7.9 mm round at a board, a post, the sill or the lowest board frees 0 of 75 wood pieces; ten at one
  board or ten at one post, 0 (MEASURED). The nail facts of #436 (`31074d412`, 2026-12-23) ended it: today's
  code and bake with the older nails falls again to one round (MEASURED). Whole timber did not end it.
- **The fault behind it is still there (#575).** A blow opens a push-only rest for good, never asked whether it
  brought the energy to lift anything. One 88 mm AP round at a board does that to all 12 rests (MEASURED).

## The wall (READ)
A mortared brick plinth, a 100 x 125 mm sill mortared on it, five 100 mm posts nailed to the sill, twelve
25 x 200 mm boards nailed to every post. Boards rest edge on edge and the lowest rests on the sill: 12 rests.
Above the sill: 70 pieces, 270 kg, 2648 N (DERIVED). The old 120 of 138 is the same group in the older, finer bake.

## What each round did (MEASURED; the predictions, written first, are in the last column)

| Round, place | Blow N s | Joints that gave, by which check | Pieces gone | Predicted |
|---|---|---|---|---|
| 7.9 board / lowest board / sill | 0.40 / 0.40 / 2.09 | none | 0 | same |
| 7.9 post | 2.09 | the crossing it hit: cavity tension, then lifts by 4 N | 0 | no crack: wrong |
| 7.9 x10, board / post | 0.40 / 2.09 each | none / the first round's crossing only | 0 | same / not predicted |
| 88 AP board | 15.4 | all 12 rests lift, for good; no nail | 0 | same |
| 88 AP post | 202 | 5 crossings (cavity); 12 rests lift; 5 post feet by pull and bending | 70, next tick | falls |
| 88 AP sill | 215 | the sill's mortar (cavity), slips; wall unmoved | 0 | not predicted |
| older nails, 7.9 board | 0.40 | 11 rests tip or lift; 5 post feet by pull and bending | 70, next tick | falls |
| older nails, 7.9 post / sill | 2.09 | as above / none | 70 / 0 | - |
| older slopes, today's strengths, 7.9 board | 0.40 | 11 rests tip or lift; feet hold at 0.51 | 0 | holds |

The landing law was not traced; no piece had left or moved before the wall went.

## Why it fell with the older nails
1. The nails were so soft that the posts hung on the boards: 2497 N of 2648 N stood on the lowest board's 25 mm
   edge, its pressure centre 9.2 mm off the middle of a 12.5 mm half width (MEASURED).
2. The round's 0.40 N s is read as 12.8 N for a whole tick. That moved the centre to 12.9 mm: the rest "tips"
   (MEASURED). It is marked separated and never closes; the rests above follow in the same tick.
3. The whole weight then hangs on five post feet, 62.5 mm off centre. By hand: 26.4 N m / (0.1^3/6 m3) - 53.0 kPa =
   105.3 kPa; the model says 105.257 kPa against 3.24 kPa, 32.5 times over (2026-12-01: 32.488, READ). So the
   first joint gives under weight alone, correctly computed. The wrong step is 2.
4. Energy: the round can give the wall at most p2/2m = 0.3 mJ, which lifts 2648 N by 0.1 um; tipping it over
the posts' back edge takes 10.9 J (DERIVED).

## What is missing
- **A law's term: the work of a blow at a rest.** Bonds ask whether the pulse stores their fracture work, landings
  bound a knock by what it delivered (`share_held`); a standing wall's rests read the tick's mean force alone
  (`settle_contacts`), and stay open when the push is over. After the 88 at a board the post feet carry all 2648 N
  instead of 570 N, at 0.51 of their strength (MEASURED), although the blow gave the wall at most 0.44 J (DERIVED).
- **The same bound at bonds.** The 88 at a post is booked 259 J in each of five feet, 1295 J (MEASURED); the wall
  as one body can take 76 J, and five feet cost 282 J (DERIVED). The struck post alone could take 1.9 kJ, so its
  own foot may go; the other four are not explained. By hand 6.78 MPa at a foot, the model 6.72.
- **A construction fact: a post stands on its sill.** A nailed joint presses on its nails' slope, 2.95e8 N/m3; the
  wood under it gives 2.1e9 (DERIVED). With that the older wall's centre sits at 0.8 mm, not 9.2, and would
  not have tipped; today's posts would carry 1055 N, not 570 (DERIVED, port).
- No patch: judging rests on the held load alone would stop a burst from ever throwing a loose part.
  For timber frames: any part that carries by resting can lose that rest to one blow.
