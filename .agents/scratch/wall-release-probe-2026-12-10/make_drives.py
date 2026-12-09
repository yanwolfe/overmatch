"""Write the wall-release probe's drive scripts into drives/ (the game's environment destruction
model, game state only): the wall-ram spring lane's six poses (`wall-ram-spring-2026-12-09/
make_drives.py`), each at full throttle and held at 1.2, 2.2 and 4.2 m/s. A held demand falls from
full to none across the 0.5 m/s under the hold (`net::harness::HOLD_BAND_M_S`), so a hull settles
a little under it: about 1, 2 and 4 m/s at the wall."""
import os

out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "drives")
os.makedirs(out, exist_ok=True)
poses = {
    "end": [(-440.7549, 120.7487), (-440.7903, 120.7555), (-440.7194, 120.7419)],
    "face": [(-442.0904, 122.0647), (-442.1258, 122.0715), (-442.0550, 122.0579)],
}
what = {
    "end": "end-on: along house_0026's -Z axis on its west wall's centreline, into that wall's north end",
    "face": "face-on: along house_0026's -Z axis on the north gable's centreline, into its face",
}
nudge = ["unnudged", "nudged 3 cm across and 2 cm back", "nudged 3 cm the other way and 2 cm forward"]
speeds = {"full": "Full", "h1.2": "Hold(1.2)", "h2.2": "Hold(2.2)", "h4.2": "Hold(4.2)"}
for drive, ps in poses.items():
    for k, (x, z) in enumerate(ps):
        for label, hold in speeds.items():
            with open(f"{out}/{drive}-{k}-{label}.ron", "w") as f:
                f.write(
                    f"""// The wall-release probe's drive {drive}-{k}-{label} (`OVERMATCH_HARNESS`), the game's
// destruction model, game state only. {what[drive]}; start {nudge[k]}; the server drives
// the player's tank, hold_m_s {hold}, after the lead.
(
    server_drives: true,
    drive: Ram(hold_m_s: {hold}),
    spawn_poses: [(at: ({x}, {z}), rot: (0.0, 0.925282, 0.0, -0.37927988))],
)
"""
                )
print(len(os.listdir(out)), "drives")
