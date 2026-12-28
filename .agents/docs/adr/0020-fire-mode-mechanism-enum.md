# Fire mechanism is a spec-level enum

> **Status: accepted. The mechanism decision stands; its original local timer/belt storage was
> superseded by [[0029-weapon-gate-is-tick-correlated-authority-state]]; a `Single`'s one reload
> time by places with their own load times, and the infinite reserve of call 1 by one finite pool of
> spare belts a tank (both in `design/loading.md`). The `rpm` is the gun's (`assets/guns/`), the belt's
> size and tracers are the tank's (`belts`), and `Automatic` keeps the seconds of a change.**

A weapon's fire mechanism — single-shot with a per-round reload versus belt-fed automatic — is one authored fact, `FireMode`, on `WeaponSpec`:

```rust
enum FireMode {
    Single    { reload_secs: f32 },
    Automatic { rpm: f32, belt_size: u32, belt_swap_secs: f32, tracer_every: u32 },
}
```

It replaces the flat `reload: f32` + `tracer_every: u32` pair, under which the 88 and the MGs ran one code path that was quietly wrong for both: the 88 authored a `tracer_every` it only consulted vacuously (`1` = "every round", because the field existed), and the MGs' authored 750 rpm cyclic rate was smuggled through the *reload* machinery as `reload: 0.08` — which made rate of fire crew-gated. That was a latent trap: the old reload tick froze the timer whenever the weapon's `load` requirement was unmet, so a dead Loader would have frozen an MG's cyclic rate mid-belt, a thing no crew casualty physically does. The mechanism split makes the crew-gate split expressible.

## The owner's four calls (2026-07-12)

1. **Finite belt, infinite reserve.** An `Automatic` fires from a `belt_size`-round belt tracked as sim state; there is no stowed-ammo inventory behind it. Running dry automatically starts a `belt_swap_secs` swap — ammunition *pressure* (bursts get interrupted; a dry gun is vulnerable for seconds) without an ammo-management meta the alpha doesn't need.
2. **The swap is crew-gated; the cyclic interval is not.** The belt swap is the human act, gated by the same `load: Requirement` machinery as the 88's reload (nobody in action to load = frozen swap = silent gun). The `60 / rpm` interval between rounds is mechanism and ticks unconditionally. `WeaponGate::worked` steps the crew's work, never the interval.
3. **No overheat — deferred.** The enum is the extension point: an overheat model adds fields to `Automatic` (or a new variant) without touching `Single` or the flat spec fields.
4. **`belt_remaining` enters the determinism hash.** The value now lives in `WeaponGateState`, which `trace::hash_tank_state` folds in whole, in the `hrld` stream. Contrast `rounds_fired`, which stays deliberately excluded: it only picks which rounds trace — a cosmetic phase that a dropped predicted shot can legitimately skew, and hashing it would flag that benign skew as divergence. The rule the pair demonstrates: *fire-gating state hashes; cosmetic-phase state does not.*

## Consequences

**One fire system, a `match` per weapon.** `shooting::fire` stays singular with a `match` on `FireMode`; the mechanisms are arms, not systems. The schedule edges (`work_weapons → fire → apply_picks` before `ConsumeCommandEdges`; recoil after fire) are determinism-load-bearing — the MEASURED 2026-07-10 recoil-order divergence came from one missing edge — and a per-mechanism system split would force every such edge to be re-proven per pair. Eligibility is root-resident in `WeaponGate`; recoil and cosmetic tracer phase remain root-resident in `TankSim::weapons`.

**No timer that changes every tick.** A belt's cyclic interval is the moment its mechanism is ready again; the crew's work, on a belt or a shell, is what was left of it at one tick and the rate it goes on at (`tank::loading::CrewWork`), and it waits where it is while nobody can do it.

**`Trigger` is pure input routing.** Which command field a weapon reads (`Primary` → `fire_primary`, `Secondary` → `fire_secondary`) stays `Trigger`; *how* the weapon consumes it derives from the mode — `Single` consumes a click edge, `Automatic` reads a held level. The original mechanism change left `TankCommand` and the wire untouched. ADR-0029 later added `WeaponGate` to the wire without changing this input-routing decision.

**Belts start full.** `WeaponGateState::stowed` spawns an `Automatic` with a whole belt — a fresh belt is spawn config, like a loaded 88. Starting dry would hand every MG a phantom first swap, or a crew-dead spawn whose belt never fills.

**Tracer identity per mode.** `tracer_round` (the belt arithmetic) is called only in the `Automatic` arm; a `Single`'s round always traces — its visual is the shell scene, not a streak, so "tracer" is just "visible round".

## Alternatives rejected

- **Component split** (`SingleShot` / `AutomaticFire` components, per-mechanism fire systems): two systems mutating `TankSim` means re-proving the determinism-critical ordering per pair (the recoil-order lesson), and the "which component does this weapon carry" invariant becomes checkable only at runtime. The enum makes the mechanism a closed, exhaustively-matched fact.
- **Optional fields on `WeaponSpec`** (`belt_size: Option<u32>`, keep `reload` + `tracer_every` flat): every invalid combination — an 88 with a belt, an MG without one, a `tracer_every` on a single-shot gun — parses fine and needs prose + validation code to reject. ADR-0010/0011's point is that the schema should refuse what the sim can't mean; the enum does it in the type.
- **Crew-gating the cyclic interval** (status quo): rejected as the trap described above.
- **A reserve per gun**, as a field of `Automatic`: a tank's guns fire from the same drums or bags, so a count at each gun would leave one gun dry beside another's spares.

## Related

[[0029-weapon-gate-is-tick-correlated-authority-state]]
