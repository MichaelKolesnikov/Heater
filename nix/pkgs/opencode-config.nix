{
  lib,
  writeTextDir,
  konnect,
}:

# Generates opencode.json with the KiCad MCP (konnect) command pointing at
# the konnect binary built into the Nix store, e.g.
#   /nix/store/<hash>-konnect-1.2.0/bin/konnect
writeTextDir "opencode.json" ''
  {
    "$schema": "https://opencode.ai/config.json",
    "mcp": {
      "servers": {
        "kicad": {
          "type": "local",
          "command": [ "${lib.getExe konnect}" ]
        }
      }
    }
  }
''
