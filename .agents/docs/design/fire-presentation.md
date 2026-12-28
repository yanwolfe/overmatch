# Announced fire owns its trajectory

Subject: Overmatch's fire presentation and damage model; game state only. Issue #388.

## Decision and alternatives

Only a validated server announcement authors a cosmetic round. Its `ShotId` joins the authority's
path; a belt count cannot supply identity, bore pose, physical birth, fired load or tracer phase.
Own and remote fire share the reconstruction path in `net::client`.

The deleted belt-derived fallback waited for an estimator-sized interval, synthesized an unkeyed
round from the current muzzle, then swallowed the later announcement. This broke two ADR-0021
receive rules: "No receive rule infers causality from cross-channel arrival order" and a cosmetic
shell "never improvises the authority's result." A snapshot's consumption count cannot prove an
announcement lost. A cursor-held announcement could also race the fallback when the cursor crossed
several ticks in one frame.

The deletion also fixes main-gun presentation: a lost packet carrying the reliable announcement
could outlast the fallback's wait. The fallback drew a round without its server path or ricochet,
then swallowed the resent keyed announcement.

A round is missing only when it arrives past the catch-up horizon. The belt count is the authority's,
replicated apart from the announcement: that it drops proves no announcement, and that none came
proves no refusal.

Rejected alternatives:

- **Wait longer:** unordered delivery supplies no finite maximum lateness. An observed quantile
  cannot become a loss bound.
- **Adopt a synthetic round by belt order:** coalesced counts and reordered announcements do not
  identify a one-to-one mapping; the provisional trajectory also invents the authority's result.
  The removed fallback is preserved in git at `7c0156e3`.

## Delivery facts

[ADR-0021's delivery table](../adr/0021-fire-replication-architecture.md#delivery-classes)
owns delivery guarantees and their rationale.

## Player outcomes

DERIVED from `net::client` release, `vfx::muzzle`, `sfx`, and `crew_ui`. Ages run from the moment the
round left to the releasing cursor.
The cue window is owned by `assets/vfx/fire_cues.ron`; the catch-up horizon is owned by
`late_round_s` in `assets/net/client.ron`. A tracer is drawn only if the announced round's visual
and tracer phase call for it. Reliable paths join independently of announcement arrival order.

| Own-gun case | Machine gun: sees / hears | Main gun: sees / hears |
|---|---|---|
| Announcement on time | Keyed round and path, muzzle flash, report; recoil if the weapon has it. | Keyed round and path, muzzle flash, report and barrel recoil. |
| Late within the cue window | Round catches up along its path; flash, report (from as far into it), recoil if configured. | Round catches up along its path; flash, report and barrel recoil. |
| Late past the cue window, within the catch-up horizon | Round catches up along its path; no flash or report; recoil if configured. | Round catches up along its path; no flash or report; late barrel recoil. |
| Late past the catch-up horizon | No round, flash, report or recoil; warned of, and traced as `stale_release`. | Same omission and diagnostic. |
| Announcement lost | A live connection sends it again until it arrives: the case is one of those above. A disconnected connection promises no further presentation. | Same. |

A machine gun's report comes a little after its flash, to keep the gun's own beat (`sfx::gun`). Its bar
follows the replicated belt in every row, independently of the announcement;
it can drop before the round appears. So can the main gun's count and arc.
For either gun, a reliable damage confirmation is independent of presentation: a hit marker can
appear before its round, or without one when the announcement came past the horizon.

## Regression witness

`net::client::tests::belt_arrival_cannot_discard_an_announced_round_or_its_path` mounts the shipped
own-fire and ballistics plugins. It covers both announcement/belt orders and both path/announcement
orders. It requires no round before the announcement is released,
then exactly one keyed round, one recoil presentation, and one played sanctioned bounce.

DERIVED by reading the removed fallback: with the belt arriving first, its synthetic projectile
violates the initial zero-projectile assertion before the later identity assertion can run.
The regression guards both assertions.
