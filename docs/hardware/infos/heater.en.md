# Heater E1 — resistive heating element 12 V · 50 W

> Source: the element's marking (engraving); sheet 07 of the
> [connection-diagram](../../connection-diagram.pdf).
> Русская версия: [heater.md](heater.md)

## Marking

```text
12 В, 50 Вт   (12 V, 50 W)
```

(from the engraving; no full datasheet available)

## Specifications (calculation for a single element)

| Parameter | Value |
|---|---|
| Supply | DC **12 V** — 24 / 36 / 230 V must not be applied |
| Power | 50 W |
| Current at 100 % | 50 / 12 ≈ **4.17 A** |
| Element resistance | 12² / 50 ≈ **2.88 Ω** |
| Terminals | two power leads (resistive element) |
| Immersion rating | cannot be determined from the engraving — check the datasheet |
| Dry running | prohibited — never energize dry |

The mains (230 V) heater variant is excluded (lab work § 3.1).

## Status in the current build (two units: 24 V and 12 V)

Sheet 07: the heater and the fan are fed from the **12 V unit** (cola
B2L400ESB, 12 V / 33.33 A) through **separate keys**; the heater has its own
protection. Command — **D5 `HEAT_CMD`**. The diagram shows the variant with
two power terminals of a resistive element.

- Key: a module with a confirmed current rating **above 4.17 A** under bench
  conditions, a 5 V input and ~977 Hz PWM support. Caution: the IRF520's
  Rds(on) is specified at 10 V gate voltage — do not connect the heater to
  an unverified red board.
- Keep the heater disconnected until the protections are verified.

## Independent protection (mandatory requirement)

In series with the heater supply there must be a unit **independent of the
Arduino** that removes power on:

- overheat,
- water shortage,
- loss of the required flow,

— even when the MOS key is shorted. The unit's switching must be rated for
DC. The 50 °C software threshold and the `STOP` command do not replace it.
Verify the protection without dry heating. Requirement: the protection must
stop heating even with a failed key (see firmware README, step 2 of «Before
the first start»).

## Missing data

- Full element datasheet: immersion rating, mounting method, terminals.
- Concrete implementation of the independent protection (bimetal / sensors /
  valve) not chosen.

## Archived revision (thermal-loop-mos, three PSUs)

PS1 `Supply_DC` (heater PSU, TBD) → F1 «TBD (heater unidentified)» →
U2 ← D5 `HEAT_CMD` → E1 `Load_DC`.
