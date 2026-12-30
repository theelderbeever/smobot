# smobot-core

Extends the root guidance for `smobot-core`.

- Every other crate depends on this one, so changes here ripple through the workspace. Keep
  dependencies minimal and gate optional parts behind features (`otel`, `object-store`).
- Libraries only emit `tracing` events and `metrics`; `telemetry::init` and `MetricsConfig::install`
  are called once, by the binary.
