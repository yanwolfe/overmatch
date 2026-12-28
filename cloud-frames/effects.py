#!/usr/bin/env python3
"""effects.py <page.html> <out dir> <arm>=<query> ...: times the clouds of the effects page on this machine's graphics card.

First it looks for a way to the card: each of WAYS is one short start of the browser, and the first in which the card draws and its
own timer answers is taken; without a timer, a way in which the card at least draws, timed by a clock. ways.txt says what each gave.
Each arm is then one start: the page comes from a server on this machine alone, times itself and posts its numbers and a picture of
every scene here. Then the table, in ms, and what it would be on a GTX 1650. Status 1 when an arm brought nothing.

CHROME names the browser; CHROME_FLAGS replaces WAYS, with " | " between several; LIMIT is the seconds an arm may take, TOTAL all of
it. SOFT=1 is the rehearsal without a card: software may draw, every way is tried, the pictures are small and the numbers mean nothing."""
import http.server, json, os, re, shlex, statistics, subprocess, sys, tempfile, threading, time
from pathlib import Path

PAGE, OUT, ARMS = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), [a.split("=", 1) for a in sys.argv[3:]]
CHROME, LIMIT = os.environ.get("CHROME", "google-chrome-stable"), float(os.environ.get("LIMIT", "150"))
SOFT, END = os.environ.get("SOFT") == "1", time.time() + float(os.environ.get("TOTAL", "540"))
REHEARSAL = "&soft=1&n=2&k=1&sizes=320x180" if SOFT else ""
WAYS = {
    # Google's own recipe for a T4: developer.chrome.com/blog/supercharge-web-ai-testing
    "vulkan": "--headless=new --no-sandbox --use-angle=vulkan --enable-features=Vulkan --disable-vulkan-surface --ignore-gpu-blocklist",
    "egl": "--headless=new --no-sandbox --use-gl=angle --use-angle=gl-egl --ignore-gpu-blocklist",
    "screen": "--no-sandbox --ozone-platform=x11 --use-gl=angle --use-angle=gl --ignore-gpu-blocklist",  # the screen DISPLAY names
}
if SOFT:
    WAYS["software"] = "--headless=new --no-sandbox --use-angle=swiftshader --enable-unsafe-swiftshader --ignore-gpu-blocklist"
if "CHROME_FLAGS" in os.environ:
    WAYS = {f"given {i + 1}": flags for i, flags in enumerate(os.environ["CHROME_FLAGS"].split(" | "))}
# Both cards are Nvidia's Turing. Texture units x clock is what the clouds live on (techpowerup.com, technical.city):
# T4 160 units; GTX 1650 with GDDR5 56 units at 1665 MHz. Memory: 320 against 128 GB/s, 2.5 times.
T4_UNITS, SMALL_RATE, MEMORY = 160, 56 * 1665, 320 / 128


class Desk(http.server.BaseHTTPRequestHandler):
    done = threading.Event()

    def do_GET(self):
        ok = self.path.split("?")[0] == "/page.html"
        body = PAGE.read_bytes() if ok else b""
        self.send_response(200 if ok else 404)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        if self.path == "/done":
            self.done.set()
        else:
            (OUT / re.sub(r"[^\w.\-]", "_", self.path.rsplit("/", 1)[-1])).write_bytes(body)
        self.send_response(200)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def log_message(self, *_):
        pass


def clock() -> tuple[int, int] | None:
    """The card's graphics clock in MHz and how busy it is; None where there is no Nvidia card."""
    try:
        said = subprocess.run(["nvidia-smi", "--query-gpu=clocks.gr,utilization.gpu", "--format=csv,noheader,nounits"], capture_output=True, text=True, timeout=5).stdout
        mhz, busy = said.strip().split(",")
        return int(mhz), int(busy)
    except (OSError, ValueError, subprocess.TimeoutExpired):
        return None


def run(arm: str, query: str, port: int, way: str, limit: float) -> dict | None:
    """One start of the browser. None when the page brought no numbers; why is in the arm's log and failed- file."""
    Desk.done.clear()
    seen, file = [], OUT / f"times-{arm}.json"
    file.unlink(missing_ok=True)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as home, open(OUT / f"{arm}-{way}.log".replace(" ", "-"), "w") as log:
        browser = subprocess.Popen([CHROME, *shlex.split(WAYS[way]), "--mute-audio", "--disable-renderer-backgrounding", "--disable-backgrounding-occluded-windows", "--no-first-run", "--disable-background-networking", "--disable-component-update", "--enable-logging=stderr",
                                    f"--user-data-dir={home}", "--window-size=1280,800", f"http://127.0.0.1:{port}/page.html?time={arm}&{query}{REHEARSAL}"], stdout=log, stderr=log)
        end = min(time.time() + limit, END)
        while time.time() < end and browser.poll() is None and not Desk.done.wait(0.5):
            seen.append(clock())
        browser.terminate()
        try:
            browser.wait(10)
        except subprocess.TimeoutExpired:
            browser.kill()
    if not file.exists():
        return None
    result = json.loads(file.read_text())
    busy = [s[0] for s in seen if s and s[1] >= 30]
    result["way"], result["clock"] = way, statistics.median(busy) if busy else None
    file.write_text(json.dumps(result, indent=1))
    return result


def ways(port: int) -> list[str]:
    """The ways in which something allowed drew the page, those with the card's own timer first."""
    found, said = {}, []
    for way in WAYS:
        why = OUT / "failed-probe.txt"
        why.unlink(missing_ok=True)
        r = run("probe", "", port, way, 60)
        said.append(f"{way}: " + (f"drawn by {r['card']}, timed by its {r['how']}" if r else "nothing drawn: " + (why.read_text()[:300] if why.exists() else "no word from the page")))
        print(said[-1], flush=True)
        if r:
            found[way] = r["how"]
            if r["how"] == "timer" and not SOFT:
                break
    (OUT / "ways.txt").write_text("\n".join(said) + "\n")
    return sorted(found, key=lambda w: found[w] != "timer")


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Desk)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    good, lines, usable = [], [], ways(server.server_port)
    for arm, query in ARMS:
        for way in usable:
            r = run(arm, query, server.server_port, way, LIMIT)
            if r:
                good.append(r)
                usable = [way] + [w for w in usable if w != way]
                break
            print(f"{arm}: NO NUMBERS by way of {way}", flush=True)
    for r in good:
        factor = T4_UNITS * r["clock"] / SMALL_RATE if r["clock"] and "T4" in r["card"] else None
        r["factor"] = factor
        lines.append(f"{r['arm']}: drawn by {r['card']} by way of {r['way']}, timed by its {r['how']}, clock {r['clock']} MHz, GTX 1650 = T4 x " + (f"{factor:.2f} by texture units and clock, x {MEMORY:.2f} by memory" if factor else "not known: this is no T4"))
    lines += ["", "ms for the clouds alone (the same without them already taken off), median; in brackets what a GTX 1650 would take (DERIVED)", ""]
    for key in dict.fromkeys((x["size"], x["scene"], x["ms"]) for r in good for x in r["rows"]):
        cells = []
        for r in good:
            here = {x["what"]: x for x in r["rows"] if (x["size"], x["scene"], x["ms"]) == key}
            cost = here["clouds"]["median"] - here["none"]["median"]
            cells.append(f"{r['arm']} {cost:.2f}" + (f" ({cost * r['factor']:.2f})" if r["factor"] else ""))
        lines.append(f"{key[0]:>10}  {key[1]}, {key[2]} ms:  " + "   ".join(cells))
    (OUT / "table.txt").write_text("\n".join(lines) + "\n")
    print("\n".join(lines))
    return 0 if len(good) == len(ARMS) else 1


sys.exit(main())
