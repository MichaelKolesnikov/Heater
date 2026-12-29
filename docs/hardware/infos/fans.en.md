# Fans — Corsair A1225M12S (×1, used) and DF1402512B2HN (×2, spares)

> Source: the fan nameplates. Current build — sheet 05 of the
> [connection-diagram](../../connection-diagram.pdf).
> Русская версия: [fans.md](fans.md)

## Corsair A1225M12S — one unit, used in the bench

Nameplate (verbatim):

```text
12V DC 0.38A BRUSHLESS FAN
CORSAIR®
cRUus
E337557
CE
A1225M12S
MADE IN CHINA
```

| Parameter | Value |
|---|---|
| Size | 120 × 120 × 25 mm |
| Supply | 12 V DC, 0.38 A (≈ 4.56 W) |
| Connector | 3-pin: black GND, red +12 V, yellow tach |
| Tachometer | open-collector, 2 pulses/rev |
| PWM wire | none — voltage control only |
| Start-up | usually will not start below ~5–7 V |
| Certification | cRUus E337557, CE |
| RPM variant | undeterminable from the label: common OEM 1200 RPM ±10 % (32.95 CFM / 0.69 mm-H₂O / ~18 dBA) or 2700 RPM (53.7 CFM / 37 dBA) |

## DF1402512B2HN — ×2, NOT used in the current build

Nameplate (verbatim):

```text
DC BRUSHLESS
MODEL: DF1402512B2HN

12V DC    0.60A    7.2W

TUV SUD
B100473575

cRUus
E313551

MADE IN CHINA
```

| Parameter | Value |
|---|---|
| Size | 140 mm frame (DF1402512 series) |
| Supply | 12 V DC, 0.60 A, 7.2 W; do not exceed 13.8 V |
| Wires | 2: red +12 V, black GND |
| Control / tachometer | neither |
| Likely OEM | ChangFeng-class («DF» prefix) |
| Certification | TÜV SÜD B100473575, cRUus E313551 |

## Status in the current build (single 36 V PSU)

Sheet 05 of the [connection-diagram](../../connection-diagram.pdf):
**one Corsair** on the 12 V rail from the **12 V unit** (shared with the
heater) through its **own** low-voltage MOS key; command — **D10
`FAN_CMD`**; the load return is broken by the key; **the tachometer is
unused** (pin left free). On a typical key module: V+/V− go to the load
(+12 V fan wire on V+, return GND on V−), VIN/GND come from the 12 V unit;
never apply the 24 V (pump unit) voltage or mains voltage to the module.
Mode: **0 or 100 %** until supply-side PWM is confirmed by the
manufacturer. The fan key and the heater key are separate modules even
though they share the 12 V rail.

## Archived revision (thermal-loop-mos: three PSUs, three fans)

PS3 12 V → F3 1 А (Corsair) / F4, F5 2 А (DF) → keys U4/U5/U6 ← D10
`FAN_CMD`; SS14 and 220 µF/25 V at each DF key. Corsair tach:
`FAN1_TACH` → D5 1N4148 diode (cathode toward the fan) → `TACH_IN` →
**D3/INT1**, R3 4.7 kΩ pull-up to +5 V, C5 100 nF filter; readable only
while the fan is powered; below 100 % PWM the low-side key lifts the fan's
GND and the tach/GND paths degrade. Do not apply to the current build.

## Missing data

- Corsair RPM variant (1200 vs 2700 RPM) — determine by running it.
- Supply-side PWM acceptability not confirmed by the manufacturer.
