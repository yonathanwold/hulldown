"""Cuts one place and time out of a day of NOAA's ship broadcasts.

    python tools/ships.py AIS_2023_12_02.zip 33.7272,-118.2303 5 2023-12-02T07:02:48 > ships.csv

The numbers are the middle, kilometers to each side, and the time of the pass. Keeps an hour
either side of it. Reads the daily CSV files, zipped or not, and the newer parquet files.
"""

import csv
import datetime
import io
import math
import struct
import sys
import zipfile

COLUMNS = "MMSI BaseDateTime LAT LON SOG COG Heading VesselName VesselType Length Width TransceiverClass".split()
NEW = "mmsi base_date_time LAT LON sog cog heading vessel_name vessel_type length width transceiver".split()
SPAN = datetime.timedelta(hours=1)


def rows(name):
    if name.endswith(".parquet"):
        import pyarrow.compute as pc
        import pyarrow.parquet as pq

        file = pq.ParquetFile(name)
        for i in range(file.num_row_groups):
            table = file.read_row_group(i)
            times = table["base_date_time"]
            table = table.filter(pc.and_(pc.greater_equal(times, TIME - SPAN), pc.less(times, TIME + SPAN)))
            for row in table.to_pylist():
                if row["geometry"]:
                    row["LON"], row["LAT"] = struct.unpack("<2d", row["geometry"][5:21])
                    row["base_date_time"] = row["base_date_time"].isoformat()[:19]
                    yield [row[key] for key in NEW]
    elif name.endswith(".zip"):
        archive = zipfile.ZipFile(name)
        for row in csv.DictReader(io.TextIOWrapper(archive.open(archive.namelist()[0]), "utf-8")):
            yield [row[key] for key in COLUMNS]


TIME = datetime.datetime.fromisoformat(sys.argv[4])
latitude, longitude = map(float, sys.argv[2].split(","))
reach = float(sys.argv[3])
early, late = (TIME - SPAN).isoformat(), (TIME + SPAN).isoformat()
found = []
for row in rows(sys.argv[1]):
    if early <= row[1] <= late:
        north = (float(row[2]) - latitude) * 111
        east = (float(row[3]) - longitude) * 111 * math.cos(math.radians(latitude))
        if max(abs(north), abs(east)) < reach:
            row = ["" if v is None else v for v in row]
            row[2], row[3] = f"{float(row[2]):.5f}", f"{float(row[3]):.5f}"
            row[4:7] = [v if v == "" else f"{float(v):g}" if isinstance(v, str) else f"{v:.1f}" for v in row[4:7]]
            found.append(row)
out = csv.writer(sys.stdout, lineterminator="\n")
out.writerow(COLUMNS)
out.writerows(sorted(found, key=lambda row: (str(row[0]), row[1])))
