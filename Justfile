# Common tasks. Run `just` to list them.

set shell := ["bash", "-euo", "pipefail", "-c"]

default:
    @just --list

# Everything the tests cover: Rust workspace and overlays.
test: test-rust test-overlay

test-rust:
    cargo test --workspace

test-overlay:
    cd overlay && pnpm test

# Lints for the whole workspace, including the GPUI app.
lint:
    cargo clippy --workspace

# Build the overlay pages. kyoshid embeds them, so run this before building the daemon for release.
overlay:
    cd overlay && pnpm install --frozen-lockfile && pnpm build

# Overlay dev server with hot reload (proxies /ws to a running kyoshid on 7878).
overlay-dev:
    cd overlay && pnpm dev

# Rebuild the mascot sprite sheet from overlay/scripts/mascot-sheet.mjs.
mascot:
    cd overlay && pnpm mascot

# Build the speech helper.
stt:
    cd helpers/kyoshi-stt && swift build

# Build everything for development, including the GPUI app.
build: overlay stt
    cargo build --workspace

# Run the daemon.
daemon:
    cargo run -p kyoshi-daemon

# Run the desktop app (starts kyoshid itself if it isn't running).
app:
    cargo run -p kyoshi-app

# Talk to a running daemon, e.g. `just ctl status`, `just ctl say Ada member "hello"`.
ctl *args:
    cargo run -q -p kyoshi-daemon -- ctl {{ args }}

# Build dist/Kyoshi.app (release; about four minutes the first time). See docs/PACKAGING.md.
bundle:
    scripts/bundle.sh

# Open the built bundle the way a user would, from Finder.
open-bundle:
    open dist/Kyoshi.app

# Remove build output and the bundle.
clean:
    cargo clean
    rm -rf dist overlay/dist helpers/kyoshi-stt/.build
