# Architecture

TODO: describe the data flow and the boundaries between crates.

| Crate | Purpose |
|-------|---------|
| `smobot` | Binary: CLI, settings loading, startup wiring. |
| `smobot-core` | Settings, telemetry, metrics, health, shutdown, TLS. |
| `smobot-api` | HTTP API (axum). |
| `smobot-api-types` | API request/response types; no server dependencies. |
