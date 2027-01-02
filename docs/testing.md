# Repeating the tests

Everything in the [README](../README.md) that has a number can be measured again. You need [Rust](https://rustup.rs). The made-up harbors are the same on every run.

## The tests

```sh
cargo test --release --workspace
cd web && npm install && npm test
```

Where each claim is checked:

| Claim | Test |
| --- | --- |
| The fast image matches the exact sum | `the_fast_picture_matches_the_exact_one` in [picture.rs](../crates/radar/tests/picture.rs) |
| A point shows up where it was put, as sharp as theory says | `a_point_is_where_it_was_put_and_as_sharp_as_theory_says` in [picture.rs](../crates/radar/tests/picture.rs) |
| The graphics card forms the same image | `the_graphics_card_would_form_the_same_picture` in [scene.rs](../crates/radar/tests/scene.rs). In the app, the first slice from the card is checked against the processor's too |
| Still, moving and silent ships get the right verdict | `every_ship_gets_the_right_verdict` in [scene.rs](../crates/radar/tests/scene.rs) |
| One broadcast belongs to one ship only | `a_broadcast_belongs_to_one_ship_only` in [pair.rs](../crates/radar/src/pair.rs) |
| The fast matching agrees with trying every combination | `matches_a_count_of_every_combination` in [pair.rs](../crates/radar/src/pair.rs) |
| Packing keeps what's in the patch and nothing else | `a_patch_of_a_recording_shows_what_is_there_and_nothing_else` in [recording.rs](../crates/radar/tests/recording.rs) |
| Damaged files are turned down and never crash | `damaged_recordings_are_turned_down_and_never_crash` in [recording.rs](../crates/radar/tests/recording.rs) |
| The browser gets the same answers | `the practice harbor comes out right, from its echoes to its verdicts` in [scene.test.ts](../web/tests/scene.test.ts) |

GitHub runs all of them after every push, the Rust ones on Linux, Windows and macOS.

## The 100 simulated harbors

```sh
cargo run --release -p hulldown -- measure 100
```

## The real recordings

```sh
python3 tools/evaluate.py /tmp/evaluation fresh
```

This downloads the 20 recordings one by one and checks the ships against AIS. [evaluation](../evaluation/README.md) has the rules they were picked by, and the result of each one.

## Speed

```sh
cargo run --release -p radar --example check -- web/public/scenes/new-york.hull 8
```

It forms slice 8 both ways, and prints how long each takes on one core and how far apart they are.
