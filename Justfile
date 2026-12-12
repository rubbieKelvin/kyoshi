# Common tasks. Run `just` to list them.

set shell := ["bash", "-euo", "pipefail", "-c"]

default:
    @just --list

# Everything the tests cover: Rust workspace and web/overlays.
test: test-rust test-web

test-rust:
    cargo test --workspace

test-web:
    cd web && pnpm test

# Lints for the whole workspace.
lint:
    cargo clippy --workspace

# Build the web dashboard and overlay pages. kyoshid embeds them, so run this before building the daemon for release.
web:
    cd web && pnpm install --frozen-lockfile && pnpm build

# Web dev server with hot reload (proxies /ws to a running kyoshid on 7878).
web-dev:
    cd web && pnpm dev

# Rebuild the mascot sprite sheet from web/scripts/mascot-sheet.mjs.
mascot:
    cd web && pnpm mascot

# Build the speech helper.
stt:
    cd kyoshi-stt && swift build

# Build everything for development.
build: web stt
    cargo build --workspace

# Build a single self-contained release binary at target/release/kyoshid (embeds web/dist and kyoshi-stt).
release: web
    cd kyoshi-stt && swift build -c release
    cargo build --release -p kyoshi-daemon --features embed-stt

# Run the daemon (serves the web dashboard at http://127.0.0.1:7878/).
daemon:
    cargo run -p kyoshi-daemon

# Talk to a running daemon, e.g. `just ctl status`, `just ctl say Ada member "hello"`.
ctl *args:
    cargo run -q -p kyoshi-daemon -- ctl {{ args }}

# Remove build output.
clean:
    cargo clean
    rm -rf web/dist kyoshi-stt/.build

# Build and install the self-contained release binary to ~/.local/bin/kyoshid.
install: release
    mkdir -p ~/.local/bin
    rm -f ~/.local/bin/kyoshid
    install -m 755 target/release/kyoshid ~/.local/bin/kyoshid
