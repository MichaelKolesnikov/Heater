#!/usr/bin/env bash
# Rewrites .opencode/opencode.json so the KiCad MCP command points at the
# Nix-store konnect binary by absolute path. This is the fallback for
# launching OpenCode outside the devShell; inside the devShell the checked
# in static config (command: ["konnect"]) works via PATH.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd -- "$SCRIPT_DIR/.." && pwd)"
CONFIG_FILE="$SCRIPT_DIR/../.opencode/opencode.json"

TMP_FILE=""
INPUT_TMP=""
cleanup() {
  if [ -n "$TMP_FILE" ]; then
    rm -f -- "$TMP_FILE"
  fi
  if [ -n "$INPUT_TMP" ]; then
    rm -f -- "$INPUT_TMP"
  fi
  return 0
}
trap cleanup EXIT

command -v jq >/dev/null 2>&1 || {
  echo "error: jq is required but was not found in PATH" >&2
  exit 1
}
command -v nix >/dev/null 2>&1 || {
  echo "error: nix is required but was not found in PATH" >&2
  exit 1
}

# Build (or fetch from cache) the konnect package and get its store path.
# NOTE: this intentionally builds the konnect derivation itself, not the
# generated opencode-config derivation.
KONNECT_PATH="$(nix build --no-link --print-out-paths "$REPO_DIR#konnect")"
KONNECT_BIN="$KONNECT_PATH/bin/konnect"

if [ ! -x "$KONNECT_BIN" ]; then
  echo "error: konnect binary not found or not executable: $KONNECT_BIN" >&2
  exit 1
fi

mkdir -p -- "$(dirname -- "$CONFIG_FILE")"

# Start from the existing config if present (empty object otherwise),
# preserving any other settings while setting the KiCad MCP server.
if [ -f "$CONFIG_FILE" ]; then
  INPUT_FILE="$CONFIG_FILE"
else
  INPUT_TMP="$(mktemp)"
  printf '{}\n' >"$INPUT_TMP"
  INPUT_FILE="$INPUT_TMP"
fi

# Write to a temp file in the same directory, then move it into place.
# Using mv (rename) also replaces the symlink-to-store that the devShell
# shellHook installs, instead of trying to modify the read-only store file.
TMP_FILE="$(mktemp "$(dirname -- "$CONFIG_FILE")/.opencode.json.tmp.XXXXXX")"

jq --arg konnect_bin "$KONNECT_BIN" '
  .["$schema"] //= "https://opencode.ai/config.json"
  | .mcp //= {}
  | .mcp.servers //= {}
  | .mcp.servers.kicad = {
      type: "local",
      command: [$konnect_bin]
    }
' "$INPUT_FILE" >"$TMP_FILE"

chmod 644 -- "$TMP_FILE"
mv -- "$TMP_FILE" "$CONFIG_FILE"
TMP_FILE=""

echo "Updated $CONFIG_FILE"
echo "  kicad MCP command: $KONNECT_BIN"
