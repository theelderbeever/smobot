set dotenv-load := true

# Run the test suite (no external services needed).
test *FLAGS:
    cargo test --workspace {{ FLAGS }}

# Run the tests that need `just up`: database tests and containers.
test-integration *FLAGS:
    cargo test --workspace {{ FLAGS }} -- --include-ignored

# Format Rust (nightly rustfmt) and TOML.
fmt:
    cargo +nightly fmt --all
    tombi format

# Everything CI and the git hooks check.
lint:
    prek run --all-files

# Fast compile check of every target.
check:
    cargo check --workspace --all-targets

# Regenerate the settings JSON schemas after changing a settings type. Never edit them by hand.
schema:
    mkdir -p schemas
    cargo run -q -- config schema api --out schemas/api.schema.json

# Run the API.
serve *FLAGS:
    cargo run -- --env-file .env api -f config/base.toml -f config/api.toml {{ FLAGS }}

# Run the API with a release build.
rserve *FLAGS:
    cargo run -r -- --env-file .env api -f config/base.toml -f config/api.toml {{ FLAGS }}
