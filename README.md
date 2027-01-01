# Hulldown

Finds ships in raw satellite radar echoes, and shows which ones have no matching AIS broadcast.

Radar satellites see ships at night and through clouds. Large ships also have to broadcast who and where they are, over a system called AIS. Hulldown will take the echoes a satellite recorded, turn them into an image, find the ships in it, and check each one against those broadcasts. All of it is going to run in the browser.

It's being built in small steps, starting with the radar code in `crates/radar`.

## Run it

With Node 22 or newer:

```sh
cd web
npm install
npm run dev     # prints an address to open
npm run page    # or packs it all into Hulldown.html, which works offline with a double click
```

The Rust part is already compiled. Changing it takes Rust, wasm-bindgen 0.2.131 and `npm run radar`.

It also runs in a terminal:

```sh
cargo run --release -p hulldown -- pack recording.cphd scene.hull --center 39.2197,-76.5269 --size 1792x1536
cargo run --release -p hulldown -- find scene.hull
```

## How often it's right

Counted strictly: each ship can be found once, each detection counts for one ship, and anything left over is a false find.

On 100 simulated harbors with 614 ships (`hulldown measure 100`):

| | |
|---|---|
| Ships over 100 m found | 149 of 167 |
| Ships of 30 to 100 m found | 219 of 263 |
| Boats under 30 m found | 159 of 184 |
| False finds | 8 in 105 km² |
| Matched to the right broadcast, or rightly to none | 521 of 527 found |
| The same with the nearest AIS position instead | 454 of 527 |
| Of those under way | 119 of 120, against 66 of 120 |
| Matched to another ship's name | 0 |

The misses are mostly faint ships: of the brighter two thirds, 410 of 421 are found. Taking the nearest AIS position does fine for ships at anchor and gets about half of those under way wrong, because radar draws them somewhere else.

On real recordings, with the ships on AIS in open water as the answer key:

| | 20 fresh recordings | 14 seen before |
|---|---|---|
| Ships matched to their AIS position | 26 of 48 | 70 of 119 |
| Over 100 m | 5 of 6 | 17 of 19 |
| 30 to 100 m | 7 of 10 | 17 of 25 |
| Under 30 m, or without a length | 14 of 32 | 36 of 75 |
| Under way | 9 of 20 | 13 of 26 |

The finder was improved while looking at the first 14 recordings, so those may flatter it. The other 20 were picked by written rules out of all 4,070 that Umbra shares, and run once. [evaluation](evaluation/README.md) has the rules, the list, every recording's own result, and the one command that repeats it all. Most detections there match no report, 331 of 376 in the fresh set. Some are boats, barges and moorings without AIS and some are false, and this check can't tell which.

The code was written with an AI assistant. MIT license.
