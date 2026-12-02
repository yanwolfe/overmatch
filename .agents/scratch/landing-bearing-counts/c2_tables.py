#!/usr/bin/env python3
"""Landing-bearing counts, C2 (game state only): the measured knock (house_0074's 660-chunk piece,
631.4 N s at 0.278 m/s) with the blow as the only source, solved at the law's two levels and at
one, on the piece with every joint whole and as landed. MEASURED on the offline replays.

The far wall's free body beyond each cut: the section's joints, the boundary joints to chunks off
the wall (one level: kernel joints; two levels: none, the part graph's hand-off is in the applied
load), the applied load and the inertial load. Strain energy is checked against the work of the
framed loads through the solved field (Clapeyron).

Usage: c2_tables.py C2_JSONL...
"""
import json
import sys


def norm(v):
    return sum(x * x for x in v) ** 0.5


def main():
    for path in sys.argv[1:]:
        print(f"\n# {path.rsplit('/', 1)[-1]}")
        rows = [json.loads(l) for l in open(path)]
        r0 = rows[0]
        print(f"tick {r0['tick']}, n {r0['n']}, blow peak {r0['blow_force_n'] / 1e3:.1f} kN, collision T "
              f"{r0['collision_j']:.1f} J, side share {r0['side_share_j']:.1f} J, far wall element "
              f"{r0['wall_element']} ({r0['wall_chunks']} chunks)")
        print("| level | state | over by distance <0.5/1/2/4/8 m (of joints) | first-pass over | far wall over | "
              "largest ratio | strain energy J: opening, sliding (Clapeyron) | part graph J | scalar ops |")
        print("|---|---|---|---:|---:|---:|---|---|---:|")
        for r in rows:
            bands = " / ".join(f"{b['over']} ({b['joints']})" for b in r["by_distance"] if b["joints"])
            largest = max(b["max_ratio"] for b in r["by_distance"])
            print(f"| {r['level']} | {r['state']} | {bands} | {r['cracked']} | {r['wall_over']} | {largest:.1f} | "
                  f"{r['energy_kernels_j'][0]:.0f}, {r['energy_kernels_j'][1]:.0f} ({r['work_of_loads_j']:.0f}) | "
                  f"{r['energy_part_graph_j'][0]:.1f}, {r['energy_part_graph_j'][1]:.1f} | {r['ops']} |")
        print("\nfar wall joints sampled (ratio of the worst traction to its limit):")
        for r in rows:
            cells = ", ".join(f"{j} {ratio:.1f}" if ratio is not None else f"{j} -" for j, ratio, *_ in r["sample"])
            print(f"  {r['level']} / {r['state']}: {cells}")
        for r in rows:
            fw = r["far_wall"]
            h = fw["handoff"]
            if h:
                hand = (f"handed {[round(x) for x in h['handed_n']]} N (|{norm(h['handed_n']):.0f}|) against the "
                        f"part's load in the piece's rigid motion {[round(x) for x in h['rigid_inertial_n']]} N "
                        f"(|{norm(h['rigid_inertial_n']):.0f}|) over {h['interface_joints']} interface joints "
                        f"({h['part_chunks']} chunks, {h['mass_kg']:.0f} kg); largest handed "
                        f"{h['largest_handed_pa'] / 1e6:.2f} MPa on joint {h['largest_joint']}")
            else:
                hand = "no first-level part (one level)"
            print(f"\n{r['level']} / {r['state']}: {hand}")
            for s in fw["sections"]:
                axis = "XYZ"[s["axis"].index(1.0)]
                print(f"  section {axis} at {s['share']:.2f}: carried {s['carried_n'] / 1e3:.1f} kN over "
                      f"{s['cut_area_m2']:.2f} m^2 (mean {s['mean_pa'] / 1e3:.0f} kPa, peak {s['peak_pa'] / 1e6:.2f} MPa); "
                      f"boundary {s['boundary_n'] / 1e3:.1f} kN, applied {s['applied_beyond_n'] / 1e3:.1f} kN, "
                      f"inertial {s['inertial_beyond_n'] / 1e3:.1f} kN, residual {s['residual_n']:.1e} N")


if __name__ == "__main__":
    main()
