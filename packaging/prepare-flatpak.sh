#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")/.."
cargo vendor --locked --versioned-dirs packaging/vendor >/dev/null
cat > packaging/cargo-config.toml <<'CONFIG'
[source.crates-io]
replace-with = "vendored-sources"
[source.vendored-sources]
directory = "packaging/vendor"
CONFIG
