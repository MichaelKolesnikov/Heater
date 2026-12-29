# Flow sensor — YF-S201 (Sea 帝江)

> Source: the sensor's label (recorded in `hardware/thermal-loop-arduino.md`);
> sheet 08 of the [connection-diagram](../../connection-diagram.pdf).
> Русская версия: [flow-sensor.md](flow-sensor.md)

## Label data

| Parameter | Value |
|---|---|
| Model | YF-S201 |
| Brand on the label | Sea 帝江 |
| Flow range | 1–30 L/min |
| Water pressure | up to 1.75 MPa |
| Supply | 3.5–24 V DC (5 V in this design) |
| Output | pulses; verify the output type on the actual unit |

## Status in the current build (single 36 V PSU)

- Arduino input: **D2** (`FLOW_HZ`).
- For the compatible version: 5 V supply and common GND from the
  low-voltage section.
- If the output is open-collector, check that a pull-up to +5 V is present.
- Before connecting, check the pulse level on D2.

## Calibration

The firmware uses `FLOW_PULSES_PER_LITRE = 450`
(`firmware/crates/thermal-core/src/config.rs`) — a **nominal placeholder**,
not calibrated. Conversion: L/min = Hz × 60 / pulses-per-litre
(`thermal-core/src/flow.rs`).

The minimum flow required by the heater must be verified separately
(firmware README, step 4 of «Before the first start»): the controller sees
the pulses with the loop filled and the heating disabled.
