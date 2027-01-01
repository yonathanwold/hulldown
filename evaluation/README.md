# The check on real recordings

How well does the finder do on recordings nobody prepared for it? This folder answers that in a way that anyone can repeat.

```sh
cargo build --release
python3 tools/evaluate.py /tmp/evaluation          # everything, about 110 GB of downloads
python3 tools/evaluate.py /tmp/evaluation fresh    # only the fresh set
python3 tools/evaluate.py /tmp/evaluation 5c40582a # only one recording
```

It needs Python 3.11 or newer, with `pyarrow` for days that NOAA only has as parquet files. Each recording is downloaded, packed, checked and deleted again, so about 25 GB of free space is enough.

## What is counted

The answer key is AIS. Every ship that broadcast near the time of the pass, and that the radar should have seen in open water, counts once. It's matched if the finder gave a detection to that very ship, not just if something bright was nearby. Ships at piers, near land and outside of the image don't count, in the app or here. The rule is `fate` in [judge.rs](../crates/radar/src/judge.rs).

AIS can't show how many detections are false: a detection without a broadcast may be a buoy, a barge or a boat that doesn't need a transmitter. In the fresh set that's 331 of 376. The last column of the table says how many detections there were. False finds were measured on [simulated harbors](../README.md#how-often-its-right) instead.

Every recording gets the same treatment: 4 by 4 km around its middle, 2 m a pixel, 5 bits a sample.

## Two sets

**Seen, 14 recordings.** The finder was improved while looking at these, so their numbers may be too good.

**Fresh, 20 recordings.** Picked by the rules below, which were written before any of them was opened. The finder ran on them once, and nothing in it was changed afterwards. Eleven of them had a ship on AIS in open water.

## The rules for the fresh set

[choose.py](../tools/choose.py) goes through all 4,070 recordings with echoes in [Umbra's open data](https://umbra.space/open-data/) as of December 30, 2026, and keeps those that

1. lie where NOAA publishes AIS, around the US,
2. have at least 10% water, by ESA WorldCover,
3. show neither a military base nor a government center,
4. weren't used while building the app, and don't show the same pass as one that was,
5. are at most 10 GB, to keep the downloads bearable,
6. aren't the same pass as another in the set, within 10 minutes and 5 km, and
7. have at least one ship on AIS within the hour.

The size limit was 40 GB at first. It was lowered after the sizes were known, but before any echoes were downloaded. Recordings from 2025 are all larger than that, so none is in the set.

[recordings.csv](recordings.csv) lists what was used, down to the file in Umbra's bucket. [left-out.csv](left-out.csv) lists the 212 others with enough water, each with the rule that left it out. `fixed/` keeps the maps of piers and buoys as they were on that day, since people keep editing OpenStreetMap.

## Every recording

Names of ships are left out on purpose.

| Recording | Time (UTC) | Place | Matched | Over 100 m | 30 to 100 m | Smaller, or no length | Under way | Detections |
|---|---|---|---|---|---|---|---|---|
| [85d384ff](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ship_detection_testdata/85d384ff-6451-4679-90a9-3a03a02ce0fb/2023-01-27-01-52-08_UMBRA-05/2023-01-27-01-52-08_UMBRA-05_CPHD.cphd) | 2023-01-27 01:52 | 39.25, -76.58 | 4 of 6 | 2 of 3 | 1 of 1 | 1 of 2 |  | 27 |
| [fe457ef3](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/Pittsburgh%2C%20PA/fe457ef3-d6b0-415f-9d6e-195969252e28/2023-02-07-02-53-06_UMBRA-04.cphd) | 2023-02-07 02:53 | 40.44, -80.00 | 0 of 1 |  |  | 0 of 1 |  | 24 |
| [7618b1db](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/Vancouver%20Shipyards%2C%20Canada/7618b1db-350f-4d7b-883b-e9b53302b27b/2023-02-26-17-54-37_UMBRA-05.cphd) | 2023-02-26 17:54 | 49.31, -123.11 | 7 of 8 | 3 of 3 | 3 of 3 | 1 of 2 | 1 of 1 | 34 |
| [20230410T150851](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/NYC%20Manhattan%20Mosaic/Harlem%20-%20Bronx%2C%20Yankee%20Stadium%2C%20NYC/2023-04-10-15-08-44_UMBRA-05.cphd) | 2023-04-10 15:08 | 40.82, -73.94 |  |  |  |  |  | 30 |
| [20230410T150920](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/NYC%20Manhattan%20Mosaic/Central%20Park%20South%2C%20NYC/2023-04-10-15-09-17_UMBRA-05.cphd) | 2023-04-10 15:09 | 40.77, -73.98 |  |  |  |  |  | 26 |
| [20230410T150948](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/NYC%20Manhattan%20Mosaic/Lower%20Manhattan/2023-04-10-15-09-41_UMBRA-05.cphd) | 2023-04-10 15:09 | 40.72, -74.00 | 6 of 14 |  |  | 6 of 14 | 4 of 10 | 54 |
| [74248e6b](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/USGIF/NYC%202/74248e6b-b5e7-40a3-bcbe-8635e46e50f1/2023-04-11-01-48-31_UMBRA-05.cphd) | 2023-04-11 01:48 | 40.76, -73.99 | 1 of 1 |  |  | 1 of 1 |  | 22 |
| [20230412T013349](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/MIT%20Media%20Lab/2023-04-12-01-33-47_UMBRA-05.cphd) | 2023-04-12 01:33 | 42.36, -71.08 |  |  |  |  |  | 8 |
| [6486f1aa](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/USGIF/NYC/6486f1aa-2b79-4845-b5d9-8675e54c241d/2023-04-12-15-06-19_UMBRA-04.cphd) | 2023-04-12 15:06 | 40.76, -73.99 | 2 of 3 |  |  | 2 of 3 | 2 of 3 | 20 |
| [73b8a9a4](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/NYC/Madison%20Square%20Garden/73b8a9a4-c432-438b-8f67-8d5c16a43b5d/2023-05-10-01-17-56_UMBRA-04/2023-05-10-01-17-56_UMBRA-04_CPHD.cphd) | 2023-05-10 01:17 | 40.75, -73.99 | 3 of 9 |  | 2 of 5 | 1 of 4 | 1 of 4 | 25 |
| [16cc1eda](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/Niagara%20Falls%2C%20NY/16cc1eda-3044-4266-aad1-3684e7dd7b33/2023-05-31-15-26-31_UMBRA-05/2023-05-31-15-26-31_UMBRA-05_CPHD.cphd) | 2023-05-31 15:26 | 43.08, -79.07 | 0 of 1 |  |  | 0 of 1 | 0 of 1 | 24 |
| [261e803e](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ship_detection_testdata/261e803e-030e-4a62-95f5-fe99c54e2f38/2023-06-15-15-15-40_UMBRA-05/2023-06-15-15-15-40_UMBRA-05_CPHD.cphd) | 2023-06-15 15:15 | 40.02, -75.03 |  |  |  |  |  | 2 |
| [a10c31f3](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/San%20Clemente%2C%20CA/a10c31f3-ed49-4a4b-8a89-d04cb183df97/2023-06-17-04-49-47_UMBRA-05/2023-06-17-04-49-47_UMBRA-05_CPHD.cphd) | 2023-06-17 04:49 | 33.44, -117.65 |  |  |  |  |  | 0 |
| [ef5b4320](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/San%20Clemente%2C%20CA/ef5b4320-7e89-45e1-994f-cc3a18583660/2023-07-01-18-01-17_UMBRA-05/2023-07-01-18-01-17_UMBRA-05_CPHD.cphd) | 2023-07-01 18:01 | 33.44, -117.65 |  |  |  |  |  | 8 |
| [30a6904c](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/Bay%20Cliff%20Village/30a6904c-698a-4cbc-84c0-80598320e0ca/2023-08-08-06-22-21_UMBRA-06/2023-08-08-06-22-21_UMBRA-06_CPHD.cphd) | 2023-08-08 06:22 | 33.44, -117.65 |  |  |  |  |  | 12 |
| [9b847902](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/Maui%20Fires/Lahaina/9b847902-68e4-4798-b565-9b2b8ec7cd45/2023-08-11-08-15-12_UMBRA-05/2023-08-11-08-15-12_UMBRA-05_CPHD.cphd) | 2023-08-11 08:15 | 20.88, -156.67 | 1 of 2 |  | 1 of 1 | 0 of 1 |  | 16 |
| [59477128](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/Bass%20Pro%20Shop%20Pyramid%20-%20Memphis%2C%20TN/59477128-bc2b-46bd-a481-4b6c1460c4fb/2023-09-19-02-41-12_UMBRA-04/2023-09-19-02-41-12_UMBRA-04_CPHD.cphd) | 2023-09-19 02:41 | 35.16, -90.05 |  |  |  |  |  | 8 |
| [f8def41f](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/Lake%20Maurepas%2C%20LA/f8def41f-26fa-4dc4-9a50-4d86377695aa/2023-10-24-15-36-39_UMBRA-05/2023-10-24-15-36-39_UMBRA-05_CPHD.cphd) | 2023-10-24 15:36 | 30.29, -90.40 | 1 of 1 |  |  | 1 of 1 | 1 of 1 | 13 |
| [682d8f5d](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/Detour%20Peninsula%20Nature%20Preserve%2C%20MI/682d8f5d-05b1-4ba2-90ce-6661a361f90b/2024-01-13-02-47-06_UMBRA-04/2024-01-13-02-47-06_UMBRA-04_CPHD.cphd) | 2024-01-13 02:47 | 45.97, -83.91 |  |  |  |  |  | 0 |
| [ce3f48d2](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/Lahaina_HI/ce3f48d2-761a-4f74-8abf-5b8433405792/2024-03-13-19-55-21_UMBRA-04/2024-03-13-19-55-21_UMBRA-04_CPHD.cphd) | 2024-03-13 19:55 | 20.88, -156.67 | 1 of 2 |  |  | 1 of 2 |  | 23 |
| **All fresh** |  |  | 26 of 48 | 5 of 6 | 7 of 10 | 14 of 32 | 9 of 20 | 376 |
| [433739b5](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/Santa%20Barbara%2C%20CA/433739b5-5f0d-403b-baba-651e897fc2d7/2023-01-20-04-55-29_UMBRA-04.cphd) | 2023-01-20 04:55 | 34.42, -119.70 |  |  |  |  |  | 2 |
| [2a50e27d](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ship_detection_testdata/2a50e27d-b75e-4ce9-8da3-039ed943623b/2023-01-23-02-43-34_UMBRA-04/2023-01-23-02-43-34_UMBRA-04_CPHD.cphd) | 2023-01-23 02:43 | 29.93, -89.99 | 15 of 24 | 6 of 6 | 2 of 4 | 7 of 14 | 2 of 2 | 35 |
| [8b7e30e7](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ship_detection_testdata/8b7e30e7-9b57-418f-a6a5-7cdbe58bd0a7/2023-01-23-02-45-04_UMBRA-04/2023-01-23-02-45-04_UMBRA-04_CPHD.cphd) | 2023-01-23 02:45 | 38.99, -76.38 |  |  |  |  |  | 31 |
| [2654b47d](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ship_detection_testdata/2654b47d-2d68-4111-8683-fd1dbd3a1ac4/2023-02-11-02-01-10_UMBRA-04/2023-02-11-02-01-10_UMBRA-04_CPHD.cphd) | 2023-02-11 02:01 | 34.23, -77.94 | 2 of 2 |  | 2 of 2 |  |  | 29 |
| [f0104bdd](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/NYC/NYC%202/f0104bdd-e906-4ab7-82cb-e3cae8011562/2023-03-20-14-31-03_UMBRA-04.cphd) | 2023-03-20 14:31 | 40.71, -74.01 | 7 of 12 | 1 of 1 | 1 of 1 | 5 of 10 | 3 of 6 | 45 |
| [d5c9daec](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/NYC/NYC%201/d5c9daec-07c9-4217-a8ab-77d4f975c31c/2023-03-20-14-31-18_UMBRA-04.cphd) | 2023-03-20 14:31 | 40.69, -74.03 | 6 of 12 | 1 of 1 | 2 of 3 | 3 of 8 | 4 of 8 | 46 |
| [29d01dd8](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/Miami%2C%20FL/Kaseya%20Center/29d01dd8-fc23-48e7-8b9e-bda685cf97d7/2023-05-08-02-50-44_UMBRA-05/2023-05-08-02-50-44_UMBRA-05_CPHD.cphd) | 2023-05-08 02:50 | 25.78, -80.19 | 13 of 22 | 1 of 1 | 5 of 9 | 7 of 12 | 0 of 1 | 80 |
| [3c4fdabc](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ad%20hoc/Chicago%2C%20IL/3c4fdabc-c0aa-4a71-95a1-197024524654/2023-06-16-16-00-28_UMBRA-06/2023-06-16-16-00-28_UMBRA-06_CPHD.cphd) | 2023-06-16 16:00 | 41.88, -87.62 | 2 of 16 |  | 0 of 1 | 2 of 15 | 2 of 7 | 47 |
| [cb14512a](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ship_detection_testdata/cb14512a-a4d7-4806-85c9-37c40780778a/2023-06-22-14-51-58_UMBRA-06/2023-06-22-14-51-58_UMBRA-06_CPHD.cphd) | 2023-06-22 14:51 | 39.95, -75.15 | 3 of 3 |  |  | 3 of 3 |  | 29 |
| [166b9d95](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ship_detection_testdata/166b9d95-d521-48f5-8a66-2a66ee702bf9/2023-08-29-02-43-48_UMBRA-05/2023-08-29-02-43-48_UMBRA-05_CPHD.cphd) | 2023-08-29 02:43 | 39.27, -76.56 | 7 of 9 | 3 of 4 | 1 of 1 | 3 of 4 |  | 42 |
| [5c40582a](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ship_detection_testdata/5c40582a-f378-443a-9b8c-fdd874b78c2d/2023-08-29-02-43-57_UMBRA-05/2023-08-29-02-43-57_UMBRA-05_CPHD.cphd) | 2023-08-29 02:43 | 39.27, -76.56 | 8 of 10 | 3 of 4 | 1 of 1 | 4 of 5 |  | 43 |
| [66569711](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ship_detection_testdata/66569711-25a9-4fc6-aa01-76e503234887/2023-10-01-14-29-47_UMBRA-04/2023-10-01-14-29-47_UMBRA-04_CPHD.cphd) | 2023-10-01 14:29 | 38.99, -76.35 |  |  |  |  |  | 34 |
| [39b8b50c](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ship_detection_testdata/39b8b50c-c158-4e99-95cb-e68b06d82708/2023-10-01-14-40-22_UMBRA-05/2023-10-01-14-40-22_UMBRA-05_CPHD.cphd) | 2023-10-01 14:40 | 38.99, -76.35 |  |  |  |  |  | 108 |
| [9f8edd56](https://umbra-open-data-catalog.s3.amazonaws.com/sar-data/tasks/ship_detection_testdata/9f8edd56-c2e8-476b-9640-2f7da4244530/2024-03-27-02-00-04_UMBRA-04/2024-03-27-02-00-04_UMBRA-04_CPHD.cphd) | 2024-03-27 02:00 | 39.22, -76.53 | 7 of 9 | 2 of 2 | 3 of 3 | 2 of 4 | 2 of 2 | 27 |
| **All seen** |  |  | 70 of 119 | 17 of 19 | 17 of 25 | 36 of 75 | 13 of 26 | 598 |
