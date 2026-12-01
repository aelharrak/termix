#!/usr/bin/env bash
# Copies every crate TermiX depends on into native/vendor and points Cargo at
# it, so the source package builds without network access (PPA, Debian,
# Flatpak alternatives). The vendored files are not committed (.gitignore).
set -Eeuo pipefail
cd "$(dirname "$0")/../native"
cargo vendor --locked vendor >/dev/null
mkdir -p .cargo
cat >.cargo/config.toml <<'EOF'
# Written by scripts/vendor.sh: build from native/vendor, offline.
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "vendor"
EOF
echo "Vendored $(find vendor -mindepth 1 -maxdepth 1 -type d | wc -l) crates into native/vendor."
