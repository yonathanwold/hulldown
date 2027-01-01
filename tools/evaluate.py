"""Runs the finder on whole real recordings and counts which ships on AIS it matched.

    python tools/evaluate.py /tmp/evaluation            all of evaluation/recordings.csv
    python tools/evaluate.py /tmp/evaluation fresh      only that set
    python tools/evaluate.py /tmp/evaluation 5c40582a   only that recording

Build the finder first with cargo build --release. Each recording is downloaded, packed the same
way, and deleted again. Writes evaluation/results.json, which the app's How page shows, and the table
in evaluation/README.md. Recordings that it doesn't run this time keep their results.
"""

import csv
import json
import os
import pathlib
import queue
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime

TOOLS = pathlib.Path(__file__).resolve().parent
HERE = TOOLS.parent / "evaluation"
FINDER = TOOLS.parent / "target/release/hulldown"
UMBRA = "https://umbra-open-data-catalog.s3.amazonaws.com/"
NOAA = "https://coast.noaa.gov/htdata/CMSP/AISDataHandler/{0:%Y}/AIS_{0:%Y_%m_%d}.zip"
# NOAA's own store for the days that its site doesn't have as a zip.
NOAA_TOO = "https://ocmgeodatastor1.blob.core.windows.net/marinecadastre/ais{0:%Y}/ais-{0:%Y-%m-%d}.parquet"

# The same for every recording: a square of 4 km in the middle, at 2 m a pixel.
SIDE = 4000
PACKING = "--size 2048x2048 --spacing 2 --bits 5 --source Umbra".split()
MAPS = "4600x4600"
HEAD = "| Recording | Time (UTC) | Place | Matched | Over 100 m | 30 to 100 m | Smaller, or no length | Under way | Detections |"
COUNTS = ["all", "over100", "from30to100", "under30", "underWay"]

lock = threading.Lock()
busy = {}


def length(url):
    for left in range(6, -1, -1):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, method="HEAD"), timeout=60) as answer:
                return int(answer.headers["Content-Length"])
        except OSError as problem:
            if not left or getattr(problem, "code", None) == 404:
                raise
            time.sleep(2)


def fetch(url, to):
    """Downloads a large file in pieces, several at a time."""
    if to.exists():
        return to
    with lock:
        mine = busy.setdefault(to, threading.Lock())
    with mine:
        if to.exists():
            return to
        size = length(url)
        part, step = to.with_suffix(f".{os.getpid()}.part"), 1 << 25
        with open(part, "wb") as file:
            file.truncate(size)

        def piece(start):
            wanted = min(size, start + step) - start
            for left in range(6, -1, -1):
                try:
                    ask = urllib.request.Request(url, headers={"Range": f"bytes={start}-{start + wanted - 1}"})
                    with urllib.request.urlopen(ask, timeout=90) as answer:
                        data = answer.read()
                    if len(data) == wanted:
                        break
                except OSError:
                    pass
                if not left:
                    raise OSError(f"{url} stopped halfway")
                time.sleep(1)
            with open(part, "r+b") as file:
                file.seek(start)
                file.write(data)

        with ThreadPoolExecutor(12) as pool:
            list(pool.map(piece, range(0, size, step)))
        part.rename(to)
    return to


def run(*command, to=None):
    done = subprocess.run([str(word) for word in command], capture_output=True, text=True)
    if done.returncode:
        raise RuntimeError(done.stderr.strip()[-500:])
    if to:
        to.write_text(done.stdout)
        return to
    return done.stdout


def ships(one, folder):
    """The AIS reports around a recording."""
    to = folder / f"ships-{one['id']}.csv"
    if to.exists():
        return to
    day = one["time"]
    try:
        file = fetch(NOAA.format(day), folder / f"{day:%Y-%m-%d}.zip")
    except urllib.error.HTTPError as problem:
        if problem.code != 404:
            raise
        file = fetch(NOAA_TOO.format(day), folder / f"{day:%Y-%m-%d}.parquet")
    place = f"{one['latitude']},{one['longitude']}"
    return run(sys.executable, TOOLS / "ships.py", file, place, 5, day.isoformat(), to=to)


def ready(one, folder):
    """Everything a recording needs: ships, maps and echoes."""
    place = f"{one['latitude']},{one['longitude']}"
    ships(one, folder)
    # The map of piers changes as people edit it, so the one that was used is kept.
    fixed = HERE / "fixed" / f"{one['id']}.txt"
    if not fixed.exists():
        run(sys.executable, TOOLS / "fixed.py", place, MAPS, to=fixed)
    water = folder / f"water-{one['id']}.txt"
    if not water.exists():
        run(sys.executable, TOOLS / "water.py", place, MAPS, to=water)
    fetch(UMBRA + urllib.parse.quote(one["echoes"]), folder / f"{one['id']}.cphd")


def check(one, folder):
    echoes, scene = folder / f"{one['id']}.cphd", folder / f"{one['id']}.hull"
    inputs = ["--water", folder / f"water-{one['id']}.txt", "--fixed", HERE / "fixed" / f"{one['id']}.txt", "--ships", folder / f"ships-{one['id']}.csv"]
    # Written this way because a latitude can start with a minus sign.
    run(FINDER, "pack", echoes, scene, "--center", f"{one['latitude']},{one['longitude']}", "--name", one["id"], *PACKING, *inputs)
    echoes.unlink()
    return json.loads(run(FINDER, "score", scene))


def total(results):
    """Adds up recordings."""
    out = {"recordings": len(results), "withShips": sum(one["all"][1] > 0 for one in results)}
    out |= {key: sum(one[key] for one in results) for key in ("alongside", "detections", "withoutAis")}
    return out | {key: [sum(one[key][i] for one in results) for i in (0, 1)] for key in COUNTS}


def write(every, known):
    each = {one["id"]: known[one["id"]] for one in every if one["id"] in known}
    sets = {name: total([one for one in each.values() if one["set"] == name]) for name in ("seen", "fresh")}
    lines = ",\n".join(f"    {json.dumps(key)}: {json.dumps(value)}" for key, value in each.items())
    totals = ",\n".join(f"  {json.dumps(key)}: {json.dumps(value)}" for key, value in sets.items())
    (HERE / "results.json").write_text(f"{{\n{totals},\n  \"each\": {{\n{lines}\n  }}\n}}\n")

    def row(name, counts, *more):
        cells = [f"{counts[key][0]} of {counts[key][1]}" if counts[key][1] else "" for key in COUNTS]
        return f"| {' | '.join([name, *more, *cells, str(counts['detections'])])} |"

    text = [HEAD, "|---" * 9 + "|"]
    for name, title in (("fresh", "All fresh"), ("seen", "All seen")):
        for one in every:
            if one["set"] == name and one["id"] in each:
                link = f"[{one['id']}]({UMBRA + urllib.parse.quote(one['echoes'])})"
                text.append(row(link, each[one["id"]], f"{one['time']:%Y-%m-%d %H:%M}", f"{float(one['latitude']):.2f}, {float(one['longitude']):.2f}"))
        text.append(row(f"**{title}**", sets[name], "", ""))
    page = HERE / "README.md"
    start = page.read_text().split(HEAD)[0]
    page.write_text(start + "\n".join(text) + "\n")


def main():
    folder = pathlib.Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    (HERE / "fixed").mkdir(exist_ok=True)
    with open(HERE / "recordings.csv") as file:
        every = [one | {"time": datetime.fromisoformat(one["time"])} for one in csv.DictReader(file)]
    wanted = [one for one in every if not sys.argv[2:] or one["set"] in sys.argv[2:] or one["id"] in sys.argv[2:]]
    results = HERE / "results.json"
    known = json.loads(results.read_text())["each"] if results.exists() else {}

    # One downloads while the one before it is worked on.
    waiting = queue.Queue(1)

    def ahead():
        for one in wanted:
            try:
                ready(one, folder)
                waiting.put((one, None))
            except (OSError, RuntimeError) as problem:
                waiting.put((one, problem))
        waiting.put(None)

    threading.Thread(target=ahead, daemon=True).start()
    while got := waiting.get():
        one, problem = got
        try:
            if problem:
                raise problem
            known[one["id"]] = {"set": one["set"]} | check(one, folder)
            print(one["id"], *known[one["id"]]["all"], flush=True)
        except (OSError, RuntimeError) as problem:
            print(one["id"], "failed:", problem, flush=True)
            continue
        write(every, known)


if __name__ == "__main__":
    main()
