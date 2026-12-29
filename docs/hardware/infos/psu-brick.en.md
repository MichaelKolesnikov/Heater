# Bench power supply units — 24 V (pump) and 12 V (heater + fan)

> Current build: two separate mains PSU units. Русская версия: [psu-brick.md](psu-brick.md)

## Composition

| Unit | Feeds | Load current | Nameplate (read) |
|---|---|---|---|
| **24 V unit — LeaDer 500W-24V** | pump M1 (19 W) directly, via branch protection and key D9 | ≈ 0.79 A + inrush | **DC 24 V, 20.8 A**; input AC180–250, 50/60 Hz; CE, RoHS; MADE IN CHINA 2023.K |
| **12 V unit — cola B2L400ESB** | 50 W heater (4.17 A) + Corsair 0.38 A, through separate keys | ≈ 4.55 A (5.09 A with the valve) | **12 V, max 33.33 A (400 W)**; input 220±20 V, 50 Hz; CE, EAC; IP20; date 11/23 |

The current margin is large: 0.79 A out of 20.8 A, and 4.55 A out of
33.33 A. Replacement examples: MEAN WELL LRS-150-24 (24 V / 6.5 A) and
LRS-150-12 (12 V / 12.5 A).

## Unit specifics

**LeaDer 500W-24V (24 V unit):**
- Output — a **single V+/V− pair** on one end; AC input ⏚ (PE), N, L on the
  opposite end.
- **The DIP switch «Brightness» (25 % / 50 % / 75 % / 100 %)** sets the
  output level. **Set and verify 100 % before connecting the pump** —
  otherwise the pump gets a reduced voltage or fails to start.
- The «Project Specific» marking suggests an LED-driver unit adapted for a
  specific job; at 100 % it works as a ordinary regulated source.

**cola B2L400ESB (12 V unit):**
- Terminals: **adj on the left, +V ×3, −V ×3, ⏚ N L (AC) on the right** —
  the three +/− pairs are one output.
- A **110/220 V selector** on the case (engraved «110V/220V is selected by
  switch»); it is set to 220 V — verify before the first power-on.
- adj adjusts the output voltage, only with a multimeter connected.

## Common requirements for both units

- 220–230 V input; the mains switch (SA1) and input fuse (FU0) are
  separate parts — never replace them with jumpers. Input-protection
  ratings follow the units' datasheets (mains draw ≈ 0.4 A total at 230 V
  including efficiency losses); account for inrush currents and cabling.
- Cord wires (IEC/GOST): brown — L, blue — N, yellow-green — PE.
- **PE is mandatory** for each unit: case to protective earth (FG); never
  operate without verified earth; never bridge PE to N or the output
  minus; never break the PE path.
- Capacitors hold a dangerous charge for ~5 min after switch-off; do not
  open the case; adjust the ADJ trimmer (if present) only with a
  multimeter connected.
- Each unit's output terminals may be grouped in pairs (+V/−V) — it is one
  output; the total current is limited by the unit's datasheet.

## Wiring

- Never tie the 12 V and 24 V positives together.
- The minuses of both units and the Arduino GND meet at **one star point**
  (for non-isolated keys the signal GNDs are tied to the power GNDs;
  verify the units allow their output minuses to be commoned).
- Each load's power current returns to **its own** unit through the key,
  bypassing the Arduino.
- Never connect the heater, fan or valve directly to the 24 V unit (they
  are 12 V parts); never connect the pump to the 12 V unit (12 V will not
  run it).
- A MOS key passes its full input voltage.

## Reference: the removed 36 V unit (nameplate read)

| Parameter | Value |
|---|---|
| Output | 36 V DC, 10 A, 360 W |
| Input | 220–230 V; red «230» switch — input selector, not a power switch |
| Terminals | ADJ regulator on the left; 3 × +V, 3 × −V (one output), PE, N, L on the right |

It was used with two DC/DC converters: 36→12 V (DDR-120C-12, input
33.6–67.2 V) and 36→24 V (DDR-60L-24). With two separate units the scheme
simplifies: no converters and no input-voltage matching to worry about.
