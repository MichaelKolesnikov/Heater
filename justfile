# Project commands. Run from anywhere: `just <recipe>` (just sets cwd to
# this justfile's directory).
#
# NOTE on firmware recipes: Cargo discovers `.cargo/config.toml` by walking
# up from the current directory, NOT from --manifest-path. The firmware
# recipes therefore `cd` into firmware/ first (so the avr-none target and
# build-std config are picked up) while still passing an explicit
# --manifest-path. Cargo's default target dir is firmware/target/.

manifest := justfile_directory() + "/firmware/Cargo.toml"
firmware_dir := justfile_directory() + "/firmware"
elf := firmware_dir + "/target/avr-none/release/uno-blink.elf"
elf_demo := firmware_dir + "/target/avr-none/release/uno-demo.elf"
elf_test := firmware_dir + "/target/avr-none/release/uno-test.elf"
schematic := "hardware/thermal-loop-uno/thermal-loop-uno.kicad_sch"

default:
    @just --list

# Build firmware (dev profile)
build:
    cd "{{firmware_dir}}" && cargo build --manifest-path "{{manifest}}"

# Build firmware (release profile)
release:
    cd "{{firmware_dir}}" && cargo build --release --manifest-path "{{manifest}}"

# Type-check firmware
check:
    cd "{{firmware_dir}}" && cargo check --manifest-path "{{manifest}}"

# Lint firmware
clippy:
    cd "{{firmware_dir}}" && cargo clippy --manifest-path "{{manifest}}" -- -D warnings

# Format firmware code
fmt:
    cd "{{firmware_dir}}" && cargo fmt --manifest-path "{{manifest}}"

# Check firmware formatting
fmt-check:
    cd "{{firmware_dir}}" && cargo fmt --check --manifest-path "{{manifest}}"

# Flash firmware to the board (requires connected Arduino Uno, via ravedude)
# bin: uno-blink | uno-demo | uno-test | test-pressure | test-flow | test-ds18b20 | test-gpio | test-pwm | test-heat
run bin="uno-demo":
    cd "{{firmware_dir}}" && cargo run --release --bin {{bin}} --manifest-path "{{manifest}}"

# Show firmware sizes (all binaries)
size: release
    avr-size "{{elf}}" "{{elf_demo}}" "{{elf_test}}"

# Export the two Arduino Uno images without touching EEPROM.
hex: release
    avr-objcopy -O ihex -R .eeprom "{{elf_demo}}" "{{firmware_dir}}/target/avr-none/release/uno-demo.hex"
    avr-objcopy -O ihex -R .eeprom "{{elf_test}}" "{{firmware_dir}}/target/avr-none/release/uno-test.hex"

# Stay in the repo root so the AVR target in firmware/.cargo does not apply.
test-host:
    cargo test --locked --manifest-path "{{manifest}}" -p thermal-core

# Remove firmware build artifacts (firmware/target/)
clean:
    cd "{{firmware_dir}}" && cargo clean --manifest-path "{{manifest}}"

# Run ERC on the KiCad schematic (report in ../tmp-files/)
erc:
    mkdir -p ../tmp-files
    kicad-cli sch erc --output ../tmp-files/thermal-loop-erc.txt "{{schematic}}"
    cat ../tmp-files/thermal-loop-erc.txt

# Export KiCad schematic PDF/SVG into hardware/output/ (gitignored, regenerable)
export:
    mkdir -p hardware/output
    kicad-cli sch export pdf --output hardware/output/thermal-loop-uno.pdf "{{schematic}}"
    kicad-cli sch export svg --output hardware/output/thermal-loop-uno.svg "{{schematic}}"

# Open the KiCad project GUI
kicad:
    kicad hardware/thermal-loop-uno/thermal-loop-uno.kicad_pro

# Open a serial console to the board (overridable port/baud)
monitor port="/dev/ttyACM0" baud="57600":
    tio {{port}} -b {{baud}}

# Point .opencode/opencode.json at the Nix-built konnect binary
setup-opencode:
    ./scripts/setup-opencode.sh

# Build the konnect MCP server package
konnect:
    nix build .#konnect --out-link ../tmp-files/konnect-result

# Build the generated opencode.json package
opencode-config:
    nix build .#opencode-config --out-link ../tmp-files/opencode-config-result
