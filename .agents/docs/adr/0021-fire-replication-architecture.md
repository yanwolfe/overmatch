# Shot replication separates trajectory presentation from authoritative consequence

> **Status: stands, with own-fire presentation governed by
> [[0037-one-authoritative-timeline-and-view-overlays]]**: fire intent and own recoil response
> are view overlays.

Subject: the game's fire presentation and damage model; game state only. The authority resolves
every projectile contact, penetration, ricochet and HP dose. Own fire presents from its server
announcement ([[0037-one-authoritative-timeline-and-view-overlays]]); no transient shot message
grants gameplay authority. Replicated combat state remains the durable result; shot messages explain and
present discrete causes and confirmations.

## Identity and source facts

`ShotId { CombatantId, weapon, fire_tick }` is constructed with the shell at spawn. A weapon slot
fires at most once per fixed tick, which makes the tuple unique: the gun registry refuses a cyclic
rate above one round a tick. A mechanism that can emit twice from one slot in one tick must widen
`ShotId` before shipping.

A gun's next round is due at a time, not a tick, so a burst keeps the sheet's rate.
`FireEvent::into_step` says how far into its tick the round left, and its origin and birth stand where
the hull has carried the muzzle by then. The authority flies it from the tick's start; a client draws
its whole flight, contacts included, from the moment it left, so tracer and flash are as evenly spaced
as the gun fires and stay on it. (The machine gun is silent until its recordings land.) A hit is therefore drawn less than a tick
after the authority resolved it. Flying the authority's round only the rest of its first tick was the
alternative: a special step in the march, for a difference no player can see.

## Delivery classes

| Fact | Delivery | Reason |
|---|---|---|
| Owner `WeaponGate` and `WeaponFuzes` | Ordered reliable replication insertion; unordered unreliable mutations with latest-state acknowledgement | Snapshots converge, but may coalesce several consumptions; they do not identify fires. |
| Every weapon's `FireEvent` | Individual message on `OutcomeChannel` (`UnorderedReliable`) | A round the authority fired is one every player sees, late rather than never; reliability supplies no finite arrival deadline. |
| Every weapon's `FlightOutcome` (including ricochet and impact) | Individual message on `OutcomeChannel` (`UnorderedReliable`) | An announced round must follow the authority's complete path, including automatic fire; large paths may fragment. |
| Owner-private `DamageConfirm` | Individual message on `DamageChannel` (`UnorderedReliable`) | An authority-confirmed dose must reach its shooter exactly once and must not disclose target internals to observers. |

DERIVED from `src/net/protocol.rs` channel/component registration and
`src/net/shot_transport.rs` queue and send rules.

One round is one message, whatever fired it. `FireEvent` names its tank by `CombatantId` and holds no
entity, so Lightyear encodes it once and every recipient's link repeats the same bytes until that
recipient acknowledges them.

Two other ways to announce a machine gun lost:

- **Expiring copies.** Three copies on successive ticks cost three times the bytes on every line, and
  a loss window as long as the copies' span took all of them: a hole in the burst, and hits with no
  round. **MEASURED 2026-12-27** (hosted, sixty guns at their real rate, one client over real UDP):
  three gaps of 219 ms cost 900 of 19,200 rounds that way and none this way, for a quarter fewer
  bytes; under scattered loss a repeated round starts late instead, 39 ms typically at a 47 ms round
  trip and 102 ms at 78 ms, for about the share of packets lost.
- **Start and stop of a burst.** The fewest bytes, but a lost stop leaves the client drawing rounds
  the authority never fired, a joiner needs a snapshot, and the client must rebuild bore, birth and
  tracer. The cure for the first is word of each round, which is this message again.

The authority captures the owning connection when a shot fires. A later damage receipt targets
only that owner and contains stable shot identity plus the authority damage tick—no target entity,
HP amount, crew state, or module state. Public and private facts never share a recipient boundary.

Lightyear's configured channel priority fields are not an enforced bandwidth policy while its
bandwidth limiter remains disabled. Separate channels currently provide delivery and disclosure
seams, not a claimed cross-channel scheduler guarantee. Enabling Lightyear's post-packing token
bucket is blocked on a representative whole-link baseline: it would also cap replication and can
delay a quota-rejected reliable packet until its normal resend interval. No arbitrary quota is a
correctness default.

## Receive rules

- No receive rule infers causality from cross-channel arrival order. `ShotId`, ricochet sequence,
  and `after_bounces` carry the ordering facts.
- A fire resolves to the one tank carrying its `CombatantId`. While none or two carry it, the fire
  waits in a bounded queue.
- Ricochet and terminal facts enter the sanctioned-outcome buffer without waiting for a shooter
  entity. A received ricochet re-seeds the cosmetic shell from the authority's post-bounce state.
  Each shot stores at most **DERIVED 100 bounces**, matching the maximum reconstructible segment
  count; excess distinct outcomes fail closed and are traced as capacity drops.
- The channel hands over each message once (READ in Lightyear 0.31.0's reliable receiver), so neither
  a fire nor an owner-private damage receipt has a ledger of its own: the authority confirms a shot
  once. A round that arrives and is not drawn is counted and logged as a warning. An explicit Battle
  epoch in `ShotId` is a
  blocking prerequisite for any session flow that keeps one connection alive across Battles;
  match-local ids may not be reused before it exists.
- A cosmetic shell that reaches armor without a sanctioned outcome holds invisibly for a bounded
  interval, then dissolves. It never improvises the authority's result.

## Evidence and remaining tuning

For the two shot channels `net::shot_transport` records the sum of per-link messages that Lightyear
has sent but not seen acknowledged, their greatest first-send age, and count high-water marks. It
does not claim bytes, application facts accepted but not yet packed, or delivery. The same gauges
are written to an armed shot trace whenever their summary changes.

`net::shot_loss` exercises production protocol registration over real loopback UDP with seeded
10 % inbound loss, on the shooter and one observer: each draws every round the authority fired
exactly once and no other, alone and through a second of thirty tanks' machine guns at their real
rate; every sanctioned ricochet carries; a cannon shot's `DamageConfirm` presents once, on its owner;
a total loss of 200 ms inside the burst leaves no hole; and a late-joining observer receives public
status and never private combat state. The same invariants were once measured at scale with a
30-combatant × two-weapon volley and a 30-receiver probe, since retired:

**MEASURED on 2026-07-13, historical:** repeated local runs presented all 1,800 volley
receiver/shot pairs exactly once at 10% configured inbound loss, delivered the contended cannon fire
exactly once to all 30 receivers, and delivered its damage receipt once to its owner and to no
observer. One run took 4.05 seconds; the slowest cannon presentation completed after 44 harness
orchestration steps. Raw counters remain opaque Lightyear link payloads—including control,
acknowledgements, and replication—not per-shot bytes or IP/UDP headers.

**MEASURED on 2026-07-14:** a late-joining observer received the existing root's public status with
zero `NetCrew` and zero owner-private ammunition arrivals, including transient component additions.
The 30-receiver probe also observed nonzero sent-unacknowledged high-water marks for both reliable
channels and both gauges returned to zero after its settlement window. These are local-loopback
harness results, not a production Internet envelope.

Per-recipient visual interest and an enforced aggregate whole-link bandwidth budget remain acceptance
work before claiming a production 30-player network envelope; gameplay-visible tanks may not be
hidden as an optimization.

## Related

[[0014-sim-view-split]] · [[0015-divergence-doctrine]] ·
[[0016-replicate-causes-derive-consequences]] ·
[[0017-mutual-contact-resolves-on-the-authority]] ·
[[0018-wire-surface-fingerprinted-and-refused]] ·
[[0029-weapon-gate-is-tick-correlated-authority-state]]
