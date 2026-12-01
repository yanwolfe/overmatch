# Capacity measurement plan (2026-12-01)

Read-only plan by a planner (Fable) for the owner's question: is server-side destruction practical
at 30 against 30 with several collapses at once? Nothing built or run. "reprice", "profile" and
"passes" are the 2026-12-01 reports in `.agents/scratch/`. Verify code claims before relying on them.

## What exists
- Tanks: every scenario has two clients (`scripts/aws/drive/*.json:3`). The driver takes only
  `ControlledBy` tanks (`src/net/harness.rs:982-991`) and refuses bots (`:1055-1068`); the client
  host needs a CPU per client (MEASURED, `scripts/aws/harness.py:1489-1493`). Server-side bots
  exist (`src/net/server.rs:1704-1711`) but only circle and fire. No scripted server-side tank.
- Buildings: `OVERMATCH_LOADTEST` events fell named instances at wall times
  (`src/net/loadtest.rs:362-385`); a scenario file can set real times today. The map has 74 houses.
- Length: `observe_s` up to 880 s (`harness.py:535-538`).
- Recorded per tick: wall and CPU time, stages, awake, tanks, Avian timers (`src/cost.rs:25-85`);
  contacts by kind, islands, thaw causes (`src/net/contact_census.rs:213-242`).
- Limits: 5 vCPUs (`harness.py:158`); `c7a.medium` failed 4 boots of 4 (MEASURED, `:173-174`).

## Experiments (one build, c7a.large pair, two clients, 32 Hz × 6, 3 rounds per session)
| # | Curve | Arms | Observed | Needs | Hours |
|---|---|---|---|---|---|
| E1 | Tick against awake pieces; settle without tanks | 1, 3, 6 houses felled at once (40 m apart); 3 felled 5 s apart; two tanks shuttling on open ground | 150 s | scenario files | 3.0 |
| E2 | Accumulation | 12 houses, one per 60 s; one per 20 s | 780 s; 400 s | scenario files | 1.8 |
| E3 | Settle with tanks | park off the pile; park on it; junction shuttle | 600 s | recorder field | 2.3 |
| E4 | Tick against tanks | 2, 4, 8, 16, 32, 60 shuttling, no rubble; 60 with 3 houses felled | 60 s; 150 s | scripted tanks | 2.0 |
| E5 | Cores | E1's 3 and 6 and E4's 60 on c7a.xlarge, one client on c7a.medium | 150 s | one boot probe | 0.2–2.4 |

E1 reads the slope of tick ms on awake pieces by arm, solver µs per constraint, CPUs busy against
the number of separate piles, seconds to zero awake. E2 reads awake pieces between collapses and
the idle tick after each against the fresh one. E3 must record awake pieces in islands holding a
tank (new).

## Build first (one lane)
`src/net/harness.rs`, `src/net/server.rs`: the script also drives bot tanks spawned at its poses,
never firing. `scripts/aws/drive_price.py`: a `bots` field. `src/net/contact_census.rs`: awake
pieces in tank islands. `scripts/aws/harness.py`: keep `pieces` and `targets` with the tick rows.
Not measurable without more: the send cost of 60 real links; rounds and hits; pieces riding a
moving tank.

## Capacity model
tick = (b + a·tanks + p·awake) × (σ + (1 − σ)·2/cores); frame = tick + s·clients.
| Coefficient | Today, two cores | Label |
|---|---|---|
| b + 2a | 1.38–1.44 ms | MEASURED (reprice) |
| a, per tank | 0.2–0.7 ms open ground; 1.2–1.4 ms in rubble | DERIVED |
| p, per awake piece | 53–81 µs | DERIVED (reprice) |
| σ, serial share | 0.65–0.75 | DERIVED (profile) |
| s, per client | 0.2–0.35 ms | DERIVED (profile) |
| peak awake per collapse | 150–360 | DERIVED (reprice) |
| r, pieces kept awake per working tank | 27–44 | DERIVED (reprice) |

Estimates today (DERIVED): two cores at 60 % hold 240–327 awake pieces beside two tanks, or 25–90
tanks with no rubble. 30 against 30 with three collapses: 36–129 ms a tick on two cores (1.2–4.1×
the budget); eight cores at today's σ: 27–105 ms. Rubble is asleep 8–9 s after the tanks park
(MEASURED, passes) and never under a working tank (680–691 awake at 54 s, MEASURED, reprice).

## Decision rule
Scale the server and settle the rubble if: p stays under 60 µs and linear to 1,000 pieces; three
separate piles keep ≥ 1.6 CPUs busy or four cores cut the tick by 30 %; piles without tanks reach
zero awake within 15 s; the idle tick after 12 houses is within 10 % of fresh; a is under 0.3 ms.
Rethink if: 60 tanks with three collapses exceed 62 ms a tick while σ stays above 0.6; the slope
rises with pile count; awake pieces or the idle tick ratchet up with each collapse.

Order: E1 then E2 on today's main while the lane is built; then E3, E4, E5. About 11–13 h of
harness time.
