# Landing energy share: report, 2026-12-02

Subject: the game's building-destruction model, game state only. When a moving chunk group lands,
the landing law (`src/debris/crumble.rs`) pays for the joints it cracks from the landing's
dissipated energy. This lane changes how much of that energy the group may spend.

## What changed

The law is `touches`' doc: each patch leaves the group its chunk's compliance share of `½ J v`
against whatever it meets (commit `0ba5cc84d`, then one review round).

**Before.** The group got the whole `½ J v` unless the other side was a moving group free to
crumble (`Patch::shared`, set from `rest_speed(point.other)`). The ground, a hull, a placed
construction and a moving group with a pending split all gave it everything.

## The share against each kind of side

Verified in the source (`crumble::meets`, `Contacts::other`, `contact_law::Contactor`,
`ConstructionKind::element_face`).

**Compliances.** `c = (1 − ν²)/E`, DERIVED from the data:

- brick: 1.090e-10 1/Pa. `E` 8.6 GPa is `Derived`; `ν` = 0.25 comes from
  `G` 3.44 GPa, which is `Unknown` (a stand-in isotropic G);
- wood: 7.929e-9 1/Pa. `E` 118.23 MPa is `Measured`; `G` is `Unknown`, the same stand-in;
- ground: 3.033e-8 1/Pa. `ground_youngs_modulus_pa` 30 MPa and `ground_poisson_ratio` 0.3 are
  both `Unknown` in `assets/ballistics/physical_laws.ron`.

**Shares.** The brick-against-ground share, 0.0035809, was also printed by the new test's failure
message under a mutant (MEASURED).

| Other side | What `meets` reads | Its compliance | Brick chunk's share | Wood chunk's share |
|---|---|---|---|---|
| Terrain (heightfield) | `Contactor::ground()` | 3.03e-8 (`Unknown` data) | 0.358 % | 20.7 % |
| A chunk of a placed construction, of a moving group (also one with a pending split), or of a frozen piece (which keeps `Piece` and `Breakage`) | `Contactor::chunk`, by its material | brick 1.09e-10, wood 7.93e-9 | 50 % vs brick, 1.36 % vs wood | 98.6 % vs brick, 50 % vs wood |
| An intact element of a placed construction | `element_face`: a breakable element's material; one that never breaks, its substance's facts | as its material | as a chunk of it | as a chunk of it |
| A hull, a launched turret, a belt's soft run, an operator stress piece, any other collider off the Terrain layer | `Contactor::RIGID` | 0 | 100 % | 100 % |
| A graybox block, or the play area's edge wall (Terrain layer, no chunk or element) | `Contactor::ground()` | 3.03e-8 | 0.358 % | 20.7 % |

Two sides carry a stand-in, not their own number:

- **Zero: a hull and every other body.** `Contactor::RIGID` is a code constant whose doc labels it
  `StandIn` ("the body's material stiffness, which no body data carries"). No data holds it, and
  it predates this lane.
  - The truthful option: read the hull's armour substance. RHA (`E` 205 GPa, `ν` 0.29, both
    `Unknown` in `materials.ron`) would leave a brick chunk 96.1 % instead of 100 % (DERIVED).
- **Soil: a graybox block and the edge wall.** `meets` sees only their Terrain layer. A
  `Prototype::Block` names a substance in data (`church_proxy`: `"Brick"`), so its compliance is
  missing rather than soil's.
  - GitHub issue #304, "Debris strikes read the struck collider's material, not soil", owns this
    route. This lane's law now reads it for the energy as well as the force: a brick chunk landing
    on a brick block spends 0.36 % instead of 50 %.
  - No block is placed on the shipped map (`church_proxy` has 0 instances in `level.json`), so no
    drive reaches it.

**No case is swallowed.** A chunk or element collider whose owner carries no `Breakage` panics in
`meets`. Verified unreachable first: a placed root carries `Breakage` from spawn
(`construction.rs`), a piece from the command that attaches its colliders (`spawn_prepared`, which
inserts the body before either collider batch), no code removes it, a despawn takes its children,
and the refit that rehomes or despawns colliders runs after the landing (`LandingSet`). The only
owner-less chunk colliders, a `track::rubble` test fixture and the track sandbox's yard wall, are
in apps that do not mount the crumble. The brief named only the chunk collider; the element case
rests on the same facts, so it panics too.

**Two moving groups** spend `c_a/(c_a+c_b) + c_b/(c_a+c_b) = 1` of one collision's energy. A test
witnesses each side's share and their sum with brick against wood
(`two_groups_colliding_spend_one_collisions_energy`).

## A pre-existing finding, left (base-truths)

A group landing on standing cells is charged for one contact's energy by two laws.
`construction::breakage::bounded::settle` adds to each pressed cell the whole work its contact
point did on the body (`Bounds::work`: `p · ½(c0 + c1)`, `avian_ext::reaction_bound`), and the
landing law gives the group its share of `½ J v` for the same patch. Between them the contact's
energy is spent `1 + share` times (verified in the source): brick on brick 1.5, wood on brick 1.99,
brick on wood 1.01. On main it was 2. Cells the bounded law leaves rigid (an unbreakable element, a
buried cell, a face slid along) take nothing. The fix belongs to the bounded law, which this lane
does not edit.

## Method

Local drives on this Mac, through `scripts/aws/drive_price.py local`. The server and two headless
clients ran unattended and muted, no other game process ran, and memory pressure was normal before
each run.

- **Builds.** All four were dev profile with `--features dev_ui,bitprobe`:
  - main `d1fc69980`, unmodified (m0) and with a print-only probe (m1);
  - the lane `0ba5cc84d`, unmodified (l0) and with the same probe (l1).
- **The probe.** It is never committed. It prints one line per landing: the group's chunks, its
  ground patches and their closing speed, the energy it may spend, cracks, partings and
  fragments.
- **Drives.** `fell-all-18.json` (copied unchanged into `.agents/scratch/landing-energy-share/`
  from the diagnosis, `.agents/scratch/shattering-sites-diagnosis-2026-12-02.md`),
  `house-and-hall.json` and `junction-and-house-rubble.json`. Each ran twice on the probed build.
- **Determinism and neutrality.** MEASURED by comparing each tick's world fingerprint (awake,
  constraints, pairs, points, touching pairs, colours) and every work counter over the runs'
  common ticks:
  - m1 against m1, l1 against l1: identical in every tick on all three drives;
  - m1 against m0 (440 ticks) and l1 against l0 (527 ticks), all-18 drive: identical. The probe
    changes nothing.
  - Every per-site piece count and landing record repeats exactly.
- **Windows.** The observation is 60 wall seconds (55 for the junction drive), so the simulated
  span depends on the server's speed:
  - all-18: 13.6–13.75 s after the felling on main, 16.5–17.4 s on the lane;
  - house-and-hall: 60.1–60.2 s;
  - junction: 52.2–55.2 s.
- **"None awake by".** The first 1 s stats line after which the site has no awake piece, as
  simulated seconds after the felling. It resolves to one stats line, so runs a and b differ by up
  to 0.3 s.
- **"Shell's first ground touch".** The first landing of a group of 100 chunks or more that has a
  terrain patch. Ticks count from the felling, which is taken as the earliest-born landed group's
  tick minus one (DERIVED; it matches the diagnosis's t+2 for house_0004 and t+9/10 for
  house_0074).
- No wall-clock timing was taken.

## All-eighteen drive, per house site

MEASURED. Pieces and landings are identical in runs a and b.

| Site | Pieces, main | Pieces, lane | None awake by, s, main (a / b) | None awake by, s, lane (a / b) | Shell's first ground touch, main | Same touch, lane |
|---|---|---|---|---|---|---|
| house_0015 | 892 | 15 | 869 awake / 869 awake | 2.0 / 2.09 | t+5, 846 ch, 0.25 m/s, 252.5 J: 352 cracks | t+5, 846 ch, 0.25 m/s, 1.0 J: 1 crack |
| house_0021 | 889 | 18 | 889 awake / 889 awake | 0.81 / 0.97 | t+8, 848 ch, 0.18 m/s, 119.3 J: 255 cracks | t+8, 848 ch, 0.18 m/s, 0.4 J: 0 cracks |
| house_0004 | 882 | 19 | 830 awake / 830 awake | 0.81 / 0.97 | t+3, 857 ch, 0.19 m/s, 341.7 J: 623 cracks | t+3, 857 ch, 0.19 m/s, 1.2 J: 2 cracks |
| house_0019 | 879 | 19 | 879 awake / 879 awake | 4.22 / 4.09 | t+4, 248 ch, 0.29 m/s, 184.8 J: 27 cracks | t+4, 248 ch, 0.29 m/s, 0.7 J: 0 cracks |
| house_0071 | 868 | 17 | 866 awake / 866 awake | 2.0 / 2.09 | t+5, 178 ch, 0.26 m/s, 109.4 J: 89 cracks | t+5, 178 ch, 0.26 m/s, 0.4 J: 0 cracks |
| house_0012 | 862 | 16 | 862 awake / 862 awake | 2.0 / 2.09 | t+3, 853 ch, 0.15 m/s, 1.7 J: 4 cracks | t+3, 853 ch, 0.15 m/s, 0.0 J: 0 cracks |
| house_0025 | 857 | 748 | 817 awake / 817 awake | 637 awake / 637 awake | t+14, 620 ch, 0.16 m/s, 156.0 J: 25 cracks | t+13, 829 ch, 0.19 m/s, 0.0 J: 0 cracks |
| house_0074 | 845 | 769 | 845 awake / 845 awake | 625 awake / 623 awake | t+10, 648 ch, 0.37 m/s, 619.8 J: 740 cracks | t+10, 652 ch, 0.37 m/s, 2.2 J: 13 cracks |
| house_0005 | 184 | 208 | 184 awake / 184 awake | 12.94 / 12.81 | t+91, 187 ch, 0.41 m/s, 52.3 J: 74 cracks | t+94, 199 ch, 1.08 m/s, 2.1 J: 3 cracks |
| house_0001 | 35 | 35 | 1.75 / 1.88 | 2.0 / 2.09 | none | none |
| house_0003 | 19 | 19 | 1.03 / 0.81 | 0.81 / 0.97 | none | none |
| house_0010 | 19 | 19 | 0.72 / 0.81 | 0.81 / 0.97 | none | none |
| house_0026 | 18 | 18 | 1.03 / 0.81 | 0.81 / 0.97 | none | none |
| house_0064 | 18 | 18 | 1.38 / 1.47 | 1.62 / 1.78 | none | none |
| house_0062 | 15 | 16 | 1.03 / 1.16 | 1.62 / 1.78 | none | none |
| house_0016 | 14 | 14 | 1.75 / 1.47 | 2.0 / 2.09 | none | none |
| house_0073 | 14 | 14 | 1.38 / 1.16 | 1.19 / 1.38 | none | none |
| house_0072 | 13 | 13 | 1.38 / 1.47 | 2.0 / 1.78 | none | none |

"N awake" means the site still had N awake pieces when the window ended.

The whole run, MEASURED:

- **Pieces.** 7,323 on main against 1,995 on the lane.
- **Awake pieces.** The peak was 7,092 against 1,591. At tick 757 (13.6 s after the felling) they
  were 7,046 against 1,340.
- **Structure-stage operation counts.** Summed over ticks 322–757 (from the felling to the
  shorter run's end), main against lane:

  | Counter | Main | Lane |
  |---|---|---|
  | `assessed_owners` | 2,570,483 | 558,630 |
  | `structure_solve_columns` | 20,258 | 4,934 |
  | `factor_attempts` | 180,046 | 36,502 |
  | `factor_ops` | 1,193,346,534 | 1,055,537,880 |
  | `kernel_of_calls` | 24,370 | 9,343 |
  | `landings` | 138,517 | 23,138 |
  | `landing_passes` | 142,012 | 23,676 |
  | `landing_ops` | 1,268,518,302 | 1,125,860,176 |

**What moved.** Six of the eight sites that shattered (house_0004, 0012, 0015, 0019, 0021, 0071)
now come down as 15–19 pieces (main: 862–892), none awake by 0.8–4.2 s. house_0025 and house_0074
still shatter, and house_0005 gives 208 pieces against 184 (both under "The believable range").
The nine other sites move by at most one piece. Owner assessments, solve columns, factor attempts
and landings fall four to six times, kernel calls 2.6 times; `factor_ops` and `landing_ops` fall
only 11 %, because the pieces that remain are larger.

## House-and-hall and junction drives

MEASURED, run a (run b repeats every tick over the common span). The tanks do the breaking, so
both drives count from the recorder's start.

| Drive, build | Peak awake | Pieces at end (house_0046 + hall) | Frozen at end | `assessed_owners` | `structure_solve_columns` | `factor_attempts` | `factor_ops` | `kernel_of_calls` | `landings` | `landing_passes` | `landing_ops` |
|---|---|---|---|---|---|---|---|---|---|---|---|
| house-and-hall, main and lane alike | 311 | 494 (303 + 191) | 441 | 128,854 | 672 | 12,216 | 677,014,013 | 992 | 10,188 | 10,344 | 2,461,341 |
| junction, main | 719 | 872 (450 + 422) | 52 | 751,242 | 4,546 | 67,671 | 528,941,394 | 5,012 | 60,537 | 60,919 | 6,903,438 |
| junction, lane | 666 | 794 (366 + 428) | 95 | 727,667 | 1,330 | 61,430 | 650,322,999 | 4,070 | 55,511 | 55,867 | 4,329,109 |

The counts are summed over ticks 1–1926 for house-and-hall and 1–1732 for the junction drive.

**House-and-hall: nothing moved.** Every tick's fingerprint and work counters match main. All
10,208 landings crack, part and fragment exactly as on main. Their summed spendable energy fell
from 424 kJ to 275 kJ, but never bound an outcome in this drive.

**Junction: it diverges from tick 272.**

- The house's pieces fall from 450 to 366, the hall's rise from 422 to 428, and peak awake drops
  from 719 to 666.
- `structure_solve_columns` falls from 4,546 to 1,330, and `landing_ops` by 37 %. `factor_ops`
  rises 23 %, because larger pieces mean larger factors.
- Frozen pieces at the window's end depend on where each run's last stats line falls: lane run a
  had 95 at tick 1732 and run b 74 at tick 1670, while main had 52 in both runs (ticks
  1765–1766).

## The believable range

- **A shell set down from millimetres stays whole: now inside.** The shells' first ground touches
  close at 0.15–0.37 m/s, the speed of a 1–7 mm drop (DERIVED, `v²/2g`). On the lane they crack
  0–13 joints; on main, 4–740.
- **A wall toppling from standing still breaks up: inside.**
  - **house_0005's east wall.** It is 199 chunks, one group since t+58. It strikes the ground at
    t+95 at 7.49 m/s and spends 10,141 J on 445 cracks, giving 151 fragments.
  - **On main** it arrived already cracked: 167 chunks at t+93 spent 5,539 J on 264 cracks and
    gave 99 fragments.
  - **Why the energy is large.** The 10,141 J fits only if the struck chunks include wood
    (INFERRED). A brick-only share of the wall's `½ m v²`, about 139 kJ (DERIVED: 199 chunks of
    about 25 kg at 7.49 m/s), would be about 500 J. Which chunks struck was not recorded.
- **A piece falling from a storey still breaks up: inside.** In the lane's all-18 run, every one
  of the 21 ground landings of 4-chunk-or-larger groups at 5 m/s or more (a drop of 1.3 m or more)
  cracked: 1,325 cracks in all, and 433 fragments beyond one each. On main, 31 of 32 cracked
  (843 cracks).
- **Outside the range: house_0074 and house_0025 still come apart.** Their halves knock together
  brick on brick at 0.27–0.73 m/s (the speed of a 4–27 mm drop, DERIVED), and each half spends
  its 50 % share on dozens to over a hundred cracks. MEASURED, lane run a:

  | Site, tick | Groups (chunks) | Closing | Energy each | Cracks |
  |---|---|---|---|---|
  | 0074, t+7 | 660 and 158 | 0.27 m/s | 28.7 J | 60 and 36 |
  | 0074, t+16 | 198 and 189 | 0.73 m/s | about 139 J | 131 and 133 |
  | 0025, t+19 | 620 and 209 | 0.43 m/s | 37–38 J | 63 and 69 |
  | 0025, t+22 | 174 and 153 | 0.66 m/s | 85 J | 27 and 125 |

  - The share is not the cause: like against like is half by Hertz.
  - The cause is upstream of it: the field overloads hundreds of joints in a resting shell, and a
    crack costs about 0.8 J. This is the diagnosis's open "resting shell's self-weight overload"
    (its presses-only solve overloads 602–1625 joints in every shell).
  - It is reported, not tuned.

## Mutants

Each was run against the final tests, then reverted. Every red is in
`a_group_spends_its_compliance_share_against_any_side` unless named.

| Mutant | Assertion it turns red |
|---|---|
| `meets`' terrain arm returns `Contactor::RIGID` | the ground row's `meets` equality: left `RIGID` (0.0), right the ground (3.03e-8) |
| `meets`' element arm yields to the terrain flag (an element read as the ground) | the placed element row's `meets` equality: left 3.03e-8, right brick 1.09e-10 |
| One chunk's compliance for the whole landing (the first patch's) | "two unlike chunks: spent 0.6633483 J of 19.526485 J" |
| Main's law back: the whole unless the other side is a chunk | "the ground: spent 92.62259 J of 92.62259 J, its share 0.33167416 J" |
| The other side's share, `c_other / (c + c_other)` | the ground row (92.29 J), and `two_groups_…`'s per-side `energy ≈ dissipated × share` (its sum-to-one assertion alone would pass) |
| The whole against every side | the ground row, and `two_groups_…`'s per-side assertion |

Under main's law `two_groups_…` stays green, as it should: the old law already shared between two
moving groups.

## Tests and gates

The `landing_on` fixture hands the drop tests an explicit `½ M v²` budget, as on main, so they test
the force path alone; the share is pinned by the two tests above.

All passed on the review round's commit:

- `cargo fmt --all --check`.
- CI clippy: `--locked --workspace --all-targets --features dev_ui,bitprobe -D warnings`.
- `scripts/serial-cargo check --no-default-features --bin overmatch-server`. Its two warnings,
  unread audio fields, are not this lane's.
- `debris`: 55 passed. Its `MEASURED threshold` line: a 1,734 kg, 72-chunk part cracks from a
  0.125 m drop on the ground (1.567 m/s).
- **Readers.** 180 passed and 1 ignored (the on-demand pricing bed):
  - `construction::breakage`, which mounts `crumble::sim_plugin`;
  - `construction::fracture::parts`, which calls `crumble`;
  - `construction::tests`, for `element_face`, which builds `Contactor`s;
  - `tests::avian_contact_reduction` and `net::contact_census`, which read the landing's
    rest-speed gate;
  - the tree guards `tests::doc_citations` and `tests::flow_boundary`.
- **Who reads what.** `touches`, `Patch`, `landings` and `meets` are private to `crumble.rs`.
  `Contactor` is also read by `construction.rs` and `contact_law.rs`. No rendered string changed,
  so `tests::ui_ascii` was not run.
- **Backlog.** Of the rows naming `crumble.rs`, destruction-26 (parked by the owner) is untouched.
  destruction-35 (an ascending-group newtype) is left: its fix spans `fracture.rs`
  (`retain_group`, `loose_groups`) and `bounded.rs::cut`, files this lane does not edit. None was
  closed and none added.

## Client and wire

The law runs on the authority alone (`crumble::sim_plugin` is gated on
`not(resource_exists::<ClientReplica>)`). No client code calls `touches`, `landings` or `crumble`;
the only other caller is a test in `construction::fracture::parts`. Players receive the record and
the pieces. No client derives state from the energy, and no replicated type changed, so
`PROTOCOL_REV` stays at 109.

## Not determined

- **How long the remaining shatterers stay awake.** house_0074 and house_0025 were still awake at
  the end of the lane's 16.5–17.4 s window. The diagnosis measured house_0074's pile alone awake
  for 90 s on main.
- **Which chunks struck in house_0005's wall landing.** The probe recorded no materials.
- **Whether the hosted platform reproduces these counts.** That remains the diagnosis's open
  question about house_0071.
- **Junction drive.** Why the hall gains six pieces while the house loses 84 was not traced. The
  divergence starts at tick 272.
