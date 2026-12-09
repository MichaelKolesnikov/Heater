{
  lib,
  rustPlatform,
  fetchFromGitHub,
  cmake,
  pkg-config,
  protobuf,
  openssl,
  writeTextDir,
}:

let
  konnect = import ./konnect.nix {
    inherit
      lib
      rustPlatform
      fetchFromGitHub
      cmake
      pkg-config
      protobuf
      openssl
      ;
  };
in
{
  inherit konnect;

  # opencode.json for this project, with konnect resolved in the Nix store
  opencode-config = import ./opencode-config.nix {
    inherit
      lib
      writeTextDir
      konnect
      ;
  };
}
