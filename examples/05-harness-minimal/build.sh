#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --manifest-path driver/Cargo.toml
if [[ "${OS:-}" == "Windows_NT" ]]; then
  mkdir -p bin/windows-x64
  cp driver/target/release/minimal-harness-driver.exe bin/windows-x64/minimal-harness-driver.exe
else
  mkdir -p bin
  cp driver/target/release/minimal-harness-driver bin/minimal-harness-driver
  chmod +x bin/minimal-harness-driver
fi
