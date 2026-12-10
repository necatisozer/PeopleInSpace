#!/usr/bin/env bash
# Builds the web app (replacement of compose-web) into web/www:
#   pkg/       `common` compiled to wasm + its JS bindings (wasm-bindgen)
#   app.js     the page, from app.ts
# Serve web/www with any static file server, e.g. `python3 -m http.server -d web/www`.
#
# Needs: rustup target wasm32-unknown-unknown, rustup component llvm-tools (its llvm-ar indexes
# the wasm SQLite archive; macOS ar cannot), wasm-bindgen-cli matching web/Cargo.toml, and bun.
set -euo pipefail
cd "$(dirname "$0")/.."
. "$HOME/.cargo/env"

export AR_wasm32_unknown_unknown="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin/llvm-ar"
cargo build -p peopleinspace-web --target wasm32-unknown-unknown --release
wasm-bindgen --target web --out-dir web/www/pkg \
  target/wasm32-unknown-unknown/release/peopleinspace_web.wasm
bun build web/www/app.ts --outfile web/www/app.js --target browser --external ./pkg/peopleinspace_web.js
