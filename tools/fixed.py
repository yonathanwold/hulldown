"""Writes what stands in the water around a place, such as piers and bridges, from OpenStreetMap.

    python tools/fixed.py 39.2199,-76.5269 2400x2000 > scenes/key-bridge/fixed.txt

One thing on each line: its name, meters either side of the line, and the line's points.
"""

import json
import math
import sys
import urllib.error
import urllib.request

API = "https://api.openstreetmap.org/api/0.6/map.json?bbox={:.5f},{:.5f},{:.5f},{:.5f}"

# What counts, what to call it, and how far to either side it reaches in meters.
KINDS = [
    ("man_made", "pier", "Pier", 15),
    ("man_made", "breakwater", "Breakwater", 20),
    ("man_made", "groyne", "Groyne", 12),
    ("man_made", "bridge", "Bridge", 25),
    ("man_made", "lighthouse", "Lighthouse", 30),
    ("power", "tower", "Power line tower", 45),
    ("seamark:type", "light_major", "Lighthouse", 30),
    ("seamark:type", "light_minor", "Light", 35),
    ("seamark:type", "beacon_lateral", "Beacon", 35),
    ("seamark:type", "beacon_special_purpose", "Beacon", 35),
    ("seamark:type", "buoy_lateral", "Buoy", 35),
    ("seamark:type", "buoy_special_purpose", "Buoy", 35),
    ("seamark:type", "buoy_cardinal", "Buoy", 35),
    ("seamark:type", "mooring", "Mooring", 35),
    ("seamark:type", "pile", "Pile", 35),
]


def ask(west, south, east, north):
    """Everything in a box. The server turns down boxes with too much in them, so those are asked for in quarters."""
    request = urllib.request.Request(API.format(west, south, east, north), headers={"User-Agent": "hulldown-tools/1.0"})
    try:
        with urllib.request.urlopen(request, timeout=60) as answer:
            return {(thing["type"], thing["id"]): thing for thing in json.load(answer)["elements"]}
    except urllib.error.HTTPError as problem:
        if problem.code != 400 or east - west < 0.002:
            raise
    middle, center = (west + east) / 2, (south + north) / 2
    corners = [(west, south), (middle, south), (west, center), (middle, center)]
    size = middle - west, center - south
    return {key: thing for a, b in corners for key, thing in ask(a, b, a + size[0], b + size[1]).items()}


def main():
    latitude, longitude = map(float, sys.argv[1].split(","))
    width, height = (float(v) for v in sys.argv[2].split("x"))
    up, right = height / 2 / 111_000, width / 2 / 111_000 / math.cos(math.radians(latitude))
    things = ask(longitude - right, latitude - up, longitude + right, latitude + up).values()
    places = {t["id"]: (t["lat"], t["lon"]) for t in things if t["type"] == "node"}
    for thing in things:
        tags = thing.get("tags", {})
        if "lat" in thing:
            line = [(thing["lat"], thing["lon"])]
        else:
            line = [places[n] for n in thing.get("nodes", []) if n in places]
        if not line:
            continue
        kinds = [(name, reach) for key, value, name, reach in KINDS if tags.get(key) == value]
        if not kinds and tags.get("bridge") == "yes" and tags.get("highway") in ("motorway", "trunk", "primary"):
            kinds = [("Bridge", 25)]
        if kinds:
            name, reach = kinds[0]
            own = tags.get("bridge:name") or tags.get("name") or tags.get("seamark:name")
            name = own if own and len(own) > 3 else f"{name} {own or ''}".strip()
            points = " ".join(f"{a:.6f},{b:.6f}" for a, b in line)
            print(f"{name.replace(';', ',')}; {reach}; {points}")


main()
