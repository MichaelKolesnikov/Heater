# Real component datasheets (`docs/hardware/infos/`)

Facts below are transcribed from the nameplates/markings of the physical
bench hardware and cross-checked against the current wiring diagram
([connection-diagram.pdf](../connection-diagram.pdf), one 36 V PSU) and the
archived KiCad revision `hardware/thermal-loop-mos/`. The directory is
self-contained: the repo does not depend on notes outside the repo.
Russian originals are the same files without the `.en` suffix.

| Component | File | In the current build (36 V) | Data status |
|---|---|---|---|
| Mains PSU | [psu-brick.en.md](psu-brick.en.md) | one unit, **36 V / 10 A / 360 W** → 2 × DC/DC (12 V and 24 V) | ✅ nameplate read |
| Heater | [heater.en.md](heater.en.md) | **12 V / 50 W**, 12 V rail, key D5 | ⚠️ marking known; immersion rating and independent-protection implementation not chosen |
| Pump | [pump.en.md](pump.en.md) | 24 V / 19 W, DC/DC 24 V, key D9 | ✅ nameplate known; no manufacturer |
| Fan | [fans.en.md](fans.en.md) | **one Corsair A1225M12S** on the 12 V rail, key D10, tach unused | ✅ models known; Corsair RPM variant undetermined |
| Solenoid valve | [solenoid.en.md](solenoid.en.md) | EVI 7/9 — separate 12 V branch, D6 free (sheet 09) | ✅ coil known; role in the plumbing unclear |
| Temperature probes | [temp-sensors.en.md](temp-sensors.en.md) | DS18B20 ×2 on D4, both used by protection | ✅ |
| Flow sensor | [flow-sensor.en.md](flow-sensor.en.md) | YF-S201 on D2, calibration pending | ✅ label known; calibration pending |
| Pressure sensors | [pressure-sensors.en.md](pressure-sensors.en.md) | p1/p2 on A0/A1 | ❌ models and ranges unknown |

Not used in the current build: **DF1402512B2HN ×2** fans (spares).

## Known discrepancy

The older doc `hardware/thermal-loop-arduino.md` marks the pump as
`A4EX41193H12` — this is **not** the real pump's marking (the case shows no
model, just «Water pump»). Do not use.

## Related documents

- Current wiring diagram: [docs/connection-diagram.pdf](../connection-diagram.pdf)
  (+ [interactive HTML](../connection-diagram.html),
  [editable overview](../heater-system.drawio))
- Archived KiCad revision: `hardware/thermal-loop-mos/README.md`
- Firmware contract (pins, commands, modes): `firmware/README.md`
