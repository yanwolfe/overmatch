# How a machine gun's rounds reach the other players (design, 2026-12-27)

Subject: the game's fire presentation; rounds are game state only. Question: #390, and item 4 of `codebase-patterns-2026-12-27.md`.
Labels: MEASURED (source named), READ (in the code or library source), DERIVED (worked out from READ facts), GUESS. Sections 1 to 6 were written before any run and describe the code before this change; sections 7 to 9 are measured.

**Verdict.** Send every machine-gun round exactly like the main gun's, and drop the shooter's entity from that message. It is plainly better than today's way and than a start and stop. It replaces a decision the owner made in November, so it needs their word. The first check has been run and does not refute it (section 7).

## 1. What the code does today (READ)

1. The server alone decides each round: bore from the muzzle's pose at the tick (`src/shooting.rs:261`), tracer from the belt count (:287), birth point outside the hull (:318). There is no scatter.
2. One round is one `FireEvent` (`src/net/protocol.rs:240`): birth, muzzle, direction, tracer, shooter, weapon, round, fuze mode, tick.
3. The main gun's goes once on `OutcomeChannel`, which repeats until acknowledged (`src/net/shot_transport.rs:732`).
4. A machine gun's goes into a queue of its own, is packed with others into `FireVisualBatch` and sent on `FireChannel`, which never repeats (:785). Three copies leave on three successive ticks (`VISUAL_COPIES`, :25).
5. The round's flight and hit, `FlightOutcome` (`src/ballistics/path.rs:98`), already goes on the repeating channel for **every** weapon (`queue_path`, :545).
6. Lost packet: one copy gone. All three gone: the round, flash and recoil are never drawn, its path waits 3 s and is thrown away, and a hit still counts.
7. The client drops repeats (`SeenShots`, `src/net/client.rs:1436`), holds a round until its view reaches the fire tick (:1598), waits 0.25 s for a tank not there yet (:1534), and catches a late round up along its path for up to 3 s (:2241). Past 0.25 s it gets no flash (`src/vfx/muzzle.rs:441`).
8. A late joiner sees a running burst from its next round, at most 94 ms later (DERIVED). Rounds already in the air are not shown.
9. Everyone receives every round; nothing is filtered by view.
10. The shooter sees nothing at the click except their own streamed gun; their rounds come by the same message at the same view time as everyone's (ADR-0037).

## 2. Bytes

Per round (DERIVED from the types, postcard's encoding and lightyear 0.31.0's framing):

| | bytes |
|---|---|
| `FireEvent` itself | 50 (three vectors 36, shooter entity 5, the rest 9) |
| Today: 51 in a batch, three copies | **153** |
| Like the main gun's | **55** |
| The same without the shooter entity | **50** |
| The round's path, sent in every design: ground / stopped by armour | 103 / 169 |

Rate: 750 rounds a minute is authored (`mg34.gun.ron`, READ); at 32 ticks a second it rounds up to one round every 3 ticks, **10.7 a second per gun, 21.3 per tank** with both guns on one trigger (DERIVED).

To one client, 30 tanks in the match (DERIVED, except the last row):

| | 8 tanks firing, 171 rounds/s | all 30 firing, 640 rounds/s |
|---|---|---|
| Today | 26.3 kB/s (211 kbit/s) | 98 kB/s (785 kbit/s) |
| Like the main gun's, no entity | 8.5 kB/s (68 kbit/s) | 32 kB/s (256 kbit/s) |
| Start and stop | under 1 kB/s (GUESS: one-second bursts) | under 2 kB/s (GUESS) |
| Paths, in every design | 17.6 kB/s (141 kbit/s) | 66 kB/s (527 kbit/s) |
| Everything else, 30 driving tanks, no fire | **59.7 kB/s (478 kbit/s), MEASURED** hosted, `capacity-runs-2026-12-01.md` | same |

Repeating against loss adds 1 % at 1 % loss and 5 % at 5 %. Today's copies add 200 % always, loss or not.
Start and stop would save a further 8 kB/s in the first column, about a tenth of what that client then receives. The paths are twice that and stay, so if bytes ever matter, `FlightOutcome` is the message to shrink.

## 3. Under loss

DERIVED by a small simulation: 56,040 rounds per case, server frames of 31.25 ms, the client's view hold and catch-up, independent loss, no jitter. "Late" means more than 16 ms after the view passed the round's fire tick. Pairs are for 40 and 80 ms round trip.

| | Today | Every round like the main gun's | Start and stop |
|---|---|---|---|
| 1 % lost | holes 0.002 %, none late | no holes; 1 % late, typically 36 / 99 ms | no holes; **1.0 / 1.7 rounds never fired** per 100 bursts |
| 5 % lost | holes 0.014 %, none late | no holes; 5 % late, typically 36 / 98 ms; past 0.25 s (no flash) 0 / 0.29 % | no holes; **4.2 / 7.5 never fired** per 100 bursts |
| 200 ms gap, trigger held | **1.4 rounds missing per gun per gap** | no holes; 0.05 / 0.4 late per gap, at most 99 ms | no holes; never-fired rounds if the stop falls in the gap |
| Hits never drawn | the same share as the holes | none while connected | none while connected |

- Exact chance of a hole today is the loss cubed: 1 in 1,000,000 at 1 %, 1 in 8,000 at 5 %. Real loss comes in runs, and there today's way fails: MEASURED 2026-07-14 (ADR-0021), one loss window took all three copies and nothing was drawn.
- During a gap the view waits too, because the tick stream is lost with it. That is why repeated rounds are rarely late after one.
- A round 36 to 99 ms late first appears 27 to 75 m out (755 m/s, READ), with its flash.
- **The honest price:** under steady, scattered loss today's way is the smoother one. The new way trades a rare missing round for 1 in 100 to 1 in 20 rounds starting a little late.
- Start and stop breaks its own rule. A lost "stopped" leaves the client drawing rounds the server never fired, which #390 forbids; the cure is to wait for word of each round, which is the per-round message again.

## 4. Cost per round (DERIVED from the code path)

- **Server, today:** each copy is cloned and measured, the growing batch is encoded again for every round added, then once more per client, because a message holding an entity is encoded for each client. With 8 tanks firing at 30 clients, about 15,400 round encodings a second.
- **Server, like the main gun's without the entity:** one encoding per round, 171 a second; each client gets a handle to the same bytes and one entry in its repeat list.
- **Client:** today up to three decodes and two discards per round; then one decode. Start and stop: almost none, but it must rebuild bore, birth and tracer itself.
- Drawing the round and following its path cost the same in every design.

## 5. The candidates

Lines are counted as spans in the files (DERIVED); additions are GUESS.

| | As today | Start and stop | Like the main gun's, no entity |
|---|---|---|---|
| Lines out | 0 | about the same 1,000 | **about 1,010**: `shot_transport.rs` 640, `client.rs` 235, `protocol.rs` 50, `scripts/shot` 85; nearly half are tests |
| Lines in | 0 | 400 to 500 | about 100, mostly tests |
| Fails by | holes when loss comes in runs | rounds never fired; a joiner misses the start and needs a snapshot; client and server must agree on bore, birth and tracer | rounds late by one repeat |
| A player notices | a gap in the tracers, a hit with no round | tracers after the gun stopped | on a bad line, a tracer that starts some way out |

**Why the entity goes.** The message already carries the tank's stable `CombatantId`, and the client already falls back to it (`resolve_shooter`, `client.rs:1869`). Without the entity the server encodes once for all, and a repeat from another life cannot point at a stale tank.

**A fourth, looked for and not chosen:** a per-tank counter in the regular tick stream (rounds fired, last tick), 6 to 8 B per firing tank. It repairs itself in one tick, invents no rounds and serves a joiner for free. But the client must rebuild bore, birth and tracer, and any later scatter would need a shared seed. It is the answer to reach for if announcements ever cost too much, ahead of start and stop.

## 6. Recommendation

Let every machine-gun round travel the way the main gun's shot already does: one small message, sent again if it is lost. Bursts then never have holes, the server sends about a third of today's bytes for them, and a whole second system of about a thousand lines goes away. The price is that on a poor connection a few rounds in a hundred appear late, usually by a tenth of a second or less, instead of a round now and then not appearing at all.

**First check, before deleting anything.** Route `Automatic` as `Single` in `ShotTransport::enqueue_public` (one line) and run the existing loss harness, `src/net/shot_loss.rs`, before and after at 10 % loss, with its stream raised from 12 to 20 rounds a tick, which is 60 guns at their real rate. The design is refuted if any of these holds:
- a fired round is missing or drawn twice;
- unacknowledged messages are not back near zero one second after the fire stops (`reliable_outcome_sent_unacked_messages`);
- bytes to the client exceed today's;
- clearly more than the lost share of rounds is late, or more than 2 in 100 arrive past the 0.25 s flash limit (two losses in a row at 10 % are 1 in 100, DERIVED).

**Build order, one lane:**
1. The check above; its numbers go in the lane's report and on #390.
2. All `FireEvent`s on `OutcomeChannel`. Delete `FireChannel`, `FireVisualBatch`, `DeliveryClass`, the visual queue with its copies, limits and counters, their eight tests, and the readers in `scripts/shot`. `FireVisualFact` stays only as the server's private queue item.
3. Remove `FireEvent.shooter` and its entity mapping; resolve by `CombatantId` alone.
4. Delete `SeenShots`: the channel hands over each message once (READ in lightyear 0.31.0's receiver), and test 1 holds that.
5. Amend ADR-0021's delivery table and `fire-presentation.md`; close playtest fork F4 and #390.

**Wire change:** one channel and one message type fewer, one field fewer; bump `PROTOCOL_REV` (121 today), re-pin `WIRE_TYPES_HASH`, deploy server and client together. Best in one wire change with the first step of #562.

**Tests:**
1. *Every round the server fired is drawn exactly once, and no other*, at 10 % loss for both kinds of gun and for the 60-gun stream. The harness exists; today it asserts only the main gun's shot during the stream.
2. *A total loss of 200 ms inside a burst leaves no hole, and each round keeps its path.* New; an unreliable channel fails it.
3. *A round finds its tank by `CombatantId`, and waits when none or two are there.* Exists; loses its entity half.

**If late rounds are felt in play:** lightyear's `rtt_resend_factor` from 1.5 to 0.5 on this channel removes nearly all lateness (at 5 % loss: none at 40 ms, 0.15 % at 80 ms) for two copies instead of one (DERIVED, same simulation). It doubles the paths as well, so with 8 tanks firing the two together would cost 52 kB/s against today's 44. A setting, not a second system.

## 7. First check (MEASURED 2026-12-27, not refuted)

Hosted runs 52127993835 (today's transport) and 52128038291 (the one-line reroute). 60 guns at their real rate for 10 s to one client over real UDP at real pace, loss in both directions, three seeds a case: 19,200 rounds in each half of a cell, 153,600 an arm. Pairs are for about 47 and 78 ms round trip. "Late" is counted from the first client frame that could have drawn the round, at 128 frames a second.

| | Never drawn, today | Never drawn, new | Late past 16 ms, today | Late past 16 ms, new | New, past 100 ms | New, past 0.25 s | kB/s to the client, today → new |
|---|---|---|---|---|---|---|---|
| 1 % lost | 0 / 0 | 0 / 0 | 0 / 0 | 0.9 / 1.0 % | 0 / 0.8 % | 0 / 0 | 239 → 175 |
| 5 % lost | 1 / 12 | 0 / 0 | 0.1 / 0.1 % | 5.2 / 6.8 % | 0.1 / 5.6 % | 0 / 0.3 % | 245 → 183 |
| 10 % lost | 23 / 39 | 0 / 0 | 0.5 / 0.4 % | 9.3 / 10.7 % | 1.6 / 7.6 % | 0 / 0.5 % | 254 → 193 |
| Three gaps of 219 ms | **900 / 900** | **0 / 0** | 0 / 0 | 0.9 / 1.9 % | 0 / 0 | 0 / 0 | 252 → 192 |

1. **Missing or twice: holds.** Every one of the 153,600 rounds was drawn exactly once; today's way lost 1,875. The channel handed over no repeat, so `SeenShots` can go.
2. **Backlog settles: holds, by comparison.** One second after the fire it is at today's level, 40 to 86 messages against 40 to 80. It is not near zero in either arm: the fixture has no ground, so rounds fly on for about 4.5 s (DERIVED) and still report their ends.
3. **Bytes: holds.** 61 to 64 kB/s fewer, a quarter of the fire's traffic; section 2 derived 63. The rest is paths, larger here than in play because every round bounces once.
4. **Lateness: holds.** The late share is the lost share: 1.0, 6.0 and 10.0 %, typically 39 / 102 ms. No round lost its flash.

A gap costs today 1.7 rounds per gun. The gap cases repeat each other across seeds, since nothing else in them is random. Not covered: jitter, several clients, moving tanks, and how the lateness looks in play.

## 8. The full match (MEASURED 2026-12-28)

The owner's condition for building this: "simpler and about as cheap to simulate as individual rounds". Hosted, 30 tanks and 30 links on loopback without loss, the server on two cores, no house falling; a firing tank holds the trigger of both its machine guns; mean and run-to-run spread, with the arms interleaved. Two machines, so compare within a run only. "Rate" is what a gun fires between belt changes: today's code rounds the sheet's 750 up to one round every 3 steps, which is 640 a minute.

| Run 52249131232, 4 repeats | Today, 640 | New, sheet set to 640 | New, 850 |
|---|---|---|---|
| Server step, 8 tanks firing (ms) | 7.72 ± 0.23 | 7.64 ± 0.14 | **8.23 ± 0.29** |
| Server step, 30 firing (ms) | 16.46 ± 0.55 | 16.35 ± 0.42 | **18.73 ± 0.26** |
| Longest step, 8 / 30 (ms) | 24.7 / 37.3 | 19.6 / 36.3 | 24.5 / 43.3 |
| To one client, 8 / 30 (kB/s) | 212 / 570 | 199 / 502 | 221 / 580 |
| Of it the fire's, 8 / 30 (kB/s) | 151 / 509 | 139 / 442 | 161 / 520 |
| Client taking the rounds in, 8 / 30 (ms a second) | 0.41 / 1.05 | 0.32 / 0.77 | 0.39 / 0.88 |
| Rounds fired a second, 8 / 30 | 132 / 494 | 132 / 494 | 163 / 608 |

| Run 52228451437, 5 repeats, a slower machine | Today, 640 | The announcement alone (#390), 640 | With #589, 850 |
|---|---|---|---|
| Server step, 8 / 30 firing (ms) | 12.16 ± 0.18 / 23.76 ± 0.20 | 12.04 ± 0.14 / 23.44 ± 0.17 | **12.62 ± 0.24 / 26.79 ± 0.22** |
| Longest step, 8 / 30 (ms) | 30.1 / 46.5 | 27.4 / 44.6 | 31.1 / 55.5 |
| Steps a second held, 30 firing (of 32) | 30.4 | 30.7 | 27.9 |
| The fire's bytes, 8 / 30 (kB/s) | 149 / 489 | 136 / 444 | 153 / 463 |

1. **The announcement meets the condition.** At the same rate the step costs what it did or slightly less, the fire's bytes fall by about a tenth, the client's intake by about a quarter, and some 1,400 lines go.
2. **The rate does not come free.** 850 a minute costs 0.5 ms a step with 8 tanks firing and 2.3 to 3.0 ms with all 30, more than the spread. It is the price of about a quarter more rounds in flight: the new code at 640 costs what today's does. So the sheet held 640 until a round cost the server less (section 9). On the slower machine a match with all 30 firing falls behind its clock already today, and further at 850.
3. **Start and stop would not save it.** The server flies every round in every design. It would save the announcements only: 7 kB/s with 8 tanks firing at 640 a minute, 9 at 850; 25 and 32 with all 30 (DERIVED, 50 and 53 B a round).
4. **Section 2 is wrong about the rest.** The fire's bytes that are not announcements come to 0.8 to 1 kB a round (DERIVED from the table), not the 103 to 169 B of one path. Section 9 says what they are.

Not covered: loss in a full match (section 7 has it for one client), real distance to the server, falling houses during the fire.

## 9. What a round costs the server, and two cures (MEASURED 2026-12-28)

Where it lay, in section 8's match at 640 a minute with all 30 firing (run 52282653229):

- **The step** took 14.2 ms more than with nobody firing, 13.0 of them the march of the rounds. 7.5 ms (DERIVED) of that went to rounds that had left the terrain and still fell about 300 steps to the floor under the map: 79 % of all rounds in the air. Hits took 3.3 ms, the rest of the flight 2.1.
- **The bytes:** 457 kB/s of fire to one client, 271 of them hull marks, because each hit sent the tank's whole record of 50 again, and 123 the rounds' paths and ends.

The cures: a round ends on the server when nothing it can still meet lies ahead of it (`MapManifest::solid_bounds`), and a client is sent only the new marks on a hull (`net::hull_marks`). Measured beside a match like a real one: the 30 tanks spread over the whole village, each firing at a tank 320 to 590 m off in bursts of 1, 1.5 or 2 s, one every 5 s, all 30 at it. The stats' clock for each round is out of every column.

| Run 52301031369, 3 starts | Before #390, 640 | Section 8's, 640 | Both cures, 640 | **Both cures, 850** |
|---|---|---|---|---|
| Server step, 8 tanks firing (ms) | 9.27 ± 0.21 | 9.09 ± 0.23 | 8.46 ± 0.10 | **8.88 ± 0.39** |
| Server step, 30 firing (ms) | 16.98 ± 0.13 | 16.90 ± 0.62 | 11.77 ± 0.71 | **12.86 ± 0.37** |
| Server step, like a match (ms) | 10.38 ± 0.17 | 10.33 ± 0.41 | 10.25 ± 0.13 | **10.68 ± 0.19** |
| 99 steps in 100 are within, 8 / 30 / match (ms) | 17.7 / 29.5 / 18.3 | 16.7 / 28.9 / 18.0 | 16.3 / 23.7 / 17.9 | 17.9 / 26.0 / 19.1 |
| Longest step, 8 / 30 / match (ms) | 23.6 / 38.5 / 27.9 | 23.6 / 38.2 / 25.4 | 25.7 / 30.1 / 25.5 | 29.7 / 35.0 / 27.4 |
| To one client, 8 / 30 / match (kB/s) | 223 / 589 / 208 | 201 / 517 / 183 | 111 / 201 / 124 | 122 / 243 / 145 |
| Rounds fired a second, 8 / 30 / match | 132 / 494 / 187 | 132 / 494 / 187 | 132 / 494 / 187 | 168 / 630 / 246 |

Nobody firing: 6.1 to 6.4 ms and 60 kB/s in every column.

1. **At 850 a step costs less than it did before #390**, by 0.4 ms with 8 tanks firing (inside the spread) and 4.1 ms with all 30. So the gun has its own rate.
2. **In a match 850 costs 0.3 ms a step more** than before #390, 0.4 more than 640. Most rounds there hit something, and the first cure saves only rounds that miss everything. The bytes fall by 30 % all the same.
3. **What is left is the hits.** The longest steps are those in which many rounds meet armour at once: about 100 in one step, some 0.17 ms each (DERIVED). At 850 more of them fall together, which is why the longest step with 8 firing grew.

Not covered: what section 8 does not cover either.
