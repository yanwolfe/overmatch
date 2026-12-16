# Timber's cut and its snap: the attack (#436), 2026-12-11

Subject: the game's building destruction model, game state only: an adversarial read of
`timber-fracture-design-2026-12-11.md` (TF) before its slice 1; nothing built or run. MEASURED: a
source's value or a baked file, read here. DERIVED: arithmetic here. READ: a repo file. ASSUMED:
chosen here. PIN: `pinning-design-2026-12-11.md`. W179: Ranta-Maunus, Denzler and Stapel, VTT
Working Papers 179 (2011), `publications.vtt.fi/pdf/workingpapers/2011/W179.pdf`.

**Holds.** `Edge::stress` on a `b × h` face is `N/bh + 6M/bh²` (DERIVED from READ
`bondsolve.rs:173, 499`). The dry row moves nothing but wall_boards until slice 4: no attachment
is `Seam("Wood")`, no shipped `"Wood"` element holds two chunks (READ). TF's arithmetic and counts
recompute (DERIVED). WH not re-read (403); a search summary shows its 74,000, 8,900, 2,400 kPa.

## 1. The cut's geometry
- **The range is four fixtures', not the law's.** A piece is 0.5 to 1.5 of `L/n`, and `L/n` runs
  1.2 to 2.0 m at `n = 2`: 0.6 to 3.0 m (DERIVED). wall_boards' post cuts to 0.61 to 1.84 m.
- **A length never snaps again.** It is one chunk with no bond: a 2.4 m length across a 2 m gap
  carries the tank for good. Slice 4's "a board bridging two chunks snaps" needs a cut in the gap.
- **The draw is an unlabelled `Taste`.** Without it house_1's 26 roof boards cut on three straight
  lines a plane (DERIVED); with it the least piece halves (3.7 kg, which PIN's kill lines read).
- **The read.** A length reads as broken only once slice 2 tears its end; slice 4 does not wait
  for slice 2. hall_1's 0.40 m course gives slabs 2 to 6 widths long: 320 of its 486 pieces.

## 2. Strength
- **A standing bond is asked only at a hole** (READ `parts.rs`), so a ram reads the block law.
  Whole, a fence board gives at its nails, 324 N (DERIVED: 3.24 kPa READ × five 0.02 m² faces).
  Cut, a pressed length holds 89 kN (TF); six are twelve faces, 534 kN, over the 503 kN a 57 t
  hull can push (DERIVED, μ 0.9 ASSUMED). Slice 1 builds the owner's objection on the proving wall.
- **The landing is decided by an `Unknown`, not the strength.** A member is rigid, so a blow peaks
  at its contact's stiffness: 122 kN for the 29.6 kg board at 7.67 m/s on a brick chunk (DERIVED:
  Hertz, READ `contact_law.rs`), where a centre blow passes 74 MPa at 7.5 kN and 40.2 MPa at 4.1 kN
  (DERIVED: free bar, FL/8). So `fracture_energy` (23,940 J/m², `Unknown`) alone decides: flat on
  a chunk one cut opens from 0.85 m, two from 1.7 m, all three from 2.55 m; end first, none below
  3.4 m (DERIVED: 239 J a section, the wood's share 0.97 ASSUMED): TF's two absurd ends. Missing:
  the member's bending compliance. A whole 3 m fall as uniform bending is 30 MPa, `v √(3Eρ)`.
- **The round's look-for is underived.** `Load::lame` is `3E/(8πd³)(1 − 3cos²θ)` (READ
  `fracture.rs:1401`): a section face in line with the hit is compressed at any strength, so the
  reachable ends are a hole, or the nails going and the board leaving whole.

## 3. The grade
**The default holds.** W179 Table 5, "All above": ungraded Norway spruce sawn timber, 38 × 100 to
44 × 200 mm, seven countries from Sweden to Ukraine, EN 408 bending on edge, adjusted to 150 mm
depth (EN 384): **mean 40.2 MPa**, CoV 0.32, n 2,776, country means 34.8 to 43.7 (MEASURED by
W179, READ here). A population mean, not characteristic: its 5th percentile is 22.9 MPa (DERIVED,
lognormal). Tension, Table 7: 27.5 MPa, so the one `tensile` field overstates a pure pull 1.46
times. The row then mixes it with red spruce's clear values: the label says so.

| at 40.2 MPa (at 74), DERIVED | P* at 1 m, 2 m | under 24 kN |
|---|---|---|
| house board | 13.4, 6.7 kN (24.7, 12.3) | snaps at both: the 72-of-74 knife edge goes |
| hall course | 26.8, 13.4 kN (49.3, 24.7) | holds at 1 m at 90 %, snaps at 2 m |
| rafter flat; on edge | 53.6, 26.8; 107, 53.6 kN | flat over 2 m at 90 %, a coin toss; on edge 45 % |

A roof board's own weight asks 166 of 3,350 N·m, 5 %. **But 24 kN is not the pin's load:** it is
23.6 kN MEASURED on the contact pinning deletes (READ `carry-36.md`, row c, of the track contact
experiments). PIN's hull climbs the board and its stop bears, up to a side's 280 kN (DERIVED): the
rafter on edge over 2 m then reads 210 MPa. "The rafter holds" is a pass condition by member name.

## 4. The pitch
1.6 m stands, on cost and look, not bytes. hall_1 at 0.8 m is 1.12 MB by record kind (DERIVED; TF
1.2 MB), but `BAKED_BYTES_MAX` is a repository rule on file size (READ
`tools/src/construction.rs:288`), no cut's reason. At 0.8 m, 933 more chunks are 11 to 21 ms by
TF's slope (DERIVED), past the 18.75 ms bar alone, and the hall's course pieces are 1 to 3 widths.
At 40.2 MPa the house board's spans that hold where they should snap are 0.56 to 2.5 m, not 1.03.
Joints 245 → 522 and 1,740 → 2,900 are part-graph edges settled per push-only change: Unknown.

## 5. The ban, the principles and the slices
- No new rule stops a contact or bond answering, nothing phases, no number is tuned. Found: pass
  conditions by member name (ADR-0034); a byte limit as a cut's reason; the unlabelled `Taste`; a
  kill line with no reader ("a timber bond cracked under gravity at load": inner bonds are judged
  only at events); `Kernel::hold` cracking every bond over its limit at once (READ `kernel.rs:289`).
- Slice 1 shares no source file with PIN's lane (READ its diff: `src/track/contact/run_face.rs`).
  It is not "no shipped building": wall_boards is on kalinovo, so the digest moves, and the scab
  change takes all three green rows' trees to 2.4 MPa (READ `materials.ron:519, 560, 604`).
- Its fixture cannot fail: the formula is exact, and the same 0.98 / 1.02 limit is already held
  on a disk (READ `parts/tests.rs:207`). It covers the polygon branch and kills nothing.

## Verdict: build slice 1, with these changes
1. **Grade.** `tensile` 40.2 MPa, `Measured`, W179 Table 5 with its scope; the grade's `Unknown`
   row goes; TF section 3's expectations restated from section 3 here.
2. **Fixtures that can kill it,** beside the gate: the baked board through `crumble`'s harness,
   flat and end first, from 1, 2 and 3 m, reporting cuts opened; `bound`'s price for a pressed
   length, whole against cut; every cut member's kernel holding its own weight at load.
3. **Look-fors.** The round's derived from `lame` or replaced; the nose-to push named as a known
   absurd end; a blast on a trunk, before and after, in the report.
4. **Text.** The range as the law gives it; the draw a `Taste`; the pitch a cost `Resolution` with
   its error at 40.2 MPa and no byte reason; the member's bending compliance a named error.
5. **Before slices 3 and 4.** Kill lines by section stress, never by member; the pin cracks the
   worst bond first; slice 3 shows one length across its gap as the pitch's error; slice 4 waits
   for slice 2, takes slice 5's kill line (a creeping hull held by standing timber; slice 5 first
   if it fires) and asks for no board whole after the hull crossed it, not "no 6.6 m board".
