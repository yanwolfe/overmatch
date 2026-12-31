# Repair in the field, and driving on one track

The game's damage model, game state only: HP pools of parts, crew as HP pools at stations. For #565; it would change point 2 of #244. Numbers are MEASURED, DERIVED or Unknown. What another game's page reports was measured by nobody here: read it as Unknown. *Excerpt* means only a search excerpt was read.

**Decided, 31 December, the owner, after driving the page:** a belt being put back is not drawn ("it throws out realism too much. makes it feel like an arcade game"): it is off until the repair allows driving, then on, whole. Built on the page as one repair of A and B: free crew work, the belt drives from a third of its pool. The owner has not yet ruled on that joining.

## 1. Repair

**Today** (read in `repair.rs`): F brakes the tank, then mends every part at once, each on its own timer at 20 HP/s, a game unit. The gun stays in use. A second press throws unfinished work away.

### Other games

- **War Thunder:** hold F, stand still, everything at once, [10 to 30 s by damage, crew and skill](https://warthunder.com/en/news/5876-development-new-repair-and-damage-mechanics-in-ground-vehicle-realistic-battles-en). Helpers [double the speed](https://devtrackers.gg/war-thunder/p/461dac2c-war-thunder-wind-of-change-changelog). Players dislike that they [cannot choose](https://forum.warthunder.com/t/allow-choosing-specific-system-groups-to-repair-first/121537), that [the gun waits](https://forum.warthunder.com/t/fix-the-damned-gun-first/45039), and that a shove or [their own recoil](https://forum.warthunder.com/t/when-you-are-reparing-your-tracks/194935) restarts it.
- **War Thunder Mobile** [reworked it in October 2026](https://wtmobile.com/en/news/1411): one button, and cancelling keeps the finished parts.
- **World of Tanks:** automatic. Hits on a mended track start it again, which players call "permatrack" ([excerpt](https://forum.worldoftanks.asia/index.php?%2Ftopic%2F60829-tanking-w-science-repair=)). Some tanks [drive on without the main track](https://worldoftanks.com/en/news/updates/brand-new-yoh-tanks/), 40 % slower.
- **Enlisted:** crew climb out and work. The whole crew outside was an easy target, so [one can go alone](https://forum.enlisted.net/t/making-enlisted-a-better-place-6/36054); later came [repair from inside, by a wheel menu](https://forum.enlisted.net/t/repairing-vehicles-from-the-inside/141705).
- **Squad, Hell Let Loose:** on foot with a tool ([excerpt](https://squad.fandom.com/wiki/Repair_toolbox), [excerpt](https://steamcommunity.com/sharedfiles/filedetails/?id=2465911982)). **Gunner HEAT PC:** none, for realism ([excerpt](https://steamcommunity.com/app/1705180/discussions/0/4329727543404987686/)). **Steel Fury:** a key per track ([excerpt](https://steamcommunity.com/app/1351450/discussions/0/4363502774079151714/)).

The lesson: waiting is accepted; lost work and having no say are not.

### Real crews

A slipped track was laid flat ahead, the tank [driven onto it](https://www.tankarchives.com/2014/04/tigers-for-dummies.html) and the pin put in. With the sprocket gone it was [closed over the first road wheel](https://en.topwar.ru/271919-oh-i-tjazhelaja-jeto-rabota-iz-bolota-taschit-podbityj-tigr.html). A bad wheel was [tied up with chain](http://www.lonesentry.com/blog/tank-driving-field-expedients.html). A cut line got a splice and clamps ([excerpt](http://docshare.tips/any-vehicle-battle-damage_5748327cb6d87f82308b463c.html)).

### A. Hands (recommended): fight or mend

- **One does:** press F. The tank stops, and every crew member in action with nothing else to do works, 4 HP/s each (DERIVED: today's 20 over five). Turning the turret keeps the gunner busy, loading keeps the loader busy.
- **Cost:** standing still. Tiger track (437 HP) 22 s, or 36 s while fighting; T-34-85 (169 HP) 8 or 14 s (DERIVED). Crew out of action are missing hands.
- **Enemy sees:** a standing tank, hammering to be heard, bare wheels and the thrown belt on the ground; then the belt is back on, whole.
- **Friend:** covers; later, once sides exist, stands alongside, presses F and lends free hands.
- **Deletes** the timers and the lost work: the pool itself fills, and an emptied part works again when full. **Adds** a count of free hands and an order: least work left first.

F again or a drive key ends it, and the work done stays, so recoil, a shove or a stray key costs nothing. A hit takes from the pool as always.

Its weak spots: jobs now add up. With every large part out a Tiger needs 82 s, against 24 s today (DERIVED), though each part returns as it is done. And the order is not the player's.

### B. Patch or whole (runner-up): when to leave

- **One does:** press F. At a third of its pool a part works again; go, or stay until it is full.
- **Cost:** a patched track has a third of its HP, so the next hit throws it sooner. Tiger 7 s or 22 s, T-34-85 3 or 8 s (DERIVED).
- **Enemy sees:** the belt back on.
- **Friend:** covers while one stays.
- **Deletes** the lost work. **Adds** one threshold; the gun never waits.

### C. Back to the belt (rejected): where to stop

- **One does:** stand beside the shed track; elsewhere the mend is slow.
- **Cost:** the way back.
- **Enemy sees:** a track on the ground, and knows where one must return.
- **Friend:** tows or pushes one there.
- **Adds** server state: where the row lies differs by up to 6.7 m between clients (MEASURED on the page). It also punishes creeping to cover, which is wanted.

**Left out at first:** spare links as a cost (they stay armour); a short track past a missing wheel (needs pools for sprocket and idler).

## 2. Driving on with one track

DERIVED throughout, by a planar script on today's drive data: 24 shoes a side, the game's ground law, the left track off. Two cautions:

- **It turns too easily.** Its bend asks 0.46 of the full turning resistance, against 0.61 MEASURED in the game. Real arcs are probably a quarter to a third wider.
- **How hard bare wheels roll is Unknown.** Sinking wheels give 0.09 to 0.45 of their load (DERIVED); 0.15 is used, with results for 0.09 and 0.25 in brackets.

**Firm ground (sandy loam)**

| Keys | Tiger | T-34-85 |
|---|---|---|
| W, 4 s from rest | 6 m ahead, 5 m left, nose 56° left [42, 88] | 6 m, 7 m, 69° [50, 146] |
| W, steady | 24 km/h, radius 22 m [51, 8] | 26 km/h, 42 m [83, 5] |
| W+A | as W | as W |
| W+D | as W | brakes the live belt: swings right, stops |
| A or D at rest | no pivot: creeps at 0.8 km/h, 6° in 12 s | A: 8 km/h, 53° left in 12 s; D: nothing, it turns the bare sprocket |
| S from rest, 12 s | 13 m back, 18 m aside, nose 80° right | 17 m, 10 m, 44° |
| S at 30 km/h | stops in 13 m, 49° right [75, 20] | 12 m, 48° [70, 24] |
| Nothing, at 30 km/h | rolls 31 m, nearly straight | the same |

So **pulling turns toward the lost side, braking toward the live side, letting go runs straight.** From rest there is one circle to move on, W forwards and S backwards.

**Creeping to cover:** ahead on the lost side, hold W. Behind, hold S. Straight ahead, only with speed: W, let go, dab S to bring the nose back.

**10 degree slope:** neither climbs it. W swings the nose downhill within about 3 s and 2 m, and after 10 s the tank runs down at about 30 km/h. Hands off, the live belt's brake holds, settling under 1 m.

**Mud:** neither gets away. One belt grips 0.14 of the weight; rolling asks as much or more. W turns the tank almost on the spot, about 10°/s (Tiger) and 20°/s (T-34-85).

**Both off:** no pull, no brake. From 30 km/h it rolls 24 m; on the slope it rolls down, 14 m in 10 s.

A real manual agrees on the main point: with one track missing, the lever on the bare side [sends power to the side that has the track](http://www.lonesentry.com/blog/tank-driving-field-expedients.html).

### What is absurd, and the law it misses

1. **Bare wheels that roll as easily as a belt**, the running-gear paper's stand-in. A one-track Tiger then reaches over 40 km/h on a 140 m radius, hardly hindered. With both tracks off it runs away on any slope over 2.5° and can never stand to mend. Wheels need a rolling resistance of their own from how they sink, in the same landing as one-sided driving.
2. **A or D that does nothing, or turns a bare sprocket.** The Driver must know what is on (below).
3. **F at speed** is full braking on one belt, a 49° swing. True to the parts, so it stays; the page will show whether it annoys.

### What the automatic Driver must know

- **Which sides have a belt.** Grip and climb are the live side's alone; today both are summed.
- **Speed from the live belt**, not the mean: a free sprocket spoils it, and rest, parking and reversing wait for both to stand.
- **No shift without need:** each cut (0.31 s Tiger, 1.0 s T-34-85) drops the pull, and the tank wobbles.
- **One steering rule for both tanks:** toward the lost side, pull on the live belt; toward the live side, brake it, and at rest drive it backwards. W and A then pull, S and D hold back.

## Open for the owner

Should crew be seen outside at the track, where they can be put out of action? Taken for now: no; the work is heard, not seen.
