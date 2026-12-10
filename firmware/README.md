# Firmware — thermal stand (Arduino Uno / ATmega328P)

Rust workspace (fenix nightly, `avr-none`, `arduino-hal`). See
`../justfile` for build/flash commands (`just release`, `just run uno-demo`,
`just run uno-test`, `just size`, …). Everything is run from the repo root
inside `nix develop ./repo`.

| Crate | What it is |
|---|---|
| `uno-blink` | Builtin-LED blink smoke test (known-good reference build). |
| `thermal-core` | Shared library: 1-Wire/DS18B20 bit-bang, pressure & flow scaling, millis tick, serial protocol parser, and the safety **supervisor** state machine. |
| `uno-test` | **Bench/test firmware.** Sensors live; actuators only via explicit, self-timing-out test commands. Use this first on real hardware. |
| `uno-demo` | **Demo firmware.** PC sets heater/pump/fan percentages and START/STOP; the supervisor owns RUN_EN and enforces the 50 °C / probe-failure / K1-feedback / flow safety rules. |
| `test-pressure` | Smallest per-piece test: A0/A1 ADC counts/mV/(placeholder) kPa at 1 Hz. No outputs driven. |
| `test-flow` | YF-S201 on D2/INT0: pulse total, Hz, L/min at 1 Hz; `RESET` zeroes the counter. |
| `test-ds18b20` | 1-Wire scan + per-probe temperature (milli-°C/raw) for every DS18B20 on D4. |
| `test-gpio` | K1 feedback level (D7) + manual RUN_EN (D8, 30 s auto-off). Energises K1 — treat with care. |
| `test-pwm` | Pump/fan PWM signals (D9/D10), timed tests with auto-off. Signals only: does not drive RUN_EN. |
| `test-heat` | Heater burst signal on D5, hard-limited (≤128/255, ≤5 s). Signal only: does not drive RUN_EN. |

The `test-*` crates each exercise one piece of hardware in isolation
(flash with `just run test-pressure`, etc.); `uno-test` combines them all
and is the one that can also power a load (RUNEN + TEST together). All
dependency versions live in the workspace (virtual) manifest
`firmware/Cargo.toml`; member crates only use `workspace = true`. The
`test-*` crates have **no local dependencies** (only 3rd-party crates):
the few `thermal-core` modules they need (`time`, `protocol`, `pressure`,
`flow`, `onewire`, `ds18b20`, `timed`, and trimmed calibration constants)
are copied into each test crate's `src/` — keep those copies in sync with
`crates/thermal-core/src/` when fixing bugs there.

Serial console: **57600 baud** over USB (`just monitor`). Commands are
ASCII lines (CR or LF), case-insensitive. Temperatures are reported in
**milli-°C** (`25000` = 25.000 °C); `ERR` means the probe read failed.

## uno-test commands

Outputs are OFF at boot. Nothing energises a load except `RUNEN`/`TEST`.

```
PING
HELP
READ                                   one sensor snapshot (also streamed 1/s)
SCAN                                   enumerate DS18B20 ROM ids on D4
TELEMETRY ON|OFF                       periodic SENS line (default ON)
RUNEN ON|OFF                           D8 -> K1 coil driver (ON auto-offs after 30 s)
TEST PUMP <0..255> <1..30 s>           timed PWM test on D9, auto-off at expiry
TEST FAN  <0..255> <1..30 s>           timed PWM test on D10
TEST HEAT <0..128> <1..5 s>            timed heater test on D5 (hard limits, see below)
TEST OFF                               all test outputs off now
STOPALL                                TEST OFF + RUNEN OFF
```

`SENS` line fields: `tout_mc tin_mc p1_counts p1_mv p1_kpa_x10 p2_counts
p2_mv p2_kpa_x10 dp_mv flow_pulses flow_hz_x10 flow_lmin_x100 k1fb_low
runen`. Pressure/flow conversions use the placeholder calibrations in
`crates/thermal-core/src/config.rs` — trust `*_counts`/`*_mv` until calibrated.

Bench notes:

- The load branches are powered through contactor K1. A `TEST` command
  alone only drives the control signal; add `RUNEN ON` first if you want
  the real load to move (K1 then also powers the other branches'
  drivers, with their commands at zero).
- `TEST HEAT` refuses duty > 128/255 or duration > 5 s until the actual
  heater/regulator hardware is confirmed. Heater output is
  time-proportioned over a 100 ms burst frame (whole mains cycles),
  suitable for a zero-cross SSR; see `HEAT_BURST_FRAME_MS` in `config.rs`.
- Run `SCAN`, note both ROM ids, flash `uno-demo`, and pin
  `OUTLET_ROM`/`INLET_ROM` in `crates/thermal-core/src/config.rs` accordingly
  (default auto-assign: first found = outlet, second = inlet).

## uno-demo commands

```
PING
STATUS                                 one TLM line now
START                                  needs both probes healthy and < 50 °C
STOP
CLEAR                                  unlatch a fault (healthy & < 50 °C required)
SET HEAT <0..100>
SET PUMP <0..100>
SET FAN  <0..100>
HELP
```

Behaviour (enforced by `crates/thermal-core/src/supervisor.rs`):

- Start: `RUN_EN` high → K1 feedback (D7 LOW) must confirm within 500 ms →
  pump at setpoint → flow pulses must prove within 3 s → Running.
- Heat output is non-zero only in Running **and** while flow reads > 0.
- Trips (RUN_EN dropped, fault latched, outputs off): either probe
  ≥ 50 °C, any probe failure, K1 feedback lost > 150 ms while running,
  flow not proven in 3 s after pump-on, flow lost > 2 s with pump/heat
  demanded. Motor/fan/heat setpoints are percent (heat is burst-gated,
  pump/fan are Timer1 PWM on D9/D10).
- Restart: `CLEAR` (only when both probes healthy and < 50 °C) then a
  fresh `START`. No auto-restart. The tank thermostat S1 in the K1 coil
  circuit is the independent hardware 50 °C backstop.
- `TLM` telemetry every 1 s: state, fault, temperatures, pressures
  (counts/mV/kPa×10, Δp in mV), flow (Hz×10, L/min×100, total pulses),
  K1 feedback, RUN_EN, and setpoint/output percentages.

## Calibrations still to fill in (`crates/thermal-core/src/config.rs`)

All marked UNVERIFIED in the source; replace with bench/datasheet values:

- `P1_CAL` / `P2_CAL` — pressure sensor ranges over their 0.5–4.5 V output
  (p1 must cover suction vacuum). Raw mV is always reported alongside.
- `FLOW_PULSES_PER_LITRE` — nominal 450 for YF-S201; measure per sensor.
- `OUTLET_ROM` / `INLET_ROM` — from `uno-test` SCAN on the real stand.
- Heater driver type: if the fitted regulator is a DC MOSFET that wants
  smooth PWM instead of burst/whole-cycle control, revisit the D5 output
  stage (currently a plain GPIO gated by `millis()`; Timer0 is taken by
  the 1 ms tick in both firmwares).

## Validation status

- `cargo build --release`, `clippy -D warnings`, `cargo fmt --check` clean;
  sizes (text): uno-blink 262 B, uno-demo ≈ 20.8 KB, uno-test ≈ 20.7 KB,
  test-ds18b20 ≈ 8.5 KB, test-flow ≈ 7.0 KB, test-pwm ≈ 5.9 KB,
  test-pressure ≈ 4.7 KB, test-heat ≈ 5.3 KB, test-gpio ≈ 2.4 KB
  (ATmega328P flash 32 KB).
- Supervisor + protocol logic host-tested (start refusal, start sequence,
  heat gating on flow, over-temp latch/CLEAR rules, K1 timeout/feedback
  loss, parser edge cases).
- simavr: both firmwares boot and stream telemetry; simavr's standalone
  build does not feed stdin to the emulated UART, so command RX was not
  exercised there. No physical board was attached during development —
  first bench run should be `uno-test` (sensors first, outputs off).
