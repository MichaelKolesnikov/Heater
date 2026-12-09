{
  lib,
  rustPlatform,
  fetchFromGitHub,
  cmake,
  pkg-config,
  protobuf,
  openssl,
}:

rustPlatform.buildRustPackage (finalAttrs: {
  pname = "konnect";
  version = "1.2.0";

  src = fetchFromGitHub {
    owner = "nevenfo";
    repo = "kicad-agentic-mcp";
    rev = "v${finalAttrs.version}";
    hash = "sha256-fo9RD+pBiS2vmW29Mo7Sw/uR2bYJOHdq0WNEVdoCRow=";
  };

  # Cargo workspace: only the `konnect` binary crate (crates/konnect)
  cargoBuildFlags = [
    "-p"
    "konnect"
  ];

  cargoHash = "sha256-HYIDaMG2f17HWcxQiY4xpwkaMBw0a59F0txemWJtMoE=";

  nativeBuildInputs = [
    cmake
    pkg-config
    protobuf
  ];
  buildInputs = [ openssl ];

  # Upstream tests need a running KiCAD / network fixtures; skip in sandbox
  doCheck = false;

  meta = {
    description = "MCP server for KiCAD EDA with embedded skills and agents";
    homepage = "https://github.com/nevenfo/kicad-agentic-mcp";
    changelog = "https://github.com/nevenfo/kicad-agentic-mcp/releases/tag/v${finalAttrs.version}";
    license = lib.licenses.agpl3Only;
    maintainers = [ ];
    mainProgram = "konnect";
    platforms = lib.platforms.linux;
  };
})
