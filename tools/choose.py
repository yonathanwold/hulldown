"""Chooses the recordings that the finder is checked on, by rules that were set before opening any of them.

    python tools/choose.py /tmp/evaluation

Writes evaluation/recordings.csv and evaluation/left-out.csv. The rules are explained in
evaluation/README.md. The folder keeps the downloads in between, mostly days of AIS.
"""

import csv
import html
import json
import math
import pathlib
import re
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime

from evaluate import HERE, SIDE, TOOLS, ships

BUCKET = "https://umbra-open-data-catalog.s3.amazonaws.com/"

# Roughly the waters that NOAA's files cover. The ships in them have the last word.
AREA = (17.5, 72, -180, -64)
LEAST_WATER = 0.1
LARGEST = 10e9
# Recordings this close in time and place show the same ships.
MINUTES, KILOMETERS = 10, 5

# All 14 that the finder was checked on while it was still being changed.
SEEN = "166b9d95 5c40582a d5c9daec f0104bdd 2a50e27d 8b7e30e7 39b8b50c 66569711 29d01dd8 cb14512a 2654b47d 9f8edd56 3c4fdabc 433739b5".split()
# The app's own scenes, and two that were tried as scenes.
APP = "0d23a41d 85807a69 15ab1e37 3640b5c7 ea5ea7c9".split()

# Military bases and government centers.
KEPT_AWAY = [
    (36.7, 37.1, -76.5, -76.0),
    (32.5, 33.0, -117.4, -117.0),
    (33.17, 33.42, -117.65, -117.3),
    (38.7, 39.0, -77.15, -76.9),
    (38.95, 39.02, -76.52, -76.44),
    (39.87, 39.92, -75.23, -75.13),
    (28.3, 28.8, -80.9, -80.4),
]


def ask(url):
    for left in range(4, -1, -1):
        try:
            with urllib.request.urlopen(url, timeout=60) as answer:
                return answer.read()
        except OSError:
            if not left:
                raise


def listing(prefix, folders=False):
    """The files, or just the folders, whose names start with something."""
    found, more = [], None
    while True:
        query = {"list-type": "2", "prefix": prefix} | ({"delimiter": "/"} if folders else {})
        page = ask(BUCKET + "?" + urllib.parse.urlencode(query | ({"continuation-token": more} if more else {}))).decode()
        if folders:
            found += map(html.unescape, re.findall(r"<CommonPrefixes><Prefix>(.*?)</Prefix>", page))
        else:
            found += [(html.unescape(key), int(size)) for key, size in re.findall(r"<Key>(.*?)</Key>.*?<Size>(\d+)</Size>", page)]
        token = re.search(r"<NextContinuationToken>(.*?)<", page)
        if not token:
            return found
        more = token.group(1)


def catalog():
    """Every recording that comes with its echoes: when, where, and in which file."""
    with ThreadPoolExecutor(48) as pool:
        files = [file for some in pool.map(listing, listing("sar-data/tasks/", folders=True)) for file in some]
        echoes = {}
        for key, size in files:
            if key.upper().endswith(".CPHD"):
                echoes[key.rsplit("/", 1)[0]] = (key, size)
        about = [key for key, _ in files if key.endswith("METADATA.json") and key.rsplit("/", 1)[0] in echoes]
        texts = pool.map(lambda key: ask(BUCKET + urllib.parse.quote(key)), about)
        recordings = {}
        for key, text in zip(about, texts):
            try:
                collect = json.loads(text)["collects"][0]
                time = datetime.fromisoformat(collect["startAtUTC"]).replace(microsecond=0, tzinfo=None)
                longitude, latitude = collect["sceneCenterPointLla"]["coordinates"][:2]
            except (KeyError, IndexError, TypeError, ValueError):
                continue
            name = re.search(r"/([0-9a-f]{8})-[0-9a-f]{4}-", key)
            file, size = echoes[key.rsplit("/", 1)[0]]
            one = {"id": name[1] if name else f"{time:%Y%m%dT%H%M%S}", "time": time, "latitude": latitude, "longitude": longitude, "bytes": size, "echoes": file}
            # Some are in the catalog twice, under different tasks.
            recordings.setdefault((time, round(latitude, 3)), one)
            if name:
                recordings[time, round(latitude, 3)] = one
    return list(recordings.values())


def near(a, b, kilometers):
    north = (a["latitude"] - b["latitude"]) * 111
    east = (a["longitude"] - b["longitude"]) * 111 * math.cos(math.radians(a["latitude"]))
    return abs((a["time"] - b["time"]).total_seconds()) < MINUTES * 60 and math.hypot(north, east) < kilometers


def water(one, folder):
    file = folder / f"share-{one['id']}.txt"
    if not file.exists():
        size = f"{SIDE}x{SIDE}"
        file.write_text(subprocess.run([sys.executable, TOOLS / "water.py", f"{one['latitude']},{one['longitude']}", size], capture_output=True, text=True, check=True).stdout)
    text = file.read_text()
    return text.count("~") / (text.count("~") + text.count("#"))


def main():
    folder = pathlib.Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    everything = catalog()
    south, north, west, east = AREA
    here = [one for one in everything if south < one["latitude"] < north and west < one["longitude"] < east]
    with ThreadPoolExecutor(16) as pool:
        for one, share in zip(here, pool.map(lambda one: water(one, folder), here)):
            one["water"] = share
    print(f"{len(everything)} recordings, {len(here)} around the US, {sum(one['water'] >= LEAST_WATER for one in here)} of them with water")

    wet = sorted((one for one in here if one["water"] >= LEAST_WATER), key=lambda one: -one["water"])
    worked = [one for one in wet if one["id"] in SEEN + APP]
    chosen, out = [], []
    for one in wet:
        inside = lambda box: box[0] < one["latitude"] < box[1] and box[2] < one["longitude"] < box[3]
        twin = next((other for other in chosen if near(one, other, KILOMETERS)), None)
        if one["id"] in SEEN:
            one["set"] = "seen"
            continue
        elif one["id"] in APP:
            reason = "used while building the app"
        elif any(inside(box) for box in KEPT_AWAY):
            reason = "military base or government center"
        elif any(near(one, other, 2 * KILOMETERS) for other in worked):
            reason = "same pass as one used while building the app"
        elif one["bytes"] > LARGEST:
            reason = "over 10 GB"
        elif twin:
            reason = f"same pass as {twin['id']}"
        else:
            one["set"] = "fresh"
            chosen.append(one)
            continue
        out.append(one | {"reason": reason})

    def broadcasting(one):
        try:
            return len({line.split(",")[0] for line in ships(one, folder).read_text().splitlines()[1:]})
        except urllib.error.HTTPError as problem:
            if problem.code != 404:
                raise
            return None

    with ThreadPoolExecutor(4) as pool:
        for one, count in zip(chosen, pool.map(broadcasting, chosen)):
            if not count:
                one["set"] = "none"
                out.append(one | {"reason": "no AIS file" if count is None else "no ships on AIS"})

    def write(name, rows, *columns):
        with open(HERE / name, "w", newline="") as file:
            table = csv.DictWriter(file, ["id", *columns], extrasaction="ignore", lineterminator="\n")
            table.writeheader()
            for one in rows:
                table.writerow(one | {"time": one["time"].isoformat(), "gigabytes": round(one["bytes"] / 1e9, 1), "water": round(one["water"], 2)})

    order = lambda one: (one.get("set") == "fresh", one["time"])
    write("recordings.csv", sorted((one for one in wet if one.get("set") in ("seen", "fresh")), key=order), "set", "time", "latitude", "longitude", "water", "gigabytes", "echoes")
    write("left-out.csv", sorted(out, key=lambda one: one["time"]), "reason", "time", "latitude", "longitude", "water", "gigabytes")


if __name__ == "__main__":
    main()
