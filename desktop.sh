#!/usr/bin/env bash
# Default desktop client: Rust, native GPU rendering, no Node or WebView.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"
if [[ "$(uname)" == Linux ]]; then
  command -v bwrap >/dev/null || { echo "Install bubblewrap before running player code."; exit 1; }
fi
cargo build --release -p farm -p farm_native
exec ./target/release/farm_native "$@"
