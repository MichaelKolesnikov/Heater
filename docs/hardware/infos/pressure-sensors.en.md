# Pressure sensors p1 / p2 — model undetermined

> Source: the schematic assumptions; sheet 08 of the
> [connection-diagram](../../connection-diagram.pdf).
> Русская версия: [pressure-sensors.md](pressure-sensors.md)

## What is known

| Ref | Measuring point | Pin | Range requirement |
|---|---|---|---|
| p1 (B1) | before the pump — suction | **A0** | must cover the possible vacuum |
| p2 (B2) | after the pump — discharge | **A1** | must cover the pump outlet pressure |

The difference **Δp = p2 − p1** is the pressure rise across the pump at the
measured flow. Take-off points are tees on the suction and discharge lines.

## Schematic assumption

Symbol: «pressure transducer, 5 V supply, 0.5–4.5 V output». A 5 V supply is
acceptable **only if it matches the selected sensor's marking**; a 0–10 V or
4–20 mA output requires a signal-conditioning converter. Before connecting,
verify the output range and pinout against the unit's datasheet.

## Missing data

- Models, ranges and nameplate data for both sensors (no hw-info files, no
  nameplate photos).
- Firmware calibrations `P1_CAL` / `P2_CAL`
  (`firmware/crates/thermal-core/src/config.rs`) — placeholders.

## Archived revision (thermal-loop-mos)

Symbols «pressure sensor before the pump» / «after the pump» with the same
«5 V, OUT 0.5–4.5 V» assumption.
