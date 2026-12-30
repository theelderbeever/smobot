# smobot agent guidance

`smobot` is a Rust workspace. See `docs/architecture.md` for how the crates fit
together; every crate has its own `AGENTS.md` that extends this file.

## Build and verification

- Run Cargo and prek commands bare, without overrides. Never
  set or clear `RUSTC_WRAPPER`, `CARGO_HOME`, `CARGO_TARGET_DIR` or `PREK_HOME` to get around a
  sandbox; if a sandbox blocks a command, ask for permission to run that original command.
- After code changes, run `prek run --all-files` (`just lint`). It runs the same checks as CI.
- Run focused tests while iterating, and `cargo test --workspace` before handoff.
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

## TLS

- rustls is the only TLS implementation, everywhere, with the aws-lc-rs crypto provider and OS
  trust roots. Post-quantum key exchange (X25519MLKEM768) is handled by rustls: it is on by
  default through the `prefer-post-quantum` feature and only exists in the aws-lc-rs provider,
  so never switch a crate to ring or another provider.
- TLS features are set once, in the workspace `Cargo.toml`; disable dependency defaults that bring
  in another provider or implementation. For reqwest use the `rustls` feature (aws-lc-rs +
  platform verifier); for object_store use `aws-base` / `gcp-base` + `reqwest` + `aws-lc-rs`.
- After adding or upgrading any network dependency, inspect
  `cargo tree --workspace -e features -i rustls`: only `rustls/aws-lc-rs` may supply crypto. Do
  not introduce `ring` as a rustls provider, `native-tls`, OpenSSL, or bundled WebPKI roots
  (`cargo tree --workspace -e all -i <crate>` must find nothing). Check affected crates on their
  own too, so feature unification cannot hide a missing provider.
- Call `smobot_core::tls::install_default_provider()` at startup and in library client
  constructors, so crates that use the process-wide provider get aws-lc-rs.

## Config

- Settings load as: `-f` files in order (`.toml`, `.yaml`/`.yml` or `.json`, by extension), then `--env-file`, then `SMOBOT__`
  environment variables (`__` separates nesting), then `--set key=value`.
- Secrets come from the environment, never from committed files.
- The repo's own config files are TOML (tombi formats and validates them against the generated
  schemas). YAML and JSON are accepted for deployments that generate config; point editors at
  the same `schemas/*.schema.json`.
- After changing the shape of the configuration, regenerate the schemas (`just schema`) instead
  of editing them by hand.

## Local vs production

- Docker Compose is only for local development and tests. Never infer production configuration
  from it.
