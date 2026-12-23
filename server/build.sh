#!/usr/bin/env bash
set -euo pipefail

# The one binary the extension ships, `wc3` (../cli), for macOS
# (universal), Linux (x86-64) and Windows into extension/bin/, from a Mac:
# wc3-macos, wc3-linux, wc3-windows.exe. It's the language backend
# (`wc3 server`, this crate) and the MCP server (`wc3 mcp`, ../../wc3-mcp),
# which the extension registers with VS Code. A release's are built by
# GitHub, each on its own system (publish.sh).

cd "$(dirname "${BASH_SOURCE[0]}")"
./package-macos.sh
./package-linux.sh
./package-windows.sh
echo "✅ Build complete:"
ls -lh ../extension/bin
