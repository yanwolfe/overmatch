#!/usr/bin/env python3
"""What the frame logs of machine.sh say: read.py <results folder>

For machine.sh itself: `--span <log>` prints the seconds a log covers and the surface it draws now; `--check <log> <the game's
output> <width> <height> <warm-up s> <measured s> <least frames>` says whether one run is evidence.

Every number is MEASURED on the machine that made the folder, in milliseconds.

frame   the wall time of one turn of the game's loop (`frame_ms`, SPIKE_FRAME_COST). With few processor cores it can be the
        processor's time rather than the card's: read the card's own time beside it.
card    the card's own time (`gpu_ms`, SPIKE_RENDER_COST, timestamp queries): the sum over the outermost spans of the renderer,
        per frame. A frame draws several views (small ones beside the battlefield), each with its own `main_opaque_pass_3d`;
        `opaque` is the battlefield's alone, and the one number to compare a shade by.
        A pass Bevy puts no timer on is not in it, so it is less than the whole frame's; a difference between arms is not hurt.
        A card's time above the frame's means that the loop ran ahead of the card: then `frame` is the processor's alone, and
        the arm a card's time is given to can be the wrong one.
spread  the middle half of the frames (25 % to 75 %).
average the mean frame: where a run has slow stretches the average feels them and the median does not, so an arm's price is given
        by both, and each run names its slowest second.
se      the standard error of a price. `by pairs of runs`: from how the pairs differ (the first run of one arm with the first of
        the other, ...); two pairs can agree by chance. `by seconds`: from drawing the seconds of each run anew (a bootstrap), so
        that a slow stretch counts once and not as its hundred frames; it does not know how runs differ. Believe the larger.

A build that switches its arms inside a run (the log's `arm`, 2 s each) is cut into those segments, each worth the median
of what is left after its first 0.3 s; an arm's price is the segment less the off segments of the same run on both sides of
it, weighed by nearness, so a slow drift cancels (the way of tmp/contact-price/read.py). Its `se` is over such pairs. Two builds are compared run by run: before, after, after, before.
"""
import collections, json, math, random, re, statistics as st, sys
from pathlib import Path

ARM_S, DROP_S = 2.0, 0.3
CONTACT = ["off", "ground", "ground, tanks", "all"]
# How long a run warms up before its rows count (machine.sh passes the same).
WARM = {"smoke": 30.0, "contact": 8.0, "arms": 30.0, "paint": 10.0, "barrel": 10.0}


def rows_of(path):
    rows = []
    for line in path.read_text(errors="replace").splitlines():
        try:
            rows.append(json.loads(line))
        except json.JSONDecodeError:
            pass  # The last line of a stopped run can be torn.
    return rows


def frames_of(path):
    return [row for row in rows_of(path) if "frame_ms" in row]


KEPT = 120  # Bevy's diagnostics keep the last 120 values of a span; the log samples them twice a second
ONCE = "render_scale_upscale"  # drawn once a frame, for the battlefield alone, whenever the 3D pass is not at 100 %


def outermost(names):
    """The spans that no other span of the log encloses."""
    return {name for name in names if not any(name.startswith(other + "/") for other in names)}


def card_of(path):
    """[(from s, to s, {span: ms a frame}, [ms of the battlefield's opaque pass])] of a render log. A row holds what its span
    measured since the sample before, all views of a frame in turn, and only the newest KEPT of them. How often a frame has a
    span is therefore learnt from the samples that lost none: at a card's speed those of machine.sh's `pulse`. A span that
    lost values in every sample is `nan`, and so is every sum with it."""
    found = collections.defaultdict(dict)
    for row in rows_of(path) if path.is_file() else []:
        if row.get("gpu_ms"):
            found[row["t"]][row["name"]] = row["gpu_ms"]
    whole = collections.defaultdict(list)  # span -> how often a frame has it, from the samples that lost none
    for spans in found.values():
        for name, values in spans.items():
            if ONCE in spans and len(values) < KEPT:
                whole[name].append(len(values) / len(spans[ONCE]))
    often = {name: max(1, round(st.median(counts))) for name, counts in whole.items()}
    out, before = [], None
    for t, spans in sorted(found.items()):
        if ONCE in spans:
            frame = {}
            for name in outermost(spans):
                values, times = spans[name], often.get(name)
                if len(values) < KEPT:
                    frame[name] = sum(values) / len(spans[ONCE])
                else:
                    frame[name] = st.mean(values[-(KEPT // times * times):]) * times if times else math.nan
            opaque = spans.get("main_opaque_pass_3d", [])
            large = percentile(opaque, 0.95) / 3 if opaque else 0
            out.append((t - 0.5 if before is None else before, t, frame, [ms for ms in opaque if ms > large]))
        before = t
    return out


def card_ms(samples, since, until, slack=0.0):
    """({span: median ms a frame}, median ms of the battlefield's opaque pass) of the samples wholly in [since + slack, until]."""
    mine = [sample for sample in samples if sample[0] >= since + slack and sample[1] <= until]
    spans = {name for sample in mine for name in sample[2]}
    opaque = [ms for sample in mine for ms in sample[3]]
    return {n: st.median(sample[2].get(n, 0.0) for sample in mine) for n in spans}, st.median(opaque) if opaque else None


def quartiles(values):
    if len(values) < 4:
        return min(values), max(values)
    cut = st.quantiles(values, n=4)
    return cut[0], cut[2]


def percentile(values, share):
    ordered = sorted(values)
    return ordered[min(len(ordered) - 1, int(share * len(ordered)))]


def warm_of(rows, wanted):
    """The warm-up to drop: the run's own, or a quarter of a run too short for it (a rehearsal)."""
    span = rows[-1]["t"] - rows[0]["t"]
    return rows[0]["t"] + (wanted if span > wanted + 10 else span / 4)


def deviation(values):
    """The sample's standard deviation; a `nan` goes through it, where statistics.stdev stops."""
    mean = math.fsum(values) / len(values)
    return math.sqrt(math.fsum((value - mean) ** 2 for value in values) / (len(values) - 1))


def known(ms):
    return ms is not None and not math.isnan(ms)


def seconds_of(rows, since):
    """{second after the warm-up: [ms of its frames]}, without the last one, which the end of the run cut."""
    found = collections.defaultdict(list)
    for row in rows:
        if row["t"] >= since:
            found[int(row["t"] - since)].append(row["frame_ms"])
    if len(found) > 1:
        del found[max(found)]
    return found


def unsure(seconds, what):
    """The standard error of `what` of a run's frames, by its seconds."""
    draw, blocks = random.Random(0), [sorted(frames) for frames in seconds.values()]
    if len(blocks) < 3:
        return math.nan
    return deviation([what([ms for block in draw.choices(blocks, k=len(blocks)) for ms in block]) for _ in range(200)])


def run_line(name, path, wanted):
    """Prints a run; {"median", "average", the `se` of each by seconds, "card": ms or None, "spans": {span: ms}}, or None."""
    rows = frames_of(path)
    if len(rows) < 3:
        print(f"  {name:12} {len(rows)} frames: nothing to read")
        return None
    since = warm_of(rows, wanted)
    kept = [row["frame_ms"] for row in rows if row["t"] >= since]
    low, high = quartiles(kept)
    drawn = [row["drawn"] for row in rows if row["t"] >= since and "drawn" in row]
    shown = f", {100 * (drawn[-1] - drawn[0]) / max(1, len(drawn) - 1):.0f}% drawn" if len(drawn) > 1 else ""
    card, opaque = card_ms(card_of(path.parent / "gpu" / path.name), since, rows[-1]["t"])
    total = sum(card.values()) if card else None
    seconds = seconds_of(rows, since)
    slowest = max(seconds, key=lambda second: st.fmean(seconds[second]))
    print(f"  {name:12} {len(kept):6d} frames  median {st.median(kept):8.3f}  average {st.fmean(kept):8.3f}  spread {low:.3f} to {high:.3f}"
          f"  p95 {percentile(kept, 0.95):.3f}  p99 {percentile(kept, 0.99):.3f}"
          f"  slowest second {st.fmean(seconds[slowest]):.3f} ({slowest} s after the warm-up){shown}"
          + (f"  card {total:.3f}" if total is not None else "") + (f"  opaque {opaque:.3f}" if opaque is not None else "")
          + ("  THE LOOP RAN AHEAD OF THE CARD" if total is not None and total > 1.05 * st.median(kept) else ""))
    return {"median": st.median(kept), "average": st.fmean(kept), "median se": unsure(seconds, st.median), "average se": unsure(seconds, st.fmean),
            "card": total, "spans": card}


def biggest(card, count=8):
    return ", ".join(f"{name} {ms:.2f}" for name, ms in sorted(card.items(), key=lambda x: -x[1])[:count])


# --------------------------------------------------------------------------------------------- arms inside one run

def segments(path):
    """segment -> {"arm", "median": ms, "average": ms, "card": ms or None, "opaque": ms or None}, whole segments after the warm-up."""
    rows = frames_of(path)
    found = collections.defaultdict(list)
    for row in rows:
        found[int(row["t"] // ARM_S)].append(row)
    card, out = card_of(path.parent / "gpu" / path.name), {}
    for index, seg in found.items():
        start = index * ARM_S
        kept = [row for row in seg if row["t"] >= start + DROP_S]
        if start < rows[0]["t"] + WARM["contact"] or seg[0]["t"] > start + DROP_S or seg[-1]["t"] < start + ARM_S - 0.2 or len(kept) < 5:
            continue
        if {row["arm"] for row in seg} != {index % len(CONTACT)}:
            sys.exit(f"{path.name}: segment {index} logs arms {({row['arm'] for row in seg})}: the build and this reader disagree")
        ms = st.median(row["frame_ms"] for row in kept)
        # The card's answers come a few frames late: a sample counts once it began that much after the switch.
        spans, opaque = card_ms(card, start, start + ARM_S, max(0.1, 5 * ms / 1000))
        out[index] = {"arm": index % len(CONTACT), "median": ms, "average": st.fmean(row["frame_ms"] for row in kept), "frames": [row["frame_ms"] for row in kept],
                      "card": sum(spans.values()) if spans else None, "opaque": opaque}
    return out


def pairs(segs, what):
    """arm -> [ms over off]."""
    found = collections.defaultdict(list)
    for index, seg in segs.items():
        arm, ms = seg["arm"], seg[what]
        if arm == 0 or not known(ms):
            continue
        sides = [(1 - arm / len(CONTACT), segs.get(index - arm)), (arm / len(CONTACT), segs.get(index + len(CONTACT) - arm))]
        sides = [(near, side[what]) for near, side in sides if side and known(side[what])]
        if sides:
            found[arm].append(ms - sum(near * off for near, off in sides) / sum(near for near, _ in sides))
    return found


def said(values):
    if not values:
        return "no pair"
    error = deviation(values) / math.sqrt(len(values)) if len(values) > 1 else math.nan
    return f"{st.mean(values):+7.3f} (se {error:.3f}, {len(values)} pairs)"


def switched(folder):
    for kind, label in (("p", "as planned"), ("a", "cut A")):
        logs = sorted(folder.glob(f"{kind}[0-9].client.jsonl"))
        if not logs:
            continue
        runs = [segments(path) for path in logs]
        if not any(runs):
            print(f"  {label}: too few frames for whole 2 s segments; the frames of each arm, unpaired")
            by_arm = collections.defaultdict(list)
            for path in logs:
                rows = frames_of(path)
                since = warm_of(rows, WARM["contact"])
                for row in rows:
                    if row["t"] >= since:
                        by_arm[row["arm"]].append(row["frame_ms"])
            for arm, values in sorted(by_arm.items()):
                print(f"    {CONTACT[arm]:14} {len(values):6d} frames  median {st.median(values):8.3f}  average {st.fmean(values):8.3f}")
            continue
        print(f"  {label}, {len(logs)} runs")
        for arm, name in enumerate(CONTACT):
            mine = [seg for run in runs for seg in run.values() if seg["arm"] == arm]
            every = [ms for seg in mine for ms in seg["frames"]]
            if not every:
                print(f"    {name:14} no whole segment")
                continue
            low, high = quartiles(every)
            line = f"    {name:14} {len(every):6d} frames  median {st.median(every):7.3f}  average {st.fmean(every):7.3f}  spread {low:.3f} to {high:.3f}"
            for what in ("card", "opaque"):
                values = [seg[what] for seg in mine if known(seg[what])]
                if values:
                    line += f"  {what} {st.median(values):.3f}"
            print(line)
            if arm:
                for what, label in (("median", "frame, median"), ("average", "frame, average"), ("card", "card"), ("opaque", "opaque")):
                    dearer = [ms for run in runs for ms in pairs(run, what)[arm]]
                    if dearer:
                        print(f"      {label:14} over off {said(dearer)}")


# --------------------------------------------------------------------------------------------- arms run by run

def runs(folder, arms, warm):
    """{run: what run_line finds of it}, forwards and back: a-1, b-1, b-2, a-2."""
    names = [f"{arm}-1" for arm in arms] + [f"{arm}-2" for arm in reversed(arms)]
    return {name: run_line(name, folder / f"{name}.client.jsonl", warm) for name in names if (folder / f"{name}.client.jsonl").is_file()}


def over(found, more, less, value, error=None):
    """What the runs of the arm `more` take over those of `less`, said with its standard errors; None if a side has no value."""
    side = {arm: {name.removeprefix(arm): run for name, run in found.items()
                  if run and re.sub(r"-\d$", "", name) == arm and known(value(run))} for arm in (more, less)}
    if not side[more] or not side[less]:
        return None
    mean = {arm: st.mean(value(run) for run in mine.values()) for arm, mine in side.items()}
    pairs, errors = [value(side[more][n]) - value(side[less][n]) for n in side[more].keys() & side[less].keys()], []
    if len(pairs) > 1:
        errors.append(f"{deviation(pairs) / math.sqrt(len(pairs)):.3f} by {len(pairs)} pairs of runs")
    if error:
        errors.append(f"{math.sqrt(sum(sum(error(run) ** 2 for run in mine.values()) / len(mine) ** 2 for mine in side.values())):.3f} by seconds")
    return f"{mean[more] - mean[less]:+.3f} (se {', '.join(errors) or 'unknown: one pair of runs'})"


def price(found, more, less, label, spans=()):
    """The arm `more` over the arm `less`: the frame, the card, the passes named, and those that moved most by the card's clock."""
    frame = {what: over(found, more, less, lambda run: run[what], lambda run: run[what + " se"]) for what in ("median", "average")}
    if not frame["median"]:
        return
    print(f"  {label}")
    for what, said_so in frame.items():
        print(f"    frame, {what:8} {said_so}")
    card = over(found, more, less, lambda run: run["card"])
    if not card:
        print("    card            NOT KNOWN: an arm was not timed, or how often a frame has its passes was not learnt (nan)")
        return
    print(f"    card            {card}")
    for span in spans:
        print(f"    {span} {over(found, more, less, lambda run: run['spans'].get(span)) or 'IS NOT IN THE LOG'}")
    mine, other = ([run["spans"] for name, run in found.items() if run and known(run["card"]) and re.sub(r"-\d$", "", name) == arm] for arm in (more, less))
    mean = lambda cards, span: st.mean(card.get(span, 0.0) for card in cards)
    moved = sorted(((mean(mine, n) - mean(other, n), n) for n in {n for card in mine + other for n in card}), key=lambda x: (-abs(x[0]), x[1]))[:6]
    print("    passes: " + ", ".join(f"{name} {ms:+.3f}" for ms, name in moved))


LATER = {"spread", "gather", "lay_over"}
BLUR = {"on": {"widest_in_rows", "widest", *LATER}, "narrow": {"widest_in_rows", "widest", *LATER}, "whole": {"whole", *LATER}}  # the passes each arm draws


def barrel(folder):
    """on: the barrel soft, as it will ship; whole: soft, the blur's first two passes in one, the old way; sharp: drawn without
    the blur; hidden: the own tank not drawn; narrow: `on` in a window of 1252x1080 (3D pass 939x810), which shows the same glass,
    as its size follows the window's smaller side alone (src/sight/glass.rs, `radius`, `lens_fov`)."""
    found = runs(folder, ("on", "narrow", "sharp", "hidden"), WARM["barrel"]) | runs(folder, ("whole",), WARM["barrel"])
    for arm in ("on", "narrow", "whole", "sharp", "hidden"):
        spans, timed = collections.defaultdict(list), False
        for path in [folder / f"{name}.client.jsonl" for name in found if name[:-2] == arm]:
            rows, card = frames_of(path), folder / "gpu" / path.name
            since = warm_of(rows, WARM["barrel"]) if rows else 0.0
            for row in rows_of(card) if card.is_file() else []:
                if row.get("gpu_ms") and row["t"] >= since + 0.5:
                    timed = True
                    if row["name"].split("/")[0] == "near_blur":
                        spans[row["name"].removeprefix("near_blur/")] += row["gpu_ms"]
        whole = spans.pop("near_blur", None)
        if whole:
            low, high = quartiles(whole)
            print(f"  the blur's own time on the card, {arm}: {st.median(whole):.3f}  spread {low:.3f} to {high:.3f}, of it "
                  + ", ".join(f"{name} {st.median(ms):.3f}" for name, ms in spans.items()))
        if timed and set(spans) != BLUR.get(arm, set()):
            print(f"  WRONG: the arm `{arm}` drew the passes {sorted(spans)}, not {sorted(BLUR.get(arm, set()))}")
        elif not timed and any(name[:-2] == arm for name in found):
            print(f"  the card was not timed in the arm `{arm}`")
    price(found, "on", "sharp", "the blur")
    price(found, "whole", "on", "the old first pass over the new two")
    price(found, "sharp", "hidden", "the tank")
    price(found, "on", "hidden", "both")
    price(found, "on", "narrow", "wide against narrow: what the sides hidden beside the glass cost AT MOST, as a narrow window also culls more and has a "
          "smaller bloom and UI", ("main_opaque_pass_3d", "main_transparent_pass_3d"))


def main(folder):
    folder = Path(folder)
    for log in sorted(folder.glob("**/*.log")):
        named = next((l for l in log.read_text(errors="replace").splitlines() if "AdapterInfo {" in l), None)
        if named:
            print("drawn by " + named[named.index("AdapterInfo {"):][:260])
            break
    if (folder / "card.csv").is_file():
        print((folder / "card.csv").read_text().strip())
    print("\nsmoke: the released client at LOW in a shown window (3D pass: 75 % of the window's sides)")
    found = {}
    for path in sorted((folder / "smoke").glob("*.client.jsonl")):
        name = path.name.removesuffix(".client.jsonl")
        got = found[name] = run_line(name, path, WARM["smoke"])
        if got and got["spans"]:
            print(f"    the card's largest spans: {biggest(got['spans'])}")
    price(found, "battle-1440", "untimed-1440", "the card's timers themselves")
    for scene in sorted((folder / "contact").glob("*/")):
        print(f"\ncontact, {scene.name}: LOW, a window of 2560x1440 with the 3D pass at 1920x1080 (a rehearsal: 640x360)")
        for path in sorted(scene.glob("*.client.jsonl")):
            run_line(path.name.removesuffix(".client.jsonl"), path, WARM["contact"])
        switched(scene)
    for part, what in (("arms", "swing arms of the road wheels"), ("paint", "new tank surfaces, first step")):
        for scene in sorted((folder / part).glob("*/")):
            print(f"\n{part}, {scene.name}: {what}")
            price(runs(scene, ("before", "after"), WARM[part]), "after", "before", "after less before")
    for scene in sorted((folder / "barrel").glob("*/")):
        if any(scene.glob("*.client.jsonl")):
            print(f"\nbarrel, {scene.name}: LOW in the gunner's sight, a window of 1920x1080 with the 3D pass at 1440x810 (a rehearsal: 640x360)")
            barrel(scene)
    notes = [f"{path.parent.name}: {line[:260]}" for path in sorted(folder.glob("**/runs.txt")) for line in path.read_text().splitlines()
             if re.search(r"NOT VALID|FAILED|short [1-9]", line)]
    if notes:
        print("\nto know of the runs above:", *notes, sep="\n  ")
    samples = [line.split(", ") for path in folder.glob("**/card.csv") if path.parent != folder for line in path.read_text().splitlines()]
    samples = [s for s in samples if len(s) == 8 and s[1].isdigit()]
    if samples:
        column = lambda i: [float(s[i]) for s in samples]
        busy, clock, power = column(1), column(2), column(4)
        print(f"\nthe card over {len(samples)} samples: use median {st.median(busy):.0f}% (highest {max(busy):.0f}%), clock {min(clock):.0f} to "
              f"{max(clock):.0f} MHz (median {st.median(clock):.0f}), power median {st.median(power):.0f} W, highest {max(power):.0f} W; "
              f"reasons it held the clock back: {dict(collections.Counter(s[7] for s in samples))}")


def surface(rows):
    return next(((row["surface_w"], row["surface_h"]) for row in reversed(rows) if "surface_w" in row), (0, 0))


def check(stream, log, width, height, warm, long, least):
    """Prints what a run is worth and exits 1 when it is no evidence. The gates of scripts/perf (frame-run.zsh, analyze.py)
    that have a subject here; a short battle window is told, not refused: a slow processor is a finding."""
    rows, text = rows_of(Path(stream)) if Path(stream).is_file() else [], Path(log).read_text(errors="replace")
    text = re.sub(r"\x1b\[[0-9;]*m", "", text)
    frames, wrong, told = [row for row in rows if "frame_ms" in row], [], []
    since = frames[0]["t"] + warm if frames else 0.0
    kept = [row for row in frames if row["t"] >= since]
    if not frames or frames[-1]["t"] < since + long:
        last = next((line for line in text.splitlines() if "panicked" in line or " ERROR " in line), (text.strip().splitlines() or [""])[-1])
        wrong.append(f"it covers {frames[-1]['t'] - frames[0]['t'] if frames else 0:.0f} s of {warm + long:.0f}: {last[:200]}")
    if len(kept) < least:
        wrong.append(f"{len(kept)} frames, {least:.0f} wanted")
    if "settings: loaded " not in text:
        wrong.append("the LOW settings were not loaded")
    if "effective present mode Immediate, frame cap off" not in text:
        wrong.append("not proven uncapped: " + (re.search(r"effective present mode.*", text) or ["no present mode named"])[0])
    sizes = {surface(rows[:1 + next((i for i, row in enumerate(rows) if row.get("t", 0) >= since), 0)])}
    sizes |= {(row["surface_w"], row["surface_h"]) for row in rows if "surface_w" in row and row["t"] >= since}
    if sizes != {(int(width), int(height))}:
        wrong.append(f"the window was {sizes}, not {width:.0f}x{height:.0f}")
    if any(row.get("occluded") for row in rows if row.get("t", 0) >= since):
        wrong.append("the window was covered")
    if len(kept) > 20 and kept[-1]["drawn"] - kept[0]["drawn"] < 0.99 * (len(kept) - 1):
        wrong.append(f"the 3D camera drew {kept[-1]['drawn'] - kept[0]['drawn']} of {len(kept)} frames")
    windows = re.findall(r"battle: window (\d+)\.\.(\d+) s real: (full|short)", text)
    if "battle: armed" in text:
        mine = [how for start, end, how in windows if float(end) > since and float(start) < since + long]
        told.append(f"battle windows full {mine.count('full')}, short {mine.count('short')}")
    print(("NOT VALID: " + "; ".join(wrong) + "; " if wrong else "valid, ") + ", ".join([f"{len(kept)} frames", *told]))
    sys.exit(1 if wrong else 0)


if sys.argv[1:2] == ["--span"]:
    path = Path(sys.argv[2])
    rows = rows_of(path) if path.is_file() else []
    times = [row["t"] for row in rows if "frame_ms" in row]
    span = times[-1] - times[0] if times else 0.0
    print(math.floor(span * 10) / 10, *surface(rows))  # never rounded up: machine.sh ends the run on it, and `check` is exact
elif sys.argv[1:2] == ["--check"]:
    check(*sys.argv[2:4], *map(float, sys.argv[4:]))
elif len(sys.argv) == 2:
    main(sys.argv[1])
else:
    sys.exit(__doc__)
