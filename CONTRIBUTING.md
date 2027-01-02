# Contributing

Bug reports, scenes it gets wrong, and pull requests are all welcome.

## Found a scene it gets wrong?

That's the most useful thing to send. Open an issue with the recording's name in [Umbra's open data](https://umbra.space/open-data/), the patch you looked at, what you expected, and what Hulldown said.

## Changing something

You need [Rust](https://rustup.rs) for the radar code and Node 22 or newer for the app.

```sh
cargo test --release --workspace                                  # the radar code
cargo fmt --check && cargo clippy --release --workspace --all-targets -- -D warnings
cd web && npm install && npm test && npm run build                # the app
```

GitHub runs the same checks on every pull request.

The app uses a compiled copy of the radar code in `web/src/wasm`. After changing it, rebuild it with `npm run radar`. That needs the `wasm32-unknown-unknown` target and `wasm-bindgen-cli` 0.2.131.

If a change could affect how often it's right, run the 100 simulated harbors before and after, and put both tables in the pull request. [docs/testing.md](docs/testing.md) has the command. Please don't tune anything on the 20 fresh recordings. They only count as long as nobody does.

## What I'd like to do next

- Find more small boats. It matched 14 of 32 under 30 m on the recordings it had never seen.
- Tell false finds from boats that just don't broadcast. Of 376 detections in those recordings, 331 match no report, and AIS alone can't say which ones are real.
- Say how sure the finder is about each ship, and check that against how often it's right.
