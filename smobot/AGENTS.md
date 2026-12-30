# smobot

Extends the root guidance for the `smobot` binary.

- Startup wiring only: parse the CLI, load settings, install telemetry and metrics, build the
  library types and run them. Business logic belongs in the library crates.
- `anyhow` is used here and nowhere else; library crates return `thiserror` enums.
- Migrations are not a subcommand. Use the Justfile recipes.
- After changing any settings type, run `just schema`.
