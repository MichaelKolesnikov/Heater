{
  description = "IoT Project";

  inputs = {
    # from fenix-monthly
    nixpkgs.url = "github:NixOS/nixpkgs/1c89083e451e891152365b799595cf7790a43325";
    # fenix monthly 2026-11-01
    fenix.url = "github:nix-community/fenix/ba9210be006df88ed8c14562f97ad4b4ffb048a0";

    fenix.inputs.nixpkgs.follows = "nixpkgs";
  };

  nixConfig = {
    substituters = [
      "https://cache.nixos.org"
      "https://fenix.cachix.org"
    ];
    trusted-public-keys = [
      "cache.nixos.org-1:6NCHdD59X431o0gWypbMrAURkbJ16ZPMQFGspcDShjY="
      "nix-community.cachix.org-1:mB9FSh9qf2dCimDSUo8Zy7bkq5CX+/rkCWyvRCYg3Fs="
    ];
  };

  outputs =
    {
      self,
      nixpkgs,
      fenix,
      ...
    }:
    let
      lib = nixpkgs.lib;

      supportedSystems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forAllSystems = lib.genAttrs supportedSystems;

      # Local packages
      localPackages = forAllSystems (system:
        import ./nix/pkgs {
          inherit (nixpkgs.legacyPackages.${system})
            lib
            rustPlatform
            fetchFromGitHub
            cmake
            pkg-config
            protobuf
            openssl
            writeTextDir
            ;
        }
      );

      # Rust nightly for Arduino Uno firmware (avr-none target, build-std).
      # Fenix monthly pin matches the tauri-app-flake example; rust-src is
      # required to build `core` for the AVR target.
      rustToolchain = forAllSystems (system:
        fenix.packages.${system}.complete.withComponents [
          "rustc"
          "cargo"
          "rust-src"
          "rustfmt"
          "clippy"
          "rust-analyzer"
        ]
      );

      # AVR GCC/binutils (avr-size, avr-objcopy, ...) from the cross pkgs.
      avrTools = forAllSystems (system:
        with nixpkgs.legacyPackages.${system}.pkgsCross.avr.buildPackages;
        [
          gcc
          binutils
        ]
      );

    in
    {
      formatter = forAllSystems (system: nixpkgs.legacyPackages.${system}.nixfmt);

      devShells = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          local = localPackages.${system};
        in
        {
          default = pkgs.mkShell {
            packages = with pkgs; [
              # Electronics and schematics
              kicad

              # Firmware
              arduino-cli
              avrdude

              # Serial communication
              tio
              (python3.withPackages (ps: [ ps.pyserial ]))

              # Development utilities
              git
              jq # used by scripts/setup-opencode.sh
              just # task runner, see ./justfile

              # Optional AVR development
              platformio
              simavr

              # Rust firmware development (Arduino Uno / ATmega328P):
              # nightly toolchain with rust-src for `avr-none` build-std,
              # ravedude as the cargo runner/flasher (avrdude above it).
              ravedude
              cargo-expand

              # KiCad MCP server (konnect)
              local.konnect
            ] ++ [ rustToolchain.${system} ]
              ++ avrTools.${system}
              ++ lib.optionals (system == "x86_64-linux") [
              # Local circuit simulation (x86_64-linux only)
              simulide
            ];

            # Needed by rust-analyzer / build-std to find the `core` sources
            RUST_SRC_PATH = "${rustToolchain.${system}}/lib/rustlib/src/rust/library";
          };
        }
      );

      packages = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          local = localPackages.${system};
        in {
          inherit (local) konnect opencode-config;
        }
      );
    };
}