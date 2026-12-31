# smobot

Receives the readings a Smobot grill controller posts to `POST /api/datapoint/{id}` and exports
them as Prometheus metrics labelled with `id`. Point local DNS for `mysmobot.com` and
`www.mysmobot.com` at the machine running it.

## Getting started

```sh
cp .env.TEMPLATE .env
prek install                 # git hooks (fmt, clippy, tombi; tests on push)
just test
just serve                   # port 80 needs privileges; add --set api.bind=127.0.0.1:8080 to try it without
```

Tools: Rust (pinned in `rust-toolchain.toml`) plus nightly for `rustfmt`, `just`, `prek`,
`tombi`.

## Layout

See [docs/architecture.md](docs/architecture.md).

## Configuration

A bare `smobot` runs the API (same as `smobot api`) with the settings in `config/`, which are
compiled in as defaults. `-f` files, the environment and `--set` override them.

`config/base.toml` holds settings shared by every command; `config/<command>.toml` layers on top.
Any setting can be overridden with `SMOBOT__SECTION__KEY` environment variables or
`--set section.key=value`. Secrets only ever come from the environment.
