"""Write the wall-ram spring probe's six drive scripts into the report folder."""
import os

out = "<bay>/.agents/scratch/wall-ram-spring-2026-12-09"
os.makedirs(out, exist_ok=True)
poses = {
    "end": [(-440.7549, 120.7487), (-440.7903, 120.7555), (-440.7194, 120.7419)],
    "face": [(-442.0904, 122.0647), (-442.1258, 122.0715), (-442.0550, 122.0579)],
}
what = {
    "end": "end-on: the hull heads along house_0026's -Z axis on its west wall's centreline\n// (x_h -1.875), into that wall's end at the north corner",
    "face": "face-on: the hull heads along house_0026's -Z axis on the north gable's\n// centreline (x_h 0), into the gable's face",
}
nudge = ["unnudged", "nudged 3 cm across and 2 cm back", "nudged 3 cm the other way across and 2 cm forward"]
for drive, ps in poses.items():
    for k, (x, z) in enumerate(ps):
        with open(f"{out}/{drive}-{k}.ron", "w") as f:
            f.write(
                f"""// The wall-ram spring probe's drive {drive}-{k} (`OVERMATCH_HARNESS`, `net::harness::Script`), the
// game's destruction model, game state only. {what[drive]};
// start {nudge[k]}. The server drives the player's tank at full throttle after the lead.
(
    server_drives: true,
    drive: Ram(hold_m_s: Full),
    spawn_poses: [(at: ({x}, {z}), rot: (0.0, 0.925282, 0.0, -0.37927988))],
)
"""
            )
print(sorted(os.listdir(out)))
