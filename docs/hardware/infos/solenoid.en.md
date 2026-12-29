# Solenoid valve — EVI 7/9 coil, 12 V DC

> Source: the coil marking; sheet 09 of the
> [connection-diagram](../../connection-diagram.pdf).
> Русская версия: [solenoid.md](solenoid.md)

## Marking (verbatim)

```text
EVI        7/9
12V        DC
6.5W       540mA
100%       ED
IP 65      CE
```

- `EVI 7/9` is the coil series (AMISCO-style), **not the valve model**.
- 100 % ED — continuous duty: rated for permanently applied power.
- IP65 — dust-tight and splash-protected, **not submersible**.

## Specifications

| Parameter | Value |
|---|---|
| Supply | 12 V DC, window ~10.8–13.2 V |
| Consumption | 6.5 W / 540 mA |
| Duty | 100 % ED (continuous) |
| Wires | red «+», black «−» (DC only) |
| Branch protection | ~1 A fuse (T1A) |

## Mandatory operating rules

- Energize the coil only while mounted on the valve body — the body sinks
  the heat; a loose coil overheats.
- **A flyback diode is mandatory** with transistor/key control: the stripe
  (cathode) toward the positive rail, the lower coil end to the key's
  switched minus. With the diode reversed there is a short circuit at
  turn-on. This scheme does not apply to AC coils.
- The valve is probably normally closed (NC): closed with no power. Verify
  the flow arrow and NC/NO marking on the valve body.
- DC only; never connect directly to the 24 V unit — the coil is a 12 V part.

## Status in the current build

Sheet 09 («additional branch · DC coil only») of the
[connection-diagram](../../connection-diagram.pdf): the coil is listed as
12 V / 6.5 W / ~0.54 A — **verify against the actual marking**. This variant
needs a **separate 12 V output channel from the 12 V unit**, its **own
key**, a control command, and a check of what happens to the water flow when
power is lost. In the archived revision the candidate pins are **D6 (free)**
and D7/D8; the mos schematic itself deliberately left the valve out until
its role is clarified (drain / bypass / spare?).

## Missing data

- The valve's role in the bench plumbing and the required behaviour on
  power loss.
- The valve body model (absent from the coil); check the connector for
  «+»/«−» marks or an integrated diode.
