# Hulldown

[![Tests](https://github.com/yonathanwold/hulldown/actions/workflows/tests.yml/badge.svg)](https://github.com/yonathanwold/hulldown/actions/workflows/tests.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-555)](LICENSE)
[![Release](https://img.shields.io/github/v/release/yonathanwold/hulldown?color=2f6f4f)](https://github.com/yonathanwold/hulldown/releases)

Finds ships in raw satellite radar echoes, and shows which ones have no matching AIS broadcast.

Radar satellites see ships at night and through clouds. Large ships also have to broadcast who and where they are, over a system called AIS. Hulldown takes the echoes a satellite recorded, turns them into an image, finds the ships in it, and checks each one against those broadcasts. Everything runs in the browser, on the processor and on the graphics card if there is one. No server, no map tiles, no finished satellite images.

**[Try it here](https://yonathanwold.github.io/hulldown/).** Nothing to install, and nothing you open leaves your computer.

![New York Harbor as a radar image. Blue rings mark ships that match an AIS report, yellow signs mark those that don’t.](docs/new-york.jpg)

## Results in short

| | |
|---|---|
| Moving ships it found, matched to the right AIS report | 119 of 120 in simulated harbors. Taking the nearest position gets 66 |
| Real recordings it had never seen | 26 of 48 ships on AIS matched, and 5 of the 6 over 100 m |
| Forming the image | 9,500 to 29,700 times faster than the exact sum, on one core |
| A whole scene, from echoes to a list of ships | 5 to 8 seconds on 4 cores |
| Data | A 1.8 GB recording becomes 19 MB, small enough to send to a browser |
| Known weak spot | Boats under 30 m. It matched 14 of 32 on the unseen recordings |

Every number can be measured again. [Repeating the tests](docs/testing.md) has the commands, and the test behind each claim.

## What's in it

**Three real passes.** The container ship Dali two nights after it brought down the Francis Scott Key Bridge, ferries at full speed around the Statue of Liberty, and the anchorage off Los Angeles at night. Plus a simulated harbor where the right answers are known.

**The image fills the screen.** The echoes come in, the satellite flies past, and the image forms while you watch. Then the ships are marked: a blue ring for one that matches an AIS report, a yellow quatrefoil for one that doesn't. The signs follow military map symbols, where yellow means unknown, not hostile.

**Motion correction you can switch off.** Radar shows a moving ship in the wrong place. In New York, the tour boat Lady Liberty makes 13 knots and shows up 108 m from where it was. Open any ship under way to see it move back.

![A tour boat under way, with the place where radar drew it and the place where it really was.](docs/motion-correction.jpg)

**The pass as a film.** A pass lasts a few seconds. Drag the slider to use only part of it and watch the image lose its sharpness, or play it. Every ship also has its own short film: the ones under way slide, and anchored ones stay put.

**Reasons.** Every detection says why it was matched or not, which other AIS positions were close, and the ordinary explanations for having none. Each has its own link.

**What the computer did.** Click the time at the top of a scene for the pulses, samples, blocks and seconds, what ran on the processor and what on the graphics card, and how closely the two agree.

**Your own recordings.** CPHD files stored by frequency, however large, such as the thousands in [Umbra's open data](https://umbra.space/open-data/), and a day of AIS from [MarineCadastre](https://marinecadastre.gov/ais/) if you like. Files stay on your computer.

## Run it

With Node 22 or newer:

```sh
cd web
npm install
npm run dev     # prints an address to open
npm run page    # or packs it all into Hulldown.html, which works offline with a double click
```

The Rust part is already compiled, so you only need Rust to change it. [CONTRIBUTING](CONTRIBUTING.md) says how, and what I'd like to do next.

It also runs in a terminal:

```sh
cargo run --release -p hulldown -- pack recording.cphd scene.hull --center 39.2197,-76.5269 --size 1792x1536
cargo run --release -p hulldown -- find scene.hull
```

The [releases](https://github.com/yonathanwold/hulldown/releases) have that page ready to download, and the terminal version for Linux, Windows and macOS.

## How it works

```mermaid
flowchart TB
    cphd["A recording, gigabytes<br/>cphd.rs"] --> pack["Keep one patch of ground<br/>pack.rs"]
    pack --> scene["A scene, megabytes<br/>scene.rs"]
    scene --> form["Form the image<br/>form.rs, on the graphics card too"]
    form --> stack["16 slices of the pass<br/>stack.rs"]
    stack --> detect["Find what stands out<br/>detect.rs"]
    stack --> motion["See what moves<br/>motion.rs"]
    detect --> judge["Match all of them together<br/>pair.rs, judge.rs"]
    motion --> judge
    ais["AIS reports"] --> predict["Where radar would draw them<br/>predict.rs"] --> judge
```

1. **Pack.** An echo holds everything within many kilometers. Moving its reference point to the wanted patch and filtering both ways leaves about a hundredth of the data. A few bits per sample are enough, as they are for the satellites themselves. The ground is put at the height of the sea, because some recordings give their height above the sea and others above the ellipsoid, and the 33 m between the two would put every ship in New York harbor in the wrong place. ([pack.rs](crates/radar/src/pack.rs), [sea.rs](crates/radar/src/sea.rs))
2. **Form.** The image is a sum over every pulse for every pixel. Going from large tiles to small ones and merging pulses on the way gives the same image thousands of times faster, to about −54 dB of the exact sum. ([form.rs](crates/radar/src/form.rs))
3. **Find.** Every spot has to be brighter than the water around it by more than chance allows, given how rough that water is. Land comes from a map, and so do piers, bridges and buoys. ([detect.rs](crates/radar/src/detect.rs))
4. **See what moves.** The same ship in eight short looks slides if it's under way. ([motion.rs](crates/radar/src/motion.rs))
5. **Match.** Radar draws a moving ship in the wrong place, often by hundreds of meters, so each AIS position is first moved to where the ship would be drawn. Place, length, direction and movement then each count for or against, and all ships are settled at once. ([predict.rs](crates/radar/src/predict.rs), [pair.rs](crates/radar/src/pair.rs))

The radar code is Rust with no dependencies, FFT included. It runs in the browser as WebAssembly on all cores. If there's a graphics card it helps out with WebGPU, but only after its first slice has been checked against the processor's.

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

## How fast it is

One slice of each scene, a sixteenth of the pass, formed on one core:

| Scene | Hulldown | The exact sum | Times faster | Difference |
|---|---|---|---|---|
| Key Bridge | 0.7 seconds | 2.9 hours | 15,000 | −53 dB |
| New York | 1.3 seconds | 8.2 hours | 23,000 | −56 dB |
| Los Angeles | 1.1 seconds | 6.3 hours | 20,000 | −53 dB |

The exact sum goes over every sample of every pulse for each pixel. It was timed on 20 pixels and scaled up. Over 15 slices of the three scenes it came to between 9,500 and 29,700 times faster, and −48 to −58 dB. This was on a cloud machine with a 2.1 GHz Xeon. The browser uses every core, and the graphics card if there is one.

## Surprises in real recordings

Each one has a test now, so it can't come back quietly.

**Heights that don't say what they're measured from.** Some recordings give their height above the sea and others above the ellipsoid, without saying which. In New York the two are 33 m apart, and that puts every ship in the wrong place. Near the coast the height now always comes from a model of the sea. Test: [`stands_where_the_model_has_it`](crates/radar/src/sea.rs).

**Wakes that count as ship.** A fast boat drags a bright wake, so a small one can look hundreds of meters long. Anything that seems longer than 200 m is now measured again, from its brightest part. Test: [`a_wake_does_not_count_toward_a_ships_length`](crates/radar/src/detect.rs).

**Pulses without a position.** In some files a few pulses don't say where the satellite was. They get their place in line from the ones around them, and their echoes don't count. Test: [`pulses_without_a_description_are_put_in_line_and_count_for_nothing`](crates/radar/tests/recording.rs).

## What it can't do

- Tell why something has no AIS match. Most are barges, moorings or small boats that don't need a transmitter, and public records have gaps.
- See ships tied up at a pier, or small boats in rough water.
- Say what kind of ship it is. That's on purpose, and so is a limit of half a meter on how fine the image gets.

## Sources

- Radar echoes: [Umbra open data](https://umbra.space/open-data/), CC BY 4.0, cut out and packed smaller.
- AIS: [MarineCadastre](https://marinecadastre.gov/ais/), by NOAA and BOEM.
- Water: [ESA WorldCover 2021](https://esa-worldcover.org/), CC BY 4.0, contains modified Copernicus Sentinel data.
- Piers, bridges, towers and buoys: © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), ODbL.
- Sea level: the EGM96 model of the National Geospatial-Intelligence Agency.
- Typeface: [Archivo](https://github.com/Omnibus-Type/Archivo) by Omnibus-Type, SIL Open Font License.

## Credits

Built by [Yonathan Woldemedhin](https://yonathanwold.com), a computer science student at George Mason University. The code is under the [MIT license](LICENSE).
