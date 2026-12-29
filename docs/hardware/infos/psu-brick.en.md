# Mains PSU — single 36 V · 10 A · 360 W unit

> Source: the unit's nameplate (read; sheets 01–02 of the
> [connection-diagram](../../connection-diagram.pdf)).
> Русская версия: [psu-brick.md](psu-brick.md)

## Nameplate data

| Parameter | Value |
|---|---|
| Output | **36 V DC, 10 A, 360 W** |
| Input | 220–230 V mains; red «230» switch |
| Terminals | ADJ regulator block on the left; 3 × +V, 3 × −V, PE, N, L on the right |
| Output terminals | three «+» and three «−» are **the same single output**; the 10 A limit is shared by the whole unit; no jumpers needed |
| Trimmer | ADJ — output voltage adjustment; no 12/24 V modes indicated on the unit |

## Mains input

- The red «230» switch is an **input-voltage selector** (220–230 V), NOT a
  power switch. Do not infer that the unit is de-energized from its internal
  fan stopping.
- The switch SA1 and the input fuse FU0 are **separate parts** — the unit has
  neither. Do not bridge SA1/FU0 with jumpers; do not energize exposed
  terminals. Example rating: **T3.15 A** (slow-blow) — but the actual input
  protection must be selected from the unit's datasheet, taking inrush
  current, cabling and upstream protection into account.
- Cord wires (IEC/GOST): brown — L, blue — N, yellow-green — PE.
- **PE is mandatory**: the protective conductor ties the metal case to the
  socket earth (FG). Never operate the unit without a verified protective
  earth. Never bridge PE to N or to the output minus; never break the PE
  path.
- Capacitors hold a dangerous charge for ~5 min after switch-off; do not
  open the case; adjust ADJ only with a multimeter connected.

## Status in the current build

Sheet 03: the single 36 V unit feeds **two buck DC/DC converters in
parallel**:

| Rail | Loads | Current | Converter example |
|---|---|---|---|
| 12 V | 50 W heater + 0.38 A Corsair | ≈ 4.55 A | MEAN WELL DDR-120C-12 (up to 9 A from a 36 V input) |
| 24 V | 19 W pump | ≈ 0.79 A | MEAN WELL DDR-60L-24 (up to 2.5 A) |

Total on loads ≈ 73.56 W, excluding converter losses and the optional
valve. Wiring rules:

- Never connect the pump, heater, fan, valve, Arduino or sensors directly to
  the 36 V output — a MOS key passes its full input voltage; 36 V is
  dangerous for all three branches even with PWM.
- Never tie the 12 V and 24 V positives together.
- Common ground: for non-isolated keys the signal GNDs are tied to the
  Arduino — verify the converters allow their output minuses to be commoned.
  Each load's power current must return to its own converter through the
  key, bypassing the Arduino. Do not bridge the inputs/outputs of isolated
  DC/DC modules.

## Archived revision (thermal-loop-mos, three PSUs)

The unit appeared as PS2 `PSU_Brick_220V` with a «TBD» rating on the pump
branch (F2 3 А) and a note «if 12 V — reassign it to the fan branch». After
the nameplate was read (36 V) its role changed — see sheets 01–03.
