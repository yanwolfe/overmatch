"""Runs each named mutant against the tests it should turn red, from one instrumented test binary.

Usage: python3 tmp/run_mutants.py <test binary>. Writes tmp/mutants.txt.
"""
import os
import re
import subprocess
import sys

binary = sys.argv[1]
seam = "avian_ext::load_path::tests::"
scorecard = "headless_test::track_scorecard::"
T1 = scorecard + "a_pivoting_belt_shoves_a_piece_at_about_its_own_speed"
T2 = seam + "a_contact_off_every_load_path_is_avians_own"
T3 = seam + "a_loaded_rest_sinks_no_further_than_under_its_own_weight"
T4 = seam + "a_body_on_a_load_path_starts_each_step_balanced"
T5 = seam + "the_predictor_agrees_with_the_settled_solver_over_the_tilt_sweep"
T6 = seam + "the_walk_ends_at_held_matter_lets_go_once_and_refuses_an_unprepared_neighbour"
T7 = scorecard + "a_tank_parked_on_pieces_falls_asleep"

runs = [(None, t) for t in (T1, T2, T3, T4, T5, T6, T7)] + [
    ("bear_emptied", T1),
    ("warm_all", T2),
    ("warm_all", T7),
    ("nl_out", T3),
    ("ref_warm", T3),
    ("ref_warm", T7),
    ("last_points", T4),
    ("rest_friction", T4),
    ("release_unwalked", T4),
    ("unclamped", T4),
    ("no_slip", T5),
    ("other_mu", T5),
    ("law_centre", T5),
    ("reach_ends", T6),
    ("walked_path", T6),
    ("skip_unsolved", T6),
]

out = open("tmp/mutants.txt", "w")
for mutant, test in runs:
    env = dict(os.environ)
    env.pop("LP_MUTANT", None)
    if mutant:
        env["LP_MUTANT"] = mutant
    try:
        result = subprocess.run(
            [binary, test, "--exact", "--nocapture", "--test-threads=1"],
            env=env,
            capture_output=True,
            text=True,
            timeout=900,
        )
        text = result.stdout + result.stderr
        verdict = "ok" if result.returncode == 0 else "RED"
    except subprocess.TimeoutExpired as e:
        text = (e.stdout or b"").decode(errors="replace") if isinstance(e.stdout, bytes) else (e.stdout or "")
        verdict = "TIMEOUT"
    lines = text.splitlines()
    keep = [l[l.index("MEASURED"):] for l in lines if "MEASURED" in l]
    panic = []
    for i, line in enumerate(lines):
        if "panicked at" in line:
            panic = lines[i : i + 12]
            break
    out.write(f"=== {mutant or 'none'} {test.split('::')[-1]}: {verdict}\n")
    for line in keep + panic:
        out.write("    " + line[:600] + "\n")
    out.flush()
out.close()
print("done")
