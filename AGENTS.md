# smobot agent guidance

`smobot` is a single Rust crate: a library (`src/lib.rs`) and a thin binary (`src/main.rs`). See
`docs/architecture.md` for how the modules fit together.

## Build and verification

- Run Cargo and prek commands bare, without overrides. Never
  set or clear `RUSTC_WRAPPER`, `CARGO_HOME`, `CARGO_TARGET_DIR` or `PREK_HOME` to get around a
  sandbox; if a sandbox blocks a command, ask for permission to run that original command.
- After code changes, run `prek run --all-files` (`just lint`). It runs the same checks as CI.
- Run focused tests while iterating, and `cargo test` before handoff.
- If a required check cannot run, report which check and why.

## Domain modeling

- Parse, don't validate: parse untrusted input into domain types at system boundaries.
- Make invalid states impossible to represent where practical: enums for closed sets, newtypes
  for constraints.
- Don't derive `Default` when the empty or zero value has a domain meaning. No sentinel values
  (`0`, `""`); use `Option`.
- Put behavior in the `impl` of the type that owns it; free functions only for helpers that span
  several types.

## Style and performance

- Idiomatic Rust. Use `?` to propagate errors; `match` on a `Result` only where the error is
  actually handled.
- Prefer borrows (`&str`, `&[T]`); avoid `.clone()` and `.to_string()` on hot paths.
- Keep heavy CPU work off async executor threads (`spawn_blocking` or a Rayon pool, bounded).
- Keep buffering and concurrency bounded and preserve backpressure.
- No magic values; put tunable settings in config with sensible defaults.
- Comments short and to the point; public APIs get doctests.

## Structure and errors

- The binary (`main.rs`, `cli.rs`, `commands/`) only does startup wiring: parse the CLI, load
  settings, install telemetry and metrics, run the library. `anyhow` is used there and nowhere else;
  library modules return `thiserror` enums.
- No `mod.rs` files.
- The `/api` paths and the `Datapoint` field names are fixed by the Smobot firmware.
- Error responses stay generic and never expose internals: build them with `ApiError`, which logs 5xx
  errors once, where it is built. Use the extractors in `src/api/extract.rs` so rejections become
  `ApiError`s.
- Use `route_layer` for middleware that needs the matched route, so unmatched paths get no
  per-route metrics label.
- Tests that need a server bind `127.0.0.1:0` and read the port from `server.local_addr()`.

## Config

- Settings load as: built-in defaults (`config/*.toml`, compiled in), then `-f` files in order (`.toml`, `.yaml`/`.yml` or `.json`, by extension), then `--env-file`, then `SMOBOT__`
  environment variables (`__` separates nesting), then `--set key=value`.
- Secrets come from the environment, never from committed files.
- The repo's own config files are TOML (tombi formats and validates them against the generated
  schemas). YAML and JSON are accepted for deployments that generate config; point editors at
  the same `schemas/*.schema.json`.
- After changing the shape of the configuration, regenerate the schemas (`just schema`) instead
  of editing them by hand.
