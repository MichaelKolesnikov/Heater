# Pump M1 — submersible brushless, DC 24 V · 19 W

> Source: the pump case nameplate. Cross-checked against sheet 06 of the
> [connection-diagram](../../connection-diagram.pdf) and the archived
> `hardware/thermal-loop-mos/` revision. Русская версия: [pump.md](pump.md)

## Nameplate (verbatim)

```text
Model:          Water pump
Voltage:        DC24V
Power:          19W
Water flow:     800L/h
Water lift:     5m
R:+             BLK:-
```

## Specifications

| Parameter | Value |
|---|---|
| Supply | DC 24 V |
| Power | 19 W (nominal current ≈ 0.79 A) |
| Flow | up to 800 L/h |
| Head | up to 5 m (drops with lift height) |
| Wires | 2: red `R:+` (+24 V), black `BLK:-` (GND) |
| Control | no control input — internal BLDC driver, power supply is the only control |
| Tachometer | none |
| Construction | submersible, not self-priming; ½″ male thread ports |
| Media | clean or mildly warm water; not acidic/alkaline; up to ~100 °C |

## Wiring and cautions

- Red wire is +24 V, black is GND; keep the polarity.
- **Dry running is prohibited**: the pump must sit under water before power
  is applied.
- DC only; never connect directly to 220 V mains.

## Status in the current build (single 36 V PSU)

Sheet 06 of the [connection-diagram](../../connection-diagram.pdf): the key's
VIN input receives **24 V from a DC/DC converter** (example: MEAN WELL
DDR-60L-24, 24 V / 2.5 A) behind the branch input protection. Command —
**D9 `PUMP_CMD`**.

- Key: a motor-rated 24 V module. Check inrush current and voltage margin in
  the pump and key datasheets. Operation of the "red board" (D4184 class) at
  24 V is **unconfirmed**.
- Mode: **0 or 100 % only** until the manufacturer confirms supply-side PWM
  is acceptable (the firmware itself has no such limit, ~977 Hz).
- First start — with the loop filled and the heater physically disconnected.
- Direct connection to 36 V is prohibited; do not tie the 12 V and 24 V
  positives together.

## Archived revision (thermal-loop-mos, three PSUs)

PS2 `PSU_Brick_220V` → F2 3 А → key U3 ← D9 `PUMP_CMD` → M1 `Pump_DC24V`;
D1 SS54 flyback at the pump terminals, C1 220 µF/50 V at the key; PWM
chopping of the 24 V supply prohibited. Do not apply the archived wiring or
ratings to the single-PSU build.

## Missing data

- Manufacturer/model: the case says only «Water pump», no brand.
- Inrush current not measured; supply-side PWM acceptability not confirmed
  by the manufacturer.
