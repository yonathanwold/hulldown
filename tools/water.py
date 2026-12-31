"""Writes where water is around a place, from ESA WorldCover's 10 m map of the world.

    python tools/water.py 39.2199,-76.5269 2400x2000 > scenes/key-bridge/water.txt

Each character is 10 m of ground: ~ for water, # for land. North is up.
"""

import io
import math
import sys
import urllib.request

import numpy as np
import tifffile

MAP = "https://esa-worldcover.s3.eu-central-1.amazonaws.com/v200/2021/map/ESA_WorldCover_10m_2021_v200_{}_Map.tif"
WATER = 80
CELLS = 12000  # in a degree
SIDE = 3 * CELLS  # of one file, which covers 3 by 3 degrees
SPACING = 10


class Remote(io.RawIOBase):
    """Reads parts of a large file on the web without downloading the rest."""

    PIECE = 1 << 18

    def __init__(self, url):
        self.url, self.at, self.pieces = url, 0, {}
        with urllib.request.urlopen(urllib.request.Request(url, method="HEAD"), timeout=30) as answer:
            self.size = int(answer.headers["Content-Length"])

    def seekable(self):
        return True

    def readable(self):
        return True

    def tell(self):
        return self.at

    def seek(self, offset, whence=0):
        self.at = [offset, self.at + offset, self.size + offset][whence]
        return self.at

    def piece(self, i):
        if i not in self.pieces:
            last = min(self.size, (i + 1) * self.PIECE) - 1
            ask = urllib.request.Request(self.url, headers={"Range": f"bytes={i * self.PIECE}-{last}"})
            with urllib.request.urlopen(ask, timeout=60) as answer:
                self.pieces[i] = answer.read()
        return self.pieces[i]

    def read(self, count=-1):
        end = self.size if count < 0 else min(self.size, self.at + count)
        if end <= self.at:
            return b""
        first, last = self.at // self.PIECE, (end - 1) // self.PIECE
        data = b"".join(self.piece(i) for i in range(first, last + 1))
        start = self.at - first * self.PIECE
        data = data[start : start + end - self.at]
        self.at = end
        return data


def main():
    latitude, longitude = map(float, sys.argv[1].split(","))
    width, height = (int(v) // SPACING for v in sys.argv[2].split("x"))

    # Meters in a degree here, on the WGS 84 ellipsoid.
    phi = math.radians(latitude)
    curve = 1 - 0.00669438 * math.sin(phi) ** 2
    per_north = math.radians(6378137 * (1 - 0.00669438) / curve**1.5)
    per_east = math.radians(6378137 * math.cos(phi) / curve**0.5)
    up = ((height - 1) / 2 - np.arange(height)) * SPACING
    right = (np.arange(width) - (width - 1) / 2) * SPACING
    # Counted in cells south of the north pole and east of the date line.
    rows = np.floor((90 - latitude - up / per_north) * CELLS).astype(int)
    columns = np.floor((180 + longitude + right / per_east) * CELLS).astype(int)
    maps, tiles = {}, {}

    def look(row, column):
        north, west = 90 - row // SIDE * 3, column // SIDE * 3 - 180
        name = f"{'S' if north <= 0 else 'N'}{abs(north - 3):02}{'W' if west < 0 else 'E'}{abs(west):03}"
        if name not in maps:
            maps[name] = tifffile.TiffFile(Remote(MAP.format(name))).pages[0]
        page = maps[name]
        row, column = row % SIDE, column % SIDE
        key = (name, row // page.tilelength, column // page.tilewidth)
        if key not in tiles:
            across = (page.imagewidth + page.tilewidth - 1) // page.tilewidth
            i = key[1] * across + key[2]
            page.parent.filehandle.seek(page.dataoffsets[i])
            tiles[key] = np.squeeze(page.decode(page.parent.filehandle.read(page.databytecounts[i]), i)[0])
        return tiles[key][row % page.tilelength, column % page.tilewidth]

    for row in rows:
        print("".join("~" if look(row, column) == WATER else "#" for column in columns))


main()
