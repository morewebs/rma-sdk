#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --manifest-path program/Cargo.toml
if [[ "${OS:-}" == "Windows_NT" ]]; then
  mkdir -p bin/windows-x64
  cp program/target/release/workspace-inspector.exe bin/windows-x64/workspace-inspector.exe
else
  mkdir -p bin
  cp program/target/release/workspace-inspector bin/workspace-inspector
  chmod +x bin/workspace-inspector
fi
