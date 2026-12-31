# Architecture

The Smobot posts a JSON reading to `POST /api/datapoint/{id}` about every 10 seconds. Each reading
sets gauges labelled with the device `id`, and Prometheus scrapes them from a separate listener
(`metrics.bind`). Nothing is stored. When a device goes quiet for `metrics.gauge_idle_timeout`, its
gauges stop being exported until it posts again.

| Module | Purpose |
|--------|---------|
| `main.rs`, `cli.rs`, `commands/` | Binary: CLI, settings loading, startup wiring. |
| `api.rs`, `api/` | HTTP server, middleware and error responses. |
| `api/datapoint.rs` | The firmware's payload and the gauges it sets. |
| `metrics.rs` | Prometheus recorder, scrape listener and idle timeout. |
| `settings.rs`, `settings/` | Layered settings and their value types. |
| `shutdown.rs`, `telemetry.rs` | Signal handling and logging. |
