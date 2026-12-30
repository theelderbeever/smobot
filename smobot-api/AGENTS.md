# smobot-api

Extends the root guidance for `smobot-api`.

## Errors

- Error responses stay generic and never expose internals. Build them with
  `ApiError::from_status(status, Some("diagnostic context"))`, which picks the public message from
  the status, or `ApiError::internal(source)` to keep and log a source error.
- Only 5xx errors are logged, once, where the `ApiError` is built. Response adapters must not
  log the same error again.
- Use the extractors in `extract.rs` (`Json`, `Path`, `Query`) so rejections become `ApiError`s
  with the standard body. `Query` is axum-extra's: repeated keys (`?tag=a&tag=b`) fill a `Vec`.

## Routes and types

- Each module defines its own sub-router (`routes/api.rs` + `routes/api/`). No `mod.rs` files and no
  central route table. The `/api` paths are fixed by the Smobot firmware.
- Request and response bodies live in `smobot-api-types`, not here.
- Service routes get a method on `ApiClient` in `smobot-api-client`. Admin routes
  (`/admin/...`) get a method on `AdminClient` and a command in the management CLI, never on
  `ApiClient`.

## Handlers and state

- Keep handlers thin: extract, call into a library crate or a store handle, map the result.
- `AppState` is cloned per request; everything in it must be cheap to clone (`Arc`, pools,
  handles). Add new shared resources as fields built once in the binary's `api` command.
- Never hold a lock guard (`std::sync::Mutex`, `RwLock`) across an `.await`.
- Blocking or CPU-heavy work goes to `tokio::task::spawn_blocking`, never inline in a handler.

## Background work: `AppState::tasks`

- Work that should outlive the response (audit writes, cache warming, fire-and-forget
  notifications) is spawned with `state.tasks.spawn(...)`, not `tokio::spawn`. `serve` closes the
  tracker on shutdown and waits for it, so the work isn't cut off mid-write.
- Only for short, bounded work. A loop that runs for the life of the process belongs in the
  binary (or its own command), not on the request tracker, or shutdown never finishes.
- Spawned tasks have no caller to return errors to: handle and log inside the task.
- If losing the work would lose data, write it durably first (a table, a Kafka topic) instead of
  relying on a background task.

## Middleware

- Layers run outside-in in reverse order of `.layer` calls: the last one added runs first.
- Use `route_layer` for middleware that needs the matched route (metrics, auth) so unmatched
  paths return 404 instead of 401 and get no per-route label.
- Auth is applied per router (`routes/api.rs`); a new top-level router needs its own. `Auth::check` is the one
  check both share.
- The timeout layer answers `408`; long operations should be jobs, not requests.

## Tests

- `serve` returns once the listener is bound, with a `Server` handle: bind `127.0.0.1:0` in tests,
  read the real port from `server.local_addr()`, then cancel the shutdown token and
  `server.wait()`. Use `127.0.0.1`, not `0.0.0.0`, so tests don't listen on every interface.
- For a single handler or middleware, skip the socket: call `router(state)` and drive it with
  `tower::ServiceExt::oneshot`.
- `tests/serve.rs` shows how to build an `AppState` without connecting to anything.
